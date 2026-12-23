//! Push 4, lane castx: X in a permanent's own "when this enters" abilities (CR 107.3m), and the
//! number of times it was kicked. The fix: bolt-core game/w4c_castx.rs. Helpers copied from
//! tests/w4_c_scope.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Condition, Effect, Filter, Game, Keywords, ObjId, Pending, Step,
    Target, Trigger, W3cBCond, W3cBEffect, When, Who, Zone,
};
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
    let names = ["Yargle, Glutton of Urborg", "Tuktuk the Explorer"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p.min(1)])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs(), &decks, &cmd, options, 7, 0);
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

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// "When this enters, ..." with every slot optional.
fn enters(targets: Vec<Filter>, effects: Vec<Effect>) -> Trigger {
    let mut ability = Ability::new(targets, effects);
    ability.min_targets = Some(0);
    Trigger {
        when: When::Enters,
        ability,
    }
}

/// "If X is `n` or more, `then`."
fn if_x(n: u8, then: Effect) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::Holds(Condition::XAtLeast(n)))),
        then: vec![then].leak(),
        otherwise: &[],
    })
}

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

/// The CMD pool with two made-up scripts:
/// - Kinetic Ooze (parked), all but its last sentence: "This creature enters with X +1/+1 counters on
///   it. When this creature enters, destroy up to one target artifact or enchantment with mana value X
///   or less. If X is 5 or more, you draw a card. If X is 10 or more, double the number of +1/+1
///   counters on this creature."
/// - The Goose Mother (another lane's), a 2/2 for {X}{G}{U}: "When this creature enters, tap up to X
///   target creatures."
fn defs() -> Arc<Vec<bolt_core::CardDef>> {
    let mut defs = set("CMD").unwrap().defs.as_ref().clone();
    let small = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        artifacts: true,
        enchantments: true,
        mana_value_at_most_x: true,
        ..Filter::ANY
    };
    let ooze = &mut defs[cid("Kinetic Ooze")];
    ooze.enters_with_x_counters = true;
    let effects = vec![
        Effect::Destroy(0),
        if_x(5, DRAW),
        if_x(10, Effect::DoubleCountersSelf),
    ];
    ooze.triggers = vec![enters(vec![small], effects)];
    let goose = &mut defs[cid("The Goose Mother")];
    let creature = Filter {
        players: false,
        planeswalkers: false,
        up_to_x: true,
        ..Filter::ANY
    };
    goose.enters_with_x_counters = false;
    goose.triggers = vec![enters(vec![creature; 4], (0..4).map(Effect::Tap).collect())];
    Arc::new(defs)
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Seat 0 casts `name` at `at` with the stack as it is, and everything resolves.
fn cast_at(g: &mut Game, name: &str, at: ObjId, f: impl FnMut(&Game) -> Action) {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(obj(at)));
    run(g, f);
}

/// Casts `card` with X = `x` and passes until it's on the battlefield, its triggers are on the stack
/// (targets chosen with `f`) and seat 0 has priority.
fn enter_with_x(g: &mut Game, card: ObjId, x: u8, mut f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    let mut guard = 0;
    while zone(g, card) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert!(!g.items.is_empty(), "its enters ability is on the stack");
}

