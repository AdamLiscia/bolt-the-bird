//! Core lane bugs50: a permanent sacrificed by its own ability, by an effect that makes everyone
//! sacrifice, or for a cost is a sacrifice for "whenever a player sacrifices a permanent" too
//! (CR 701.21a). No cards and no engine file of its own; the fixes are in bolt-core/src/game.rs.
//! Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Takes each of `want` that is offered, in order, then stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

/// `answer` when it's legal, else what `f` says.
fn or_else(answer: Action, f: impl Fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| if can(g, answer) { answer } else { f(g) }
}

/// Seat 0 controls `c`, which seat `p` owns.
fn stolen(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].controller = 0;
    c
}

/// Seat 0's creatures attack seat `q`; what triggers on that resolves, answered by `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat with these blocks (blocker, attacker), to the second main phase.
fn to_main2(g: &mut Game, blocks: &[(ObjId, ObjId)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let block = blocks
            .iter()
            .map(|&(blocker, attacker)| Action::Block { blocker, attacker })
            .find(|&a| can(g, a));
        let a = match g.pending {
            Pending::DeclareBlockers(_) => block.unwrap_or(Action::FinishBlocks),
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Everyone passes until seat `q` has priority, in the same step.
fn priority_to(g: &mut Game, q: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step, "seat {q} never had priority");
    }
}

fn untap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = false;
}

fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, only(vec![c]));
}

/// The player asked now, if a decision is waiting.
fn asked(g: &Game) -> Option<usize> {
    match g.pending {
        Pending::Decide(q) => Some(q),
        _ => None,
    }
}

/// Picks what's listed for the player asked, in order; else the first legal answer. Notes who was
/// asked.
fn picks<'a>(want: &'a [ObjId], order: &'a mut Vec<usize>) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = want.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a));
        if let (Some(q), Some(_)) = (asked(g), a) {
            order.push(q);
        }
        a.unwrap_or(l[0])
    }
}

/// The creatures seat `p` controls.
fn creatures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).types.creature).collect()
}

/// Seat 0's next upkeep, with its trigger waiting to resolve.
fn next_upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        (g.turn, g.step) == (turn, Step::Upkeep) && !g.items.is_empty()
    });
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn all_seats(n: usize) -> Vec<usize> {
    (0..n).collect()
}

/// Everything these tests put on the table or cast.
#[test]
fn every_card_used_here_is_supported() {
    for name in [
        "Animate Dead",
        "Ball Lightning",
        "Binding the Old Gods",
        "Braids, Arisen Nightmare",
        "Cauldron Dance",
        "Cataclysmic Gearhulk",
        "Command Tower",
        "Crackling Doom",
        "Deadly Brew",
        "Disenchant",
        "Electroduplicate",
        "Emrakul, the World Anew",
        "Gateway Plaza",
        "Grizzly Bears",
        "Jadar, Ghoulcaller of Nephalia",
        "Kiki-Jiki, Mirror Breaker",
        "Korvold, Fae-Cursed King",
        "Liliana, Dreadhorde General",
        "Llanowar Elves",
        "Mayhem Devil",
        "Mondrak, Glory Dominus",
        "Mulldrifter",
        "Murder",
        "Mythos of Snapdax",
        "Plaguecrafter",
        "Promise of Loyalty",
        "Radiant Solar",
        "Savannah Lions",
        "Sigarda, Host of Herons",
        "Sneak Attack",
        "Sol Ring",
        "The Fire Crystal",
        "The Gitrog Monster",
        "Uro, Titan of Nature's Wrath",
        "Viscera Seer",
        "Waning Wurm",
        "Wave of Vitriol",
        "Zopandrel, Hunger Dominus",
    ] {
        supported(name);
    }
}

// ---------------------------------------------------------------- helpers of this lane

/// Mayhem Devil's damage goes to seat `q`; what's in `picks` is chosen where it's offered; anything
/// optional is declined; else the first legal answer.
fn ans(q: usize, picks: Vec<ObjId>) -> impl Fn(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let face = Action::Target(Target::Player(q));
        if l.contains(&face) {
            return face;
        }
        let picked = picks
            .iter()
            .flat_map(|&c| [Action::Pick(c), Action::Target(Target::Object(c))])
            .find(|a| l.contains(a));
        match picked {
            Some(a) => a,
            None if l.contains(&Action::No) => Action::No,
            None => l[0],
        }
    }
}

