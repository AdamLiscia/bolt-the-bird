//! Push 4 core, lane bugs93: every counter a player puts on a permanent or a player asks Vorinclex, Monstrous
//! Raider (twice as many of yours, half of an opponent's, rounded down), Lae'zel (one more) and Doubling Season
//! (twice as many on your permanents, if an effect puts them). Engine: bolt-core/src/game/w4c_bugs93.rs.
#![allow(dead_code)]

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
    g.multi_combat = n > 2;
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

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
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

const VORINCLEX: &str = "Vorinclex, Monstrous Raider";
const LAEZEL: &str = "Lae'zel, Vlaakith's Champion";
const SEASON: &str = "Doubling Season";

/// `f` at two and four seats: without Vorinclex, with player 0's, and with an opponent's. It gets the game,
/// the opponent (seat 1 of 2, seat 2 of 4) and how many counters land when player 0 puts that many.
fn tables(mut f: impl FnMut(&mut Game, usize, &dyn Fn(i32) -> i32)) {
    for n in [2, 4] {
        for owner in [None, Some(0), Some(n / 2)] {
            let mut g = game_n(n);
            if let Some(q) = owner {
                put(&mut g, q, VORINCLEX);
            }
            let times = move |k: i32| match owner {
                None => k,
                Some(0) => 2 * k,
                _ => k / 2,
            };
            f(&mut g, n / 2, &times);
        }
    }
}

/// Resolves everything, choosing `at` whenever it's offered as a target, else the first legal answer.
fn settle_at(g: &mut Game, at: Target) {
    run(g, |g| {
        let l = g.legal_actions();
        let a = Action::Target(at);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    });
}

fn cast(g: &mut Game, name: &str) -> ObjId {
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    c
}

/// Player 0 casts `name`; everything it targets is `at`.
fn cast_at(g: &mut Game, name: &str, at: Target) -> ObjId {
    let c = cast(g, name);
    settle_at(g, at);
    c
}

// ---------------------------------------------------------------- counters on players

#[test]
fn energy() {
    tables(|g, _, times| {
        let hub = hand(g, 0, "Aether Hub");
        act(g, Action::PlayLand(hub));
        settle(g);
        assert_eq!(g.players[0].energy as i32, times(1));
        let before = g.players[0].energy as i32;
        cast(g, "Aethersphere Harvester"); // {E}{E}
        settle(g);
        assert_eq!(g.players[0].energy as i32, before + times(2));
    });
}

/// Lae'zel's one more comes before Vorinclex doubles or halves.
#[test]
fn energy_with_laezel() {
    tables(|g, _, times| {
        put(g, 0, LAEZEL);
        put(g, 0, SEASON); // a player isn't a permanent
        let hub = hand(g, 0, "Aether Hub");
        act(g, Action::PlayLand(hub));
        settle(g);
        assert_eq!(g.players[0].energy as i32, times(2));
    });
}

#[test]
fn rad_counters_on_an_opponent() {
    tables(|g, far, times| {
        cast_at(g, "Mirelurk Queen", Target::Player(far));
        assert_eq!(g.t8.rad[far].0, times(2));
        assert_eq!(g.t8.rad[0].0, 0);
    });
}

#[test]
fn an_experience_counter() {
    tables(|g, far, times| {
        let otharri = put(g, 0, "Otharri, Suns' Glory");
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(g, Action::PassPriority);
        }
        let attack = if g.n_players() == 2 {
            Action::Attack(otharri)
        } else {
            Action::AttackPlayer(otharri, far)
        };
        act(g, attack);
        act(g, Action::FinishAttacks);
        while !(g.items.is_empty() && g.triggered.is_empty()) {
            act(g, Action::PassPriority);
        }
        assert_eq!(g.grpd.experience[0] as i32, times(1));
        assert_eq!(tokens(g, 0, "Rebel").len() as i32, times(1));
    });
}

// ---------------------------------------------------------------- charge and other named counters

#[test]
fn charge_counters_by_abilities() {
    tables(|g, far, times| {
        let relic = put(g, 0, "Coalition Relic");
        act(g, Action::Activate(relic, 0));
        settle(g);
        assert_eq!(g.obj(relic).kind_counters, times(1));
        // On an opponent's permanent: who puts them counts.
        let ring = put(g, far, "Sol Ring");
        let tapper = put(g, 0, "Coretapper");
        act(g, Action::Activate(tapper, 1));
        settle_at(g, Target::Object(ring));
        assert_eq!(g.obj(ring).kind_counters, times(2));
    });
}

