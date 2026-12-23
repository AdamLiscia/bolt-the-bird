//! Cards push 4, core lane last4. Scripts in src/scripts/w4_c_last4.rs. Helpers copied
//! from tests/w4_c_becomes2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj, resolve_all};
use std::sync::Arc;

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

fn game_defs(n: usize, change: impl Fn(&mut Vec<CardDef>)) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut defs: Vec<CardDef> = set("CMD").unwrap().defs.to_vec();
    change(&mut defs);
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// `name` owned by `owner` and controlled by `p`, there since before this turn.
fn borrowed(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let x = put(g, owner, name);
    g.objects[x.0 as usize].controller = p;
    x
}

/// Lets everyone pass once, so that state-based actions are checked.
fn tick(g: &mut Game) {
    act(g, Action::PassPriority);
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn to_attackers(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
}

/// Attacks with `x` alone and resolves what triggers, answering with `f`.
fn attack_with(g: &mut Game, x: ObjId, f: impl FnMut(&Game) -> Action) {
    to_attackers(g);
    act(g, Action::Attack(x));
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn at(x: ObjId) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Object(x)])
}

/// Every way `p` can crew `x` now.
fn crews(g: &Game, x: ObjId) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.retain(|a| matches!(a, Action::ActivateWith(y, _, _) if *y == x));
    v
}

fn makes(g: &Game, p: usize, land: ObjId) -> Vec<[bool; 5]> {
    let v = g.mana_sources(p).into_iter();
    v.filter(|e| e.0 == land).map(|e| e.1.colors).collect()
}

/// Whether `x` can be declared attacking each of the seats 0-3 now.
fn can_attack(g: &Game, x: ObjId) -> [bool; 4] {
    let l = g.legal_actions();
    [0, 1, 2, 3].map(|q| l.contains(&Action::AttackPlayer(x, q)))
}

/// Declares the attacks and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], f: impl FnMut(&Game) -> Action) {
    to_attackers(g);
    for &(x, q) in who {
        act(g, Action::AttackPlayer(x, q));
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

#[test]
fn every_lane_last4_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_LAST4_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Stormtide Leviathan

#[test]
fn stormtide_leviathan_keeps_the_others_home() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let river = put(&mut g, 0, "River Bear");
    let storm = put(&mut g, 2, "Stormtide Leviathan");
    let mut h = g.clone();
    to_attackers(&mut g);
    let others = [false, true, true, true];
    assert_eq!(can_attack(&g, bears), [false; 4], "neither");
    assert_eq!(can_attack(&g, angel), others, "flying");
    assert_eq!(can_attack(&g, river), others, "islandwalk");
    // Gone, it holds nobody back.
    let murder = hand(&mut h, 0, "Murder");
    cast_with(&mut h, murder, pick(vec![Target::Object(storm)]));
    assert_eq!(h.obj(storm).zone, Zone::Graveyard);
    to_attackers(&mut h);
    assert_eq!(can_attack(&h, bears), others);
}

#[test]
fn stormtide_leviathan_without_abilities_restricts_nothing() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let forest = put(&mut g, 0, "Forest");
    put(&mut g, 2, "Stormtide Leviathan");
    put(&mut g, 1, "Dress Down");
    // The land types are layer 4 (CR 613.6), the attack rule isn't.
    assert!(g.has_subtype(forest, "Island"));
    to_attackers(&mut g);
    assert_eq!(can_attack(&g, bears), [false, true, true, true]);
}

#[test]
fn stormtide_leviathan_makes_the_island_it_walks_on() {
    let mut g = game_with(4, 0);
    g.multi_combat = true;
    let forest = put(&mut g, 2, "Forest");
    let blocker = put(&mut g, 2, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.has_subtype(forest, "Island"));
    let storm = put(&mut g, 0, "Stormtide Leviathan");
    assert!(g.has_subtype(forest, "Island"));
    to_attackers(&mut g);
    assert_eq!(can_attack(&g, storm), [false, true, true, true]);
    assert_eq!(can_attack(&g, bears), [false; 4], "its controller's too");
    attack(&mut g, &[(storm, 2)], first);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => {
                let l = g.legal_actions();
                assert!(!l
                    .iter()
                    .any(|a| matches!(a, Action::Block(x, _) if *x == blocker)));
                Action::FinishBlocks
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g), vec![40, 40, 32, 40]);
}
