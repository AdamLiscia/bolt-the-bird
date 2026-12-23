//! Cards push 4, core lane bugs59: evolve, on top of lane bugs5's fix (engine/bolt-core/src/game/w4c_bugs5.rs).
//! Helpers copied from tests/w4_c_bugs5.rs.
//!
//! CR 702.100a: "Whenever a creature you control enters, if that creature's power is greater than this
//! creature's power and/or that creature's toughness is greater than this creature's toughness, put a
//! +1/+1 counter on this creature."
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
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

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// A card from the library or among the choices, else yes, else the first legal action.
fn pick_or_yes(g: &Game) -> Action {
    let l = g.legal_actions();
    let picked = l.iter().copied().find(|a| matches!(a, Action::Pick(_)));
    picked.unwrap_or_else(|| yes_or_first(g))
}

/// The cards `Pick` offers now.
fn picks(g: &Game) -> Vec<ObjId> {
    let l = g.legal_actions();
    l.iter()
        .filter_map(|a| if let Action::Pick(c) = a { Some(*c) } else { None })
        .collect()
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
        act(g, Action::PassPriority);
    }
}

/// The entries on the stack (and waiting to go there) from `c`.
fn from_source(g: &Game, c: ObjId) -> usize {
    g.items
        .iter()
        .chain(&g.triggered)
        .filter(|i| i.source == c)
        .count()
}

// ---------------------------------------------------------------- Evolve

/// Seat 0 casts `name` from hand and it enters; what that triggers is on the stack, unresolved.
fn enters(g: &mut Game, name: &str) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    pass_until(g, |g| zone(g, c) == Zone::Battlefield);
    c
}

#[test]
fn a_pump_in_response_cannot_make_up_for_a_trigger_that_never_was() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let e = put(&mut g, 0, "Experiment One");
        let c = enters(&mut g, "Memnite"); // 1/1, as Experiment One
        assert_eq!(from_source(&g, e), 0, "{seats} seats");
        zap(&mut g, "Giant Growth", c, first);
        assert_eq!((g.power(c), o(&g, e).counters), (4, 0), "{seats} seats");
    }
}

#[test]
fn a_pump_of_the_evolving_creature_in_response_stops_the_counter() {
    for seats in [2, 4] {
        for pumped in [false, true] {
            let mut g = game_n(seats);
            let e = put(&mut g, 0, "Experiment One");
            enters(&mut g, "Grizzly Bears");
            assert_eq!(from_source(&g, e), 1);
            if pumped {
                zap(&mut g, "Giant Growth", e, first); // 4/4: compared again (CR 603.4)
            } else {
                settle(&mut g);
            }
            assert_eq!(o(&g, e).counters, i32::from(!pumped), "{seats} seats, {pumped}");
        }
    }
}

/// Gyre Sage's ruling: "If the creature that entered the battlefield leaves the battlefield before
/// evolve tries to resolve, use its last known power and toughness to compare the stats."
#[test]
fn a_removal_in_response_leaves_the_last_known_size() {
    for seats in [2, 4] {
        // A 4/2 that died with 3 damage was still a 4/2. One that died as a 1/-1 isn't bigger.
        for (removal, counters) in [("Lightning Bolt", 1), ("Last Gasp", 0)] {
            let mut g = game_n(seats);
            let e = put(&mut g, 0, "Experiment One");
            let c = enters(&mut g, "Alpine Grizzly");
            assert_eq!(from_source(&g, e), 1);
            zap(&mut g, removal, c, first);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            assert_eq!(o(&g, e).counters, counters, "{seats} seats, {removal}");
        }
    }
}

/// It dies before the trigger is even put on the stack (CR 603.3, 704.3).
#[test]
fn a_creature_that_dies_as_it_enters_still_counts() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let e = put(&mut g, 0, "Experiment One");
        plus(&mut g, e, 2);
        put(&mut g, seats - 1, "Elesh Norn, Grand Cenobite"); // your creatures get -2/-2
        assert_eq!((g.power(e), g.toughness(e)), (1, 1));
        let c = hand(&mut g, 0, "Alpine Grizzly"); // 2/0
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(o(&g, e).counters, 3, "{seats} seats");
    }
}

/// The evolving creature left and came back: a new object (CR 400.7), not the one that evolves.
#[test]
fn an_evolving_creature_that_blinked_gets_nothing() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let e = put(&mut g, 0, "Experiment One");
        enters(&mut g, "Grizzly Bears");
        assert_eq!(from_source(&g, e), 1);
        zap(&mut g, "Ephemerate", e, first);
        assert_eq!(
            (zone(&g, e), o(&g, e).counters),
            (Zone::Battlefield, 0),
            "{seats} seats"
        );
    }
}

/// The rulings' example: both trigger, and the second finds a creature that is no longer smaller.
#[test]
fn two_at_once_trigger_twice_and_are_each_compared_again() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let e = put(&mut g, 0, "Experiment One");
        let c = hand(&mut g, 0, "Talrand's Invocation"); // two 2/2 Drakes
        act(&mut g, Action::Cast(c));
        pass_until(&mut g, |g| zone(g, c) == Zone::Graveyard);
        assert_eq!(from_source(&g, e), 2, "{seats} seats");
        settle(&mut g);
        assert_eq!(o(&g, e).counters, 1, "{seats} seats");
    }
}

/// A God that enters as no creature: evolve asks for "a creature you control" that is bigger, and only
/// creatures have power and toughness (CR 208.3).
#[test]
fn a_god_that_is_no_creature_makes_nothing_evolve() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let e = put(&mut g, 0, "Experiment One");
        let god = enters(&mut g, "Klothys, God of Destiny"); // 4/5, devotion 3 of 7
        assert!(!g.types_of(god).creature);
        assert_eq!(from_source(&g, e), 0, "{seats} seats");
        settle(&mut g);
        assert_eq!(o(&g, e).counters, 0);
    }
}

/// Another player's creature makes nobody else's evolve.
#[test]
fn only_your_own_creatures_make_it_evolve() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let mine = put(&mut g, 0, "Experiment One");
        let theirs = put(&mut g, seats - 1, "Experiment One");
        enters(&mut g, "Grizzly Bears");
        assert_eq!(
            [mine, theirs].map(|e| from_source(&g, e)),
            [1, 0],
            "{seats} seats"
        );
        settle(&mut g);
        assert_eq!([mine, theirs].map(|e| o(&g, e).counters), [1, 0]);
    }
}
