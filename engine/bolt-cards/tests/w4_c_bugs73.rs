//! Push 4, lane bugs73: what leaves together sees each other leave (CR 603.10a), for copies, transformed
//! cards and abilities a permanent gained. Engine: bolt-core game/w4c_bugs73.rs on lane bugs18's
//! `Game::w4bugs18_leave_together`; more tests in game/w4c_bugs18.rs. Helpers copied from
//! tests/w4_c_bugs18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Casts seat 0's `spell` and resolves everything; every "target player" is `aim`. Returns how
/// many of those choices each seat made: one for each Blood Artist trigger.
fn wipe(g: &mut Game, spell: &str, aim: usize) -> Vec<usize> {
    supported(spell);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    let mut asked = vec![0; g.n_players()];
    run(g, |g: &Game| match g.pending {
        Pending::ChooseTarget(p) => {
            asked[p] += 1;
            Action::Target(Target::Player(aim))
        }
        _ => first(g),
    });
    asked
}

/// `watcher` for seat `p` and the `others`, the watcher first (`early`) or last on the battlefield.
fn board(g: &mut Game, p: usize, watcher: &str, others: &[(usize, &str)], early: bool) -> ObjId {
    supported(watcher);
    let there = early.then(|| put(g, p, watcher));
    for &(q, name) in others {
        put(g, q, name);
    }
    there.unwrap_or_else(|| put(g, p, watcher))
}

/// The first of `want` that can be picked or aimed at, else yes, else as little as possible.
fn aim(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .flat_map(|&x| [Action::Pick(x), Action::Target(Target::Object(x))])
            .chain([Action::Yes, Action::No])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Lane p1 remembers the battlefield itself (game/w4c_p1.rs): with this function it still triggers
/// exactly once for each.
#[test]
fn lane_p1s_watcher_triggers_once_for_each() {
    supported("Arnyn, Deathbloom Botanist");
    for n in [2, 4] {
        let q = seat(n);
        for early in [true, false] {
            let mut g = multi(n);
            let small = [
                (0, "Llanowar Elves"),
                (0, "Llanowar Elves"),
                (q, "Llanowar Elves"),
            ];
            board(&mut g, 0, "Arnyn, Deathbloom Botanist", &small, early);
            let before = life(&g)[0];
            wipe(&mut g, "Day of Judgment", q);
            // "... a creature you control with power or toughness 1 or less": the two Elves.
            assert_eq!(life(&g)[0], before + 4, "first: {early}, {n} seats");
        }
    }
}

/// Seat 0 casts a Phyrexian Metamorph that enters as a copy of `of`.
fn metamorph(g: &mut Game, of: ObjId) -> ObjId {
    supported("Phyrexian Metamorph");
    let id = hand(g, 0, "Phyrexian Metamorph");
    cast_with(g, id, aim(vec![of]));
    assert_eq!(g.def_of(id).name, g.def_of(of).name);
    id
}

#[test]
fn a_copy_of_blood_artist_sees_every_creature_a_wipe_destroys() {
    for n in [2, 4] {
        let q = seat(n);
        for last in [true, false] {
            let mut g = multi(n);
            let artist = put(&mut g, 0, "Blood Artist");
            let copy = metamorph(&mut g, artist);
            let mut dying = 4;
            if !last {
                put(&mut g, 0, "Blood Artist"); // it goes after the copy
                dying += 1;
            }
            put(&mut g, 0, "Grizzly Bears");
            put(&mut g, q, "Grizzly Bears");
            let theirs = life(&g)[q];
            let asked = wipe(&mut g, "Day of Judgment", q);
            assert_eq!(g.obj(copy).zone, Zone::Graveyard);
            // "Whenever this creature or another creature dies": each Artist sees all of them.
            let want = dying * (dying - 2);
            assert_eq!(asked[0], want, "{n} seats, last: {last}");
            assert_eq!(life(&g)[q], theirs - want as i32, "{n} seats, last: {last}");
        }
    }
}

#[test]
fn a_copy_of_blood_artist_sees_itself_die() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let artist = put(&mut g, 0, "Blood Artist");
        let copy = metamorph(&mut g, artist);
        let theirs = life(&g)[q];
        let c = hand(&mut g, 0, "Murder");
        let at = [Target::Object(copy), Target::Player(q)];
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            let a = at.iter().map(|&t| Action::Target(t)).find(|a| l.contains(a));
            a.unwrap_or(l[0])
        });
        assert_eq!(g.obj(copy).zone, Zone::Graveyard);
        assert_eq!(life(&g)[q], theirs - 2, "{n} seats: the Artist's and its own");
    }
}

#[test]
fn a_blood_artist_sees_all_that_lane_p1_destroys() {
    // "Destroy all creatures, then return a creature card put into a graveyard this way ..."
    for n in [2, 4] {
        let q = seat(n);
        for early in [true, false] {
            let mut g = multi(n);
            let bears = [(0, "Grizzly Bears"), (q, "Grizzly Bears"), (q, "Grizzly Bears")];
            board(&mut g, 0, "Blood Artist", &bears, early);
            let theirs = life(&g)[q];
            let asked = wipe(&mut g, "Necromantic Selection", q);
            assert_eq!(asked[0], 4, "first: {early}, {n} seats");
            assert_eq!(life(&g)[q], theirs - 4, "first: {early}, {n} seats");
            let back = (0..n)
                .flat_map(|p| g.permanents(p))
                .filter(|&x| g.types_of(x).creature);
            assert_eq!(back.count(), 1, "one of them returned");
        }
    }
}