#[test]
fn counters_an_artifact_enters_with() {
    tables(|g, _, times| {
        let tome = cast(g, "Tome of Legends");
        settle(g);
        assert_eq!(g.obj(tome).kind_counters, times(1));
        // Doubling Season sees these too (CR 614.16), before Vorinclex halves them.
        put(g, 0, SEASON);
        let horn = hand(g, 0, "Astral Cornucopia");
        act(g, Action::CastX(horn, 1));
        settle(g);
        assert_eq!(g.obj(horn).kind_counters, times(2));
        let relic = put(g, 0, "Coalition Relic");
        act(g, Action::Activate(relic, 0));
        settle(g);
        assert_eq!(g.obj(relic).kind_counters, times(2));
    });
}

#[test]
fn age_counters() {
    tables(|g, _, times| {
        let remora = put(g, 0, "Mystic Remora");
        let next = 3 + g.n_players() as u32;
        advance(g, |g| {
            matches!(g.decision, Some(Decision::PayUpkeep { .. })) || (g.turn, g.step) == (next, Step::Draw)
        });
        assert_eq!((g.turn, zone(g, remora)), (next, Zone::Battlefield));
        assert_eq!(g.obj(remora).kind_counters, times(1));
    });
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

// ---------------------------------------------------------------- stun counters

#[test]
fn a_stun_counter_on_an_opponents_creature() {
    tables(|g, far, times| {
        let elves = put(g, far, "Llanowar Elves");
        cast_at(g, "Rapier Wit", Target::Object(elves));
        assert!(g.obj(elves).tapped);
        assert_eq!(g.obj(elves).stun, times(1));
        // Their Doubling Season doubles what's put on their creature.
        put(g, far, SEASON);
        let bears = put(g, far, "Grizzly Bears");
        cast_at(g, "Rapier Wit", Target::Object(bears));
        assert_eq!(g.obj(bears).stun, times(2));
    });
}

/// Lae'zel sees only creatures you control.
#[test]
fn a_stun_counter_on_your_creature_with_laezel() {
    tables(|g, far, times| {
        put(g, 0, LAEZEL);
        let mine = put(g, 0, "Llanowar Elves");
        cast_at(g, "Rapier Wit", Target::Object(mine));
        assert_eq!(g.obj(mine).stun, times(2));
        let theirs = put(g, far, "Llanowar Elves");
        cast_at(g, "Rapier Wit", Target::Object(theirs));
        assert_eq!(g.obj(theirs).stun, times(1));
    });
}

/// Slumbering Trudge enters with three stun counters less X.
#[test]
fn stun_counters_a_creature_enters_with() {
    tables(|g, _, times| {
        let trudge = hand(g, 0, "Slumbering Trudge");
        act(g, Action::CastX(trudge, 0));
        settle(g);
        assert_eq!(g.obj(trudge).stun, times(3));
        assert!(g.obj(trudge).tapped);
    });
}

// ---------------------------------------------------------------- lore counters

fn made(g: &Game, sub: &str) -> usize {
    g.permanents(0)
        .filter(|&x| g.is_token(x) && g.has_subtype(x, sub))
        .count()
}

/// Two lore counters at once trigger two chapters; none trigger nothing, and the Saga waits.
#[test]
fn lore_counters_as_it_enters_and_each_turn() {
    tables(|g, _, times| {
        let oath = cast(g, "Oath of Eorl");
        settle(g);
        assert_eq!(g.obj(oath).lore as i32, times(1));
        assert_eq!(made(g, "Soldier"), if times(1) >= 1 { 2 } else { 0 }, "chapter I");
        assert_eq!(made(g, "Knight"), if times(1) >= 2 { 2 } else { 0 }, "chapter II");
        let next = 3 + g.n_players() as u32;
        turn_of(g, next, 0);
        if times(1) == 2 {
            assert_eq!(zone(g, oath), Zone::Graveyard, "after chapter III");
            assert_eq!(g.monarch.map(|m| m.0), Some(0));
        } else {
            assert_eq!(g.obj(oath).lore as i32, 2 * times(1));
            assert_eq!(made(g, "Knight") as i32, 2 * times(1));
            assert_eq!(g.monarch, None);
        }
    });
}

/// It "enters with a lore counter", which Doubling Season sees (CR 715.3a, 614.16); the one it gets each turn
/// is a turn-based action (CR 715.3c).
#[test]
fn lore_counters_with_doubling_season() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, SEASON);
        let oath = cast(&mut g, "Oath of Eorl");
        settle(&mut g);
        assert_eq!(g.obj(oath).lore, 2);
        assert_eq!((made(&g, "Soldier"), made(&g, "Knight")), (4, 4));
        let next = 3 + n as u32;
        advance(&mut g, |g| (g.turn, g.step) == (next, Step::Main1));
        assert_eq!(g.obj(oath).lore, 3);
    }
}