/// Plays on until `done`, without attacks or blocks, answering targets and decisions with `f`.
fn play_to(g: &mut Game, done: impl Fn(&Game) -> bool, f: impl Fn(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat 0's first main phase on turn `turn`, with nothing waiting.
fn main_of(turn: u32) -> impl Fn(&Game) -> bool {
    move |g: &Game| {
        (g.turn, g.step) == (turn, Step::Main1) && g.items.is_empty() && g.pending == Pending::Priority(0)
    }
}

/// The damage Mayhem Devil has dealt seat `q`, where nothing else changed their life total.
fn pings(g: &Game, q: usize) -> i32 {
    40 - g.players[q].life
}

/// Two bears for every seat.
fn bears(g: &mut Game) -> Vec<[ObjId; 2]> {
    let seats = 0..g.n_players();
    seats
        .map(|p| [put(g, p, "Grizzly Bears"), put(g, p, "Grizzly Bears")])
        .collect()
}

// ---------------------------------------------------------------- one permanent's own ability

#[test]
fn an_evoked_creature_is_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let c = hand(&mut g, 0, "Mulldrifter");
        act(&mut g, Action::CastAlternative(c));
        run(&mut g, ans(q, vec![]));
        assert_eq!((zone(&g, c), pings(&g, q)), (Zone::Graveyard, 1));
    }
}

/// "At the beginning of the end step, sacrifice this creature"; "sacrifice it unless it escaped".
#[test]
fn a_permanent_that_sacrifices_itself_is_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let uro = hand(&mut g, 0, "Uro, Titan of Nature's Wrath");
        cast_with(&mut g, uro, ans(q, vec![]));
        assert_eq!((zone(&g, uro), pings(&g, q)), (Zone::Graveyard, 1));
        let ball = put(&mut g, 0, "Ball Lightning");
        play_to(&mut g, |g| g.turn == 4, ans(q, vec![]));
        assert_eq!((zone(&g, ball), pings(&g, q)), (Zone::Graveyard, 2));
    }
}

#[test]
fn a_land_you_dont_pay_for_is_sacrificed() {
    for n in [2, 4] {
        for pay in [true, false] {
            let q = n - 1;
            let mut g = multi(n);
            put(&mut g, 0, "Mayhem Devil");
            let c = hand(&mut g, 0, "Gateway Plaza");
            act(&mut g, Action::PlayLand(c));
            if pay {
                run(&mut g, or_else(Action::Yes, ans(q, vec![])));
                assert_eq!((zone(&g, c), pings(&g, q)), (Zone::Battlefield, 0));
            } else {
                run(&mut g, ans(q, vec![]));
                assert_eq!((zone(&g, c), pings(&g, q)), (Zone::Graveyard, 1));
            }
        }
    }
}

/// The Gitrog Monster without a land to sacrifice (lane bugs39 has this line as well).
#[test]
fn gitrog_without_a_land_is_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Mayhem Devil");
        let gitrog = put(&mut g, 0, "The Gitrog Monster");
        play_to(&mut g, main_of(3 + n as u32), ans(q, vec![]));
        assert_eq!((zone(&g, gitrog), pings(&g, q)), (Zone::Graveyard, 1));
    }
}

#[test]
fn a_creature_whose_last_time_counter_goes_is_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let wurm = hand(&mut g, 0, "Waning Wurm");
        cast_with(&mut g, wurm, ans(q, vec![]));
        play_to(&mut g, main_of(3 + n as u32), ans(q, vec![]));
        assert_eq!((zone(&g, wurm), pings(&g, q)), (Zone::Battlefield, 0));
        play_to(&mut g, main_of(3 + 2 * n as u32), ans(q, vec![]));
        assert_eq!((zone(&g, wurm), pings(&g, q)), (Zone::Graveyard, 1));
    }
}

// ---------------------------------------------------------------- at a later step

#[test]
fn a_creature_put_in_until_the_end_step_is_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let sneak = put(&mut g, 0, "Sneak Attack");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Activate(sneak, 0));
        run(&mut g, ans(q, vec![bear]));
        assert_eq!((zone(&g, bear), pings(&g, q)), (Zone::Battlefield, 0));
        play_to(&mut g, |g| g.turn == 4, ans(q, vec![]));
        assert_eq!((zone(&g, bear), pings(&g, q)), (Zone::Graveyard, 1));
    }
}

