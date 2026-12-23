//! Push 4, lane bugs85: changelings and costs for spells of a type; threshold and tokens (bolt-core game/w4c_bugs85.rs).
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
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone,
};
use common::act;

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

// ---- this lane's helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 attacks seat `q` with `who`; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The first stop with priority in `step` of turn `turn`, what triggered then still on the stack.
fn at(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(g.active)
    });
}

/// `at`, then everything on the stack resolves.
fn through(g: &mut Game, turn: u32, step: Step) {
    at(g, turn, step);
    settle(g);
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Passes until `done` (no attacks or blocks), answering targets and decisions with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// This turn's second main phase, everything before it resolved.
fn second_main(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let turn = g.turn;
    until(
        g,
        |g| {
            assert_eq!(g.turn, turn);
            g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        },
        f,
    );
}

/// `x` is attached to `to`.
fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    g.objects[x.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 casts an instant at `x`; what it leaves on the stack stays there.
fn at_instant(g: &mut Game, name: &str, x: ObjId) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, at_object(x));
    }
    while zone(g, c) == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// Player `p` holds exactly `k` cards.
fn hold(g: &mut Game, p: usize, k: usize) {
    g.players[p].hand.truncate(k);
    while g.players[p].hand.len() < k {
        hand(g, p, "Forest");
    }
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Puts `names` into seat 0's graveyard.
fn fill(g: &mut Game, names: &[&str]) {
    for name in names {
        graveyard(g, 0, name);
    }
}

/// A Treasure token of seat 0 that was just put into the graveyard: no state-based check yet.
fn dead_treasure(g: &mut Game) {
    let treasure = g.defs.iter().position(|d| d.token && d.name == "Treasure");
    let t = g.add_card(0, treasure.expect("a Treasure token"), Zone::Battlefield);
    g.move_card(t, Zone::Graveyard);
    assert!(g.is_token(t) && g.players[0].graveyard.contains(&t));
}

/// All but `k` of seat 0's lands are tapped.
fn leave_untapped(g: &mut Game, k: usize) {
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for (i, x) in lands.into_iter().enumerate() {
        g.objects[x.0 as usize].tapped = i >= k;
    }
}

/// The token `name`, on the battlefield of `p`.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g.defs.iter().position(|d| d.token && d.name == name);
    let t = g.add_card(p, def.expect("a token"), Zone::Battlefield);
    g.objects[t.0 as usize].since_turn = 0;
    t
}

/// Only these many of seat 0's lands of each kind are untapped.
fn mana(g: &mut Game, lands: &[(&str, usize)]) {
    leave_untapped(g, 0);
    for &(name, k) in lands {
        for x in named(g, 0, name).into_iter().take(k) {
            g.objects[x.0 as usize].tapped = false;
        }
    }
}

/// Whether seat 0 can cast `card` with exactly these lands, and pays them all when it does.
fn castable_for(g: &Game, action: Action, lands: &[(&str, usize)]) -> bool {
    let mut g = g.clone();
    mana(&mut g, lands);
    can(&g, action)
}

/// "Hero spells you cast cost {1} less to cast." Changeling: "This object is every creature type", in every
/// zone (CR 702.73a).
#[test]
fn a_changeling_is_a_hero_spell_for_its_cost() {
    supported("Director Nick Fury");
    for (card, less) in [
        ("Impostor of the Sixth Pride", vec![("Plains", 1)]), // {1}{W}
        ("Nameless Inversion", vec![("Swamp", 1)]),           // {1}{B}, a kindred instant
    ] {
        supported(card);
        for n in [2, 4] {
            let mut g = multi(n);
            put(&mut g, n - 1, "Bear Cub");
            let c = hand(&mut g, 0, card);
            assert!(!castable_for(&g, Action::Cast(c), &less), "{card}: full cost");
            let mut theirs = g.clone();
            put(&mut theirs, 1, "Director Nick Fury");
            assert!(
                !castable_for(&theirs, Action::Cast(c), &less),
                "{card}: not theirs"
            );

            put(&mut g, 0, "Director Nick Fury");
            assert!(castable_for(&g, Action::Cast(c), &less), "{card}: {{1}} less");
            // Generic mana only (CR 118.7a).
            assert!(!castable_for(&g, Action::Cast(c), &[("Island", 1)]), "{card}");
            // What's asked is what's paid.
            mana(&mut g, &less);
            cast_with(&mut g, c, first);
            assert_ne!(zone(&g, c), Zone::Hand, "{card}");
        }
    }
}

/// A creature that is no Hero and has no changeling pays in full; a Hero doesn't.
#[test]
fn only_heroes_cost_less() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Director Nick Fury");
        let c = hand(&mut g, 0, "Bear Cub"); // {1}{G}
        assert!(!castable_for(&g, Action::Cast(c), &[("Forest", 1)]));
        assert!(castable_for(&g, Action::Cast(c), &[("Forest", 2)]));
    }
}

