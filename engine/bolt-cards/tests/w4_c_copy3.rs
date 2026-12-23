//! Cards push 4, core lane copy3: delayed copies, copied enters triggers, replicate by tapping or for
//! the spell's mana cost, and the Kenriths. Scripts in src/scripts/w4_c_copy3.rs; the engine piece is
//! bolt-core/src/game/w4c_copy3.rs. Helpers copied from tests/w4_c_copy2.rs. At the end: lane copy2's
//! conspire and replicate on free casts, from the command zone and on a paradigm copy.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::mana::ManaCost;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;
use std::sync::Arc;

fn obj(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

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
    game_from(set("CMD").unwrap().defs.clone(), n, k)
}

fn game_from(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    game_led(defs, n, k, "Bello, Bard of the Brambles")
}

/// With `leader` as the commander of seats 0 and 2.
fn game_led(defs: Arc<Vec<CardDef>>, n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_) => f(g),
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

#[test]
fn every_core_lane_copy3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COPY3_SCRIPTED {
        supported(name);
    }
}

// ------------------------------------------------------------------------------------ helpers

fn on(id: ObjId) -> Target {
    Target::Object(id)
}

/// Attacks with `who`: seat 0's, at `q` (2 players: at the opponent).
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in who {
        let a = if g.n_players() > 2 {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Answers `want` targets first, `Yes` to every yes/no, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

fn to_step(g: &mut Game, step: Step) {
    advance(g, |g| g.step == step);
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map(|c| c.attackers.clone()).unwrap_or_default()
}

fn has(g: &Game, id: ObjId, s: &str) -> bool {
    g.def_of(id).subtypes.iter().any(|x| x == s)
}

/// Casts `card` as a clone and copies `of`.
fn clone_of(g: &mut Game, card: ObjId, of: ObjId) {
    act(g, Action::Cast(card));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            l[0]
        }
    });
}

// --------------------------------------------------------------------------- this lane's helpers

/// The number of the activated ability of `id` that `pick` picks.
fn ability(g: &Game, id: ObjId, pick: impl Fn(&bolt_core::Activated) -> bool) -> usize {
    let d = g.def_of(id);
    d.activated
        .iter()
        .position(pick)
        .unwrap_or_else(|| panic!("{}", d.name))
}

/// The number of `id`'s first activated ability with a target.
fn targeted(g: &Game, id: ObjId) -> usize {
    ability(g, id, |a| !a.ability.targets.is_empty())
}

/// Activates `id`'s first ability with a target, at `t`.
fn use_at(g: &mut Game, id: ObjId, t: Target) {
    let n = targeted(g, id);
    act(g, Action::Activate(id, n));
    act(g, Action::Target(t));
}

fn can_use(g: &Game, id: ObjId) -> bool {
    let n = targeted(g, id);
    g.legal_actions().contains(&Action::Activate(id, n))
}

fn counters(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters = n;
}

fn bolt(g: &mut Game, t: Target) -> ObjId {
    let c = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(c));
    act(g, Action::Target(t));
    c
}

const P0: Target = Target::Player(0);
const P1: Target = Target::Player(1);
const P2: Target = Target::Player(2);
const P3: Target = Target::Player(3);

/// Passes until `done`; attacks only if it must.
fn onward(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let easy = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ];
        let a = easy.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]);
        act(g, a);
    }
}

fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Exile);
    g.objects[id.0 as usize].playable = Some((p, u32::MAX));
    id
}

/// Every answer offered for this lane's question is an action clients know.
fn known(g: &Game) {
    assert!(
        matches!(g.decision, Some(Decision::W4cCopy2Ask(_))),
        "{:?}",
        g.decision
    );
    let l = g.legal_actions();
    assert!(!l.is_empty());
    for a in l {
        match a {
            Action::Mode(_) | Action::Pick(_) | Action::Amount(_) | Action::No => {}
            other => panic!("{other:?} isn't an answer to {:?}", g.decision),
        }
    }
}

fn asks(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::W4cCopy2Ask(_)))
}

/// Answers this lane's questions with `lane`, checking the answers offered, and the rest with `rest`.
fn with(
    mut lane: impl FnMut(&Game) -> Action,
    mut rest: impl FnMut(&Game) -> Action,
) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if asks(g) {
            known(g);
            lane(g)
        } else {
            rest(g)
        }
    }
}

fn never(g: &Game) -> Action {
    panic!("asked {:?}", g.decision)
}

/// The cards this lane's question offers.
fn picks(g: &Game) -> Vec<ObjId> {
    let l = g.legal_actions().into_iter();
    l.filter_map(|a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    })
    .collect()
}

fn name(g: &Game, id: ObjId) -> &str {
    g.def_of(id).name.as_str()
}

