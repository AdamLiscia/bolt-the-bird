//! Push 4 core, lane bugs51: two targets controlled by different players (bolt-core/src/game/w4c_bugs51.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Chosen, StackItem, MAX_SEATS};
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

const RUN: &str = "Run Away Together";
const BEAR: &str = "Grizzly Bears";
const ANGEL: &str = "Serra Angel";

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_by_key(|x| x.0);
    v
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Seat 0 casts `name` at `a` and `b` and keeps priority.
fn aimed(g: &mut Game, name: &str, a: ObjId, b: ObjId) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    act(g, aim(a));
    act(g, aim(b));
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(g.items.len(), 1);
}

/// Seat `q`, who has priority or gets it by passing, casts `name` at `x`, and only that resolves.
fn respond(g: &mut Game, q: usize, name: &str, x: ObjId) {
    let c = hand(g, q, name);
    let below = g.items.len();
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "it resolved too early");
    act(g, Action::Cast(c));
    act(g, aim(x));
    while g.items.len() > below {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below);
}

// ---- choosing the targets ----

#[test]
fn run_away_together_takes_creatures_of_any_two_players() {
    for n in [2, 4] {
        for (p, q) in (0..n)
            .flat_map(|p| (0..n).map(move |q| (p, q)))
            .filter(|(p, q)| p != q)
        {
            let mut g = multi(n);
            let v: Vec<ObjId> = (0..n).map(|s| put(&mut g, s, BEAR)).collect();
            let also: Vec<ObjId> = (0..n).map(|s| put(&mut g, s, ANGEL)).collect();
            let c = hand(&mut g, 0, RUN);
            act(&mut g, Action::Cast(c));
            let all = v.iter().chain(&also).copied().collect();
            assert_eq!(sorted(object_targets(&g)), sorted(all), "{n} seats");
            act(&mut g, aim(v[p]));
            let others = (0..n).filter(|&s| s != p).flat_map(|s| [v[s], also[s]]).collect();
            assert_eq!(
                sorted(object_targets(&g)),
                sorted(others),
                "{n} seats, first seat {p}'s"
            );
            act(&mut g, aim(v[q]));
            settle(&mut g);
            for s in 0..n {
                let want = if s == p || s == q {
                    Zone::Hand
                } else {
                    Zone::Battlefield
                };
                assert_eq!(zone(&g, v[s]), want, "{n} seats, {p} and {q}: seat {s}'s");
                assert_eq!(zone(&g, also[s]), Zone::Battlefield);
            }
            assert!(g.players[p].hand.contains(&v[p]) && g.players[q].hand.contains(&v[q]));
        }
    }
}

#[test]
fn run_away_together_needs_two_players_with_creatures() {
    for n in [2, 4] {
        for only in 0..n {
            let mut g = multi(n);
            put(&mut g, only, BEAR);
            put(&mut g, only, ANGEL);
            let c = hand(&mut g, 0, RUN);
            assert!(
                !can(&g, Action::Cast(c)),
                "{n} seats, only seat {only} has creatures"
            );
            put(&mut g, (only + 1) % n, BEAR);
            assert!(can(&g, Action::Cast(c)), "{n} seats, seat {only} and the next");
        }
    }
}

// ---- as it resolves ----

/// "If both creatures are controlled by the same player as Run Away Together tries to resolve, both
/// targets are illegal", other creatures or not.
#[test]
fn run_away_together_does_nothing_once_one_player_controls_both() {
    for n in [2, 4] {
        for other in [false, true] {
            for mine_first in [true, false] {
                let mut g = multi(n);
                let mine = put(&mut g, 0, BEAR);
                let theirs = put(&mut g, n - 1, ANGEL);
                if other {
                    for s in 0..n {
                        put(&mut g, s, BEAR);
                    }
                }
                let (a, b) = if mine_first {
                    (mine, theirs)
                } else {
                    (theirs, mine)
                };
                aimed(&mut g, RUN, a, b);
                respond(&mut g, 0, "Word of Seizing", theirs);
                assert_eq!(g.obj(theirs).controller, 0);
                settle(&mut g);
                assert_eq!(
                    (zone(&g, mine), zone(&g, theirs)),
                    (Zone::Battlefield, Zone::Battlefield)
                );
            }
        }
    }
}

