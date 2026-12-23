//! Push 4 core, lane bugs64: what a player who leaves the game controlled (bolt-core/src/game/w4c_bugs64.rs),
//! CR 800.4a and 800.4c, at three and four seats. Helpers copied from handoff/push4/test_helpers.rs.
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

const BEAR: &str = "Grizzly Bears";
const ANGEL: &str = "Serra Angel";

fn at(g: &Game, x: ObjId) -> (Zone, usize) {
    (g.obj(x).zone, g.obj(x).controller)
}

/// Passes until `q` has priority with the stack as it is.
fn to_priority(g: &mut Game, q: usize) {
    let below = g.items.len();
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "something resolved");
}

/// `q` casts `name` at `x` (`cast` makes the action of the card), and only that resolves.
fn at_target(g: &mut Game, q: usize, name: &str, x: ObjId, cast: fn(ObjId) -> Action) {
    let c = hand(g, q, name);
    to_priority(g, q);
    let below = g.items.len();
    act(g, cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::Target(obj(x)));
    }
    let mut guard = 0;
    while g.items.len() > below || !g.triggered.is_empty() {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `q`'s "until end of turn" control of `x`.
fn seize(g: &mut Game, q: usize, x: ObjId) {
    at_target(g, q, "Word of Seizing", x, Action::Cast);
    assert_eq!(at(g, x), (Zone::Battlefield, q));
}

/// `q`'s control of `x`, a bear, for good.
fn charm(g: &mut Game, q: usize, x: ObjId) {
    at_target(g, q, "Entrancing Melody", x, |c| Action::CastX(c, 2));
    assert_eq!(at(g, x), (Zone::Battlefield, q));
}

/// Seat 0 reanimates seat `owner`'s `name`.
fn reanimated(g: &mut Game, owner: usize, name: &str) -> ObjId {
    let x = graveyard(g, owner, name);
    at_target(g, 0, "Reanimate", x, Action::Cast);
    assert_eq!(at(g, x), (Zone::Battlefield, 0));
    x
}

/// Until the turn after this one has reached its first main phase.
fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn == turn + 1 && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

// ---- entered under the leaver's control ----

/// The rule's Bribery example: exiled if the player who put it there leaves, out of the game if its
/// owner does, and untouched if anybody else does.
#[test]
fn a_reanimated_creature_of_an_opponent_is_exiled() {
    for n in [3, 4] {
        for owner in 1..n {
            for leaver in 0..n {
                let mut g = multi(n);
                let x = reanimated(&mut g, owner, ANGEL);
                let own = put(&mut g, leaver, BEAR);
                g.concede(leaver);
                let want = match leaver {
                    0 => (Zone::Exile, owner),
                    p if p == owner => (Zone::Left, owner),
                    _ => (Zone::Battlefield, 0),
                };
                assert_eq!(at(&g, x), want, "{n} seats, seat {owner}'s, seat {leaver} leaves");
                assert_eq!(g.obj(own).zone, Zone::Left);
                assert_eq!(g.exile.contains(&x), leaver == 0);
            }
        }
    }
}

/// Your own creature from your own graveyard is just yours.
#[test]
fn a_reanimated_creature_of_the_leaver_leaves_with_them() {
    for n in [3, 4] {
        let mut g = multi(n);
        let x = reanimated(&mut g, 0, ANGEL);
        g.concede(0);
        assert_eq!(g.obj(x).zone, Zone::Left);
    }
}

/// Animate Dead, whose Aura leaves the game together with its controller.
#[test]
fn animate_deads_creature_is_exiled() {
    for n in [3, 4] {
        let mut g = multi(n);
        let x = graveyard(&mut g, 1, ANGEL);
        at_target(&mut g, 0, "Animate Dead", x, Action::Cast);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0));
        g.concede(0);
        settle(&mut g);
        assert_eq!(g.obj(x).zone, Zone::Exile, "{n} seats");
        // Under another player's effect then: the Aura's own ability is gone with its controller, so
        // nobody sacrifices it (CR 800.4d), and it's exiled when that effect ends (CR 800.4c).
        let mut g = multi(n);
        let x = graveyard(&mut g, 1, ANGEL);
        at_target(&mut g, 0, "Animate Dead", x, Action::Cast);
        seize(&mut g, 2, x);
        g.concede(0);
        assert_eq!(at(&g, x), (Zone::Battlefield, 2), "{n} seats");
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Exile, 1), "{n} seats");
    }
}

