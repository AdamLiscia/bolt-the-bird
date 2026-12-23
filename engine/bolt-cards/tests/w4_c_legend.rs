//! Push 4, lane legend: the "legend rule" (CR 704.5j): each player chooses the one they keep, then
//! the rest leave together. Helpers copied from handoff/push4/test_helpers.rs.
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

#[test]
fn a_player_may_keep_the_older_legend_with_its_counters_and_aura() {
    supported(LEGEND);
    supported("Pacifism");
    for n in [2, 4] {
        for keep_older in [true, false] {
            let mut g = multi(n);
            let old = put(&mut g, 0, LEGEND);
            g.objects[old.0 as usize].counters = 3;
            let aura = put(&mut g, seat(n), "Pacifism");
            g.objects[aura.0 as usize].attached_to = Some((old, g.obj(old).zcc));
            let new = hand(&mut g, 0, LEGEND);
            act(&mut g, Action::Cast(new));
            advance(&mut g, |g| asked(g).is_some());
            assert_eq!(asked(&g), Some((0, vec![Action::Pick(new), Action::Pick(old)])));
            assert!(on(&g, &[old, new, aura]), "nothing moves before the choice");
            let (keep, other) = if keep_older { (old, new) } else { (new, old) };
            act(&mut g, Action::Pick(keep));
            assert_eq!(asked(&g), None);
            assert_eq!(
                (zone(&g, keep), zone(&g, other)),
                (Zone::Battlefield, Zone::Graveyard)
            );
            assert_eq!(g.pending, Pending::Priority(0), "{n} seats");
            if keep_older {
                assert_eq!(g.obj(old).counters, 3);
                assert_eq!(g.obj(aura).attached_to, Some((old, g.obj(old).zcc)));
            } else {
                assert_eq!(zone(&g, aura), Zone::Graveyard);
            }
        }
    }
}

#[test]
fn two_pairs_are_chosen_one_after_the_other_and_leave_together() {
    let konrad = "Syr Konrad, the Grim";
    supported(konrad);
    for n in [2, 4] {
        for k in [0, 1] {
            let mut g = multi(n);
            let konrads = [put(&mut g, 0, konrad), put(&mut g, 0, konrad)];
            let others = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
            let before = life(&g);
            check(&mut g);
            let picks = |v: [ObjId; 2]| Some((0, vec![Action::Pick(v[1]), Action::Pick(v[0])]));
            assert_eq!(asked(&g), picks(konrads));
            act(&mut g, Action::Pick(konrads[k]));
            assert_eq!(asked(&g), picks(others));
            assert!(
                on(&g, &konrads) && on(&g, &others),
                "nothing moves before both choices"
            );
            act(&mut g, Action::Pick(others[0]));
            assert_eq!(asked(&g), None);
            assert!(on(&g, &[konrads[k], others[0]]));
            assert_eq!(zone(&g, konrads[1 - k]), Zone::Graveyard);
            assert_eq!(zone(&g, others[1]), Zone::Graveyard);
            settle(&mut g);
            // The one kept sees both others die, the one that goes sees the other legend go with it.
            for q in 1..n {
                assert_eq!(life(&g)[q], before[q] - 3, "{n} seats, kept {k}");
            }
        }
    }
}