/// Answers "enter as a copy" with `of`, anything else with the first legal action.
fn copying(of: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let copy = [Action::Pick(of), Action::Target(obj(of)), Action::Yes];
        copy.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// The targets the enters trigger of `card`, cast with X = `x`, is offered.
fn offered(g: &Game, card: ObjId, x: u8) -> Vec<ObjId> {
    let mut h = g.clone();
    act(&mut h, Action::CastX(card, x));
    while matches!(h.pending, Pending::Priority(_)) && !h.items.is_empty() {
        act(&mut h, Action::PassPriority);
    }
    object_targets(&h)
}

// ---- Target filters, conditions and "up to X", on made-up cards ----

#[test]
fn the_enters_trigger_targets_by_x() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let last = n - 1;
        let ring = put(&mut g, last, "Sol Ring"); // 1
        let signet = put(&mut g, 1, "Arcane Signet"); // 2
        let panharmonicon = put(&mut g, last, "Panharmonicon"); // 4
        let ooze = hand(&mut g, 0, "Kinetic Ooze");
        assert_eq!(offered(&g, ooze, 1), [ring]);
        let two = offered(&g, ooze, 2);
        assert!(two.contains(&ring) && two.contains(&signet) && !two.contains(&panharmonicon));
        assert!(offered(&g, ooze, 4).contains(&panharmonicon));
        let cards = library(&g, 0);
        cast_x(&mut g, ooze, 4, pick(vec![obj(panharmonicon)]));
        assert_eq!(zone(&g, panharmonicon), Zone::Graveyard);
        assert_eq!(
            (zone(&g, ring), zone(&g, signet)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        assert_eq!((pt(&g, ooze), cards - library(&g, 0)), ((4, 4), 0));
    }
}

#[test]
fn conditions_on_x_in_the_enters_trigger() {
    for (x, size, drawn) in [(4, 4, 0), (5, 5, 1), (9, 9, 1), (10, 20, 1)] {
        let mut g = game2();
        let cards = library(&g, 0);
        let ooze = hand(&mut g, 0, "Kinetic Ooze");
        cast_x(&mut g, ooze, x, first);
        assert_eq!(
            (pt(&g, ooze), cards - library(&g, 0)),
            ((size, size), drawn),
            "X = {x}"
        );
    }
}

#[test]
fn up_to_x_targets_in_the_enters_trigger() {
    let mut g = multi(4);
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Fire Elemental")).collect();
    let goose = hand(&mut g, 0, "The Goose Mother");
    let want: Vec<Target> = theirs.iter().map(|&t| obj(t)).collect();
    cast_x(&mut g, goose, 2, pick(want));
    let tapped = theirs.iter().filter(|&&t| g.obj(t).tapped).count();
    assert_eq!(tapped, 2, "two targets, not three");
    // X = 0: no targets at all.
    let mut g = game2();
    let theirs = put(&mut g, 1, "Fire Elemental");
    let goose = hand(&mut g, 0, "The Goose Mother");
    cast_x(&mut g, goose, 0, pick(vec![obj(theirs)]));
    assert!(!g.obj(theirs).tapped);
}

#[test]
fn cast_without_paying_x_is_0() {
    let mut g = game2();
    put(&mut g, 0, "Omniscience");
    put(&mut g, 0, "Glorious Anthem"); // the Ooze lives
    let ring = put(&mut g, 1, "Sol Ring");
    let cards = library(&g, 0);
    let ooze = hand(&mut g, 0, "Kinetic Ooze");
    cast_with(&mut g, ooze, pick(vec![obj(ring)]));
    assert_eq!((pt(&g, ooze), zone(&g, ring)), ((1, 1), Zone::Battlefield));
    assert_eq!(cards, library(&g, 0));
}

#[test]
fn blinked_x_is_0() {
    let mut g = game2();
    put(&mut g, 0, "Glorious Anthem");
    let ring = put(&mut g, 1, "Sol Ring");
    let ooze = hand(&mut g, 0, "Kinetic Ooze");
    // Not the Ring yet: `No` stops choosing.
    cast_x(&mut g, ooze, 6, |g| *g.legal_actions().last().unwrap());
    assert_eq!((pt(&g, ooze), zone(&g, ring)), ((7, 7), Zone::Battlefield));
    let cards = library(&g, 0);
    cast_at(&mut g, "Cloudshift", ooze, pick(vec![obj(ring)]));
    assert_eq!((pt(&g, ooze), zone(&g, ring)), ((1, 1), Zone::Battlefield));
    assert_eq!(cards, library(&g, 0));
}

#[test]
fn blinked_with_its_first_trigger_on_the_stack() {
    // The first trigger still has the 5, the second one has 0.
    let mut g = game2();
    put(&mut g, 0, "Glorious Anthem");
    let signet = put(&mut g, 1, "Arcane Signet");
    let ring = put(&mut g, 1, "Sol Ring");
    let cards = library(&g, 0);
    let ooze = hand(&mut g, 0, "Kinetic Ooze");
    enter_with_x(&mut g, ooze, 5, pick(vec![obj(signet)]));
    cast_at(&mut g, "Cloudshift", ooze, pick(vec![obj(ring)]));
    assert_eq!(
        (zone(&g, signet), zone(&g, ring)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!((pt(&g, ooze), cards - library(&g, 0)), ((1, 1), 1));
}

#[test]
fn a_copy_of_the_permanent_spell_has_the_x() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 1, "Panharmonicon"), put(&mut g, 1, "Omniscience"));
    let cards = library(&g, 0);
    let ooze = hand(&mut g, 0, "Kinetic Ooze");
    act(&mut g, Action::CastX(ooze, 5));
    let see = hand(&mut g, 0, "See Double");
    act(&mut g, Action::CastModal(see, 0));
    act(&mut g, Action::Target(obj(ooze)));
    run(&mut g, pick(vec![obj(a)]));
    let copy = tokens(&g, 0, "Kinetic Ooze");
    assert_eq!(copy.len(), 1);
    assert_eq!((pt(&g, copy[0]), pt(&g, ooze)), ((5, 5), (5, 5)));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Battlefield)); // 4 and 10
    assert_eq!(cards - library(&g, 0), 2, "each draws for its own X");
}

#[test]
fn a_clone_on_the_battlefield_has_no_x() {
    let mut g = game2();
    put(&mut g, 0, "Glorious Anthem");
    let ring = put(&mut g, 1, "Sol Ring");
    let ooze = hand(&mut g, 0, "Kinetic Ooze");
    cast_x(&mut g, ooze, 6, |g| *g.legal_actions().last().unwrap());
    let cards = library(&g, 0);
    let clone = hand(&mut g, 0, "Phantasmal Image");
    act(&mut g, Action::Cast(clone));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let copy = [Action::Pick(ooze), Action::Target(obj(ooze)), Action::Yes];
        let ring = Action::Target(obj(ring));
        assert!(!l.contains(&ring), "mana value 0 or less");
        copy.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(named(&g, 0, "Kinetic Ooze").len(), 2);
    assert_eq!(pt(&g, clone), (1, 1));
    assert_eq!((zone(&g, ring), cards), (Zone::Battlefield, library(&g, 0)));
}

