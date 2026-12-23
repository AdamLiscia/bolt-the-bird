//! Push 4 core, lane bugs63: lane bugs52's rule (what a copy makes happen later is kept with it) for the
//! cards of lanes fill2 and fromexile: Garruk, Apex Predator and Grishnákh, Brash Instigator, copied.
//! Helpers copied from w4_c_bugs43.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Ability, Effect, EmblemKind, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::game::{Chosen, StackItem, StackKind};
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

const GARRUK: &str = "Garruk, Apex Predator";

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
    game_seeded(n, k, 7)
}

fn game_seeded(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// Goes to the declare attackers step and attacks with `who` (seat 1, or the last seat).
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 2)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// Answers `want` in order, one each, and declines (or takes the first legal action) after that.
fn in_order(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match want.next() {
        Some(a) => {
            assert!(g.legal_actions().contains(&a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => no_or_first(g),
    }
}

fn hurt(g: &mut Game, x: ObjId, counters: i32) {
    g.objects[x.0 as usize].counters = counters;
}

// ---- this lane's tests ----

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Everyone passes until seat `p` has priority.
fn pass_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn which(g: &Game) -> Option<usize> {
    match &g.decision {
        Some(Decision::W3cPStackAbility { options, .. }) => Some(options.len()),
        _ => None,
    }
}

// ---- fault 1: the source is its own card again before its ability resolves ----

/// A walker of seat `q`'s, and `clone` (seat 0's) there as a copy of it with this loyalty.
fn copied_walker(n: usize, clone: &str, q: usize, walker: &str, loyalty: i32) -> (Game, ObjId) {
    supported(clone);
    supported(walker);
    let mut g = multi(n);
    let w = put(&mut g, q, walker);
    g.objects[w.0 as usize].loyalty = 3;
    let copy = cast(&mut g, clone, vec![Action::Pick(w)]);
    assert_eq!(g.def_of(copy).name, walker);
    g.objects[copy.0 as usize].loyalty = loyalty;
    (g, copy)
}

/// CR 113.7a: "Once activated or triggered, an ability exists on the stack independently of its source."
#[test]
fn a_copied_garruks_last_loyalty_destroys_and_gains_life() {
    for n in [2, 4] {
        let q = far(&multi(n));
        for (clone, whose) in [("Spark Double", 0), ("Clever Impersonator", q)] {
            let (mut g, copy) = copied_walker(n, clone, whose, GARRUK, 3);
            let angel = put(&mut g, q, "Serra Angel");
            act(&mut g, Action::Loyalty(copy, 2));
            run(&mut g, prefer(vec![aim(angel)]));
            assert_eq!(zone(&g, copy), Zone::Graveyard);
            assert_eq!(g.def_of(copy).name, clone);
            assert_eq!(zone(&g, angel), Zone::Graveyard, "{clone}");
            assert_eq!(life(&g)[0], 44, "{clone}: its toughness");
        }
    }
}

/// The emblem's ability is there for good, though the copy is gone: as it makes the emblem (its last
/// loyalty) or later.
#[test]
fn a_copied_garruks_emblem_works_without_it() {
    for n in [2, 4] {
        let q = far(&multi(n));
        for (clone, whose) in [("Spark Double", 0), ("Clever Impersonator", q)] {
            for loyalty in [8, 9] {
                let (mut g, copy) = copied_walker(n, clone, whose, GARRUK, loyalty);
                let bear = put(&mut g, 0, "Grizzly Bears");
                act(&mut g, Action::Loyalty(copy, 3));
                run(&mut g, prefer(vec![seat(q)]));
                assert_eq!(g.emblems.len(), 1);
                assert_eq!(g.emblems[0].0, q);
                if loyalty == 9 {
                    assert_eq!(zone(&g, copy), Zone::Battlefield);
                    cast(&mut g, "Vindicate", vec![aim(copy)]);
                }
                assert_eq!(zone(&g, copy), Zone::Graveyard);
                assert_eq!(g.def_of(copy).name, clone);
                attack(&mut g, &[bear], first);
                assert_eq!((g.power(bear), g.toughness(bear)), (7, 7), "{clone}, {loyalty}");
                assert!(g.keywords(bear).has(Keywords::TRAMPLE));
            }
        }
    }
}

/// "When you do" (CR 603.12) of a copy's trigger, the copy destroyed while that trigger was on the stack.
#[test]
fn a_copied_grishnakhs_when_you_do_still_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let orc = put(&mut g, 0, "Grishnákh, Brash Instigator");
        let bears = put(&mut g, q, "Grizzly Bears");
        let copy = hand(&mut g, 0, "Spark Double");
        act(&mut g, Action::Cast(copy));
        let mut guard = 0;
        while zone(&g, copy) != Zone::Battlefield || g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => prefer(vec![Action::Pick(orc)])(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(g.def_of(copy).name, g.def_of(orc).name);
        assert_eq!(g.items.len(), 1, "its enters trigger");
        let kill = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(kill));
        while zone(&g, copy) == Zone::Battlefield {
            guard += 1;
            assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => prefer(vec![aim(copy)])(&g),
            };
            act(&mut g, a);
        }
        assert_eq!((g.items.len(), g.obj(bears).controller), (1, q));
        run(&mut g, prefer(vec![aim(bears)]));
        assert_eq!(g.obj(bears).controller, 0, "an Orc Army 2/2 takes a 2/2");
        assert!(g.keywords(bears).has(Keywords::HASTE));
    }
}