#[test]
fn a_decayed_attacker_is_sacrificed_at_end_of_combat() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        put(&mut g, 0, "Jadar, Ghoulcaller of Nephalia");
        play_to(&mut g, main_of(3 + n as u32), ans(q, vec![]));
        let zombie = tokens(&g, 0, "Zombie");
        assert_eq!((zombie.len(), pings(&g, q)), (1, 0));
        attack(&mut g, &zombie, q, ans(q, vec![]));
        to_main2(&mut g, &[], ans(q, vec![]));
        assert!(tokens(&g, 0, "Zombie").is_empty());
        assert_eq!(pings(&g, q), 2 + 1, "its combat damage and the sacrifice");
    }
}

#[test]
fn animate_deads_creature_is_sacrificed_when_the_aura_leaves() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let aura = hand(&mut g, 0, "Animate Dead");
        cast_with(&mut g, aura, ans(q, vec![bear]));
        assert_eq!((zone(&g, bear), pings(&g, q)), (Zone::Battlefield, 0));
        let disenchant = hand(&mut g, 0, "Disenchant");
        cast_with(&mut g, disenchant, ans(q, vec![aura]));
        assert_eq!(
            (zone(&g, aura), zone(&g, bear)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(pings(&g, q), 1, "the creature, not the Aura");
    }
}

// ---------------------------------------------------------------- "sacrifices the rest"

/// Seat 0 keeps Mayhem Devil and loses two bears; every other seat keeps one bear of two.
#[test]
fn what_nobody_chose_to_keep_is_sacrificed() {
    for n in [2, 4] {
        for card in ["Cataclysmic Gearhulk", "Promise of Loyalty"] {
            let q = n - 1;
            let mut g = multi(n);
            let devil = put(&mut g, 0, "Mayhem Devil");
            bears(&mut g);
            let c = hand(&mut g, 0, card);
            cast_with(&mut g, c, ans(q, vec![devil]));
            assert_eq!(zone(&g, devil), Zone::Battlefield, "{card}");
            assert_eq!(named(&g, 0, "Grizzly Bears").len(), 0, "{card}");
            for p in 1..n {
                assert_eq!(named(&g, p, "Grizzly Bears").len(), 1, "{card}: seat {p}");
            }
            assert_eq!(pings(&g, q), 2 + (n as i32 - 1), "{card}");
        }
    }
}

/// Mythos of Snapdax, with each player choosing and with its caster choosing for everyone.
#[test]
fn mythos_of_snapdax_sacrifices_the_rest_either_way() {
    for n in [2, 4] {
        for lands in [["Plains"; 4], ["Plains", "Plains", "Swamp", "Mountain"]] {
            let q = n - 1;
            let mut g = game_with(n, 0);
            for land in lands {
                put(&mut g, 0, land);
            }
            let devil = put(&mut g, 0, "Mayhem Devil");
            bears(&mut g);
            let c = hand(&mut g, 0, "Mythos of Snapdax");
            cast_with(&mut g, c, ans(q, vec![devil]));
            assert_eq!(named(&g, 0, "Grizzly Bears").len(), 0, "{lands:?}");
            for p in 1..n {
                assert_eq!(named(&g, p, "Grizzly Bears").len(), 1, "{lands:?}: seat {p}");
            }
            assert_eq!(pings(&g, q), 2 + (n as i32 - 1), "{lands:?}");
        }
    }
}

/// Each opponent keeps one creature and one land of two each.
#[test]
fn lilianas_last_ability_makes_opponents_sacrifice_the_rest() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Mayhem Devil");
        let liliana = put(&mut g, 0, "Liliana, Dreadhorde General");
        g.objects[liliana.0 as usize].loyalty = 9;
        bears(&mut g);
        for p in 0..n {
            put(&mut g, p, "Forest");
            put(&mut g, p, "Forest");
        }
        act(&mut g, Action::Loyalty(liliana, 2));
        run(&mut g, ans(q, vec![]));
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2);
        for p in 1..n {
            let left = (named(&g, p, "Grizzly Bears").len(), named(&g, p, "Forest").len());
            assert_eq!(left, (1, 1), "seat {p}");
        }
        assert_eq!(pings(&g, q), 2 * (n as i32 - 1));
    }
}