#[test]
fn the_trigger_keeps_x_once_the_permanent_has_left() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let panharmonicon = put(&mut g, n - 1, "Panharmonicon");
        let cards = library(&g, 0);
        let ooze = hand(&mut g, 0, "Kinetic Ooze");
        enter_with_x(&mut g, ooze, 5, pick(vec![obj(panharmonicon)]));
        cast_at(&mut g, "Murder", ooze, first);
        assert_eq!(
            (zone(&g, ooze), zone(&g, panharmonicon)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(cards - library(&g, 0), 1);
    }
}

#[test]
fn a_doubled_trigger_has_the_x_too() {
    let mut g = game2();
    put(&mut g, 0, "Panharmonicon");
    let signet = put(&mut g, 1, "Arcane Signet");
    let stone = put(&mut g, 1, "Mind Stone");
    let cards = library(&g, 0);
    let ooze = hand(&mut g, 0, "Kinetic Ooze");
    cast_x(&mut g, ooze, 5, pick(vec![obj(signet), obj(stone)]));
    // Both triggers' targets are chosen before either resolves; both may name the Signet.
    assert_eq!(zone(&g, signet), Zone::Graveyard);
    assert_eq!(cards - library(&g, 0), 2);
}

// ---- Live cards ----

#[test]
fn live_cards_count_x_once() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Champions from Beyond");
        cast_x(&mut g, c, 3, first);
        assert_eq!(tokens(&g, 0, "Hero").len(), 3);
        assert_eq!((1..n).map(|q| tokens(&g, q, "Hero").len()).sum::<usize>(), 0);
    }
}

#[test]
fn a_copied_live_permanent_spell_has_the_x() {
    // Seat 2 copies seat 0's spell: its token, its Heroes.
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Champions from Beyond");
    let see = hand(&mut g, 2, "See Double");
    act(&mut g, Action::CastX(c, 3));
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::CastModal(see, 0));
    act(&mut g, Action::Target(obj(c)));
    settle(&mut g);
    let heroes: Vec<usize> = (0..4).map(|q| tokens(&g, q, "Hero").len()).collect();
    assert_eq!(heroes, [3, 0, 3, 0]);
    assert_eq!(tokens(&g, 2, "Champions from Beyond").len(), 1);
}

#[test]
fn a_blinked_or_cloned_live_permanent_has_no_x() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Wildfire Awakener");
    cast_x(&mut g, w, 2, first);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
    cast_at(&mut g, "Cloudshift", w, first);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
    let clone = hand(&mut g, 0, "Phantasmal Image");
    act(&mut g, Action::Cast(clone));
    run(&mut g, copying(w));
    assert_eq!(named(&g, 0, "Wildfire Awakener").len(), 2);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
}

#[test]
fn ravenous_draws_after_the_creature_has_died() {
    for (x, drawn) in [(4, 0), (5, 1)] {
        let mut g = game2();
        let cards = library(&g, 0);
        let guard = hand(&mut g, 0, "Tyrant Guard");
        if x == 5 {
            enter_with_x(&mut g, guard, x, first);
            cast_at(&mut g, "Murder", guard, first);
            assert_eq!(zone(&g, guard), Zone::Graveyard);
        } else {
            cast_x(&mut g, guard, x, first);
            assert_eq!(pt(&g, guard), (7, 7));
        }
        assert_eq!(cards - library(&g, 0), drawn, "X = {x}");
    }
}

#[test]
fn a_clone_cast_with_x_keeps_its_own_x() {
    // Mockingbird for X = 2: three mana spent, so it may be a Wildfire Awakener (mana value 3), and
    // the X of the spell it was is 2.
    let mut g = game2();
    let w = put(&mut g, 1, "Wildfire Awakener");
    let bird = hand(&mut g, 0, "Mockingbird");
    cast_x(&mut g, bird, 2, copying(w));
    assert_eq!(named(&g, 0, "Wildfire Awakener"), [bird]);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
}

// ---- Other choices made for a copied permanent spell ----

/// Seat 0 casts its spell `card` with `how`, seat 2 copies it, and everything resolves.
fn copied_by_seat_2(g: &mut Game, card: ObjId, how: Action) {
    let see = hand(g, 2, "See Double");
    act(g, how);
    while g.pending != Pending::Priority(2) {
        act(g, Action::PassPriority);
    }
    act(g, Action::CastModal(see, 0));
    act(g, Action::Target(obj(card)));
    settle(g);
}

#[test]
fn a_copy_of_a_kicked_permanent_spell_was_kicked() {
    for kicked in [true, false] {
        let how = |c: ObjId| {
            if kicked {
                Action::CastKicked(c)
            } else {
                Action::Cast(c)
            }
        };
        // "When this creature enters, if it was kicked": each controller's creatures.
        let mut g = game_n(4);
        let bears: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        let goblin = hand(&mut g, 0, "Goblin Bushwhacker");
        copied_by_seat_2(&mut g, goblin, how(goblin));
        assert_eq!(tokens(&g, 2, "Goblin Bushwhacker").len(), 1);
        let up = 2 + i32::from(kicked);
        let powers: Vec<i32> = bears.iter().map(|&b| pt(&g, b).0).collect();
        assert_eq!(powers, [up, 2, up, 2], "kicked: {kicked}");

        // "If this creature was kicked, it enters with two +1/+1 counters on it."
        let mut g = game_n(4);
        let colony = hand(&mut g, 0, "Gnarlid Colony");
        copied_by_seat_2(&mut g, colony, how(colony));
        let copy = tokens(&g, 2, "Gnarlid Colony");
        assert_eq!(copy.len(), 1);
        let n = if kicked { 2 } else { 0 };
        assert_eq!([colony, copy[0]].map(|x| g.obj(x).counters), [n, n]);
    }
}