fn size(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Passes until seat `q` has priority.
fn priority_of(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

/// `Amount(n)` to the replicate question.
fn times(n: u8) -> impl FnMut(&Game) -> Action {
    with(move |_| Action::Amount(n), first)
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && obj(g, x).tapped)
        .count()
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Picks these creatures, in order, for conspire.
fn conspire(with_these: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut left = with_these.into_iter();
    move |g: &Game| match left.next() {
        Some(x) => {
            assert!(picks(g).contains(&x), "{x:?} in {:?}", picks(g));
            Action::Pick(x)
        }
        None => Action::No,
    }
}

/// The CMD pool with one card more, which gives red and green instants and sorceries conspire.
fn with_conspire() -> (Arc<Vec<CardDef>>, usize) {
    let mut defs = set("CMD").unwrap().defs.as_ref().clone();
    let mut raid = CardDef::creature("Test Raidmother", "{4}{R}{G}", 3, 3, Keywords::NONE);
    raid.gr_pc.w4c_copy2.grants_conspire = true;
    defs.push(raid);
    let at = defs.len() - 1;
    (Arc::new(defs), at)
}

/// Casts whatever is offered for free, else answers with `rest`.
fn free(mut rest: impl FnMut(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if !matches!(g.pending, Pending::FreeCast(_)) {
            return rest(g);
        }
        let l = g.legal_actions();
        let cast = l.iter().copied().find(|a| *a != Action::PassPriority);
        cast.unwrap_or(l[0])
    }
}

fn untap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = false;
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Kessig Wolf Run with this X, at `t`.
fn wolf_run(g: &mut Game, id: ObjId, x: u8, t: ObjId) {
    let n = targeted(g, id);
    act(
        g,
        Action::ActivateX {
            id,
            n,
            victim: None,
            x,
        },
    );
    act(g, Action::Target(on(t)));
}

// ------------------------------------------------------------------- "when you next cast or activate"

#[test]
fn magus_lucea_kane_copies_the_next_spell_with_x() {
    let mut g = game_with(4, 10);
    let m = put(&mut g, 0, "Magus Lucea Kane");
    // Offered though the engine pays for spells itself; no other source is.
    let taps = |a: &Action| matches!(a, Action::TapForMana(..));
    let moves: Vec<Action> = g.legal_actions().into_iter().filter(taps).collect();
    assert_eq!(moves, [Action::TapForMana(m, 5)]);
    act(&mut g, Action::TapForMana(m, 5));
    assert_eq!(g.players[0].pool.len(), 2);
    bolt(&mut g, P1);
    run(&mut g, never); // no {X} in its cost
    let c = hand(&mut g, 0, "Devil's Play");
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Target(P1));
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 35, 38, 40]);
    // Only the next one.
    let c = hand(&mut g, 0, "Devil's Play");
    act(&mut g, Action::CastX(c, 1));
    act(&mut g, Action::Target(P3));
    run(&mut g, never);
    assert_eq!(life(&g), [40, 35, 38, 39]);
}

#[test]
fn magus_lucea_kanes_own_mana_can_pay_for_the_spell_it_copies() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Magus Lucea Kane");
    put(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "Devil's Play");
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Target(P1));
    run(&mut g, pick(vec![P1]));
    assert!(obj(&g, m).tapped);
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn magus_lucea_kane_copies_permanent_spells_once_for_each_time_its_tapped() {
    let mut g = game_with(2, 10);
    let m = put(&mut g, 0, "Magus Lucea Kane");
    act(&mut g, Action::TapForMana(m, 5));
    untap(&mut g, m);
    act(&mut g, Action::TapForMana(m, 5));
    let b = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(b, 2));
    settle(&mut g);
    let all = named(&g, 0, "Walking Ballista");
    assert_eq!((all.len(), tokens(&g, 0, "Walking Ballista").len()), (3, 2));
    assert!(all.iter().all(|&x| obj(&g, x).counters == 2));
}

#[test]
fn magus_lucea_kane_copies_an_ability_with_x_this_turn() {
    let mut g = game_with(2, 10);
    let m = put(&mut g, 0, "Magus Lucea Kane");
    let run_ = put(&mut g, 0, "Kessig Wolf Run");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    act(&mut g, Action::TapForMana(m, 5));
    wolf_run(&mut g, run_, 3, a);
    run(&mut g, pick(vec![on(b)]));
    assert_eq!((size(&g, a), size(&g, b)), ((5, 2), (5, 2)));
    untap(&mut g, run_);
    wolf_run(&mut g, run_, 1, a);
    run(&mut g, never);
    assert_eq!((size(&g, a), size(&g, b)), ((6, 2), (5, 2)));
    // Not in a later turn.
    untap(&mut g, m);
    act(&mut g, Action::TapForMana(m, 5));
    turn_of(&mut g, 5, 0);
    wolf_run(&mut g, run_, 1, a);
    run(&mut g, never);
    assert_eq!((size(&g, a), size(&g, b)), ((3, 2), (2, 2)));
}

#[test]
fn magus_lucea_kane_puts_a_counter_on_a_creature_each_combat() {
    let mut g = game_n(2);
    put(&mut g, 0, "Magus Lucea Kane");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    run(&mut g, pick(vec![on(b)]));
    assert_eq!(obj(&g, b).counters, 1);
}

#[test]
fn repeated_reverberation_copies_the_next_spell_twice() {
    let mut g = game_with(4, 15);
    let jace = walker(&mut g, 0, "Jace Beleren", 9);
    let r = hand(&mut g, 0, "Repeated Reverberation");
    cast_with(&mut g, r, never);
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, never);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 34, 40]);
    // That was the next one: the loyalty ability isn't copied.
    let n = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(jace, 1));
    act(&mut g, Action::Target(P0));
    run(&mut g, never);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn repeated_reverberation_copies_a_loyalty_ability_twice() {
    let mut g = game_with(4, 15);
    let jace = walker(&mut g, 0, "Jace Beleren", 9);
    let r = hand(&mut g, 0, "Repeated Reverberation");
    cast_with(&mut g, r, never);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(jace, 1));
    act(&mut g, Action::Target(P0));
    run(&mut g, pick(vec![P0]));
    assert_eq!(g.players[0].hand.len(), n + 3);
    bolt(&mut g, P3);
    run(&mut g, never);
    assert_eq!(life(&g)[3], 37);
}

// ------------------------------------------------------------------------- what a creature triggers

