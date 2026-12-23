//! Push 4 core, lane TYPES2. Scripts in src/scripts/w4_c_types2.rs, engine in bolt-core/src/game/w4c_types2.rs.
//! Helpers copied from tests/w3_s18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::Outcome;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Ability, Activated, CardDef, Effect, Filter, Trigger, W4cTypes2Effect, When};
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- this lane's helpers

/// Sorted, for comparing.
fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

/// Answers targets with `want`, "you may" with yes, anything else with the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

/// Passes until seat `p` is asked for a target.
fn until_target(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::ChooseTarget(p));
}

/// Destroys `victim` with Murder, wherever it goes.
fn kill(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn disenchant(g: &mut Game, victim: ObjId) {
    let c = hand(g, 0, "Disenchant");
    cast_with(g, c, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn op(e: W4cTypes2Effect) -> Effect {
    Effect::LaneW4cTypes2(e)
}

/// `n` seats (one combat for all when there are more than two) with one card's definition changed:
/// pieces whose own cards still wait for another lane are tried on a stand-in.
fn stand_in(n: usize, name: &str, change: impl Fn(&mut CardDef)) -> Game {
    let mut g = if n > 2 { four(5) } else { game_n(n) };
    let mut defs = (*g.defs).clone();
    change(&mut defs[cid(name)]);
    g.defs = std::sync::Arc::new(defs);
    g
}

/// The number of a token's definition.
fn token_def(name: &str) -> usize {
    let defs = &set("CMD").unwrap().defs;
    defs.iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

fn cast_at(g: &mut Game, name: &str, victim: ObjId) {
    let c = hand(g, 0, name);
    cast_with(g, c, pick(t(victim)));
}

/// Resolves everything unless the game ends first.
fn play_on(g: &mut Game) {
    for _ in 0..200 {
        let quiet = g.items.is_empty() && g.triggered.is_empty();
        if g.is_over() || (quiet && matches!(g.pending, Pending::Priority(_))) {
            return;
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("stuck at {:?}", g.pending);
}

fn divination(g: &mut Game) {
    let c = hand(g, 0, "Divination");
    act(g, Action::Cast(c));
    play_on(g);
}

/// A few priority passes, so the state-based checks happen.
fn check(g: &mut Game) {
    for _ in 0..8 {
        if g.is_over() {
            return;
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => first(g),
        };
        act(g, a);
    }
}

#[test]
fn every_card_of_the_lane_is_supported() {
    for name in bolt_cards::scripts::W4_C_TYPES2_SCRIPTED {
        supported(name);
    }
    supported("Archangel");
}

// ---------------------------------------------------------------- Turn to Frog, Snakeform

#[test]
fn turn_to_frog_leaves_only_a_blue_one_one_frog_until_end_of_turn() {
    let mut g = game_n(4);
    let dragon = put(&mut g, 2, "Steel Hellkite");
    g.objects[dragon.0 as usize].counters = 1;
    cast_at(&mut g, "Turn to Frog", dragon);
    assert!(g.has_subtype(dragon, "Frog"));
    assert!(!g.has_subtype(dragon, "Dragon"));
    let types = g.types_of(dragon);
    assert!(types.creature && types.artifact, "its card types stay");
    assert_eq!(pt(&g, dragon), (2, 2), "the +1/+1 counter still counts");
    assert_eq!(g.colors_of(dragon), [false, true, false, false, false]);
    assert!(!has(&g, dragon, Keywords::FLYING));
    ok(&g);
    turn_of(&mut g, 4, 1);
    assert!(g.has_subtype(dragon, "Dragon") && !g.has_subtype(dragon, "Frog"));
    assert_eq!(pt(&g, dragon), (6, 6));
    assert_eq!(g.colors_of(dragon), [false; 5]);
    assert!(has(&g, dragon, Keywords::FLYING));
}

#[test]
fn snakeform_takes_a_changelings_types_and_draws() {
    let mut g = game2();
    let changeling = put(&mut g, 1, "Changeling Outcast");
    assert!(g.has_subtype(changeling, "Elf"));
    let n = hand_len(&g, 0);
    cast_at(&mut g, "Snakeform", changeling);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert!(g.has_subtype(changeling, "Snake"));
    assert!(!g.has_subtype(changeling, "Elf") && !g.has_subtype(changeling, "Shapeshifter"));
    assert_eq!(g.colors_of(changeling), [false, false, false, false, true]);
    assert_eq!(pt(&g, changeling), (1, 1));
    turn_of(&mut g, 4, 1);
    assert!(g.has_subtype(changeling, "Elf"));
}

#[test]
fn the_newer_of_a_frog_and_an_elk_counts() {
    for frog_first in [true, false] {
        let mut g = game2();
        let oko = put(&mut g, 0, "Oko, Thief of Crowns");
        g.objects[oko.0 as usize].loyalty = 4;
        let angel = put(&mut g, 1, "Serra Angel");
        if frog_first {
            cast_at(&mut g, "Turn to Frog", angel);
        }
        act(&mut g, Action::Loyalty(oko, 1));
        run(&mut g, pick(t(angel)));
        assert!(g.has_subtype(angel, "Elk") && !g.has_subtype(angel, "Frog"));
        assert_eq!(pt(&g, angel), (3, 3));
        if !frog_first {
            cast_at(&mut g, "Turn to Frog", angel);
            assert!(g.has_subtype(angel, "Frog") && !g.has_subtype(angel, "Elk"));
            assert_eq!(pt(&g, angel), (1, 1));
        }
        turn_of(&mut g, 4, 1);
        assert!(g.has_subtype(angel, "Elk"), "Oko's change stays");
        assert_eq!(pt(&g, angel), (3, 3));
    }
}

// ---------------------------------------------------------------- Abyssal Persecutor

#[test]
fn abyssal_persecutor_keeps_each_opponent_in_the_game() {
    let mut g = game_n(4);
    put(&mut g, 0, "Abyssal Persecutor");
    g.players[1].life = -3;
    g.players[2].poison = 10;
    check(&mut g);
    assert!((0..4).all(|p| !g.players[p].lost));
    // Its controller can lose. It leaves with them, and then so do the others.
    g.players[0].life = 0;
    check(&mut g);
    assert_eq!(g.result, Some(Outcome::Winner(3)));
}

#[test]
fn without_its_abilities_abyssal_persecutor_protects_nobody() {
    let mut g = game2();
    let demon = put(&mut g, 0, "Abyssal Persecutor");
    assert!(has(&g, demon, Keywords::FLYING) && has(&g, demon, Keywords::TRAMPLE));
    g.players[1].life = 0;
    let c = hand(&mut g, 0, "Turn to Frog");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(demon)));
    assert!(!g.is_over());
    play_on(&mut g);
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

#[test]
fn an_empty_library_draw_is_forgotten_once_it_was_checked() {
    let mut g = game2();
    let demon = put(&mut g, 0, "Abyssal Persecutor");
    g.players[1].drew_from_empty = true;
    check(&mut g);
    assert!(!g.is_over());
    turn_of(&mut g, 5, 0);
    kill(&mut g, demon);
    assert!(!g.is_over(), "only draws since the last check count (CR 704.5b)");
}

#[test]
fn its_controller_cant_win_but_an_opponent_can() {
    // Seat 0 would win with Laboratory Maniac.
    for (n, demon, over) in [(2, 0, false), (2, 1, true), (4, 0, false), (4, 2, true)] {
        let mut g = game_n(n);
        put(&mut g, 0, "Laboratory Maniac");
        put(&mut g, demon, "Abyssal Persecutor");
        g.players[0].library.clear();
        divination(&mut g);
        assert_eq!(g.is_over(), over, "{n} players, seat {demon}'s Persecutor");
        if over {
            assert_eq!(g.result, Some(Outcome::Winner(0)));
        } else {
            assert!((0..n).all(|p| !g.players[p].lost));
        }
    }
}

#[test]
fn a_player_can_concede_to_abyssal_persecutor() {
    let mut g = game2();
    put(&mut g, 0, "Abyssal Persecutor");
    g.concede(1);
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

#[test]
fn platinum_angel_is_unchanged_beside_it() {
    // Seat 1's Angel still stops seat 0 from winning, and seat 1 from losing.
    let mut g = game2();
    put(&mut g, 0, "Laboratory Maniac");
    put(&mut g, 1, "Platinum Angel");
    put(&mut g, 1, "Abyssal Persecutor");
    g.players[0].library.clear();
    g.players[1].life = 0;
    divination(&mut g);
    assert!(!g.is_over());
    assert!(!g.players[0].lost && !g.players[1].lost);
}

// ---------------------------------------------------------------- Arlinn Kord

#[test]
fn arlinn_pumps_up_to_one_creature() {
    let mut g = game2();
    let arlinn = put(&mut g, 0, "Arlinn Kord");
    g.objects[arlinn.0 as usize].loyalty = 3;
    let bears = fresh(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(arlinn, 0));
    assert!(can(&g, Action::No), "up to one");
    run(&mut g, pick(t(bears)));
    assert_eq!(pt(&g, bears), (4, 4));
    assert!(has(&g, bears, Keywords::VIGILANCE) && has(&g, bears, Keywords::HASTE));
    assert_eq!(g.obj(arlinn).loyalty, 4);
}

/// Seat 0's turn 7 of four seats: Arlinn made a Wolf and transformed on turn 3.
fn embraced() -> (Game, ObjId, ObjId) {
    let mut g = four(5);
    let arlinn = put(&mut g, 0, "Arlinn Kord");
    g.objects[arlinn.0 as usize].loyalty = 3;
    act(&mut g, Action::Loyalty(arlinn, 1));
    settle(&mut g);
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 1);
    assert_eq!(pt(&g, wolves[0]), (2, 2));
    assert_eq!(g.def_of(arlinn).name, "Arlinn, Embraced by the Moon");
    assert_eq!(g.obj(arlinn).loyalty, 3);
    assert!(!can(&g, Action::Loyalty(arlinn, 0)), "once each turn");
    turn_of(&mut g, 7, 0);
    (g, arlinn, wolves[0])
}

#[test]
fn arlinn_embraced_by_the_moon_pumps_or_burns_and_turns_back() {
    let (mut g, arlinn, wolf) = embraced();
    let mut h = g.clone();
    act(&mut h, Action::Loyalty(arlinn, 0));
    settle(&mut h);
    assert_eq!(pt(&h, wolf), (3, 3));
    assert!(has(&h, wolf, Keywords::TRAMPLE));
    act(&mut g, Action::Loyalty(arlinn, 1));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), vec![40, 40, 40, 37]);
    assert_eq!(g.def_of(arlinn).name, "Arlinn Kord");
    assert_eq!(g.obj(arlinn).loyalty, 2);
}

#[test]
fn arlinns_emblem_gives_your_creatures_haste_and_a_bite() {
    let (mut g, arlinn, wolf) = embraced();
    g.objects[arlinn.0 as usize].loyalty = 7;
    act(&mut g, Action::Loyalty(arlinn, 2));
    settle(&mut g);
    let bears = fresh(&mut g, 0, "Grizzly Bears");
    let frog = fresh(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(has(&g, bears, Keywords::HASTE) && !has(&g, theirs, Keywords::HASTE));
    act(&mut g, Action::Activate(bears, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert!(g.obj(bears).tapped);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    // Killed in response, it still deals its last known power.
    act(&mut g, Action::Activate(wolf, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    cast_at(&mut g, "Murder", wolf);
    assert_eq!(life(&g), vec![40, 38, 38, 40]);
    // Without abilities it has neither.
    assert!(can(&g, Action::Activate(frog, 0)));
    cast_at(&mut g, "Turn to Frog", frog);
    assert!(!has(&g, frog, Keywords::HASTE));
    assert!(!can(&g, Action::Activate(frog, 0)));
    ok(&g);
}

/// A soulbond ability whose pair ended while it was on the stack is still the soulbond ability, with
/// Arlinn's emblem in the game too, its controller's or an opponent's.
#[test]
fn arlinns_emblem_leaves_a_soulbond_ability_alone() {
    for owner in [0, 1] {
        let (mut g, arlinn, _) = embraced();
        let kind = bolt_core::effect::EmblemKind::LaneW4cTypes2Arlinn;
        g.w4c_types2.on = true;
        g.emblems.push((owner, kind, arlinn));
        let bears = put(&mut g, 0, "Grizzly Bears");
        let nav = put(&mut g, 0, "Deadeye Navigator");
        let zcc = |g: &Game, x: ObjId| g.obj(x).zcc;
        let (b, n) = (zcc(&g, bears), zcc(&g, nav));
        g.objects[bears.0 as usize].paired_with = Some((nav, n));
        g.objects[nav.0 as usize].paired_with = Some((bears, b));
        // Your own emblem's ability comes first.
        let flicker = if owner == 0 { 1 } else { 0 };
        act(&mut g, Action::Activate(bears, flicker));
        cast_at(&mut g, "Murder", nav);
        assert_eq!(g.obj(nav).zone, Zone::Graveyard);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert!(zcc(&g, bears) > b, "exiled and returned");
        assert_eq!(life(&g), vec![40; 4]);
        ok(&g);
    }
}

// ---------------------------------------------------------------- Brine Elemental

#[test]
fn brine_elemental_turned_up_skips_each_opponents_next_untap_step() {
    let mut g = game_n(4);
    let elves: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Elvish Mystic")).collect();
    for e in &elves {
        g.objects[e.0 as usize].tapped = true;
    }
    let brine = hand(&mut g, 0, "Brine Elemental");
    act(&mut g, Action::CastAlternative(brine));
    settle(&mut g);
    assert!(g.obj(brine).face_down);
    assert_eq!(pt(&g, brine), (2, 2));
    act(&mut g, Action::Activate(brine, 0));
    settle(&mut g);
    assert!(!g.obj(brine).face_down);
    assert_eq!(pt(&g, brine), (5, 4));
    for p in 1..4 {
        turn_of(&mut g, 3 + p as u32, p);
        assert!(g.obj(elves[p]).tapped, "seat {p}'s untap step is skipped");
    }
    turn_of(&mut g, 7, 0);
    assert!(!g.obj(elves[0]).tapped, "yours isn't");
    turn_of(&mut g, 8, 1);
    assert!(!g.obj(elves[1]).tapped, "only the next one");
}

#[test]
fn two_skips_take_two_untap_steps() {
    let twice = |d: &mut CardDef| {
        let skip = op(W4cTypes2Effect::EachOpponentSkipsUntap);
        d.triggers.push(Trigger {
            when: When::Enters,
            ability: Ability::new(vec![], vec![skip, skip]),
        });
    };
    let mut g = stand_in(2, "Grizzly Bears", twice);
    let elf = put(&mut g, 1, "Elvish Mystic");
    g.objects[elf.0 as usize].tapped = true;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    for (turn, tapped) in [(4, true), (6, true), (8, false)] {
        turn_of(&mut g, turn, 1);
        assert_eq!(g.obj(elf).tapped, tapped, "turn {turn}");
    }
}

// ---------------------------------------------------------------- Drana, sweepers, Archangel

#[test]
fn drana_shrinks_a_creature_and_grows() {
    let mut g = game2();
    let drana = put(&mut g, 0, "Drana, Kalastria Bloodchief");
    let angel = put(&mut g, 1, "Serra Angel");
    let x = |x| Action::ActivateX {
        id: drana,
        n: 0,
        victim: None,
        x,
    };
    act(&mut g, x(3));
    run(&mut g, pick(t(angel)));
    assert_eq!(pt(&g, angel), (4, 1));
    assert_eq!(pt(&g, drana), (7, 4));
    act(&mut g, x(2));
    run(&mut g, pick(t(drana)));
    assert_eq!(pt(&g, drana), (9, 2), "she may be the target");
    turn_of(&mut g, 4, 1);
    assert_eq!((pt(&g, drana), pt(&g, angel)), ((4, 4), (4, 4)));
}

#[test]
fn rough_hits_the_ground_and_tumble_the_air_for_every_player() {
    for tumble in [false, true] {
        let mut g = game_n(4);
        let demon = put(&mut g, 0, "Abyssal Persecutor");
        let elf = put(&mut g, 0, "Elvish Mystic");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let birds = put(&mut g, 2, "Birds of Paradise");
        let dragon = put(&mut g, 3, "Steel Hellkite");
        let c = hand(&mut g, 0, "Rough // Tumble");
        act(
            &mut g,
            if tumble {
                Action::CastOmen(c)
            } else {
                Action::Cast(c)
            },
        );
        settle(&mut g);
        let gone = |x: ObjId| g.obj(x).zone == Zone::Graveyard;
        for x in [demon, birds, dragon] {
            assert_eq!(gone(x), tumble, "{}", g.def_of(x).name);
        }
        for x in [elf, bears] {
            assert_eq!(gone(x), !tumble, "{}", g.def_of(x).name);
        }
        assert!(gone(c));
        assert_eq!(life(&g), vec![40; 4]);
    }
}

#[test]
fn infest_shrinks_every_creature_until_end_of_turn() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let angel = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Infest");
    cast_with(&mut g, c, first);
    assert!(bears.iter().all(|&b| g.obj(b).zone == Zone::Graveyard));
    assert_eq!(pt(&g, angel), (2, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, angel), (4, 4));
}

#[test]
fn archangel_flies_with_vigilance() {
    let mut g = game2();
    let angel = hand(&mut g, 0, "Archangel");
    cast_with(&mut g, angel, first);
    assert_eq!(pt(&g, angel), (5, 5));
    assert!(has(&g, angel, Keywords::FLYING) && has(&g, angel, Keywords::VIGILANCE));
    assert!(g.has_subtype(angel, "Angel"));
}

// ---------------------------------------------------------------- Ever After

#[test]
fn ever_after_returns_black_zombies_and_goes_to_the_bottom() {
    let mut g = game2();
    let elf = graveyard(&mut g, 0, "Elvish Mystic");
    let dragon = graveyard(&mut g, 0, "Steel Hellkite");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ever After");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&elf) && offered.contains(&dragon));
    assert!(!offered.contains(&stone) && !offered.contains(&theirs));
    act(&mut g, Action::Target(Target::Object(elf)));
    act(&mut g, Action::Target(Target::Object(dragon)));
    settle(&mut g);
    for x in [elf, dragon] {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        assert!(g.has_subtype(x, "Zombie"));
    }
    assert!(g.has_subtype(elf, "Elf") && g.has_subtype(dragon, "Dragon"));
    assert_eq!(g.colors_of(elf), [false, false, true, false, true]);
    assert_eq!(g.colors_of(dragon), [false, false, true, false, false]);
    assert!(g.types_of(dragon).artifact && has(&g, dragon, Keywords::FLYING));
    assert_eq!(g.obj(c).zone, Zone::Library);
    assert_eq!(g.players[0].library[0], c, "the bottom");
    ok(&g);
    turn_of(&mut g, 5, 0);
    assert!(g.has_subtype(elf, "Zombie"), "for good");
}

#[test]
fn ever_after_may_return_nothing() {
    let mut g = game2();
    let elf = graveyard(&mut g, 0, "Elvish Mystic");
    let c = hand(&mut g, 0, "Ever After");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library[0], c);
}

/// They enter together: Twilight Diviner, moved second, sees the first (CR 603.6a).
#[test]
fn ever_after_returns_both_at_once() {
    let mut g = game_n(4);
    let elf = graveyard(&mut g, 0, "Elvish Mystic");
    let diviner = graveyard(&mut g, 0, "Twilight Diviner");
    let c = hand(&mut g, 0, "Ever After");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(elf)));
    act(&mut g, Action::Target(Target::Object(diviner)));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Pick(elf)) {
            Action::Pick(elf)
        } else {
            first(g)
        }
    });
    let copies = tokens(&g, 0, "Elvish Mystic");
    assert_eq!(copies.len(), 1);
    ok(&g);
}

/// A card that couldn't return isn't a Zombie when something else returns it later.
#[test]
fn ever_after_leaves_no_zombie_behind_in_the_graveyard() {
    let mut g = game_with(4, 10);
    let cage = put(&mut g, 1, "Grafdigger's Cage");
    let elf = graveyard(&mut g, 0, "Elvish Mystic");
    let c = hand(&mut g, 0, "Ever After");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(elf)));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    disenchant(&mut g, cage);
    cast_at(&mut g, "Reanimate", elf);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    assert!(!g.has_subtype(elf, "Zombie") && g.has_subtype(elf, "Elf"));
    assert_eq!(g.colors_of(elf), [false, false, false, false, true]);
}