/// Sigarda, Host of Herons: an opponent's ability can't make her player sacrifice.
#[test]
fn lilianas_last_ability_takes_nothing_from_sigardas_player() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let liliana = put(&mut g, 0, "Liliana, Dreadhorde General");
        g.objects[liliana.0 as usize].loyalty = 9;
        for p in 1..n {
            put(&mut g, p, "Sigarda, Host of Herons");
        }
        let before: Vec<usize> = (0..n).map(|p| g.permanents(p).count()).collect();
        act(&mut g, Action::Loyalty(liliana, 2));
        run(&mut g, ans(q, vec![]));
        for p in 1..n {
            assert_eq!(g.permanents(p).count(), before[p], "seat {p}");
        }
        assert_eq!(pings(&g, q), 0);
    }
}

/// Emrakul leaving: all creatures its controller has. Seat `q` watches, so nothing hides it.
#[test]
fn emrakul_leaving_sacrifices_all_your_creatures() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, q, "Mayhem Devil");
        let b = bears(&mut g);
        let seer = put(&mut g, 0, "Viscera Seer");
        let emrakul = put(&mut g, 0, "Emrakul, the World Anew");
        act(&mut g, Action::ActivateWith(seer, 0, emrakul));
        run(&mut g, ans(q, vec![]));
        for c in [emrakul, seer, b[0][0], b[0][1]] {
            assert_eq!(zone(&g, c), Zone::Graveyard);
        }
        assert_eq!(zone(&g, b[q][0]), Zone::Battlefield);
        assert_eq!(pings(&g, q), 4);
    }
}

#[test]
fn wave_of_vitriol_sacrifices_artifacts_and_nonbasic_lands() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        for p in 0..n {
            put(&mut g, p, "Sol Ring");
            put(&mut g, p, "Command Tower");
        }
        let c = hand(&mut g, 0, "Wave of Vitriol");
        cast_with(&mut g, c, ans(q, vec![]));
        for p in 0..n {
            assert!(named(&g, p, "Sol Ring").is_empty() && named(&g, p, "Command Tower").is_empty());
        }
        assert_eq!(pings(&g, q), 2 * n as i32);
    }
}

#[test]
fn deadly_brew_is_a_sacrifice_for_every_player() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let mine: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let c = hand(&mut g, 0, "Deadly Brew");
        cast_with(&mut g, c, ans(q, mine.clone()));
        for &b in &mine {
            assert_eq!(zone(&g, b), Zone::Graveyard);
        }
        assert_eq!(pings(&g, q), n as i32);
    }
}

/// It's the permanent's controller who sacrificed it: Korvold counts only his own player's two.
#[test]
fn each_player_sacrifices_their_own() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        bears(&mut g);
        let c = hand(&mut g, 0, "Cataclysmic Gearhulk");
        cast_with(&mut g, c, ans(q, vec![korvold]));
        assert!(named(&g, q, "Grizzly Bears").is_empty());
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
        assert_eq!(g.obj(korvold).counters, 2);
    }
}

// ---------------------------------------------------------------- Braids

#[test]
fn braids_and_each_opponent_who_agrees_sacrifice() {
    for n in [2, 4] {
        for agree in [true, false] {
            let q = n - 1;
            let mut g = multi(n);
            put(&mut g, 0, "Mayhem Devil");
            put(&mut g, 0, "Braids, Arisen Nightmare");
            let mut picks: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
            if !agree {
                picks.truncate(1);
            }
            play_to(&mut g, |g| g.turn == 4, ans(q, picks.clone()));
            for &b in &picks {
                assert_eq!(zone(&g, b), Zone::Graveyard);
            }
            if agree {
                assert_eq!(pings(&g, q), n as i32);
            } else {
                assert_eq!(pings(&g, q), 1 + 2, "one sacrifice, and Braids' 2 life");
            }
        }
    }
}

// ---------------------------------------------------------------- costs

#[test]
fn two_permanents_sacrificed_for_a_cost_are_two_sacrifices() {
    for n in [2, 4] {
        for card in ["Zopandrel, Hunger Dominus", "Mondrak, Glory Dominus"] {
            let q = n - 1;
            let mut g = multi(n);
            put(&mut g, 0, "Mayhem Devil");
            let c = put(&mut g, 0, card);
            let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Savannah Lions"));
            act(&mut g, Action::ActivateWith(c, 0, a));
            act(&mut g, Action::Pick(b));
            run(&mut g, ans(q, vec![]));
            assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
            assert_eq!(pings(&g, q), 2, "{card}");
            assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
        }
    }
}