#[test]
fn a_copy_with_lithoform_engine_keeps_x_and_kicker() {
    // From lane bugs: seat 0 copies its own spell with "{4}, {T}: Copy target permanent spell you control."
    fn both(n: usize, card: &str, how: impl Fn(ObjId) -> Action) -> (Game, Vec<ObjId>) {
        let mut g = game_with(n, 6);
        let engine = put(&mut g, 0, "Lithoform Engine");
        let c = hand(&mut g, 0, card);
        act(&mut g, how(c));
        act(&mut g, Action::Activate(engine, 2));
        run(&mut g, pick(vec![obj(c)]));
        let two = named(&g, 0, card);
        assert_eq!(
            (two.len(), tokens(&g, 0, card).len()),
            (2, 1),
            "{card} and its copy"
        );
        (g, two)
    }
    for n in [2, 4] {
        let (g, two) = both(n, "Walking Ballista", |c| Action::CastX(c, 2));
        assert!(two.iter().all(|&x| pt(&g, x) == (2, 2)), "X is 2");
        let ways: [(fn(ObjId) -> Action, i32); 2] = [(Action::CastKicked, 2), (Action::Cast, 0)];
        for (how, counters) in ways {
            let (g, two) = both(n, "Gnarlid Colony", how);
            assert!(two.iter().all(|&x| g.obj(x).counters == counters), "{counters}");
        }
        let (g, two) = both(n, "Everflowing Chalice", |c| Action::CastX(c, 2));
        assert!(two.iter().all(|&x| g.obj(x).kind_counters == 2), "kicked twice");
    }
}

#[test]
fn a_clone_of_a_kicked_creature_was_not_kicked() {
    let mut g = game2();
    let colony = hand(&mut g, 0, "Gnarlid Colony");
    act(&mut g, Action::CastKicked(colony));
    settle(&mut g);
    let clone = hand(&mut g, 0, "Phantasmal Image");
    act(&mut g, Action::Cast(clone));
    run(&mut g, copying(colony));
    assert_eq!(named(&g, 0, "Gnarlid Colony").len(), 2);
    assert_eq!([colony, clone].map(|x| g.obj(x).counters), [2, 0]);
}

#[test]
fn a_copy_of_an_evoked_spell_was_evoked() {
    for evoked in [true, false] {
        let mut g = game_n(4);
        let cards = [0, 2].map(|q| library(&g, q));
        let m = hand(&mut g, 0, "Mulldrifter");
        let how = if evoked {
            Action::CastAlternative(m)
        } else {
            Action::Cast(m)
        };
        copied_by_seat_2(&mut g, m, how);
        assert_eq!([cards[0] - library(&g, 0), cards[1] - library(&g, 2)], [2, 2]);
        let stay = usize::from(!evoked);
        assert_eq!([0, 2].map(|q| named(&g, q, "Mulldrifter").len()), [stay; 2]);
    }
}

#[test]
fn a_copy_of_a_spell_with_offspring_has_offspring() {
    for (paid, want) in [(true, [2, 2]), (false, [1, 1])] {
        let mut g = game_n(4);
        let mage = hand(&mut g, 0, "Coruscation Mage");
        let how = if paid {
            Action::CastKicked(mage)
        } else {
            Action::Cast(mage)
        };
        copied_by_seat_2(&mut g, mage, how);
        assert_eq!([0, 2].map(|q| named(&g, q, "Coruscation Mage").len()), want);
        let small = |q| {
            named(&g, q, "Coruscation Mage")
                .iter()
                .filter(|&&x| pt(&g, x) == (1, 1))
                .count()
        };
        assert_eq!([small(0), small(2)], want.map(|n| n - 1));
    }
}

#[test]
fn a_copy_with_an_exception_keeps_the_choices() {
    // Jackal, Genius Geneticist copies seat 0's own creature spells of the mana value its power is.
    let mut g = game2();
    let jackal = put(&mut g, 0, "Jackal, Genius Geneticist");
    g.objects[jackal.0 as usize].counters = 4;
    let cards = library(&g, 0);
    let m = hand(&mut g, 0, "Mulldrifter");
    act(&mut g, Action::CastAlternative(m));
    settle(&mut g);
    assert_eq!(cards - library(&g, 0), 4);
    assert!(named(&g, 0, "Mulldrifter").is_empty(), "both sacrificed");
    // Offspring: the spell and its copy, and a 1/1 for each.
    g.objects[jackal.0 as usize].counters = 1;
    let mage = hand(&mut g, 0, "Coruscation Mage");
    act(&mut g, Action::CastKicked(mage));
    settle(&mut g);
    assert_eq!(named(&g, 0, "Coruscation Mage").len(), 4);
}