#[test]
fn aboleth_spawn_may_copy_what_an_opponents_creature_triggers() {
    for copy in [true, false] {
        let mut g = game_with(4, 10);
        put(&mut g, 1, "Aboleth Spawn");
        let victim = put(&mut g, 1, "Fire Elemental");
        let mine = put(&mut g, 0, "Fire Elemental");
        let third = put(&mut g, 2, "Fire Elemental");
        let c = hand(&mut g, 0, "Ravenous Chupacabra");
        act(&mut g, Action::Cast(c));
        let mut asked = 0;
        run(&mut g, |g| {
            if g.pending == Pending::Decide(1) {
                asked += 1;
                assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                return if copy { Action::Yes } else { Action::No };
            }
            if g.pending == Pending::ChooseTarget(1) {
                // The copy is seat 1's: their opponents' creatures.
                let t = object_targets(g);
                assert!(t.contains(&mine) && t.contains(&third) && !t.contains(&victim));
                return Action::Target(on(mine));
            }
            assert_eq!(g.pending, Pending::ChooseTarget(0));
            Action::Target(on(victim))
        });
        assert_eq!(asked, 1);
        assert_eq!(obj(&g, victim).zone, Zone::Graveyard);
        let dead = obj(&g, mine).zone == Zone::Graveyard;
        assert_eq!(dead, copy);
        assert_eq!(obj(&g, third).zone, Zone::Battlefield);
    }
}

#[test]
fn aboleth_spawn_copies_an_ability_that_has_already_resolved() {
    // On its controller's turn its trigger goes onto the stack first, so it resolves last.
    let mut g = game_with(4, 10);
    put(&mut g, 0, "Aboleth Spawn");
    let r = put(&mut g, 1, "Phyrexian Rager");
    let c = hand(&mut g, 1, "Cloudshift");
    priority_of(&mut g, 1);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(r)));
    let n = [g.players[0].hand.len(), g.players[1].hand.len()];
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), [39, 39, 40, 40]);
    assert_eq!(
        [g.players[0].hand.len(), g.players[1].hand.len()],
        [n[0] + 1, n[1] + 1]
    );
}

#[test]
fn aboleth_spawn_copies_each_time_the_ability_triggers() {
    let mut g = game_with(2, 10);
    put(&mut g, 0, "Panharmonicon");
    put(&mut g, 1, "Aboleth Spawn");
    let c = hand(&mut g, 0, "Phyrexian Rager");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(life(&g), [38, 38]);
}

#[test]
fn aboleth_spawn_leaves_other_triggers_alone() {
    let mut g = game_with(2, 15);
    put(&mut g, 0, "Aboleth Spawn");
    // Your own creature.
    let c = hand(&mut g, 0, "Phyrexian Rager");
    cast_with(&mut g, c, never);
    assert_eq!(life(&g), [39, 40]);
    // Another creature's ability: Soul Warden sees the Bears.
    turn_of(&mut g, 4, 1);
    put(&mut g, 1, "Soul Warden");
    let c = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, c, never);
    assert_eq!(life(&g), [39, 41]);
    // An ability whose condition isn't met never triggered.
    let s = put(&mut g, 1, "Crackling Spellslinger");
    let c = hand(&mut g, 1, "Cloudshift");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(s)));
    run(&mut g, never);
}

#[test]
fn aboleth_spawn_sees_what_a_creature_that_entered_as_a_copy_triggers() {
    // Cast (Spark Double), and put onto the battlefield (Synth Infiltrator, core lane C's clones).
    for cast in [true, false] {
        let mut g = game_with(4, 10);
        put(&mut g, 2, "Aboleth Spawn");
        let victim = put(&mut g, 2, "Fire Elemental");
        let chupacabra = put(&mut g, 0, "Ravenous Chupacabra");
        let mine = put(&mut g, 0, "Fire Elemental");
        let (clone, spell) = if cast {
            let c = hand(&mut g, 0, "Spark Double");
            (c, c)
        } else {
            let c = graveyard(&mut g, 0, "Synth Infiltrator");
            (c, hand(&mut g, 0, "Zombify"))
        };
        act(&mut g, Action::Cast(spell));
        let mut asked = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if matches!(g.decision, Some(Decision::EnterAsCopy { .. })) {
                return Action::Pick(chupacabra);
            }
            if g.pending == Pending::Decide(2) {
                asked += 1;
                assert_eq!(l, [Action::Yes, Action::No]);
                return Action::Yes;
            }
            if g.pending == Pending::ChooseTarget(2) {
                return Action::Target(on(mine)); // the copy is seat 2's
            }
            assert_eq!(g.pending, Pending::ChooseTarget(0));
            if l.contains(&Action::Target(on(clone))) {
                return Action::Target(on(clone)); // Zombify
            }
            Action::Target(on(victim))
        });
        assert_eq!(asked, 1, "cast: {cast}");
        assert_eq!(name(&g, clone), "Ravenous Chupacabra");
        assert_eq!(obj(&g, victim).zone, Zone::Graveyard);
        assert_eq!(obj(&g, mine).zone, Zone::Graveyard);
    }
}

// ---------------------------------------------------------------------------------------- goaded

#[test]
fn mocking_doppelganger_goads_creatures_with_its_name() {
    let mut g = multi(4);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let other = put(&mut g, 1, "Fire Elemental");
    let third = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mocking Doppelganger");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g| {
        assert!(matches!(g.decision, Some(Decision::EnterAsCopy { .. })));
        let l = g.legal_actions();
        assert!(l.contains(&Action::Pick(other)) && !l.contains(&Action::Pick(mine)));
        Action::Pick(theirs)
    });
    assert_eq!((name(&g, m), size(&g, m)), ("Grizzly Bears", (2, 2)));
    for (x, goaded) in [
        (theirs, true),
        (third, true),
        (mine, true),
        (m, false),
        (other, false),
    ] {
        assert_eq!(g.is_goaded(x), goaded, "{x:?}");
    }
    // Seat 1's must attack, and not seat 0.
    onward(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::FinishAttacks));
    assert!(!l.contains(&Action::AttackPlayer(theirs, 0)));
    assert!(l.contains(&Action::AttackPlayer(theirs, 2)) && l.contains(&Action::AttackPlayer(other, 0)));
    act(&mut g, Action::AttackPlayer(theirs, 2));
    act(&mut g, Action::FinishAttacks);
    // For as long as it's there.
    let b = hand(&mut g, 0, "Lightning Bolt");
    priority_of(&mut g, 0);
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(on(m)));
    advance(&mut g, |g| g.items.is_empty());
    assert_eq!(obj(&g, m).zone, Zone::Graveyard);
    assert!(!g.is_goaded(third) && !g.is_goaded(mine));
}