#[test]
fn legends_of_different_players_dont_affect_each_other() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, LEGEND);
    let theirs = put(&mut g, 2, LEGEND);
    check(&mut g);
    assert_eq!(asked(&g), None);
    assert!(on(&g, &[mine, theirs]));
    let second = put(&mut g, 2, LEGEND);
    settle(&mut g);
    assert!(on(&g, &[mine]));
    assert_eq!(
        (zone(&g, theirs), zone(&g, second)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn several_players_choose_in_turn_order_before_anything_moves() {
    let mut g = multi(4);
    let c = [put(&mut g, 3, LEGEND), put(&mut g, 3, LEGEND)];
    let b = [put(&mut g, 2, LEGEND), put(&mut g, 2, LEGEND)];
    let a = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
    check(&mut g);
    for (q, pair) in [(0, a), (2, b), (3, c)] {
        assert_eq!(asked(&g).map(|e| e.0), Some(q));
        assert!(on(&g, &a) && on(&g, &b) && on(&g, &c));
        act(&mut g, Action::Pick(pair[0]));
    }
    for pair in [a, b, c] {
        assert_eq!(
            (zone(&g, pair[0]), zone(&g, pair[1])),
            (Zone::Battlefield, Zone::Graveyard)
        );
    }
    assert_eq!(g.pending, Pending::Priority(0));
}

#[test]
fn the_rest_are_neither_destroyed_nor_sacrificed() {
    let avacyn = "Avacyn, Angel of Hope"; // indestructible, and so are the others
    supported(avacyn);
    supported("Mayhem Devil");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, seat(n), "Mayhem Devil");
        let pair = [put(&mut g, 0, avacyn), put(&mut g, 0, avacyn)];
        check(&mut g);
        act(&mut g, Action::Pick(pair[0]));
        assert_eq!(
            (zone(&g, pair[0]), zone(&g, pair[1])),
            (Zone::Battlefield, Zone::Graveyard)
        );
        assert_eq!(g.items.len(), 1, "only the instant: nothing was sacrificed");
        assert!(g.triggered.is_empty());
    }
}

#[test]
fn the_choice_comes_before_creatures_die_in_the_same_check() {
    for n in [2, 4] {
        for keep_dying in [true, false] {
            let mut g = multi(n);
            let bears = put(&mut g, seat(n), "Grizzly Bears");
            let pair = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
            g.objects[bears.0 as usize].damage = 2;
            g.objects[pair[0].0 as usize].damage = 9;
            check(&mut g);
            assert_eq!(asked(&g).map(|e| e.0), Some(0));
            assert!(on(&g, &[bears, pair[0], pair[1]]));
            act(&mut g, Action::Pick(pair[usize::from(!keep_dying)]));
            assert_eq!(zone(&g, bears), Zone::Graveyard);
            assert_eq!(zone(&g, pair[0]), Zone::Graveyard, "lethal damage");
            // Keeping the dying one saves neither: it's all one event.
            let newer = if keep_dying {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert_eq!(zone(&g, pair[1]), newer, "{n} seats");
            assert_eq!(g.pending, Pending::Priority(0));
        }
    }
}

#[test]
fn a_player_who_leaves_while_choosing_doesnt_stop_the_game() {
    for leaver in [0, 2] {
        let mut g = multi(4);
        let a = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
        let b = [put(&mut g, 2, LEGEND), put(&mut g, 2, LEGEND)];
        check(&mut g);
        assert_eq!(asked(&g).map(|e| e.0), Some(0));
        if leaver == 2 {
            act(&mut g, Action::Pick(a[0]));
            assert_eq!(asked(&g).map(|e| e.0), Some(2));
        }
        g.concede(leaver);
        if leaver == 0 {
            assert_eq!(asked(&g).map(|e| e.0), Some(2), "the other still chooses");
            act(&mut g, Action::Pick(b[0]));
            assert_eq!(
                (zone(&g, b[0]), zone(&g, b[1])),
                (Zone::Battlefield, Zone::Graveyard)
            );
        } else {
            assert_eq!(
                (zone(&g, a[0]), zone(&g, a[1])),
                (Zone::Battlefield, Zone::Graveyard)
            );
        }
        assert_eq!(asked(&g), None);
        assert!(!g.is_over());
        let turn = g.turn;
        advance(&mut g, |g| {
            g.turn > turn && matches!(g.pending, Pending::Priority(_))
        });
    }
}

/// `asked`, after checking that the seat asked has at least two legends to choose from, all its own.
fn asked_own(g: &Game) -> Option<(usize, Vec<Action>)> {
    let (q, offered) = asked(g)?;
    assert!(offered.len() > 1, "a choice of {offered:?}");
    for &a in &offered {
        let Action::Pick(x) = a else { panic!("{a:?}") };
        assert!(on(g, &[x]));
        assert_eq!(g.obj(x).controller, q, "seat {q} chooses among its own");
    }
    Some((q, offered))
}

/// CR 800.4a: the legend seat 0 took from seat 2 leaves with seat 2 during seat 0's choice.
#[test]
fn another_player_leaves_and_takes_one_of_the_legends_along() {
    for others in [false, true] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, LEGEND);
        let taken = put(&mut g, 2, LEGEND);
        g.objects[taken.0 as usize].controller = 0;
        let pair = others.then(|| [put(&mut g, 3, LEGEND), put(&mut g, 3, LEGEND)]);
        check(&mut g);
        assert_eq!(
            asked_own(&g),
            Some((0, vec![Action::Pick(taken), Action::Pick(mine)]))
        );
        g.concede(2);
        assert!(!g.is_over());
        if let Some([a, b]) = pair {
            // Seat 0 has nothing left to choose, seat 3 has.
            assert_eq!(asked_own(&g), Some((3, vec![Action::Pick(b), Action::Pick(a)])));
            act(&mut g, Action::Pick(a));
            assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Battlefield, Zone::Graveyard));
        }
        assert_eq!(asked(&g), None);
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(!g.legal_actions().is_empty());
        assert!(on(&g, &[mine]) && !on(&g, &[taken]));
        let turn = g.turn;
        advance(&mut g, |g| {
            g.turn > turn && matches!(g.pending, Pending::Priority(_))
        });
    }
}

