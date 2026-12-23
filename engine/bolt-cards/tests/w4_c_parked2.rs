//! Cards push 4, lane parked2. Scripts in src/scripts/w4_c_parked2.rs. Helpers copied from
//! handoff/push4/test_helpers.rs.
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

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` offered (as a target), else yes, else the first legal action.
fn aim(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// Passes until seat `q` has priority.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `card` attacks one player each, unblocked, to the second main phase.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// These cards on top of `p`'s library, the first one on top.
fn top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names.iter().rev().map(|n| library(g, p, n)).collect();
    v.reverse();
    v
}

/// The cards offered as picks now, in the order of their ids.
fn offered(g: &Game) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect();
    v.sort_by_key(|c| c.0);
    v
}

fn sorted(v: &[ObjId]) -> Vec<ObjId> {
    let mut v = v.to_vec();
    v.sort_by_key(|c| c.0);
    v
}

/// Picks `c` when it's offered, else the first legal action.
fn take(c: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if can(g, Action::Pick(c)) {
            Action::Pick(c)
        } else {
            first(g)
        }
    }
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// On to seat `p`'s declaration of attackers on `turn`.
fn attackers(g: &mut Game, turn: u32, p: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lands(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.types_of(x).land).collect()
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    lands(g, p).into_iter().filter(|&x| g.obj(x).tapped).count()
}

#[test]
fn every_lane_w4_c_parked2_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_PARKED2_SCRIPTED {
        supported(name);
    }
}

// ---- X of the spell it was ----

#[test]
fn exocrine_hits_everyone_and_draws_from_five_four_seats() {
    for (x, drawn) in [(3, 0), (5, 1)] {
        let mut g = multi(4);
        let far = put(&mut g, 2, "Serra Angel"); // 4/4
        let own = put(&mut g, 0, "Serra Angel");
        let c = hand(&mut g, 0, "Exocrine");
        act(&mut g, Action::CastX(c, x));
        let before = hand_size(&g, 0);
        settle(&mut g);
        let n = i32::from(x);
        assert_eq!(life(&g), vec![40 - n; 4]);
        assert_eq!((g.power(c), g.obj(c).damage), (2 + n, 0), "each other creature");
        for angel in [far, own] {
            assert_eq!(zone(&g, angel) == Zone::Battlefield, x < 4, "X is {x}");
        }
        assert_eq!(hand_size(&g, 0), before + drawn, "X is {x}");
    }
}

#[test]
fn sporocyst_puts_x_basics_in_tapped_four_seats() {
    for x in [2, 5] {
        let mut g = multi(4);
        let c = hand(&mut g, 0, "Sporocyst");
        act(&mut g, Action::CastX(c, x));
        let before: Vec<usize> = (0..4).map(|p| lands(&g, p).len()).collect();
        let (paid, cards) = (tapped_lands(&g, 0), hand_size(&g, 0));
        assert_eq!(paid, 2 * usize::from(x) + 1, "{{X}}{{X}}{{G}}");
        run(&mut g, |g| {
            assert_ne!(g.pending, Pending::Decide(1), "only you search");
            match offered(g).first() {
                Some(&land) => Action::Pick(land),
                None => first(g),
            }
        });
        let n = usize::from(x);
        let after: Vec<usize> = (0..4).map(|p| lands(&g, p).len()).collect();
        assert_eq!(after, [before[0] + n, before[1], before[2], before[3]]);
        assert_eq!(tapped_lands(&g, 0), paid + n, "they enter tapped");
        assert_eq!((g.power(c), g.toughness(c)), (n as i32, n as i32));
        assert_eq!(hand_size(&g, 0), cards + usize::from(x >= 5), "ravenous");
    }
}

#[test]
fn sporocyst_may_find_fewer() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sporocyst");
    act(&mut g, Action::CastX(c, 3));
    let before = lands(&g, 0).len();
    let mut found = 0;
    run(&mut g, |g| match offered(g).first() {
        Some(&land) if found == 0 => {
            found += 1;
            Action::Pick(land)
        }
        Some(_) => Action::No,
        None => first(g),
    });
    assert_eq!(lands(&g, 0).len(), before + 1, "up to X");
}

// ---- "you may pay" ----

#[test]
fn elenda_and_azor_pay_for_cards_as_they_attack() {
    for (seats, q) in [(2, 1), (4, 2)] {
        for x in [Some(4), None] {
            let mut g = multi(seats);
            let e = put(&mut g, 0, "Elenda and Azor");
            attackers(&mut g, 3, 0);
            let how = if seats > 2 {
                Action::AttackPlayer(e, q)
            } else {
                Action::Attack(e)
            };
            act(&mut g, how);
            if g.pending == Pending::DeclareAttackers(0) {
                act(&mut g, Action::FinishAttacks);
            }
            let before = hand_size(&g, 0);
            let mut asked = 0;
            run(&mut g, |g| {
                asked += 1;
                assert_eq!(g.pending, Pending::Decide(0));
                assert!(!can(g, Action::Mode(23)), "25 lands pay for 22 at most");
                x.map_or(Action::No, Action::Mode)
            });
            assert_eq!(asked, 1);
            let (drawn, paid) = x.map_or((0, 0), |x| (usize::from(x), usize::from(x) + 3));
            assert_eq!(hand_size(&g, 0), before + drawn);
            assert_eq!(tapped_lands(&g, 0), paid, "{{X}}{{W}}{{U}}{{B}}");
        }
    }
}

#[test]
fn elenda_and_azor_pay_life_for_knights_at_each_end_step() {
    for yes in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Elenda and Azor");
        let c = hand(&mut g, 0, "Divination");
        cast_with(&mut g, c, first);
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!((g.turn, g.step, g.pending), (3, Step::End, Pending::Decide(0)));
        let drawn = g.draws_this_turn[0] as usize;
        assert!(drawn >= 2);
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        let knights = tokens(&g, 0, "Vampire Knight");
        assert_eq!(life(&g), vec![if yes { 36 } else { 40 }, 40]);
        assert_eq!(knights.len(), if yes { drawn } else { 0 });
        for k in knights {
            assert_eq!((g.power(k), g.toughness(k)), (1, 1));
            assert!(g.keywords(k).has(Keywords::LIFELINK));
        }
        // An opponent's end step too.
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!((g.turn, g.step, g.pending), (4, Step::End, Pending::Decide(0)));
    }
}

// ---- the colors of a spell ----

#[test]
fn jenson_carthalion_scries_and_makes_an_angel_for_all_five_colors() {
    for (spell, asks, angels) in [
        ("Fusion Elemental", true, 1),
        ("Chrome Courier", true, 0),
        ("Bear Cub", false, 0),
    ] {
        let mut g = game2();
        put(&mut g, 0, "Jenson Carthalion, Druid Exile");
        let c = hand(&mut g, 0, spell);
        act(&mut g, Action::Cast(c));
        let mut scried = false;
        run(&mut g, |g| {
            scried |= matches!(g.decision, Some(Decision::Scry { .. }));
            first(g)
        });
        assert_eq!(scried, asks, "{spell}");
        let made = tokens(&g, 0, "Angel");
        assert_eq!(made.len(), angels, "{spell}");
        for a in made {
            assert_eq!((g.power(a), g.toughness(a)), (4, 4));
            let k = g.keywords(a);
            assert!(k.has(Keywords::FLYING) && k.has(Keywords::VIGILANCE));
        }
    }
}

#[test]
fn jenson_carthalion_turns_five_mana_into_five_colors() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jenson Carthalion, Druid Exile");
    let c = hand(&mut g, 0, "Fusion Elemental");
    // Five Plains are all that's left to tap.
    for x in lands(&g, 0) {
        g.objects[x.0 as usize].tapped = g.def_of(x).name != "Plains";
    }
    assert!(!can(&g, Action::Cast(c)));
    act(&mut g, Action::Activate(j, 0));
    settle(&mut g);
    assert!(g.obj(j).tapped);
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Angel").len(), 1);
}

// ---- triggers about an opponent ----

#[test]
fn battle_mammoth_draws_when_an_opponent_targets_yours_four_seats() {
    let mut g = multi(4);
    let mammoth = put(&mut g, 0, "Battle Mammoth"); // 6/5
    let bear = put(&mut g, 0, "Bear Cub");
    let far = put(&mut g, 1, "Bear Cub");
    let own = hand(&mut g, 0, "Shock");
    let mut before = hand_size(&g, 0) - 1;
    cast_with(&mut g, own, aim(vec![obj(mammoth)]));
    assert_eq!(hand_size(&g, 0), before, "your own spell");
    for (target, yes, drawn) in [(mammoth, false, 0), (bear, true, 1), (far, true, 0)] {
        let s = hand(&mut g, 2, "Shock");
        priority_to(&mut g, 2);
        act(&mut g, Action::Cast(s));
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => pick(vec![obj(target)])(g),
            _ if yes => yes_or_first(g),
            _ => no_or_first(g),
        });
        before += drawn;
        assert_eq!(
            hand_size(&g, 0),
            before,
            "only for a permanent of yours, if you like"
        );
    }
}

#[test]
fn battle_mammoth_is_foretold() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Battle Mammoth");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((zone(&g, c), tapped_lands(&g, 0)), (Zone::Exile, 2));
    assert!(!can(&g, Action::Cast(c)), "not the turn it was foretold");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), 4, "{{2}}{{G}}{{G}}");
}

#[test]
fn pain_distributor_gives_treasures_and_hits_the_artifacts_player_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Pain Distributor");
    let ring = put(&mut g, 2, "Sol Ring");
    let mine = put(&mut g, 0, "Sol Ring");
    for (turn, seat) in [(3, 0), (4, 1)] {
        turn_of(&mut g, turn, seat);
        for _ in 0..2 {
            let c = hand(&mut g, seat, "Memnite");
            cast_with(&mut g, c, first);
        }
        let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Treasure").len()).collect();
        let want: Vec<usize> = (0..4).map(|p| usize::from(p <= seat)).collect();
        assert_eq!(made, want, "the first spell only, for whoever cast it");
    }
    for x in [mine, ring] {
        let c = hand(&mut g, 1, "Disenchant");
        cast_with(&mut g, c, pick(vec![obj(x)]));
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(life(&g), vec![40, 40, 39, 40], "not for your own artifact");
}