#[test]
fn a_copy_of_mocking_doppelgangers_copy_goads_too() {
    let mut g = multi(4);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mocking Doppelganger");
    clone_of(&mut g, m, theirs);
    assert!(g.is_goaded(theirs) && !g.is_goaded(m));
    // CR 707.2, 707.9b: what the copy is except for is copied as well.
    let c = hand(&mut g, 0, "Cackling Counterpart");
    cast_with(&mut g, c, pick(vec![on(m)]));
    let t = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(t.len(), 1);
    assert!(g.is_goaded(m) && g.is_goaded(t[0]));
    // Without the first one, the token still goads.
    bolt(&mut g, on(m));
    settle(&mut g);
    assert_eq!(obj(&g, m).zone, Zone::Graveyard);
    assert!(g.is_goaded(theirs) && !g.is_goaded(t[0]));
}

#[test]
fn mocking_doppelganger_may_enter_as_itself() {
    let mut g = game_n(2);
    put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mocking Doppelganger");
    cast_with(&mut g, m, |_| Action::No);
    assert_eq!(obj(&g, m).zone, Zone::Graveyard); // a 0/0
}

// -------------------------------------------------------------------------------------- replicate

#[test]
fn psionic_ritual_replicates_by_tapping_horrors() {
    let mut g = game_with(4, 5);
    let horrors = [
        put(&mut g, 0, "Phyrexian Rager"),
        put(&mut g, 0, "Ravenous Chupacabra"),
        put(&mut g, 0, "Phyrexian Rager"),
    ];
    g.objects[horrors[2].0 as usize].tapped = true;
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Phyrexian Rager");
    let cards = [
        graveyard(&mut g, 0, "Lightning Bolt"),
        graveyard(&mut g, 1, "Lightning Bolt"),
        graveyard(&mut g, 2, "Lightning Bolt"),
    ];
    let r = hand(&mut g, 0, "Psionic Ritual");
    act(&mut g, Action::Cast(r));
    known(&g);
    assert_eq!(picks(&g), [horrors[0], horrors[1]]);
    assert!(g.legal_actions().contains(&Action::No));
    act(&mut g, Action::Pick(horrors[1]));
    known(&g);
    assert_eq!(picks(&g), [horrors[0]]);
    act(&mut g, Action::Pick(horrors[0]));
    act(&mut g, Action::Target(on(cards[0])));
    assert!(obj(&g, horrors[0]).tapped && obj(&g, horrors[1]).tapped);
    // Two copies, each with another card; every copied Bolt at seat 3.
    let mut left = vec![on(cards[1]), on(cards[2])];
    run(
        &mut g,
        free(|g: &Game| {
            let l = g.legal_actions();
            if let Some(n) = left.iter().position(|&t| l.contains(&Action::Target(t))) {
                return Action::Target(left.remove(n));
            }
            assert!(l.contains(&Action::Target(P3)), "{l:?}");
            Action::Target(P3)
        }),
    );
    assert_eq!(life(&g), [40, 40, 40, 31]);
    for x in cards.into_iter().chain([r]) {
        assert_eq!(obj(&g, x).zone, Zone::Exile);
    }
}

#[test]
fn psionic_ritual_without_replicate_or_casting_the_copy() {
    let mut g = game_with(2, 5);
    let h = put(&mut g, 0, "Phyrexian Rager");
    let b = graveyard(&mut g, 1, "Lightning Bolt");
    let r = hand(&mut g, 0, "Psionic Ritual");
    act(&mut g, Action::Cast(r));
    act(&mut g, Action::No);
    act(&mut g, Action::Target(on(b)));
    let mut windows = 0;
    run(&mut g, |g| {
        assert!(matches!(g.pending, Pending::FreeCast(0)));
        windows += 1;
        Action::PassPriority
    });
    assert_eq!(windows, 1);
    assert_eq!((obj(&g, b).zone, obj(&g, r).zone), (Zone::Exile, Zone::Exile));
    assert!(!obj(&g, h).tapped);
    assert_eq!(life(&g), [40, 40]);
}

#[test]
fn djinn_illuminatus_gives_replicate_for_the_mana_cost() {
    let mut g = game_with(4, 5);
    put(&mut g, 0, "Djinn Illuminatus");
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    known(&g);
    assert_eq!(g.legal_actions().len(), 5); // five Mountains: up to four times more
    act(&mut g, Action::Amount(2));
    act(&mut g, Action::Target(P1));
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 34, 40]);
    assert_eq!(tapped_lands(&g, 0), 3);
    // The same X for the replicate cost.
    let c = hand(&mut g, 0, "Devil's Play");
    act(&mut g, Action::CastX(c, 3));
    known(&g);
    assert_eq!(g.legal_actions(), [Action::Amount(0), Action::Amount(1)]);
    act(&mut g, Action::Amount(1));
    act(&mut g, Action::Target(P3));
    run(&mut g, pick(vec![P3]));
    assert_eq!(life(&g)[3], 34);
    assert_eq!(tapped_lands(&g, 0), 11);
    // Not a creature spell, nor another player's spell.
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, never);
    let c = hand(&mut g, 1, "Lightning Bolt");
    priority_of(&mut g, 1);
    act(&mut g, Action::Cast(c));
    assert_eq!(g.pending, Pending::ChooseTarget(1));
}

/// `n` of each of these lands for seat 0, and no others.
fn lands_only(lands: &[(&str, usize)]) -> Game {
    let mut g = game_with(4, 0);
    for &(name, n) in lands {
        for _ in 0..n {
            put(&mut g, 0, name);
        }
    }
    g
}