#[test]
fn a_rat_king_sees_the_rest_returned_with_it() {
    for n in [2, 4] {
        for early in [true, false] {
            let mut g = multi(n);
            let kept = put(&mut g, 0, "Grizzly Bears");
            let bears = [
                (0, "Grizzly Bears"),
                (seat(n), "Grizzly Bears"),
                (0, "Grizzly Bears"),
            ];
            let king = board(&mut g, 0, "Rat King, Pale Piper", &bears, early);
            supported(RETURNER);
            let c = hand(&mut g, 0, RETURNER);
            cast_with(&mut g, c, aim(vec![kept]));
            assert_eq!(g.obj(kept).zone, Zone::Battlefield);
            assert_eq!(g.obj(king).zone, Zone::Hand);
            // "Rat King or another nontoken creature you control": itself and two Bears.
            assert_eq!(tokens(&g, 0, "Rat").len(), 3, "first: {early}, {n} seats");
        }
    }
}

/// Each player keeps a nonland permanent, and the rest are returned to their owners' hands.
const RETURNER: &str = "Consuming Tide";

/// Tiana, Ship's Caretaker (lane later2): "Whenever an Aura or Equipment you control is put into a
/// graveyard from the battlefield, you may return that card to its owner's hand at the beginning of the
/// next end step." Also those that are destroyed together with her.
#[test]
fn tiana_sees_auras_and_equipment_destroyed_with_her() {
    supported("Tiana, Ship's Caretaker");
    for n in [2, 4] {
        for early in [true, false] {
            let mut g = multi(n);
            let q = seat(n);
            let tiana = early.then(|| put(&mut g, 0, "Tiana, Ship's Caretaker"));
            let bears = put(&mut g, 0, "Grizzly Bears");
            let sword = put_on(&mut g, 0, "Bonesplitter", bears);
            let aura = put_on(&mut g, 0, "Pacifism", bears);
            let theirs = put_on(&mut g, q, "Bonesplitter", bears);
            let tiana = tiana.unwrap_or_else(|| put(&mut g, 0, "Tiana, Ship's Caretaker"));
            let c = hand(&mut g, 0, "Akroma's Vengeance");
            cast_with(&mut g, c, aim(vec![]));
            for x in [tiana, bears, sword, aura, theirs] {
                assert_eq!(g.obj(x).zone, Zone::Graveyard, "not before the end step");
            }
            assert_eq!(g.w4c_delay_waiting(), 2, "{n} seats, first: {early}");
            advance(&mut g, |g| g.step == Step::End);
            run(&mut g, aim(vec![]));
            assert_eq!(g.obj(sword).zone, Zone::Hand, "{n} seats, first: {early}");
            assert_eq!(g.obj(aura).zone, Zone::Hand, "{n} seats, first: {early}");
            assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "not yours");
            assert_eq!(g.obj(tiana).zone, Zone::Graveyard);
        }
    }
}

/// `name` for `p`, attached to `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

#[test]
fn a_rat_king_sees_himself_leave_alone() {
    // "Whenever Rat King or another nontoken creature you control leaves the battlefield, create a
    // 1/1 black Rat creature token."
    for n in [2, 4] {
        let mut g = multi(n);
        let king = put(&mut g, 0, "Rat King, Pale Piper");
        put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Murder");
        cast_with(&mut g, c, aim(vec![king]));
        assert_eq!(g.obj(king).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Rat").len(), 1, "{n} seats");
    }
}

/// Dress Down: "Creatures lose all abilities." A creature that leaves together with it had none (CR
/// 603.10a), whichever the engine moves first.
#[test]
fn a_creature_leaving_together_with_dress_down_has_no_trigger() {
    supported("Dress Down");
    for n in [2, 4] {
        let q = seat(n);
        for spell in ["Akroma's Vengeance", "Apocalypse"] {
            for early in [true, false] {
                let mut g = multi(n);
                let there = early.then(|| put(&mut g, q, "Dress Down"));
                put(&mut g, 0, "Rat King, Pale Piper");
                put(&mut g, 0, "Grizzly Bears");
                put(&mut g, q, "Blood Artist");
                let dress = there.unwrap_or_else(|| put(&mut g, q, "Dress Down"));
                let before = life(&g);
                let asked = wipe(&mut g, spell, 0);
                let what = format!("{spell}, {n} seats, Dress Down first: {early}");
                assert_ne!(g.obj(dress).zone, Zone::Battlefield, "{what}");
                assert_eq!(asked[q], 0, "{what}: no Blood Artist trigger");
                assert_eq!(life(&g), before, "{what}");
                assert!(tokens(&g, 0, "Rat").is_empty(), "{what}");
            }
        }
    }
}
