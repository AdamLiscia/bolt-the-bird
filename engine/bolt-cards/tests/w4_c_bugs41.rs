//! Push 4, lane bugs41: a Saga that has lost its chapter abilities (Urza's Saga under Blood Moon).
//! Helpers copied from handoff/push4/test_helpers.rs.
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

const URZA: &str = "Urza's Saga";
const MOON: &str = "Blood Moon";

fn lore(g: &Game, x: ObjId) -> u8 {
    g.obj(x).lore
}

/// Whether an ability of `x` waits or is on the stack.
fn has_ability(g: &Game, x: ObjId) -> bool {
    g.items.iter().chain(&g.triggered).any(|i| i.source == x)
}

/// Seat 0 casts `spell` at `x` and everything resolves.
fn at(g: &mut Game, spell: &str, x: ObjId) {
    supported(spell);
    let c = hand(g, 0, spell);
    cast_with(g, c, pick(vec![Target::Object(x)]));
}

/// Secrets of Strixhaven Update Bulletin, Wizards of the Coast, April 15, 2026
/// (magic.wizards.com/en/news/announcements/secrets-of-strixhaven-update-bulletin): "Urza's Saga will
/// now enter with zero lore counters instead of one while Blood Moon is on the battlefield." The lore
/// counter comes from an intrinsic ability (CR 715.3a), which it has lost (CR 305.7).
#[test]
fn urzas_saga_enters_without_a_lore_counter_under_blood_moon() {
    supported(URZA);
    supported(MOON);
    for n in [2, 4] {
        let mut g = multi(n);
        let moon = put(&mut g, seat(n), MOON);
        let saga = hand(&mut g, 0, URZA);
        act(&mut g, Action::PlayLand(saga));
        assert_eq!((lore(&g, saga), has_ability(&g, saga)), (0, false), "{n} seats");
        // CR 715.3c: only "each Saga they control with one or more chapter abilities".
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!((g.obj(saga).zone, lore(&g, saga)), (Zone::Battlefield, 0));
        // Without the Blood Moon it starts with chapter I.
        at(&mut g, "Disenchant", moon);
        assert_eq!(lore(&g, saga), 0);
        advance(&mut g, |g| g.turn == 3 + 2 * n as u32 && g.step == Step::Main1);
        assert_eq!((lore(&g, saga), has_ability(&g, saga)), (1, true));
        // As ever without one.
        let mut g = multi(n);
        let saga = hand(&mut g, 0, URZA);
        act(&mut g, Action::PlayLand(saga));
        assert_eq!((lore(&g, saga), has_ability(&g, saga)), (1, true));
    }
}

/// CR 715.4: only a Saga "with one or more chapter abilities" is sacrificed.
#[test]
fn a_saga_without_chapter_abilities_isnt_sacrificed() {
    for n in [2, 4] {
        for mooned in [true, false] {
            let mut g = multi(n);
            let moon = mooned.then(|| put(&mut g, seat(n), MOON));
            let saga = put(&mut g, 0, URZA);
            g.objects[saga.0 as usize].lore = 3;
            let opt = hand(&mut g, 0, "Opt");
            cast_with(&mut g, opt, first);
            let Some(moon) = moon else {
                assert_eq!(g.obj(saga).zone, Zone::Graveyard);
                continue;
            };
            assert_eq!((g.obj(saga).zone, lore(&g, saga)), (Zone::Battlefield, 3));
            at(&mut g, "Disenchant", moon);
            assert_eq!(g.obj(saga).zone, Zone::Graveyard, "its chapters are back");
        }
    }
}

/// An effect still puts lore counters on it, and no chapter triggers.
#[test]
fn a_lore_counter_on_a_saga_without_chapter_abilities_triggers_nothing() {
    supported("Contentious Plan");
    for n in [2, 4] {
        for mooned in [true, false] {
            let mut g = multi(n);
            if mooned {
                put(&mut g, seat(n), MOON);
            }
            let saga = put(&mut g, 0, URZA);
            g.objects[saga.0 as usize].lore = 1;
            let plan = hand(&mut g, 0, "Contentious Plan");
            act(&mut g, Action::Cast(plan));
            let mut triggered = false;
            while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
                let l = g.legal_actions();
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ if l.contains(&Action::Pick(saga)) => Action::Pick(saga),
                    _ => yes_or_first(&g),
                };
                act(&mut g, a);
                triggered |= has_ability(&g, saga);
            }
            assert_eq!((lore(&g, saga), triggered), (2, !mooned), "{n} seats");
        }
    }
}

/// A Saga creature under Dress Down has lost them too; a Saga that isn't a land is nothing to a
/// Blood Moon.
#[test]
fn other_sagas_and_other_ways_to_lose_abilities() {
    let summon = "Summon: G.F. Ifrit";
    for name in [summon, "Dress Down", "Oath of Eorl"] {
        supported(name);
    }
    for n in [2, 4] {
        for dressed_down in [true, false] {
            let mut g = multi(n);
            if dressed_down {
                put(&mut g, 0, "Dress Down");
            }
            let saga = hand(&mut g, 0, summon);
            act(&mut g, Action::Cast(saga));
            while g.obj(saga).zone != Zone::Battlefield {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(lore(&g, saga), u8::from(!dressed_down));
            assert_eq!(has_ability(&g, saga), !dressed_down);
        }
        let mut g = multi(n);
        put(&mut g, seat(n), MOON);
        let oath = hand(&mut g, 0, "Oath of Eorl");
        cast_with(&mut g, oath, first);
        assert_eq!(lore(&g, oath), 1);
    }
}