/// Pendant of Prosperity enters under the chosen opponent's control: exiled when they leave.
#[test]
fn a_permanent_that_enters_under_an_opponents_control_is_exiled_when_they_leave() {
    for n in [3, 4] {
        for (q, leaver) in [(1, 1), (2, 2), (2, 1)] {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Pendant of Prosperity");
            act(&mut g, Action::Cast(c));
            let to = Action::ChoosePlayer(q);
            for _ in 0..50 {
                let a = if g.legal_actions().contains(&to) {
                    to
                } else {
                    Action::PassPriority
                };
                act(&mut g, a);
                if a == to {
                    break;
                }
            }
            assert_eq!(at(&g, c), (Zone::Battlefield, q));
            g.concede(leaver);
            let want = if leaver == q {
                (Zone::Exile, 0)
            } else {
                (Zone::Battlefield, q)
            };
            assert_eq!(at(&g, c), want, "{n} seats, under seat {q}, seat {leaver} leaves");
        }
    }
}

// ---- a control effect ends ----

/// The rule's Act of Treason example, an effect that lasts for good, and the Mind Control example.
#[test]
fn a_creature_taken_by_an_effect_goes_back() {
    for n in [3, 4] {
        for owner in 1..n {
            for how in 0..3 {
                let mut g = multi(n);
                let x = put(&mut g, owner, BEAR);
                match how {
                    0 => seize(&mut g, 0, x),
                    1 => charm(&mut g, 0, x),
                    _ => at_target(&mut g, 0, "Control Magic", x, Action::Cast),
                }
                assert_eq!(at(&g, x), (Zone::Battlefield, 0));
                g.concede(0);
                assert_eq!(at(&g, x), (Zone::Battlefield, owner), "{n} seats, effect {how}");
                next_turn(&mut g);
                assert_eq!(at(&g, x), (Zone::Battlefield, owner), "a turn later");
            }
        }
    }
}

/// Taken from the player it entered under, it goes back to them, not to its owner.
#[test]
fn a_reanimated_creature_that_was_taken_goes_back_to_who_reanimated_it() {
    for n in [3, 4] {
        let mut g = multi(n);
        let x = reanimated(&mut g, 1, BEAR);
        seize(&mut g, 2, x);
        g.concede(2);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0), "{n} seats");
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0));
    }
}

/// CR 800.4c: the default controller has left, so it's exiled as the other player's effect ends, or
/// as that player leaves too.
#[test]
fn a_taken_creature_is_exiled_when_the_effect_ends_after_its_default_controller_left() {
    for n in [3, 4] {
        let mut g = multi(n);
        let x = reanimated(&mut g, 1, BEAR);
        seize(&mut g, 2, x);
        g.concede(0);
        assert_eq!(at(&g, x), (Zone::Battlefield, 2), "seat 2's effect goes on");
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Exile, 1), "{n} seats");
    }
    let mut g = multi(4);
    let x = reanimated(&mut g, 1, BEAR);
    seize(&mut g, 2, x);
    g.concede(0);
    g.concede(2);
    assert_eq!(at(&g, x), (Zone::Exile, 1));
}

/// Two effects on one creature: the newest goes on, whoever leaves.
#[test]
fn the_effect_of_a_player_who_stays_goes_on() {
    for n in [3, 4] {
        // Seat 0 took it first, seat 2 from them. Seat 0 leaves: seat 2 has it until end of turn, then its owner.
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        charm(&mut g, 0, x);
        seize(&mut g, 2, x);
        g.concede(0);
        assert_eq!(at(&g, x), (Zone::Battlefield, 2));
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats");
        // Seat 2 leaves: seat 0's effect is still there.
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        charm(&mut g, 0, x);
        seize(&mut g, 2, x);
        g.concede(2);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0));
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0), "{n} seats");
    }
}

// ---- spells ----

/// A spell someone took is its caster's again, and so is the permanent it became (CR 110.2b).
#[test]
fn a_taken_spell_and_its_permanent_go_back_to_the_caster() {
    for n in [3, 4] {
        for resolved in [false, true] {
            let mut g = multi(n);
            let c = hand(&mut g, 0, BEAR);
            act(&mut g, Action::Cast(c));
            at_target(&mut g, 2, "Aethersnatch", c, Action::Cast);
            assert_eq!(at(&g, c), (Zone::Stack, 2));
            if resolved {
                settle(&mut g);
                assert_eq!(at(&g, c), (Zone::Battlefield, 2));
            }
            g.concede(2);
            settle(&mut g);
            assert_eq!(
                at(&g, c),
                (Zone::Battlefield, 0),
                "{n} seats, resolved: {resolved}"
            );
        }
    }
}