#[test]
fn a_copy_of_a_spell_cast_for_prowl_was_too() {
    for prowl in [true, false] {
        let mut g = game_n(4);
        let scout = put(&mut g, 0, "Latchkey Faerie");
        let (zcc, turn) = (g.obj(scout).zcc, g.turn);
        g.combat_damaged_player.push((scout, zcc, turn));
        let cards = [0, 2].map(|q| library(&g, q));
        let latch = hand(&mut g, 0, "Latchkey Faerie");
        let how = if prowl {
            Action::CastAlternative(latch)
        } else {
            Action::Cast(latch)
        };
        copied_by_seat_2(&mut g, latch, how);
        assert_eq!(tokens(&g, 2, "Latchkey Faerie").len(), 1);
        let n = usize::from(prowl);
        assert_eq!([cards[0] - library(&g, 0), cards[1] - library(&g, 2)], [n, n]);
    }
}

// ---- The other alternative costs (CR 707.10), and the face that's up (CR 712.10) ----

/// Up to seat 0's end step, its beginning over.
fn to_end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Seat 0's `name` cast by `how`, and seat 2's copy of it, both on the battlefield.
fn with_copy(name: &str, how: fn(ObjId) -> Action) -> (Game, ObjId, ObjId) {
    let mut g = game_with(4, 6);
    let card = hand(&mut g, 0, name);
    copied_by_seat_2(&mut g, card, how(card));
    let copy = tokens(&g, 2, name);
    assert_eq!(copy.len(), 1, "{name}");
    assert_eq!(zone(&g, card), Zone::Battlefield, "{name}");
    (g, card, copy[0])
}

fn is_creature(g: &Game, x: ObjId) -> bool {
    (0..g.n_players()).any(|q| g.creatures(q).any(|c| c == x))
}

#[test]
fn a_copy_of_an_impending_spell_is_impending() {
    for name in [
        "Overlord of the Hauntwoods",
        "Overlord of the Boilerbilges",
        "Overlord of the Mistmoors",
    ] {
        let (g, card, copy) = with_copy(name, Action::CastAlternative);
        for x in [card, copy] {
            assert_eq!((g.obj(x).time_counters, is_creature(&g, x)), (4, false), "{name}");
        }
        if name == "Overlord of the Boilerbilges" {
            continue; // as creatures, its two triggers could kill one
        }
        let (g, card, copy) = with_copy(name, Action::Cast);
        for x in [card, copy] {
            assert_eq!((g.obj(x).time_counters, is_creature(&g, x)), (0, true), "{name}");
        }
    }
}

#[test]
fn a_copy_of_a_prototyped_spell_is_prototyped() {
    let (g, card, copy) = with_copy("Cradle Clearcutter", Action::CastAlternative);
    assert_eq!((pt(&g, card), pt(&g, copy)), ((1, 3), (1, 3)));
    let (g, card, copy) = with_copy("Cradle Clearcutter", Action::Cast);
    assert_eq!(pt(&g, card), pt(&g, copy));
    assert_ne!(pt(&g, copy), (1, 3));
}