fn amounts(g: &Game) -> Vec<u8> {
    let l = g.legal_actions().into_iter();
    l.map(|a| match a {
        Action::Amount(n) => n,
        other => panic!("{other:?}"),
    })
    .collect()
}

#[test]
fn a_phyrexian_replicate_cost_is_paid_with_mana_or_life() {
    // Gut Shot costs {R/P} (CR 107.4f). One Mountain is left and 5 life: up to 1 + 2 times.
    let mut g = lands_only(&[("Mountain", 2)]);
    put(&mut g, 0, "Djinn Illuminatus");
    g.players[0].life = 5;
    let c = hand(&mut g, 0, "Gut Shot");
    act(&mut g, Action::Cast(c));
    known(&g);
    assert_eq!(amounts(&g), [0, 1, 2, 3]);
    act(&mut g, Action::Amount(2));
    known(&g);
    assert_eq!(amounts(&g), [1, 2]); // how many of the two with life
    act(&mut g, Action::Amount(2));
    act(&mut g, Action::Target(P2));
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [1, 40, 37, 40]);
    assert_eq!(tapped_lands(&g, 0), 1);
    // Not replicated: nothing more is asked or paid.
    let c = hand(&mut g, 0, "Gut Shot");
    act(&mut g, Action::Cast(c));
    assert_eq!(g.pending, Pending::ChooseTarget(0)); // 1 life and no land left
    act(&mut g, Action::Target(P2));
    run(&mut g, never);
    assert_eq!(life(&g), [1, 40, 36, 40]);
}

#[test]
fn a_phyrexian_spell_and_its_replicate_cost_share_the_life() {
    // Dismember, its own two {B/P} with life, and each time {1} and two {B/P} more.
    let mut g = lands_only(&[("Plains", 3)]);
    put(&mut g, 0, "Djinn Illuminatus");
    let e = [0, 1].map(|_| put(&mut g, 2, "Fire Elemental"));
    g.players[0].life = 9;
    let c = hand(&mut g, 0, "Dismember");
    act(&mut g, Action::CastAlternative(c));
    known(&g);
    assert_eq!(amounts(&g), [0, 1]); // twice would be 12 life
    act(&mut g, Action::Amount(1)); // no black mana: only with life
    act(&mut g, Action::Target(on(e[0])));
    run(&mut g, pick(vec![on(e[1])]));
    assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (1, 2));
    assert!(e.iter().all(|&x| obj(&g, x).zone == Zone::Graveyard));
}

// ---------------------------------------------------------------- copies that exile their spell

/// Answers with `f` and passes until only `n` objects are left on the stack.
fn down_to(g: &mut Game, n: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.items.len() > n || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn a_copy_of_a_spell_with_rebound_leaves_the_original_alone() {
    let mut g = game_with(4, 5);
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Fire Elemental"));
    let strike = hand(&mut g, 0, "Distortion Strike");
    let twin = hand(&mut g, 0, "Twincast");
    act(&mut g, Action::Cast(strike));
    down_to(&mut g, 1, pick(vec![on(a)]));
    act(&mut g, Action::Cast(twin));
    down_to(&mut g, 2, pick(vec![on(strike)]));
    down_to(&mut g, 1, yes_pick(vec![on(b)]));
    // The copy has resolved. It wasn't cast from a hand, and nothing happened to the original.
    assert_eq!((size(&g, a), size(&g, b)), ((2, 2), (6, 4)));
    assert_eq!(obj(&g, strike).zone, Zone::Stack);
    assert!(g.rebound.is_empty());
    settle(&mut g);
    assert_eq!(size(&g, a), (3, 2));
    assert_eq!((obj(&g, strike).zone, g.rebound.len()), (Zone::Exile, 1));
}

// ------------------------------------------------------------------------------------ the Kenriths

#[test]
fn rowan_kenrith_makes_a_players_creatures_attack_next_turn() {
    let mut g = multi(4);
    let rowan = walker(&mut g, 0, "Rowan Kenrith", 4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let c = put(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Loyalty(rowan, 0));
    act(&mut g, Action::Target(P1));
    settle(&mut g);
    assert_eq!(obj(&g, rowan).loyalty, 6);
    onward(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    let late = put(&mut g, 1, "Fire Elemental"); // each creature they control by then
    onward(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    for x in [a, late] {
        assert!(!g.legal_actions().contains(&Action::FinishAttacks));
        act(&mut g, Action::AttackPlayer(x, 3));
    }
    act(&mut g, Action::FinishAttacks);
    // Nobody else's, and not in a later turn.
    onward(&mut g, |g| g.pending == Pending::DeclareAttackers(2));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
    assert!(g.legal_actions().contains(&Action::AttackPlayer(c, 3)));
    onward(&mut g, |g| {
        g.turn > 7 && g.pending == Pending::DeclareAttackers(1)
    });
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn rowan_kenrith_burns_tapped_creatures() {
    let mut g = game_n(4);
    let rowan = walker(&mut g, 0, "Rowan Kenrith", 4);
    let [a, b, c] = [1, 1, 2].map(|q| put(&mut g, q, "Fire Elemental"));
    for x in [a, c] {
        g.objects[x.0 as usize].tapped = true;
    }
    act(&mut g, Action::Loyalty(rowan, 1));
    act(&mut g, Action::Target(P1));
    settle(&mut g);
    assert_eq!([a, b, c].map(|x| obj(&g, x).damage), [3, 0, 0]);
}

#[test]
fn rowan_kenriths_emblem_copies_activated_abilities() {
    let mut g = game_with(4, 5);
    let rowan = walker(&mut g, 0, "Rowan Kenrith", 9);
    act(&mut g, Action::Loyalty(rowan, 2));
    act(&mut g, Action::Target(P1));
    settle(&mut g);
    // Seat 1's, whoever Rowan's controller is. Seat 0's abilities aren't copied.
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let mine = put(&mut g, 0, "Kessig Wolf Run");
    wolf_run(&mut g, mine, 1, a);
    run(&mut g, never);
    assert_eq!((size(&g, a), size(&g, b)), ((3, 2), (2, 2)));
    let theirs = put(&mut g, 1, "Kessig Wolf Run");
    priority_of(&mut g, 1);
    wolf_run(&mut g, theirs, 1, a);
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::ChooseTarget(1));
        Action::Target(on(b))
    });
    assert_eq!((size(&g, a), size(&g, b)), ((4, 2), (3, 2)));
    // A loyalty ability too; not a mana ability, and not a triggered one.
    turn_of(&mut g, 4, 1);
    let jace = walker(&mut g, 1, "Jace Beleren", 5);
    let n = g.players[1].hand.len();
    act(&mut g, Action::Loyalty(jace, 1));
    act(&mut g, Action::Target(P1));
    run(&mut g, pick(vec![P1]));
    assert_eq!(g.players[1].hand.len(), n + 2);
    let r = hand(&mut g, 1, "Phyrexian Rager");
    cast_with(&mut g, r, never);
    assert_eq!(life(&g)[1], 39);
}

#[test]
fn the_kenriths_find_each_other() {
    for (first_, other) in [
        ("Rowan Kenrith", "Will Kenrith"),
        ("Will Kenrith", "Rowan Kenrith"),
    ] {
        let mut g = game_with(4, 5);
        let w = library(&mut g, 2, other);
        let r = hand(&mut g, 0, first_);
        act(&mut g, Action::Cast(r));
        let find = |g: &Game| {
            let l = g.legal_actions();
            if g.pending == Pending::ChooseTarget(0) {
                return Action::Target(P2);
            }
            assert_eq!(g.pending, Pending::Decide(2)); // that player may
            assert!(l.contains(&Action::Pick(w)), "{l:?}");
            Action::Pick(w)
        };
        run(&mut g, find);
        assert_eq!(obj(&g, w).zone, Zone::Hand);
        assert_eq!(obj(&g, r).loyalty, 4);
    }
}

#[test]
fn will_kenrith_shrinks_two_creatures_until_your_next_turn() {
    let mut g = game_n(4);
    let will = walker(&mut g, 0, "Will Kenrith", 4);
    let d = put(&mut g, 1, "Shivan Dragon");
    let e = put(&mut g, 2, "Fire Elemental");
    act(&mut g, Action::Loyalty(will, 0));
    act(&mut g, Action::Target(on(d)));
    act(&mut g, Action::Target(on(e)));
    settle(&mut g);
    for turn in 3..7 {
        advance(&mut g, |g| g.turn == turn);
        assert_eq!((size(&g, d), size(&g, e)), ((0, 3), (0, 3)));
        assert!(!g.keywords(d).has(Keywords::FLYING));
    }
    advance(&mut g, |g| g.turn == 7);
    assert_eq!((size(&g, d), size(&g, e)), ((5, 5), (5, 4)));
    assert!(g.keywords(d).has(Keywords::FLYING));
    // "Up to": none.
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Loyalty(will, 0));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let l = g.legal_actions();
        let done = l.iter().copied().find(|a| !matches!(a, Action::Target(_)));
        act(&mut g, done.expect("a way to stop"));
    }
    settle(&mut g);
    assert_eq!(size(&g, d), (5, 5));
}

