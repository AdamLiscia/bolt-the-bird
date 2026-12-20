//! NL league decks, lane NA. Scripts in src/scripts/nl_na.rs. Helpers copied from
//! tests/trc_tb.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.

#[test]
fn every_lane_nl_na_card_is_supported() {
    // Parked (card-only not possible here): see the lane report.
    for name in bolt_cards::scripts::NL_NA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn owlbear_draws_on_entering() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Owlbear");
    let before = g.players[0].hand.len();
    cast_with(&mut g, o, first);
    assert_eq!(named(&g, 0, "Owlbear").len(), 1);
    assert_eq!(g.players[0].hand.len(), before); // -1 cast, +1 draw
}

#[test]
fn gigantic_big_bear_cant_be_countered() {
    let g = game2();
    let def = &g.defs[cid("Gigantic Big Bear")];
    assert!(def.uncounterable);
    assert!(def.keywords.has(Keywords::HEXPROOF) && def.keywords.has(Keywords::HASTE));
}

#[test]
fn steady_progress_proliferates_then_draws() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let sp = hand(&mut g, 0, "Steady Progress");
    let before = g.players[0].hand.len();
    let mut answers = vec![Action::Pick(bear), Action::Yes].into_iter();
    cast_with(&mut g, sp, move |g| {
        let l = g.legal_actions();
        answers.next().filter(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(g.obj(bear).counters, 2);
    assert_eq!(g.players[0].hand.len(), before);
}

#[test]
fn atomize_destroys_a_nonland_permanent_and_proliferates() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.objects[mine.0 as usize].counters = 1;
    let theirs = put(&mut g, 1, "Sol Ring");
    let a = hand(&mut g, 0, "Atomize");
    let mut answers = vec![
        Action::Target(Target::Object(theirs)),
        Action::Pick(mine),
        Action::Yes,
    ]
    .into_iter();
    cast_with(&mut g, a, move |g| {
        let l = g.legal_actions();
        answers.next().filter(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert!(named(&g, 1, "Sol Ring").is_empty());
    assert_eq!(g.obj(mine).counters, 2);
}

#[test]
fn quarrel_has_my_creature_deal_its_power_to_theirs() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Owlbear");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let q = hand(&mut g, 0, "Quarrel");
    cast_with(
        &mut g,
        q,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
    assert!(!named(&g, 0, "Owlbear").is_empty());
}