// ---------------------------------------------------------------- The Eternal Wanderer's pieces

#[test]
fn only_one_creature_can_attack_it_each_combat() {
    let limit = |d: &mut CardDef| d.lp_pb.w4c_types2.one_attacker_each_combat = true;
    for n in [2, 4] {
        let mut g = stand_in(n, "Garruk Wildspeaker", limit);
        let garruk = put(&mut g, 1, "Garruk Wildspeaker");
        let oko = put(&mut g, 1, "Oko, Thief of Crowns");
        for w in [garruk, oko] {
            g.objects[w.0 as usize].loyalty = 20;
        }
        let bears: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        for turn in [3, 3 + n as u32] {
            turn_of(&mut g, turn, 0);
            advance_to_attacks(&mut g);
            act(&mut g, Action::AttackPlaneswalker(bears[0], garruk));
            assert!(!can(&g, Action::AttackPlaneswalker(bears[1], garruk)));
            // Any number can attack another planeswalker or its controller.
            act(&mut g, Action::AttackPlaneswalker(bears[1], oko));
            act(&mut g, Action::AttackPlaneswalker(bears[2], oko));
            let player = if n > 2 {
                Action::AttackPlayer(bears[3], 1)
            } else {
                Action::Attack(bears[3])
            };
            act(&mut g, player);
            act(&mut g, Action::FinishAttacks);
            finish_combat(&mut g);
        }
        assert_eq!(g.obj(garruk).loyalty, 16);
        assert_eq!(g.obj(oko).loyalty, 12);
    }
}