#[test]
fn a_copy_of_a_dashed_spell_has_haste_and_goes_back() {
    let (mut g, card, copy) = with_copy("Ragavan, Nimble Pilferer", Action::CastAlternative);
    assert!([card, copy].iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
    to_end_step(&mut g);
    assert_eq!(zone(&g, card), Zone::Hand);
    assert!(tokens(&g, 2, "Ragavan, Nimble Pilferer").is_empty());
    let (mut g, card, copy) = with_copy("Ragavan, Nimble Pilferer", Action::Cast);
    to_end_step(&mut g);
    assert_eq!([zone(&g, card), zone(&g, copy)], [Zone::Battlefield; 2]);
}

#[test]
fn a_copy_of_a_blitzed_spell_is_sacrificed_and_draws() {
    let (mut g, card, copy) = with_copy("Jaxis, the Troublemaker", Action::CastAlternative);
    assert!([card, copy].iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
    let cards: Vec<usize> = (0..4).map(|q| library(&g, q)).collect();
    to_end_step(&mut g);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert!(tokens(&g, 2, "Jaxis, the Troublemaker").is_empty());
    let drawn: Vec<usize> = (0..4).map(|q| cards[q] - library(&g, q)).collect();
    assert_eq!(drawn, [1, 0, 1, 0]);
}

#[test]
fn a_copy_of_a_warped_spell_leaves_at_the_end_step() {
    let (mut g, card, _) = with_copy("Weftstalker Ardent", Action::CastAlternative);
    to_end_step(&mut g);
    assert_eq!(zone(&g, card), Zone::Exile);
    assert!(tokens(&g, 2, "Weftstalker Ardent").is_empty());
    let (mut g, card, copy) = with_copy("Weftstalker Ardent", Action::Cast);
    to_end_step(&mut g);
    assert_eq!([zone(&g, card), zone(&g, copy)], [Zone::Battlefield; 2]);
}

#[test]
fn a_copy_doesnt_have_a_warp_that_was_granted() {
    // Tannuk grants the card in seat 0's hand warp; Weftstalker Ardent's own is copied (above).
    supported("Tannuk, Steadfast Second");
    let mut g = game_with(4, 6);
    put(&mut g, 0, "Tannuk, Steadfast Second");
    let ring = hand(&mut g, 0, "Sol Ring");
    copied_by_seat_2(&mut g, ring, Action::CastAlternative(ring));
    assert!(g.obj(ring).warped);
    let copy = tokens(&g, 2, "Sol Ring");
    assert_eq!(copy.len(), 1);
    assert!(!g.obj(copy[0]).warped);
    to_end_step(&mut g);
    assert_eq!(
        [zone(&g, ring), zone(&g, copy[0])],
        [Zone::Exile, Zone::Battlefield]
    );
}

#[test]
fn a_copy_has_an_evoke_of_its_own_but_not_one_that_was_granted() {
    // No card here grants evoke: the Bears' cast is noted as evoked, as such a card would.
    for (name, own) in [("Mulldrifter", true), ("Grizzly Bears", false)] {
        let mut g = game_with(4, 6);
        let card = hand(&mut g, 0, name);
        let see = hand(&mut g, 2, "See Double");
        if own {
            act(&mut g, Action::CastAlternative(card));
        } else {
            act(&mut g, Action::Cast(card));
            let zcc = g.obj(card).zcc + 1;
            g.evoked.push((card, zcc));
        }
        while g.pending != Pending::Priority(2) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::CastModal(see, 0));
        act(&mut g, Action::Target(obj(card)));
        settle(&mut g);
        let others = g.evoked.iter().filter(|e| e.0 != card).count();
        assert_eq!(others, usize::from(own), "{name}");
        assert!(g.evoked.iter().any(|e| e.0 == card), "{name}");
        assert_eq!(tokens(&g, 2, name).len(), usize::from(!own), "{name}");
    }
}

/// Seat 0 casts Nighthowler bestowed on seat 3's Grizzly Bears, and seat 2's See Double has made its
/// copy, which waits on the stack.
fn nighthowlers() -> (Game, ObjId, ObjId) {
    let mut g = game_with(4, 6);
    let bears = put(&mut g, 3, "Grizzly Bears");
    let card = hand(&mut g, 0, "Nighthowler");
    let see = hand(&mut g, 2, "See Double");
    act(&mut g, Action::CastAlternative(card));
    let at_bears = Action::Target(obj(bears));
    if g.legal_actions().contains(&at_bears) {
        act(&mut g, at_bears);
    }
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::CastModal(see, 0));
    act(&mut g, Action::Target(obj(card)));
    while zone(&g, see) != Zone::Graveyard || g.pending != Pending::Priority(0) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => pick(vec![obj(bears)])(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.items.len(), 2, "the spell and its copy");
    (g, card, bears)
}

#[test]
fn a_copy_of_a_bestowed_aura_spell_is_an_aura() {
    let (mut g, card, bears) = nighthowlers();
    settle(&mut g);
    let copy = tokens(&g, 2, "Nighthowler");
    assert_eq!(copy.len(), 1);
    for x in [card, copy[0]] {
        assert_eq!(g.obj(x).attached_to.map(|a| a.0), Some(bears));
        assert!(!is_creature(&g, x));
    }
    // Two creature cards in graveyards: each Nighthowler gives +2/+2.
    graveyard(&mut g, 1, "Llanowar Elves");
    graveyard(&mut g, 1, "Llanowar Elves");
    assert_eq!(pt(&g, bears), (6, 6));
}

#[test]
fn a_bestowed_copy_without_a_target_is_a_creature() {
    // CR 702.103e, for the spell and its copy.
    let (mut g, card, bears) = nighthowlers();
    cast_at(&mut g, "Murder", bears, first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    let copy = tokens(&g, 2, "Nighthowler");
    assert_eq!(copy.len(), 1);
    for x in [card, copy[0]] {
        assert!(is_creature(&g, x) && g.obj(x).attached_to.is_none());
        assert_eq!(pt(&g, x), (1, 1), "the Bears are in a graveyard");
    }
}

#[test]
fn a_copy_of_animate_dead_returns_the_creature_first() {
    let mut g = game_with(4, 6);
    let angel = graveyard(&mut g, 1, "Serra Angel");
    let card = hand(&mut g, 0, "Animate Dead");
    let see = hand(&mut g, 2, "See Double");
    act(&mut g, Action::Cast(card));
    let mut at_angel = pick(vec![obj(angel)]);
    while g.pending != Pending::Priority(2) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => at_angel(&g),
        };
        act(&mut g, a);
    }
    act(&mut g, Action::CastModal(see, 0));
    act(&mut g, Action::Target(obj(card)));
    run(&mut g, at_angel);
    assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, 2));
    assert_eq!(tokens(&g, 2, "Animate Dead").len(), 1);
    assert_eq!(zone(&g, card), Zone::Graveyard, "its target was gone");
}