// ---------------------------------------------------------------- Tomb of Annihilation

/// Casts `cards` with Radiant Solar out: each ventures into Tomb of Annihilation, by way of Veils of
/// Fear (`Mode(0)`) or the Oubliette (`Mode(1)`).
fn tomb(g: &mut Game, way: u8, cards: &[&str], q: usize, picks: &[ObjId]) {
    for name in cards {
        let c = hand(g, 0, name);
        let f = ans(q, picks.to_vec());
        cast_with(g, c, |g| match g.decision {
            Some(Decision::ChooseDungeon { .. }) => Action::Mode(2),
            Some(Decision::ChooseRoom { .. }) => Action::Mode(way),
            _ => f(g),
        });
    }
}

#[test]
fn the_oubliette_sacrifices_three() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        put(&mut g, 0, "Radiant Solar");
        let ring = put(&mut g, 0, "Sol Ring");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let land = named(&g, 0, "Island")[0];
        hand(&mut g, 0, "Murder"); // to discard
        tomb(
            &mut g,
            1,
            &["Llanowar Elves", "Savannah Lions"],
            q,
            &[ring, bear, land],
        );
        for c in [ring, bear, land] {
            assert_eq!(zone(&g, c), Zone::Graveyard);
        }
        assert_eq!(pings(&g, q), 1 + 3, "the Trapped Entry and three sacrifices");
    }
}

#[test]
fn sandfall_cell_is_a_sacrifice_for_each_player_who_makes_one() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        put(&mut g, 0, "Radiant Solar");
        let lands: Vec<ObjId> = (0..n).map(|p| named(&g, p, "Island")[0]).collect();
        tomb(
            &mut g,
            0,
            &["Llanowar Elves", "Savannah Lions", "Grizzly Bears"],
            q,
            &lands,
        );
        for &c in &lands {
            assert_eq!(zone(&g, c), Zone::Graveyard);
        }
        assert_eq!(
            pings(&g, q),
            1 + 2 + n as i32,
            "the Trapped Entry, the Veils of Fear and the sacrifices"
        );
    }
}

// ---------------------------------------------------------------- other games

/// Dying and being discarded still aren't sacrifices.
#[test]
fn what_dies_or_is_discarded_isnt_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let korvold = put(&mut g, 0, "Korvold, Fae-Cursed King");
        let bear = put(&mut g, 0, "Grizzly Bears");
        for _ in 0..12 {
            hand(&mut g, 0, "Grizzly Bears");
        }
        murder(&mut g, bear);
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        play_to(&mut g, |g| g.turn == 4, ans(q, vec![]));
        assert_eq!(g.players[0].hand.len(), 7);
        assert_eq!((pings(&g, q), g.obj(korvold).counters), (0, 0));
    }
}

// ---------------------------------------------------------------- Sagas

/// CR 715.4: after its final chapter "that Saga's controller sacrifices it".
#[test]
fn a_saga_after_its_last_chapter_is_sacrificed_by_its_controller() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let mine = put(&mut g, 0, "Korvold, Fae-Cursed King");
        let theirs = put(&mut g, q, "Korvold, Fae-Cursed King");
        let saga = put(&mut g, q, "Binding the Old Gods");
        g.objects[saga.0 as usize].lore = 2;
        act(&mut g, Action::PassPriority);
        assert_eq!(zone(&g, saga), Zone::Battlefield);
        g.objects[saga.0 as usize].lore = 3;
        act(&mut g, Action::PassPriority);
        run(&mut g, ans(q, vec![]));
        assert_eq!((zone(&g, saga), pings(&g, q)), (Zone::Graveyard, 1));
        assert_eq!((g.obj(theirs).counters, g.obj(mine).counters), (1, 0));
    }
}

// ---------------------------------------------------------------- nothing to choose between

/// "Each opponent sacrifices a creature with the greatest power": one such creature, or a tie.
#[test]
fn the_only_creature_with_the_greatest_power_is_sacrificed_too() {
    for n in [2, 4] {
        for tie in [false, true] {
            let q = n - 1;
            let mut g = multi(n);
            put(&mut g, 0, "Mayhem Devil");
            for p in 1..n {
                put(&mut g, p, "Grizzly Bears");
                put(&mut g, p, if tie { "Grizzly Bears" } else { "Llanowar Elves" });
            }
            let c = hand(&mut g, 0, "Crackling Doom");
            cast_with(&mut g, c, ans(q, vec![]));
            for p in 1..n {
                assert_eq!(named(&g, p, "Grizzly Bears").len(), usize::from(tie), "seat {p}");
            }
            assert_eq!(
                pings(&g, q),
                2 + (n as i32 - 1),
                "its 2 damage and each sacrifice"
            );
        }
    }
}