#[test]
fn an_exiled_card_returns_at_its_owners_next_end_step() {
    let exile = |d: &mut CardDef| {
        let gone = op(W4cTypes2Effect::ExileUntilOwnersEndStep(0));
        d.spell = Some(Ability::new(vec![Filter::CREATURE], vec![gone]));
    };
    let mut g = stand_in(4, "Unsummon", exile);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    g.objects[theirs.0 as usize].controller = 1; // seat 1 has taken it
    cast_at(&mut g, "Unsummon", mine);
    cast_at(&mut g, "Unsummon", theirs);
    assert_eq!((g.obj(mine).zone, g.obj(theirs).zone), (Zone::Exile, Zone::Exile));
    end_step(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    turn_of(&mut g, 5, 2);
    assert_eq!(g.obj(theirs).zone, Zone::Exile, "not at seat 1's end step");
    turn_of(&mut g, 6, 3);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).controller, 2, "under its owner's control");
}

// ---------------------------------------------------------------- Saint Traft's and Blink's pieces

#[test]
fn a_token_for_the_first_second_and_third_resolution_each_turn() {
    let names = ["Soldier", "Zombie", "Spirit"];
    let made = op(W4cTypes2Effect::TokenByResolution(names.map(token_def)));
    let mut g = stand_in(4, "Mind Stone", |d| {
        d.activated.push(Activated {
            ability: Ability::new(vec![], vec![made]),
            ..Activated::default()
        });
    });
    let stone = put(&mut g, 0, "Mind Stone");
    let other = put(&mut g, 0, "Mind Stone");
    let n = g.def_of(stone).activated.len() - 1;
    let count = |g: &Game| names.map(|x| tokens(g, 0, x).len());
    for want in [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 1, 1]] {
        act(&mut g, Action::Activate(stone, n));
        settle(&mut g);
        assert_eq!(count(&g), want);
    }
    act(&mut g, Action::Activate(other, n));
    settle(&mut g);
    assert_eq!(count(&g), [2, 1, 1], "another one's ability counts for itself");
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Activate(stone, n));
    settle(&mut g);
    assert_eq!(count(&g), [3, 1, 1], "a new turn");
}

