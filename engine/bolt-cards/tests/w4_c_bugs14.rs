//! Push 4, lane bugs14: explore, mill and surveil, Saga chapters, free casts, Tree of Perdition,
//! the second main phase. Code in bolt-core's game/w4c_bugs14.rs.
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

// ---- helpers of this lane ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Seat 0 attacks `q` with `a` alone.
fn attack(g: &mut Game, a: ObjId, q: usize) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    let one = if g.n_players() > 2 {
        Action::AttackPlayer(a, q)
    } else {
        Action::Attack(a)
    };
    act(g, one);
    act(g, Action::FinishAttacks);
}

/// The seat that isn't next to seat 0 when there is one.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Goes on until something is on the stack, targeting `x` when asked for a target.
fn until_stack(g: &mut Game, x: ObjId) {
    let mut guard = 0;
    while g.items.is_empty() {
        guard += 1;
        assert!(guard < 200, "nothing went on the stack: {:?}", g.pending);
        let at = Action::Target(Target::Object(x));
        let a = match g.pending {
            Pending::ChooseTarget(_) if can(g, at) => at,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

// ---- 1. Explore ----
//
// CR 701.44a: "Certain spells and abilities instruct a permanent to explore. To do so, that
// permanent's controller reveals the top card of their library. If a land card is revealed this way,
// that player puts that card into their hand. Otherwise, that player puts a +1/+1 counter on the
// exploring permanent and may put the revealed card into their graveyard."
// CR 701.17a: "For a player to mill a number of cards, that player puts that many cards from the top
// of their library into their graveyard." Exploring says "put", not "mill": it doesn't mill.
// CR 701.44b: "A permanent 'explores' after the process described in rule 701.44a is complete, even
// if some or all of those actions were impossible."
// CR 701.44c: "If a permanent is no longer on the battlefield as an effect instructs it to explore,
// its last known information is used to determine which object explored and who controlled it."

/// Every script that explores.
const EXPLORERS: [&str; 6] = [
    "Map",
    "Path of Discovery",
    "Captain Kathryn Janeway",
    "Francisco, Fowl Marauder",
    "Lieutenant Hikaru Sulu",
    "Seasoned Dungeoneer",
];

/// Puts seat 0's "[it] explores" from `name` on the stack; returns the creature that will explore.
fn exploring(g: &mut Game, name: &str) -> ObjId {
    let q = far(g.n_players());
    let x = match name {
        "Map" => {
            let elf = put(g, 0, "Llanowar Elves");
            let defs = set("CMD").unwrap().defs.clone();
            let map = defs.iter().position(|d| d.token && d.name == "Map").expect("Map");
            let map = g.add_card(0, map, Zone::Battlefield);
            act(g, Action::Activate(map, 0));
            elf
        }
        "Path of Discovery" | "Captain Kathryn Janeway" => {
            put(g, 0, name);
            let elf = hand(g, 0, "Llanowar Elves");
            act(g, Action::Cast(elf));
            while zone(g, elf) != Zone::Battlefield {
                act(g, Action::PassPriority);
            }
            elf
        }
        _ => {
            let x = put(g, 0, name);
            attack(g, x, q);
            x
        }
    };
    until_stack(g, x);
    assert_eq!(g.items.len(), 1, "{name}");
    x
}

/// Resolves the stack with `answer` to the yes or no questions; returns how many there were.
fn answered(g: &mut Game, answer: Action) -> usize {
    let mut asked = 0;
    run(g, |g| {
        if can(g, answer) {
            asked += 1;
            return answer;
        }
        first(g)
    });
    asked
}

#[test]
fn exploring_puts_the_card_into_the_graveyard_once_or_leaves_it() {
    for n in [2, 4] {
        for name in EXPLORERS {
            for (answer, to) in [(Action::Yes, Zone::Graveyard), (Action::No, Zone::Library)] {
                let mut g = multi(n);
                let x = exploring(&mut g, name);
                let below = library(&mut g, 0, "Shivan Dragon");
                let top = library(&mut g, 0, "Shivan Dragon");
                let (cards, hand) = (g.players[0].library.len(), g.players[0].hand.len());
                assert_eq!(answered(&mut g, answer), 1, "{name}, {n} seats: one question");
                assert_eq!(zone(&g, top), to, "{name}, {n} seats, {answer:?}");
                assert_eq!(zone(&g, below), Zone::Library, "{name}: only the top card");
                let gone = usize::from(answer == Action::Yes);
                assert_eq!(g.players[0].library.len(), cards - gone, "{name}");
                assert_eq!(g.players[0].hand.len(), hand, "{name}");
                assert_eq!(g.obj(x).counters, 1, "{name}");
            }
        }
    }
}

#[test]
fn exploring_puts_a_land_into_the_hand() {
    for n in [2, 4] {
        for name in EXPLORERS {
            let mut g = multi(n);
            let x = exploring(&mut g, name);
            let top = library(&mut g, 0, "Forest");
            let below = g.players[0].library.len() - 1;
            assert_eq!(answered(&mut g, Action::Yes), 0, "{name}: nothing to ask");
            assert_eq!(zone(&g, top), Zone::Hand, "{name}");
            assert_eq!(g.players[0].library.len(), below, "{name}");
            assert_eq!(g.obj(x).counters, 0, "{name}");
        }
    }
}

/// Seat 0's cards that trigger when cards are milled.
fn mill_watchers(g: &mut Game) -> ObjId {
    put(g, 0, "Zellix, Sanity Flayer");
    put(g, 0, "Screeching Scorchbeast");
    put(g, 0, "Mirelurk Queen")
}

/// Whether they triggered: a Horror, Zombie Mutants, and a card and a counter for the Queen.
fn milled(g: &Game, queen: ObjId) -> bool {
    let horrors = tokens(g, 0, "Horror").len();
    let mutants = tokens(g, 0, "Zombie Mutant").len();
    let grown = g.obj(queen).counters;
    let all = horrors > 0 && mutants > 0 && grown > 0;
    assert!(
        all || (horrors, mutants, grown) == (0, 0, 0),
        "{horrors} {mutants} {grown}"
    );
    all
}

#[test]
fn exploring_isnt_milling() {
    for n in [2, 4] {
        for name in EXPLORERS {
            let mut g = multi(n);
            let queen = mill_watchers(&mut g);
            exploring(&mut g, name);
            let top = library(&mut g, 0, "Shivan Dragon");
            answered(&mut g, Action::Yes);
            assert_eq!(zone(&g, top), Zone::Graveyard, "{name}");
            assert!(!milled(&g, queen), "{name}");
        }
    }
}

#[test]
fn a_creature_that_left_still_explores() {
    for n in [2, 4] {
        for name in EXPLORERS {
            for (answer, to) in [(Action::Yes, Zone::Graveyard), (Action::No, Zone::Library)] {
                let mut g = multi(n);
                let x = exploring(&mut g, name);
                // Another player kills it in response.
                let q = far(n);
                while g.pending != Pending::Priority(q) {
                    act(&mut g, Action::PassPriority);
                }
                let murder = hand(&mut g, q, "Murder");
                act(&mut g, Action::Cast(murder));
                act(&mut g, Action::Target(Target::Object(x)));
                while zone(&g, murder) == Zone::Stack {
                    act(&mut g, Action::PassPriority);
                }
                assert_ne!(zone(&g, x), Zone::Battlefield, "{name}");
                let top = library(&mut g, 0, "Shivan Dragon");
                let mut land = g.clone();
                let asked = answered(&mut g, answer);
                // A target that's gone: the ability doesn't resolve at all (CR 608.2b).
                let targeted = matches!(name, "Map" | "Seasoned Dungeoneer");
                assert_eq!(asked, usize::from(!targeted), "{name}, {n} seats");
                assert_eq!(zone(&g, top), if targeted { Zone::Library } else { to }, "{name}");
                assert_eq!(g.obj(x).counters, 0, "{name}: no counter anywhere");
                // A land still goes to the hand.
                let forest = library(&mut land, 0, "Forest");
                assert_eq!(answered(&mut land, answer), 0, "{name}");
                let to = if targeted { Zone::Library } else { Zone::Hand };
                assert_eq!(zone(&land, forest), to, "{name}");
            }
        }
    }
}

#[test]
fn exploring_with_an_empty_library_gives_the_counter() {
    for name in EXPLORERS {
        let mut g = multi(2);
        let x = exploring(&mut g, name);
        g.players[0].library.clear();
        assert_eq!(answered(&mut g, Action::Yes), 0, "{name}");
        assert_eq!(g.obj(x).counters, 1, "{name}");
    }
}