#[test]
fn a_copy_of_a_spell_cast_as_its_back_face_has_that_face_up() {
    // See Double, whose copy is on the card itself.
    const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms";
    supported(HALVAR);
    let mut g = game_with(4, 6);
    let card = hand(&mut g, 0, HALVAR);
    copied_by_seat_2(&mut g, card, Action::CastModal(card, 1));
    assert_eq!(named(&g, 0, "Sword of the Realms"), [card]);
    assert_eq!(tokens(&g, 2, "Sword of the Realms").len(), 1);
    assert!(tokens(&g, 2, HALVAR).is_empty());
    let mut g = game_with(4, 6);
    let card = hand(&mut g, 0, HALVAR);
    copied_by_seat_2(&mut g, card, Action::Cast(card));
    assert_eq!(tokens(&g, 2, HALVAR).len(), 1, "cast as its front");
    // The Sixth Doctor, whose copy is an object of its own.
    let mut g = game_with(4, 6);
    put(&mut g, 0, "The Sixth Doctor");
    let card = hand(&mut g, 0, HALVAR);
    act(&mut g, Action::CastModal(card, 1));
    settle(&mut g);
    assert_eq!(named(&g, 0, "Sword of the Realms").len(), 2);
    assert_eq!(tokens(&g, 0, "Sword of the Realms").len(), 1);
    assert!(named(&g, 0, HALVAR).is_empty());
}

#[test]
fn a_copy_keeps_its_face_when_the_spell_is_countered() {
    let mut g = game_with(4, 6);
    let card = hand(&mut g, 0, "Halvar, God of Battle // Sword of the Realms");
    let see = hand(&mut g, 2, "See Double");
    act(&mut g, Action::CastModal(card, 1));
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::CastModal(see, 0));
    act(&mut g, Action::Target(obj(card)));
    while zone(&g, see) != Zone::Graveyard || g.pending != Pending::Priority(0) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    // The original's entry, not its copy's.
    let counter = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::Cast(counter));
    act(&mut g, Action::Target(obj(card)));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!(tokens(&g, 2, "Sword of the Realms").len(), 1);
}

// ---- The number of kicks ----

#[test]
fn lightkeeper_of_emeria_gains_2_for_each_kick() {
    supported("Lightkeeper of Emeria");
    for (n, kicks) in [(2, 1), (2, 3), (4, 3)] {
        let mut g = game_n(n);
        let l = hand(&mut g, 0, "Lightkeeper of Emeria");
        cast_x(&mut g, l, kicks, first);
        let mut want = vec![40; n];
        want[0] += 2 * i32::from(kicks);
        assert_eq!(life(&g), want);
        // Blinked: not cast, so not kicked.
        cast_at(&mut g, "Cloudshift", l, first);
        assert_eq!((zone(&g, l), life(&g)), (Zone::Battlefield, want));
    }
    let mut g = game2();
    let l = hand(&mut g, 0, "Lightkeeper of Emeria");
    cast_with(&mut g, l, first);
    assert_eq!((zone(&g, l), life(&g)[0]), (Zone::Battlefield, 40));
}

#[test]
fn lightkeeper_of_emeria_dead_in_response_still_gains() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Lightkeeper of Emeria");
    enter_with_x(&mut g, l, 2, first);
    cast_at(&mut g, "Murder", l, first);
    assert_eq!((zone(&g, l), life(&g)[0]), (Zone::Graveyard, 44));
}

#[test]
fn lightkeeper_of_emeria_copies() {
    // A copy of the spell was kicked as often; a clone wasn't, whatever its own X.
    let mut g = game2();
    let l = hand(&mut g, 0, "Lightkeeper of Emeria");
    act(&mut g, Action::CastX(l, 2));
    let see = hand(&mut g, 0, "See Double");
    act(&mut g, Action::CastModal(see, 0));
    act(&mut g, Action::Target(obj(l)));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Lightkeeper of Emeria").len(), 1);
    assert_eq!(life(&g)[0], 48);
    let bird = hand(&mut g, 0, "Mockingbird");
    cast_x(&mut g, bird, 3, copying(l));
    assert_eq!(named(&g, 0, "Lightkeeper of Emeria").len(), 3);
    assert_eq!(life(&g)[0], 48);
}

// ---- Lane castx2: "if it was kicked", once the permanent has left (CR 603.10, 608.2h) ----