/// "Creatures you control are every creature type. The same is true for creature spells you control and creature
/// cards you own that aren't on the battlefield." A bestowed spell is an Aura, not a creature (CR 702.103b).
#[test]
fn maskwood_nexus_makes_creature_spells_heroes() {
    supported("Maskwood Nexus");
    supported("Boon Satyr");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Director Nick Fury");
        put(&mut g, 0, "Bear Cub");
        let bear = hand(&mut g, 0, "Bear Cub"); // {1}{G}
        let satyr = hand(&mut g, 0, "Boon Satyr"); // {1}{G}{G}, bestow {3}{G}{G}
        let ring = hand(&mut g, 0, "Sol Ring"); // {1}, no creature
        let two = [("Forest", 2)];
        let four = [("Forest", 4)];
        assert!(!castable_for(&g, Action::Cast(satyr), &two));
        let mut theirs = g.clone();
        put(&mut theirs, 1, "Maskwood Nexus");
        assert!(!castable_for(&theirs, Action::Cast(satyr), &two), "their Nexus");

        put(&mut g, 0, "Maskwood Nexus");
        assert!(castable_for(&g, Action::Cast(bear), &[("Forest", 1)]));
        assert!(castable_for(&g, Action::Cast(satyr), &two));
        assert!(
            !castable_for(&g, Action::CastAlternative(satyr), &four),
            "an Aura spell"
        );
        assert!(castable_for(&g, Action::CastAlternative(satyr), &[("Forest", 5)]));
        assert!(!castable_for(&g, Action::Cast(ring), &[]), "no creature spell");
    }
}

/// Changeling gives creature types only (CR 205.3m): Equipment and Spacecraft are artifact types (CR 205.3g).
#[test]
fn a_changeling_is_no_equipment_and_no_spacecraft() {
    supported("Bladegraft Aspirant");
    supported("V\u{f5}x, Child of the Collective");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bladegraft Aspirant");
        let c = hand(&mut g, 0, "Impostor of the Sixth Pride");
        assert!(!castable_for(&g, Action::Cast(c), &[("Plains", 1)]), "Equipment");

        let mut g = multi(n);
        let vox = hand(&mut g, 0, "V\u{f5}x, Child of the Collective");
        cast_with(&mut g, vox, first);
        assert_eq!(zone(&g, vox), Zone::Battlefield);
        let c = hand(&mut g, 0, "Impostor of the Sixth Pride");
        assert!(!castable_for(&g, Action::Cast(c), &[("Plains", 1)]), "Spacecraft");
    }
}

/// "Threshold — This creature gets +1/+2 as long as there are seven or more cards in your graveyard." A token
/// still in the graveyard isn't a card (CR 111.6). (Cabal Initiate, 2/1)
#[test]
fn threshold_creature_does_not_count_a_dead_token() {
    supported("Cabal Initiate");
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Cabal Initiate");
        fill(&mut g, &["Opt"; 6]);
        assert_eq!(pt(&g, x), (2, 1), "six cards");
        dead_treasure(&mut g);
        assert_eq!(pt(&g, x), (2, 1), "six cards and a token");
        fill(&mut g, &["Opt"]);
        assert_eq!(pt(&g, x), (3, 3), "seven cards");
    }
}

/// "Activate only if there are seven or more cards in your graveyard."
#[test]
fn threshold_ability_does_not_count_a_dead_token() {
    supported("Barbarian Ring");
    for n in [2, 4] {
        let mut g = multi(n);
        let ring = put(&mut g, 0, "Barbarian Ring");
        fill(&mut g, &["Opt"; 6]);
        assert!(!can(&g, Action::Activate(ring, 0)), "six cards");
        dead_treasure(&mut g);
        assert!(!can(&g, Action::Activate(ring, 0)), "six cards and a token");
        fill(&mut g, &["Opt"]);
        assert!(can(&g, Action::Activate(ring, 0)), "seven cards");
    }
}

/// Kirtar's Wrath: creature tokens it destroys don't bring the graveyard to seven cards.
#[test]
fn kirtars_wrath_does_not_count_the_tokens_it_destroys() {
    supported("Kirtar's Wrath");
    for n in [2, 4] {
        for (cards, spirits) in [(5, 0), (7, 2)] {
            let mut g = multi(n);
            for _ in 0..cards {
                graveyard(&mut g, 0, "Opt");
            }
            let doomed: Vec<ObjId> = (0..2).map(|_| token(&mut g, 0, "Zombie")).collect();
            let c = hand(&mut g, 0, "Kirtar's Wrath");
            cast_with(&mut g, c, first);
            assert!(doomed.iter().all(|&x| zone(&g, x) != Zone::Battlefield));
            assert_eq!(tokens(&g, 0, "Spirit").len(), spirits, "{cards} cards");
        }
    }
}