/// Plays on until the decision `is` waits.
fn until_asked(g: &mut Game, is: fn(&Decision) -> bool) {
    let mut guard = 0;
    while !g.decision.as_ref().is_some_and(is) {
        guard += 1;
        assert!(guard < 200, "never asked; at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Another player's card that seat 0 may cast from exile.
fn borrowed(g: &mut Game, owner: usize, name: &str) -> ObjId {
    let c = g.add_card(owner, cid(name), Zone::Exile);
    g.objects[c.0 as usize].playable = Some((0, u32::MAX));
    c
}

/// CR 800.4a: another player's card is still a spell on the stack while it resolves, so it's exiled.
#[test]
fn another_players_card_that_is_resolving_is_exiled() {
    for n in [3, 4] {
        let mut g = multi(n);
        let c = borrowed(&mut g, 1, "Opt");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g, |d| matches!(d, Decision::Scry { .. }));
        assert_eq!(g.obj(c).zone, Zone::Stack);
        g.concede(0);
        settle(&mut g);
        assert_eq!(at(&g, c), (Zone::Exile, 1), "{n} seats");
        assert!(g.check_invariants().is_ok());
    }
}

// ---- leaving while it enters ----

/// CR 614.12a, 800.4b: riot is chosen before the creature enters. If the player leaves instead, a card
/// put onto the battlefield stays where it was, and a spell, still on the stack, is exiled (CR 800.4a).
#[test]
fn a_card_whose_new_controller_leaves_as_it_enters() {
    let riot: fn(&Decision) -> bool = |d| matches!(d, Decision::Riot { .. });
    for n in [3, 4] {
        for cast in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Rhythm of the Wild");
            let x = if cast {
                let x = borrowed(&mut g, 1, BEAR);
                act(&mut g, Action::Cast(x));
                x
            } else {
                let x = graveyard(&mut g, 1, BEAR);
                let c = hand(&mut g, 0, "Reanimate");
                act(&mut g, Action::Cast(c));
                if matches!(g.pending, Pending::ChooseTarget(_)) {
                    act(&mut g, Action::Target(obj(x)));
                }
                x
            };
            until_asked(&mut g, riot);
            g.concede(0);
            settle(&mut g);
            let zone = if cast { Zone::Exile } else { Zone::Graveyard };
            assert_eq!(at(&g, x), (zone, 1), "{n} seats, cast: {cast}");
            assert_eq!(g.players[1].graveyard.contains(&x), !cast);
            assert!(!g.battlefield.contains(&x) && g.check_invariants().is_ok());
            // Once it has entered, it's exiled either way.
            let mut g = multi(n);
            put(&mut g, 0, "Rhythm of the Wild");
            let x = reanimated(&mut g, 1, BEAR);
            g.concede(0);
            assert_eq!(at(&g, x), (Zone::Exile, 1));
        }
    }
}

// ---- phased out ----

/// CR 702.26n: a phased-out permanent is exiled or changes control like any other, and one that phased
/// out under the leaver's control phases in after their next turn would have begun.
#[test]
fn phased_out_permanents_are_exiled_or_go_back() {
    for n in [3, 4] {
        let mut g = multi(n);
        let x = reanimated(&mut g, 1, ANGEL);
        at_target(&mut g, 0, "Slip Out the Back", x, Action::Cast);
        assert!(!g.battlefield.contains(&x));
        g.concede(0);
        assert_eq!(at(&g, x), (Zone::Exile, 1), "{n} seats");
        assert!(g.check_invariants().is_ok());

        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        charm(&mut g, 0, x);
        at_target(&mut g, 0, "Slip Out the Back", x, Action::Cast);
        g.concede(0);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1));
        for _ in 1..n {
            assert!(!g.battlefield.contains(&x), "turn {}", g.turn);
            next_turn(&mut g);
        }
        // Seats 1 to n - 1 had a turn; the next is seat 1's, after seat 0's would have begun.
        assert!(!g.battlefield.contains(&x), "turn {}", g.turn);
        next_turn(&mut g);
        assert_eq!(g.active, 1);
        assert!(g.battlefield.contains(&x), "{n} seats: phased in");
        assert_eq!(at(&g, x), (Zone::Battlefield, 1));
    }
}