/// Casts `card` with `how` and passes until it's on the battlefield, its triggers are on the stack
/// (targets chosen with `f`) and seat 0 has priority.
fn enter(g: &mut Game, card: ObjId, how: Action, mut f: impl FnMut(&Game) -> Action) {
    act(g, how);
    let mut guard = 0;
    while zone(g, card) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// `n` seats, with two Grizzly Bears for the last one.
fn with_bears(n: usize) -> (Game, usize) {
    let mut g = game_with(n, 6);
    for _ in 0..2 {
        put(&mut g, n - 1, "Grizzly Bears");
    }
    (g, n - 1)
}

#[test]
fn a_kicked_gatekeeper_killed_in_response_still_makes_them_sacrifice() {
    for n in [2, 4] {
        let (mut g, last) = with_bears(n);
        let gate = hand(&mut g, 0, "Gatekeeper of Malakir");
        enter(
            &mut g,
            gate,
            Action::CastKicked(gate),
            pick(vec![Target::Player(last)]),
        );
        assert!(!g.items.is_empty(), "its enters ability is on the stack");
        cast_at(&mut g, "Murder", gate, first);
        assert_eq!(zone(&g, gate), Zone::Graveyard);
        assert_eq!(named(&g, last, "Grizzly Bears").len(), 1, "{n} seats");
    }
}

#[test]
fn a_kicked_gatekeeper_dead_before_its_trigger_is_on_the_stack() {
    // Elesh Norn: it enters as a 0/0 and is gone before the ability is put onto the stack (CR 603.3b).
    for n in [2, 4] {
        for (kicked, left) in [(true, 1), (false, 2)] {
            let (mut g, last) = with_bears(n);
            put(&mut g, last, "Elesh Norn, Grand Cenobite");
            let gate = hand(&mut g, 0, "Gatekeeper of Malakir");
            let how = if kicked {
                Action::CastKicked(gate)
            } else {
                Action::Cast(gate)
            };
            act(&mut g, how);
            let bears = named(&g, last, "Grizzly Bears");
            run(&mut g, |g| {
                let l = g.legal_actions();
                let want = [Action::Target(Target::Player(last)), Action::Pick(bears[0])];
                want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
            });
            assert_eq!(zone(&g, gate), Zone::Graveyard);
            assert_eq!(named(&g, last, "Grizzly Bears").len(), left, "kicked: {kicked}");
        }
    }
}

#[test]
fn a_kicked_gatekeeper_blinked_in_response_makes_them_sacrifice_once() {
    // The ability of the one that left; the one that came back wasn't kicked.
    for n in [2, 4] {
        let (mut g, last) = with_bears(n);
        let gate = hand(&mut g, 0, "Gatekeeper of Malakir");
        let at_last = || pick(vec![Target::Player(last)]);
        enter(&mut g, gate, Action::CastKicked(gate), at_last());
        cast_at(&mut g, "Cloudshift", gate, at_last());
        assert_eq!(zone(&g, gate), Zone::Battlefield);
        assert_eq!(named(&g, last, "Grizzly Bears").len(), 1);
    }
}

#[test]
fn an_unkicked_gatekeeper_does_nothing_dead_or_alive() {
    for n in [2, 4] {
        let (mut g, last) = with_bears(n);
        let gate = hand(&mut g, 0, "Gatekeeper of Malakir");
        enter(&mut g, gate, Action::Cast(gate), first);
        assert!(g.items.is_empty(), "no ability triggered");
        cast_at(&mut g, "Murder", gate, first);
        assert_eq!(named(&g, last, "Grizzly Bears").len(), 2);
    }
}

#[test]
fn a_kicked_bushwhacker_killed_in_response_still_pumps() {
    for n in [2, 4] {
        let (mut g, last) = with_bears(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let goblin = hand(&mut g, 0, "Goblin Bushwhacker");
        enter(&mut g, goblin, Action::CastKicked(goblin), first);
        cast_at(&mut g, "Murder", goblin, first);
        assert_eq!(zone(&g, goblin), Zone::Graveyard);
        assert_eq!(pt(&g, mine), (3, 2));
        assert_eq!(pt(&g, named(&g, last, "Grizzly Bears")[0]), (2, 2));
    }
}

#[test]
fn both_triggers_of_a_doubled_kicked_gatekeeper_remember_it() {
    let (mut g, last) = with_bears(4);
    put(&mut g, 0, "Panharmonicon");
    let gate = hand(&mut g, 0, "Gatekeeper of Malakir");
    let at_last = || pick(vec![Target::Player(last)]);
    enter(&mut g, gate, Action::CastKicked(gate), at_last());
    assert_eq!(g.items.len(), 2);
    cast_at(&mut g, "Murder", gate, first);
    assert!(named(&g, last, "Grizzly Bears").is_empty());
}

#[test]
fn a_copy_of_a_kicked_gatekeeper_killed_in_response_still_makes_them_sacrifice() {
    // One sacrifice for the token, dead before its ability resolves, and one for the original. With 4
    // seats another player made the copy.
    for n in [2, 4] {
        let (mut g, last) = with_bears(n);
        let copier = n - 2;
        let gate = hand(&mut g, 0, "Gatekeeper of Malakir");
        let see = hand(&mut g, copier, "See Double");
        act(&mut g, Action::CastKicked(gate));
        while g.pending != Pending::Priority(copier) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::CastModal(see, 0));
        act(&mut g, Action::Target(obj(gate)));
        let mut guard = 0;
        while tokens(&g, copier, "Gatekeeper of Malakir").is_empty() || g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => pick(vec![Target::Player(last)])(&g),
            };
            act(&mut g, a);
        }
        let token = tokens(&g, copier, "Gatekeeper of Malakir")[0];
        cast_at(&mut g, "Murder", token, pick(vec![Target::Player(last)]));
        assert!(tokens(&g, copier, "Gatekeeper of Malakir").is_empty());
        assert_eq!(zone(&g, gate), Zone::Battlefield);
        assert!(named(&g, last, "Grizzly Bears").is_empty(), "{n} seats");
    }
}

#[test]
fn a_kicked_skyclave_relic_returned_in_response_still_makes_two() {
    let mut g = game_n(4);
    let relic = hand(&mut g, 0, "Skyclave Relic");
    enter(&mut g, relic, Action::CastKicked(relic), first);
    cast_at(&mut g, "Into the Roil", relic, first);
    assert_eq!(zone(&g, relic), Zone::Hand);
    assert_eq!(tokens(&g, 0, "Skyclave Relic").len(), 2);
}