/// Plaguecrafter: "each player sacrifices a creature or planeswalker", with one to take or two.
#[test]
fn a_players_only_creature_is_sacrificed_to_plaguecrafter() {
    for n in [2, 4] {
        for each in [1, 2] {
            let q = n - 1;
            let mut g = multi(n);
            let devil = put(&mut g, 0, "Mayhem Devil");
            for p in 1..n {
                for _ in 0..each {
                    put(&mut g, p, "Grizzly Bears");
                }
            }
            let c = hand(&mut g, 0, "Plaguecrafter");
            cast_with(&mut g, c, ans(q, vec![c]));
            assert_eq!(
                (zone(&g, c), zone(&g, devil)),
                (Zone::Graveyard, Zone::Battlefield)
            );
            for p in 1..n {
                assert_eq!(named(&g, p, "Grizzly Bears").len(), each - 1, "seat {p}");
            }
            assert_eq!(pings(&g, q), n as i32);
        }
    }
}

// ---------------------------------------------------------------- another player controls it by then

/// Seat `p` gains control of `c`.
fn give(g: &mut Game, c: ObjId, p: usize) {
    g.objects[c.0 as usize].controller = p;
}

/// `c` has entered and what triggered on that waits on the stack; somebody has priority.
fn entered(g: &mut Game, c: ObjId, q: usize) {
    play_to(
        g,
        |g| {
            zone(g, c) == Zone::Battlefield
                && !g.items.is_empty()
                && matches!(g.pending, Pending::Priority(_))
        },
        ans(q, vec![]),
    );
}

/// "Sacrifice it" is an instruction to the ability's controller, who can't sacrifice another player's
/// permanent (CR 701.21a). Seat `q`'s Korvold shows that they haven't sacrificed it either.
#[test]
fn a_permanent_someone_else_controls_by_then_isnt_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        // Ball Lightning, "at the beginning of the end step, sacrifice this creature".
        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        let ball = put(&mut g, 0, "Ball Lightning");
        play_to(
            &mut g,
            |g| g.step == Step::End && !g.items.is_empty() && matches!(g.pending, Pending::Priority(_)),
            ans(q, vec![]),
        );
        give(&mut g, ball, q);
        run(&mut g, ans(q, vec![]));
        assert_eq!((zone(&g, ball), g.obj(korvold).counters), (Zone::Battlefield, 0));

        // Uro, "sacrifice it unless it escaped".
        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        let uro = hand(&mut g, 0, "Uro, Titan of Nature's Wrath");
        act(&mut g, Action::Cast(uro));
        entered(&mut g, uro, q);
        give(&mut g, uro, q);
        run(&mut g, ans(q, vec![]));
        assert_eq!((zone(&g, uro), g.obj(korvold).counters), (Zone::Battlefield, 0));

        // Gateway Plaza, "sacrifice it unless you pay {1}": seat 0 is asked and doesn't pay.
        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        let plaza = hand(&mut g, 0, "Gateway Plaza");
        act(&mut g, Action::PlayLand(plaza));
        entered(&mut g, plaza, q);
        give(&mut g, plaza, q);
        run(&mut g, ans(q, vec![]));
        assert_eq!((zone(&g, plaza), g.obj(korvold).counters), (Zone::Battlefield, 0));
    }
}

/// The Gitrog Monster, "sacrifice The Gitrog Monster unless you sacrifice a land", with and without one.
#[test]
fn gitrog_someone_else_controls_by_then_isnt_sacrificed() {
    for n in [2, 4] {
        for k in [0, 1] {
            let q = n - 1;
            let mut g = game_with(n, k);
            let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
            let gitrog = put(&mut g, 0, "The Gitrog Monster");
            next_upkeep(&mut g);
            give(&mut g, gitrog, q);
            run(&mut g, ans(q, vec![]));
            assert_eq!(
                (zone(&g, gitrog), g.obj(korvold).counters),
                (Zone::Battlefield, 0)
            );
        }
    }
}