/// CR 800.4a: seat 3's control of seat 0's legend ends during seat 2's choice, so seat 0 chooses too,
/// first in turn order. An answer already given stays.
#[test]
fn another_player_leaves_and_gives_a_legend_back() {
    let konrad = "Syr Konrad, the Grim";
    let mut g = multi(4);
    let konrads = [put(&mut g, 0, konrad), put(&mut g, 0, konrad)];
    let mine = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
    g.objects[mine[1].0 as usize].controller = 3;
    let theirs = [put(&mut g, 2, LEGEND), put(&mut g, 2, LEGEND)];
    check(&mut g);
    assert_eq!(asked_own(&g).map(|e| e.0), Some(0));
    act(&mut g, Action::Pick(konrads[0]));
    assert_eq!(asked_own(&g).map(|e| e.0), Some(2));
    g.concede(3);
    assert_eq!(
        asked_own(&g),
        Some((0, vec![Action::Pick(mine[1]), Action::Pick(mine[0])]))
    );
    act(&mut g, Action::Pick(mine[0]));
    assert_eq!(
        asked_own(&g),
        Some((2, vec![Action::Pick(theirs[1]), Action::Pick(theirs[0])]))
    );
    assert!(on(&g, &konrads) && on(&g, &mine) && on(&g, &theirs));
    act(&mut g, Action::Pick(theirs[0]));
    assert_eq!(asked(&g), None);
    for pair in [konrads, mine, theirs] {
        assert_eq!(
            (zone(&g, pair[0]), zone(&g, pair[1])),
            (Zone::Battlefield, Zone::Graveyard)
        );
    }
}

#[test]
fn a_mirror_box_frees_only_its_controllers_permanents() {
    supported("Mirror Box");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        put(&mut g, 0, "Mirror Box");
        let mine = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
        let theirs = [put(&mut g, q, LEGEND), put(&mut g, q, LEGEND)];
        check(&mut g);
        assert_eq!(asked(&g).map(|e| e.0), Some(q));
        act(&mut g, Action::Pick(theirs[0]));
        assert_eq!(asked(&g), None);
        assert!(on(&g, &mine) && on(&g, &theirs[..1]) && !on(&g, &theirs[1..]));
        assert_eq!(g.pending, Pending::Priority(0));
    }
}