#[test]
fn will_kenrith_makes_a_players_spells_cost_less() {
    let mut g = game_n(4);
    let will = walker(&mut g, 0, "Will Kenrith", 4);
    let n = g.players[1].hand.len();
    act(&mut g, Action::Loyalty(will, 1));
    act(&mut g, Action::Target(P1));
    settle(&mut g);
    assert_eq!(g.players[1].hand.len(), n + 2);
    // What seat `q` pays for `name`.
    let paid = |g: &mut Game, q: usize, name: &str| {
        let was = tapped_lands(g, q);
        let c = hand(g, q, name);
        cast_with(g, c, first);
        tapped_lands(g, q) - was
    };
    assert_eq!(paid(&mut g, 0, "Divination"), 3);
    turn_of(&mut g, 4, 1);
    assert_eq!(paid(&mut g, 1, "Divination"), 1);
    assert_eq!(paid(&mut g, 1, "Jace Beleren"), 2);
    assert_eq!(paid(&mut g, 1, "Phyrexian Rager"), 3);
    // Until seat 0's next turn.
    turn_of(&mut g, 7, 0);
    turn_of(&mut g, 8, 1);
    assert_eq!(paid(&mut g, 1, "Divination"), 3);
}

#[test]
fn will_kenriths_emblem_copies_instants_and_sorceries() {
    let mut g = game_with(4, 5);
    let will = walker(&mut g, 0, "Will Kenrith", 9);
    act(&mut g, Action::Loyalty(will, 2));
    act(&mut g, Action::Target(P0));
    settle(&mut g);
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 37, 40]);
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, never);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    let c = hand(&mut g, 1, "Lightning Bolt");
    priority_of(&mut g, 1);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(P3));
    run(&mut g, never);
    assert_eq!(life(&g), [40, 37, 37, 37]);
}

/// Spark Double as a copy of `of`, with exactly the loyalty that ability `n` costs, which it activates.
fn double_spends_its_last_loyalty(g: &mut Game, of: ObjId, n: usize, target: Option<Target>) -> ObjId {
    let d = hand(g, 0, "Spark Double");
    clone_of(g, d, of);
    assert_eq!(name(g, d), name(g, of));
    g.objects[d.0 as usize].loyalty = -g.def_of(d).loyalty_abilities[n].0;
    act(g, Action::Loyalty(d, n));
    if let Some(t) = target {
        act(g, Action::Target(t));
    }
    assert_eq!(obj(g, d).zone, Zone::Graveyard);
    assert_eq!(name(g, d), "Spark Double");
    settle(g);
    d
}