/// "Sacrifice it at the beginning of the next end step" belongs to the player whose ability said so
/// (CR 603.7e), and there's only one next end step.
#[test]
fn what_someone_else_controls_at_the_next_end_step_stays() {
    for n in [2, 4] {
        for card in ["Sneak Attack", "Kiki-Jiki, Mirror Breaker", "The Fire Crystal"] {
            for given in [true, false] {
                let q = n - 1;
                let mut g = multi(n);
                let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
                let x = put(&mut g, 0, card);
                let sneak = card == "Sneak Attack";
                let bear = if sneak {
                    hand(&mut g, 0, "Grizzly Bears")
                } else {
                    put(&mut g, 0, "Grizzly Bears")
                };
                act(&mut g, Action::Activate(x, 0));
                run(&mut g, ans(q, vec![bear]));
                let it = if sneak {
                    bear
                } else {
                    tokens(&g, 0, "Grizzly Bears")[0]
                };
                if given {
                    give(&mut g, it, q);
                }
                play_to(&mut g, |g| g.turn == 4, ans(q, vec![]));
                assert_eq!(g.battlefield.contains(&it), given, "{card}");
                give(&mut g, it, 0);
                play_to(&mut g, |g| g.turn == 5, ans(q, vec![]));
                assert_eq!(g.battlefield.contains(&it), given, "{card}");
                assert_eq!(g.obj(korvold).counters, 0, "{card}");
            }
        }
    }
}

/// The same for a decayed attacker, "sacrifice it at end of combat".
#[test]
fn a_decayed_attacker_someone_else_controls_by_then_isnt_sacrificed() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        put(&mut g, 0, "Jadar, Ghoulcaller of Nephalia");
        play_to(&mut g, main_of(3 + n as u32), ans(q, vec![]));
        let zombie = tokens(&g, 0, "Zombie");
        attack(&mut g, &zombie, q, ans(q, vec![]));
        play_to(&mut g, |g| g.step == Step::CombatDamage, ans(q, vec![]));
        give(&mut g, zombie[0], q);
        to_main2(&mut g, &[], ans(q, vec![]));
        assert_eq!(tokens(&g, q, "Zombie"), zombie);
        assert_eq!(g.obj(korvold).counters, 0);
    }
}

/// Where the text leaves it to whoever controls the permanent then, that player sacrifices it: evoke
/// ("its controller sacrifices it", CR 702.74a), vanishing (its own trigger as the last time counter
/// goes, CR 702.63a), Cauldron Dance ("its controller sacrifices it"), and a token that itself has "at
/// the beginning of the end step, sacrifice this token" (Electroduplicate).
#[test]
fn what_its_controller_sacrifices_is_sacrificed_by_the_new_controller() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        let c = hand(&mut g, 0, "Mulldrifter");
        act(&mut g, Action::CastAlternative(c));
        entered(&mut g, c, q);
        give(&mut g, c, q);
        run(&mut g, ans(q, vec![]));
        assert_eq!((zone(&g, c), g.obj(korvold).counters), (Zone::Graveyard, 1));

        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        let wurm = put(&mut g, 0, "Waning Wurm");
        g.objects[wurm.0 as usize].time_counters = 1;
        next_upkeep(&mut g);
        give(&mut g, wurm, q);
        run(&mut g, ans(q, vec![]));
        assert_eq!((zone(&g, wurm), g.obj(korvold).counters), (Zone::Graveyard, 1));

        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        let back = graveyard(&mut g, 0, "Grizzly Bears");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        let dance = hand(&mut g, 0, "Cauldron Dance");
        cast_with(&mut g, dance, ans(q, vec![back, bear]));
        assert_eq!(zone(&g, bear), Zone::Battlefield);
        give(&mut g, bear, q);
        play_to(&mut g, |g| g.turn == 4, ans(q, vec![]));
        assert_eq!((zone(&g, bear), g.obj(korvold).counters), (Zone::Graveyard, 1));

        let mut g = multi(n);
        let korvold = put(&mut g, q, "Korvold, Fae-Cursed King");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let copy = hand(&mut g, 0, "Electroduplicate");
        cast_with(&mut g, copy, ans(q, vec![bear]));
        let token = tokens(&g, 0, "Grizzly Bears")[0];
        give(&mut g, token, q);
        play_to(&mut g, |g| g.turn == 4, ans(q, vec![]));
        assert!(!g.battlefield.contains(&token));
        assert_eq!(g.obj(korvold).counters, 1);
    }
}
