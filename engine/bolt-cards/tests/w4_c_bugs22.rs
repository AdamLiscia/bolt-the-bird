//! Push 4, lane bugs22: "for as long as" control ends with its source (CR 611.2b), also when a
//! state-based action is what removes the source. Fix in bolt-core/src/game/w4c_bugs22.rs.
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

/// Answers the first target offered of `want`; when none is, stops choosing (else the first legal
/// action).
fn choose(want: &[ObjId]) -> impl FnMut(&Game) -> Action {
    let want: Vec<Action> = want.iter().map(|&x| target(x)).collect();
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn on_field(g: &Game, xs: &[ObjId]) -> Vec<bool> {
    xs.iter().map(|&x| zone(g, x) == Zone::Battlefield).collect()
}

/// Passes until the next target choice.
fn to_targets(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
}

/// `p`'s library now has `name` on top.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Both numbers of seats, with the opponent the effects are used on.
fn tables() -> [(Game, usize); 2] {
    [(game2(), 1), (multi(4), 2)]
}

fn controller(g: &Game, x: ObjId) -> usize {
    g.objects[x.0 as usize].controller
}

/// Resolves everything on the stack and stops at the first priority after it: what's true then is
/// what the state-based actions left.
fn resolve_with(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    run(g, f);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
}

/// Seat 0 casts `thief`, takes `victim` with it, then casts `kill` at the thief.
fn steal_then_kill(g: &mut Game, thief: &str, victim: ObjId, kill: &str) -> ObjId {
    let thief = hand(g, 0, thief);
    let kill = hand(g, 0, kill);
    cast_with(g, thief, choose(&[victim]));
    assert_eq!(controller(g, victim), 0, "taken");
    act(g, Action::Cast(kill));
    act(g, target(thief));
    resolve_with(g, no_or_first);
    assert_eq!(zone(g, thief), Zone::Graveyard);
    thief
}

#[test]
fn a_source_that_dies_of_damage_gives_the_creature_back_at_once() {
    for thief in ["Sower of Temptation", "Mind Flayer"] {
        for (mut g, q) in tables() {
            let angel = put(&mut g, q, "Serra Angel");
            steal_then_kill(&mut g, thief, angel, "Lightning Bolt");
            assert_eq!(
                controller(&g, angel),
                q,
                "{thief}: CR 611.2b, before anyone has priority"
            );
        }
    }
}

#[test]
fn master_thief_gives_the_artifact_back_at_once() {
    for (mut g, q) in tables() {
        let ring = put(&mut g, q, "Sol Ring");
        steal_then_kill(&mut g, "Master Thief", ring, "Lightning Bolt");
        assert_eq!(controller(&g, ring), q);
        assert!(!g.legal_actions().contains(&Action::Activate(ring, 0)));
    }
}

#[test]
fn the_thief_cant_sacrifice_what_it_no_longer_controls() {
    for (mut g, q) in tables() {
        let seer = put(&mut g, 0, "Viscera Seer");
        let angel = put(&mut g, q, "Serra Angel");
        steal_then_kill(&mut g, "Sower of Temptation", angel, "Lightning Bolt");
        let l = g.legal_actions();
        assert!(l.contains(&Action::ActivateWith(seer, 0, seer)), "{l:?}");
        assert!(
            !l.contains(&Action::ActivateWith(seer, 0, angel)),
            "it's seat {q}'s again"
        );
    }
}

#[test]
fn a_destroyed_source_still_gives_it_back_at_once() {
    // As before the fix: destroyed by the spell, not by a state-based action.
    for (mut g, q) in tables() {
        let angel = put(&mut g, q, "Serra Angel");
        steal_then_kill(&mut g, "Sower of Temptation", angel, "Murder");
        assert_eq!(controller(&g, angel), q);
    }
}

#[test]
fn an_aura_that_falls_off_gives_the_creature_back_at_once() {
    for (mut g, q) in tables() {
        let mother = put(&mut g, 0, "Mother of Runes");
        let angel = put(&mut g, q, "Serra Angel");
        let magic = hand(&mut g, 0, "Control Magic");
        cast_with(&mut g, magic, choose(&[angel]));
        assert_eq!(controller(&g, angel), 0);
        act(&mut g, Action::Activate(mother, 0));
        act(&mut g, target(angel));
        // Protection from blue: the Aura is put into the graveyard (CR 704.5m).
        resolve_with(&mut g, |g| {
            let blue = Action::Mode(1);
            let l = g.legal_actions();
            if l.contains(&blue) {
                blue
            } else {
                l[0]
            }
        });
        assert_eq!(zone(&g, magic), Zone::Graveyard);
        assert_eq!(controller(&g, angel), q);
    }
}

#[test]
fn an_ended_effect_doesnt_start_again() {
    // Seat q's Mind Flayer holds a creature of seat 0. Seat 0's Sower takes the Flayer: seat 0 has both,
    // and once the Sower dies only the Flayer goes back (an effect that ended doesn't start again).
    for (mut g, q) in tables() {
        let bear = put(&mut g, 0, "Grizzly Bears");
        let sower = hand(&mut g, 0, "Sower of Temptation");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let flayer = put(&mut g, q, "Mind Flayer");
        let (bz, fz) = (g.objects[bear.0 as usize].zcc, g.objects[flayer.0 as usize].zcc);
        g.control_while.push((bear, bz, flayer, fz, q, 0));
        g.objects[bear.0 as usize].controller = q;
        cast_with(&mut g, sower, choose(&[flayer]));
        assert_eq!((controller(&g, flayer), controller(&g, bear)), (0, 0));
        act(&mut g, Action::Cast(bolt));
        act(&mut g, target(sower));
        resolve_with(&mut g, no_or_first);
        assert_eq!((controller(&g, flayer), controller(&g, bear)), (q, 0));
    }
}

#[test]
fn a_player_who_leaves_gives_it_back() {
    let mut g = multi(4);
    let angel = put(&mut g, 3, "Serra Angel");
    let sower = put(&mut g, 2, "Sower of Temptation");
    let (az, sz) = (g.objects[angel.0 as usize].zcc, g.objects[sower.0 as usize].zcc);
    g.lppa
        .control_while_on_battlefield
        .push((angel, az, sower, sz, 2, 3));
    g.objects[angel.0 as usize].controller = 2;
    g.players[2].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    resolve_with(&mut g, no_or_first);
    assert!(g.players[2].lost);
    assert_eq!(
        (zone(&g, angel), controller(&g, angel)),
        (Zone::Battlefield, 3),
        "CR 800.4a"
    );
}

#[test]
fn control_stays_while_the_source_does() {
    for (mut g, q) in tables() {
        let angel = put(&mut g, q, "Serra Angel");
        let bear = put(&mut g, q, "Grizzly Bears");
        let sower = hand(&mut g, 0, "Sower of Temptation");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, sower, choose(&[angel]));
        act(&mut g, Action::Cast(bolt));
        act(&mut g, target(bear));
        resolve_with(&mut g, no_or_first);
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!((controller(&g, angel), controller(&g, sower)), (0, 0));
    }
}