#[test]
fn a_copied_planeswalkers_last_ability_still_resolves() {
    let mut g = game_with(4, 5);
    let jace = walker(&mut g, 0, "Jace Beleren", 3);
    let n = g.players[2].hand.len();
    double_spends_its_last_loyalty(&mut g, jace, 1, Some(P2));
    assert_eq!(g.players[2].hand.len(), n + 1);
    assert_eq!(obj(&g, jace).loyalty, 3);
}

#[test]
fn an_emblem_from_a_copied_planeswalker_has_its_ability() {
    // This lane's emblems.
    let mut g = game_with(4, 10);
    let will = walker(&mut g, 0, "Will Kenrith", 4);
    let d = double_spends_its_last_loyalty(&mut g, will, 2, Some(P0));
    // The emblem itself is the source (CR 113.7), and the entry names the card it copied.
    let (owner, _, source) = g.emblems[0];
    assert!(owner == 0 && source != d && source != will);
    assert_eq!(obj(&g, source).def, cid("Will Kenrith"));
    bolt(&mut g, P1);
    assert!(g.items.iter().any(|i| i.source == source));
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 37, 40]);
    // Rowan's, for another player.
    let mut g = game_with(4, 10);
    let rowan = walker(&mut g, 0, "Rowan Kenrith", 4);
    double_spends_its_last_loyalty(&mut g, rowan, 2, Some(P2));
    let (a, b) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears"));
    let w = put(&mut g, 2, "Kessig Wolf Run");
    priority_of(&mut g, 2);
    wolf_run(&mut g, w, 1, a);
    run(&mut g, pick(vec![on(b)]));
    assert_eq!((size(&g, a), size(&g, b)), ((3, 2), (3, 2)));
}

#[test]
fn an_older_emblem_from_a_copied_planeswalker_has_its_ability() {
    // "Whenever you gain life, target opponent loses that much life."
    let mut g = game_with(4, 5);
    let fel = walker(&mut g, 0, "Professor Dellian Fel", 5);
    double_spends_its_last_loyalty(&mut g, fel, 3, None);
    act(&mut g, Action::Loyalty(fel, 0));
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [43, 40, 37, 40]);
}

#[test]
fn rals_storm_emblem_from_a_copied_planeswalker_has_its_ability() {
    let mut g = game_with(4, 5);
    let ral = walker(&mut g, 0, "Ral, Crackling Wit", 5);
    let d = double_spends_its_last_loyalty(&mut g, ral, 2, None);
    let (owner, source) = g.lppa.storm_emblems[0];
    assert!(owner == 0 && source != d && source != ral);
    // One spell was cast before it this turn: Spark Double.
    assert_eq!(g.spells_cast[0], 1);
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 37, 40]);
}

/// Every nonland permanent of seat 0 becomes a Grizzly Bears of seat 1.
fn mirrorform(g: &mut Game) {
    let bear = put(g, 1, "Grizzly Bears");
    let c = hand(g, 0, "Mirrorform");
    act(g, Action::Cast(c));
    act(g, Action::Target(on(bear)));
}

#[test]
fn a_planeswalkers_ability_resolves_after_it_became_something_else() {
    // In response: the ability, and what the emblem gets, are as they were activated (CR 113.7a).
    let mut g = game_with(4, 5);
    let will = walker(&mut g, 0, "Will Kenrith", 10);
    act(&mut g, Action::Loyalty(will, 2));
    act(&mut g, Action::Target(P0));
    mirrorform(&mut g);
    run(&mut g, first);
    assert_eq!(name(&g, will), "Grizzly Bears");
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 37, 40]);
}

#[test]
fn an_emblem_keeps_its_ability_when_its_planeswalker_becomes_something_else() {
    let mut g = game_with(4, 5);
    let ral = walker(&mut g, 0, "Ral, Crackling Wit", 12);
    act(&mut g, Action::Loyalty(ral, 2));
    run(&mut g, first);
    mirrorform(&mut g);
    run(&mut g, first);
    assert_eq!(name(&g, ral), "Grizzly Bears");
    assert_eq!(g.spells_cast[0], 1);
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 37, 40]);
}

#[test]
fn one_object_that_copied_two_planeswalkers_has_both_emblems() {
    // The same kind of emblem from one Spark Double: each has its own ability.
    let mut g = game_with(4, 10);
    let will = walker(&mut g, 0, "Will Kenrith", 4);
    let d = double_spends_its_last_loyalty(&mut g, will, 2, Some(P0));
    let ral = walker(&mut g, 0, "Ral, Crackling Wit", 5);
    g.move_card(d, Zone::Hand);
    clone_of(&mut g, d, ral);
    g.objects[d.0 as usize].loyalty = 10;
    act(&mut g, Action::Loyalty(d, 2));
    settle(&mut g);
    // Will's copy and one storm copy for each of the two Spark Doubles cast before it.
    assert_eq!(g.spells_cast[0], 2);
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 31, 40]);
}

// --------------------------------------------- lane copy2's conspire and replicate, other casts

#[test]
fn conspire_on_a_free_cast() {
    let (defs, raid) = with_conspire();
    let mut g = game_from(defs, 4, 5);
    put_def(&mut g, 0, raid);
    let (a, b) = (put(&mut g, 0, "Fire Elemental"), put(&mut g, 0, "Fire Elemental"));
    let bolts = [
        graveyard(&mut g, 1, "Lightning Bolt"),
        graveyard(&mut g, 1, "Lightning Bolt"),
    ];
    for (n, card) in bolts.into_iter().enumerate() {
        // The Ritual is blue: only the copied Bolt has conspire.
        let r = hand(&mut g, 0, "Psionic Ritual");
        for x in g
            .permanents(0)
            .filter(|&x| g.types_of(x).land)
            .collect::<Vec<_>>()
        {
            untap(&mut g, x);
        }
        act(&mut g, Action::Cast(r));
        assert!(!asks(&g));
        act(&mut g, Action::Target(on(card)));
        let creatures = if n == 0 { vec![a, b] } else { Vec::new() };
        let mut at = vec![P1, P2].into_iter();
        let targets = |_: &Game| Action::Target(at.next().expect("a target too many"));
        run(&mut g, free(with(conspire(creatures), targets)));
        // The second time nothing is paid.
        assert_eq!((obj(&g, a).tapped, obj(&g, b).tapped), (n == 0, n == 0));
        let want = if n == 0 {
            [40, 37, 37, 40]
        } else {
            [40, 34, 37, 40]
        };
        assert_eq!(life(&g), want);
        untap(&mut g, a);
        untap(&mut g, b);
    }
}