#[test]
fn a_legend_given_back_in_the_cleanup_step_is_chosen_there() {
    supported("Claim the Firstborn");
    for n in [2, 4] {
        for k in [0, 1] {
            let q = seat(n);
            let mut g = multi(n);
            let first_one = put(&mut g, q, LEGEND);
            let claim = hand(&mut g, 0, "Claim the Firstborn");
            cast_with(&mut g, claim, pick(vec![Target::Object(first_one)]));
            assert_eq!(g.obj(first_one).controller, 0);
            let pair = [first_one, put(&mut g, q, LEGEND)];
            advance(&mut g, |g| asked(g).is_some());
            assert_eq!((g.turn, g.active, g.step), (3, 0, Step::Cleanup));
            assert_eq!(asked(&g).map(|e| e.0), Some(q));
            act(&mut g, Action::Pick(pair[k]));
            assert_eq!(zone(&g, pair[k]), Zone::Battlefield);
            assert_eq!(zone(&g, pair[1 - k]), Zone::Graveyard);
            // CR 514.3a: a state-based action was performed, so the active player gets priority,
            // though nothing triggered, and another cleanup step follows.
            assert!(g.items.is_empty() && g.triggered.is_empty());
            assert_eq!(
                (g.turn, g.step, g.pending),
                (3, Step::Cleanup, Pending::Priority(0))
            );
            assert!(g.cleanup_again, "another cleanup step to come");
            for _ in 0..n {
                assert_eq!((g.turn, g.step), (3, Step::Cleanup), "{n} seats");
                act(&mut g, Action::PassPriority);
            }
            // Nothing happened in the second one: nobody gets priority in it.
            assert!(!g.cleanup_again);
            assert_eq!((g.turn, g.active), (4, 1));
        }
    }
}

#[test]
fn a_cleanup_step_without_a_legend_choice_gives_no_priority() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, LEGEND);
        put(&mut g, seat(n), LEGEND);
        advance(&mut g, |g| {
            assert!((g.step, g.pending) != (Step::Cleanup, Pending::Priority(0)));
            g.turn == 4
        });
        assert_eq!(g.active, 1);
    }
}

/// The pair leaves with the player asked: no state-based action is performed, so no priority.
#[test]
fn a_player_who_leaves_while_choosing_in_the_cleanup_step() {
    supported("Claim the Firstborn");
    let mut g = multi(4);
    let one = put(&mut g, 2, LEGEND);
    let claim = hand(&mut g, 0, "Claim the Firstborn");
    cast_with(&mut g, claim, pick(vec![Target::Object(one)]));
    put(&mut g, 2, LEGEND);
    advance(&mut g, |g| asked(g).is_some());
    assert_eq!((g.turn, g.step), (3, Step::Cleanup));
    assert_eq!(asked(&g).map(|e| e.0), Some(2));
    g.concede(2);
    assert_eq!(asked(&g), None);
    assert!(!g.is_over() && !g.cleanup_again);
    assert_eq!((g.turn, g.active), (4, 1));
}

/// The first check of the combat damage step takes the Sakashima whose static ability kept both, so
/// only the second one asks.
#[test]
fn a_legend_rule_that_starts_in_combat_is_asked_there() {
    let saka = "Sakashima of a Thousand Faces";
    supported(saka);
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let wall = put(&mut g, q, "Avacyn, Angel of Hope");
        let saka = put(&mut g, 0, saka);
        let pair = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        assert!(on(&g, &pair));
        act(
            &mut g,
            if n > 2 {
                Action::AttackPlayer(saka, q)
            } else {
                Action::Attack(saka)
            },
        );
        act(&mut g, Action::FinishAttacks);
        let block = Action::Block {
            blocker: wall,
            attacker: saka,
        };
        while !g.legal_actions().contains(&block) {
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        act(&mut g, block);
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| asked(g).is_some());
        assert_eq!(g.step, Step::CombatDamage);
        assert_eq!(zone(&g, saka), Zone::Graveyard);
        assert!(on(&g, &pair));
        act(&mut g, Action::Pick(pair[0]));
        assert_eq!(
            (zone(&g, pair[0]), zone(&g, pair[1])),
            (Zone::Battlefield, Zone::Graveyard)
        );
        assert_eq!((g.step, g.pending), (Step::CombatDamage, Pending::Priority(0)));
    }
}
