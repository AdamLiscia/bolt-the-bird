//! Push 4, lane bugs33: the legend rule after its exemption is lost, priority in the cleanup step
//! after state-based actions, and Karmic Justice's own destruction. Helpers copied from
//! handoff/push4/test_helpers.rs.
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

/// A legendary creature whose ability doesn't matter here.
const LEGEND: &str = "Bruvac the Grandiloquent";

/// The seat asked for the "legend rule" now, and what it may keep.
fn asked(g: &Game) -> Option<(usize, Vec<Action>)> {
    let Some(Decision::LpPbAsk { player, why, .. }) = &g.decision else {
        return None;
    };
    assert_eq!(g.pending, Pending::Decide(*player));
    (format!("{why:?}") == "W4Legend").then(|| (*player, g.legal_actions()))
}

/// A priority stop, before which the state-based actions are checked: seat 0 casts an instant.
fn check(g: &mut Game) {
    let c = hand(g, 0, "Opt");
    act(g, Action::Cast(c));
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn on(g: &Game, all: &[ObjId]) -> bool {
    all.iter().all(|&x| zone(g, x) == Zone::Battlefield)
}

/// Seat 0 casts `spell` at `x`.
fn at(g: &mut Game, spell: &str, x: ObjId) {
    supported(spell);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Object(x)));
}

/// A permanent that lost its abilities doesn't turn the "legend rule" off any more (CR 613.1f).
#[test]
fn a_mirror_box_without_abilities_doesnt_stop_the_legend_rule() {
    for n in [2, 4] {
        for (source, aura) in [
            ("Mirror Box", "Song of the Dryads"),
            ("Sakashima of a Thousand Faces", "Darksteel Mutation"),
        ] {
            supported(source);
            let mut g = multi(n);
            let source = put(&mut g, 0, source);
            let pair = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
            check(&mut g);
            settle(&mut g);
            assert!(on(&g, &pair), "it works until then");
            at(&mut g, aura, source);
            advance(&mut g, |g| asked(g).is_some());
            assert!(on(&g, &[source, pair[0], pair[1]]));
            act(&mut g, Action::Pick(pair[0]));
            assert_eq!(
                (zone(&g, pair[0]), zone(&g, pair[1])),
                (Zone::Battlefield, Zone::Graveyard)
            );
        }
    }
}

/// A Sakashima that entered as a copy keeps its own other ability, until it loses its abilities.
#[test]
fn a_copying_sakashima_without_abilities_doesnt_stop_the_legend_rule() {
    for n in [2, 4] {
        let mut g = multi(n);
        let legend = put(&mut g, 0, LEGEND);
        let saka = hand(&mut g, 0, "Sakashima of a Thousand Faces");
        cast_with(&mut g, saka, |g| {
            let l = g.legal_actions();
            let copy = Action::Pick(legend);
            if l.contains(&copy) {
                copy
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(g.name_of(saka), LEGEND);
        assert!(on(&g, &[legend, saka]));
        // An Aura that leaves the name and the legendary supertype alone.
        at(&mut g, "Darksteel Mutation", saka);
        advance(&mut g, |g| asked(g).is_some());
        act(&mut g, Action::Pick(legend));
        assert_eq!(
            (zone(&g, legend), zone(&g, saka)),
            (Zone::Battlefield, Zone::Graveyard)
        );
    }
}