#[test]
fn replicate_on_a_free_cast() {
    let mut g = game_with(4, 5);
    put(&mut g, 0, "Djinn Illuminatus");
    let b = graveyard(&mut g, 1, "Lightning Bolt");
    let r = hand(&mut g, 0, "Psionic Ritual");
    act(&mut g, Action::Cast(r));
    known(&g); // the Ritual has it too
    act(&mut g, Action::Amount(0));
    act(&mut g, Action::Target(on(b)));
    let was = tapped_lands(&g, 0);
    // The Bolt is free, its replicate isn't.
    run(&mut g, free(with(|_| Action::Amount(2), pick(vec![P2]))));
    assert_eq!(life(&g), [40, 40, 31, 40]);
    assert_eq!(tapped_lands(&g, 0), was + 2);
}

#[test]
fn replicate_from_the_command_zone() {
    let defs = set("CMD").unwrap().defs.clone();
    let mut g = game_led(defs, 4, 10, "Sol Ring");
    put(&mut g, 0, "Hugh, First of Many");
    let c = g
        .objects
        .iter()
        .position(|o| o.zone == Zone::Command && o.owner == 0);
    let c = ObjId(c.expect("a commander") as u32);
    cast_with(&mut g, c, times(2));
    assert_eq!(obj(&g, c).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Sol Ring").len(), 2);
    assert_eq!(tapped_lands(&g, 0), 7);
}

#[test]
fn conspire_and_replicate_on_a_paradigm_copy() {
    let (defs, raid) = with_conspire();
    let mut g = game_from(defs, 2, 10);
    let raid = put_def(&mut g, 0, raid);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Germination Practicum");
    cast_with(&mut g, c, with(|_| Action::No, first));
    assert_eq!((obj(&g, c).zone, obj(&g, bear).counters), (Zone::Exile, 2));
    put(&mut g, 0, "Djinn Illuminatus");
    let offered = |g: &Game| matches!(g.decision, Some(Decision::ParadigmCast { .. }));
    advance(&mut g, |g| g.turn == 5 && offered(g));
    act(&mut g, Action::Yes);
    let mut questions = 0;
    let answers = |g: &Game| {
        questions += 1;
        match g.decision.as_ref() {
            Some(Decision::W4cCopy2Ask(why)) => match why.as_ref() {
                bolt_core::game::w4c_copy2::W4cCopy2Why::Conspire { first: None, .. } => Action::Pick(raid),
                bolt_core::game::w4c_copy2::W4cCopy2Why::Conspire { .. } => Action::Pick(bear),
                _ => Action::Amount(1),
            },
            other => panic!("{other:?}"),
        }
    };
    run(&mut g, with(answers, first));
    assert_eq!(questions, 3);
    // The copy cast, one for conspire and one for replicate.
    assert_eq!(obj(&g, bear).counters, 8);
    assert!(obj(&g, raid).tapped && obj(&g, bear).tapped);
    assert_eq!(tapped_lands(&g, 0), 5); // the replicate cost, {3}{G}{G}
    assert_eq!((g.step, g.pending), (Step::Main1, Pending::Priority(0)));
}

// ------------------------------------------------------------------------- nothing else changes

/// A game past every hook with existing cards, and what came of it. With `extra` one of this lane's
/// cards is in seat 1's library.
fn a_game(extra: bool) -> (bool, Vec<String>) {
    let mut g = multi(4);
    if extra {
        library(&mut g, 1, "Aboleth Spawn");
    }
    let mut log = Vec::new();
    let mut note = |g: &Game| {
        let all: Vec<(i32, i32, i32, bool)> = (0..4)
            .flat_map(|q| g.permanents(q).collect::<Vec<_>>())
            .map(|x| (g.power(x), g.toughness(x), obj(g, x).counters, obj(g, x).tapped))
            .collect();
        log.push(format!("{:?} {all:?} {}", life(g), g.players[0].hand.len()));
    };
    let ring = put(&mut g, 0, "Sol Ring");
    let jace = walker(&mut g, 0, "Jace Beleren", 4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Loyalty(jace, 1));
    act(&mut g, Action::Target(P0));
    settle(&mut g);
    note(&g);
    // Mana from an artifact, a spell and an ability with {X}, a trigger from entering.
    let c = hand(&mut g, 0, "Devil's Play");
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Target(P1));
    settle(&mut g);
    assert!(obj(&g, ring).zone == Zone::Battlefield);
    note(&g);
    let w = put(&mut g, 0, "Kessig Wolf Run");
    wolf_run(&mut g, w, 1, bear);
    settle(&mut g);
    note(&g);
    let c = hand(&mut g, 0, "Phyrexian Rager");
    cast_with(&mut g, c, first);
    note(&g);
    // Turns and attacks.
    onward(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    onward(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
    note(&g);
    (g.w4copy3.on, log)
}

#[test]
fn existing_cards_play_the_same_at_every_hook() {
    let (without, with) = (a_game(false), a_game(true));
    assert!(!without.0 && with.0);
    assert_eq!(without.1, with.1);
    assert!(without.1[1].starts_with("[40, 38, 40, 40]"), "{}", without.1[1]);
    assert!(without.1[4].starts_with("[39, 38, 38, 40]"), "{}", without.1[4]);
}