/// "If one of the two target creatures becomes an illegal target ... the other creature is still a
/// legal target, it's returned", without another creature to pair it with.
#[test]
fn run_away_together_returns_the_one_that_is_left() {
    for n in [2, 4] {
        for (dies, stays) in [(0, 1), (1, 0)] {
            let mut g = multi(n);
            let v = [put(&mut g, 0, BEAR), put(&mut g, n - 1, ANGEL)];
            aimed(&mut g, RUN, v[0], v[1]);
            respond(&mut g, 0, "Murder", v[dies]);
            settle(&mut g);
            assert_eq!(zone(&g, v[dies]), Zone::Graveyard);
            assert_eq!(zone(&g, v[stays]), Zone::Hand, "{n} seats, target {stays}");
        }
    }
}

/// Of one that died, who controlled it last counts, not who owns it.
#[test]
fn run_away_together_asks_who_controlled_the_dead_one_last() {
    for n in [2, 4] {
        let q = n - 1;
        for stolen_first in [true, false] {
            // Two creatures `q` owns, one under seat 0's control as it dies: the other goes back.
            let mut g = multi(n);
            let (stolen, theirs) = (put(&mut g, q, BEAR), put(&mut g, q, ANGEL));
            let word = hand(&mut g, 0, "Word of Seizing");
            cast_with(&mut g, word, pick(vec![obj(stolen)]));
            assert_eq!(g.obj(stolen).controller, 0);
            let (a, b) = if stolen_first {
                (stolen, theirs)
            } else {
                (theirs, stolen)
            };
            aimed(&mut g, RUN, a, b);
            respond(&mut g, 0, "Murder", stolen);
            settle(&mut g);
            assert_eq!(
                (zone(&g, stolen), zone(&g, theirs)),
                (Zone::Graveyard, Zone::Hand)
            );
            // Stolen after it was targeted, then killed: seat 0 controlled both, so seat 0's stays.
            let mut g = multi(n);
            let (mine, stolen) = (put(&mut g, 0, ANGEL), put(&mut g, q, BEAR));
            put(&mut g, q, BEAR); // someone else's creature doesn't help
            let (a, b) = if stolen_first {
                (stolen, mine)
            } else {
                (mine, stolen)
            };
            aimed(&mut g, RUN, a, b);
            respond(&mut g, 0, "Word of Seizing", stolen);
            respond(&mut g, 0, "Murder", stolen);
            settle(&mut g);
            assert_eq!(
                (zone(&g, stolen), zone(&g, mine)),
                (Zone::Graveyard, Zone::Battlefield)
            );
        }
    }
}

/// Modify Memory names its targets the same way: with both controlled by one player it doesn't
/// resolve, so nobody draws.
#[test]
fn modify_memory_draws_nothing_once_one_player_controls_both() {
    for n in [2, 4] {
        let q = n - 1;
        for seized in [false, true] {
            let mut g = multi(n);
            let mine = put(&mut g, 0, BEAR);
            put(&mut g, 0, ANGEL); // would pair with the seized one
            let theirs = put(&mut g, q, ANGEL);
            aimed(&mut g, "Modify Memory", mine, theirs);
            if seized {
                respond(&mut g, q, "Word of Seizing", mine);
                assert_eq!(g.obj(mine).controller, q);
            }
            let cards = g.players[0].hand.len();
            settle(&mut g);
            assert_eq!(g.players[0].hand.len(), cards, "{n} seats, seized: {seized}");
            let want = if seized { (q, q) } else { (q, 0) };
            assert_eq!((g.obj(mine).controller, g.obj(theirs).controller), want);
        }
    }
}