#[test]
fn its_owner_shuffles_it_away_and_investigates() {
    let away = op(W4cTypes2Effect::OwnerShufflesAwayInvestigates {
        slot: 0,
        clue: token_def("Clue"),
    });
    let mut g = stand_in(4, "Unsummon", |d| {
        d.spell = Some(Ability::new(vec![Filter::CREATURE], vec![away]));
    });
    let bears = put(&mut g, 2, "Grizzly Bears");
    g.objects[bears.0 as usize].controller = 1;
    cast_at(&mut g, "Unsummon", bears);
    assert_eq!(g.obj(bears).zone, Zone::Library);
    assert!(g.players[2].library.contains(&bears));
    let clues: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Clue").len()).collect();
    assert_eq!(clues, vec![0, 0, 1, 0], "the owner, not its controller or you");
    ok(&g);
}

#[test]
fn it_isnt_a_creature_until_end_of_turn() {
    let mut g = stand_in(2, "Steel Hellkite", |d| {
        d.triggers.push(Trigger {
            when: When::Enters,
            ability: Ability::new(vec![], vec![op(W4cTypes2Effect::SourceNotCreature)]),
        });
    });
    let dragon = hand(&mut g, 0, "Steel Hellkite");
    cast_with(&mut g, dragon, first);
    let types = g.types_of(dragon);
    assert!(types.artifact && !types.creature);
    turn_of(&mut g, 4, 1);
    assert!(g.types_of(dragon).creature);
    assert_eq!(pt(&g, dragon), (5, 5));
}
