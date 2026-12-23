//! Push 4 core, lane fill10: The Girl in the Fireplace. Script in src/scripts/w4_c_fill10.rs, the
//! engine's piece in bolt-core/src/game/w4c_fill10.rs. Helpers copied from tests/w4_c_fill7.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{LpPbWhy, MAX_SEATS};
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, W4cSuspendAsk, Zone,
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as seat 0's commander.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(if p == 0 { leader } else { names[p % 2] })])
        .collect();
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

/// `game_n` with `name` as seat 0's commander, in the command zone; the game and the commander.
fn game_as(n: usize, name: &str) -> (Game, ObjId) {
    let mut g = game_led_by(n, 5, name);
    g.multi_combat = n > 2;
    let c = g.commanders[0].expect("a commander");
    assert_eq!(g.obj(c).zone, Zone::Command);
    (g, c)
}

fn untap_all(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts `name` from the command zone for its mana value, then again for {2} more (CR 903.8).
/// It's on the battlefield afterwards, able to attack.
fn from_command_zone(n: usize, name: &str, mana_value: usize) -> (Game, ObjId) {
    let (mut g, c) = game_as(n, name);
    for tax in [0, 2] {
        untap_all(&mut g, 0);
        let before = untapped_lands(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
        assert_eq!(before - untapped_lands(&g, 0), mana_value + tax, "{name}");
        if tax == 0 {
            g.move_card(c, Zone::Command);
            assert_eq!(g.obj(c).zone, Zone::Command, "{name}");
        }
    }
    untap_all(&mut g, 0);
    g.objects[c.0 as usize].since_turn = 0;
    (g, c)
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let s = set("CMD").unwrap();
    let def = (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// To the end step of the turn under way, its triggers on the stack or asking for targets.
fn to_end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

#[test]
fn every_lane_w4_c_fill10_card_is_supported() {
    let missing: Vec<&&str> = bolt_cards::scripts::W4_C_FILL10_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

const FIREPLACE: &str = "The Girl in the Fireplace";
const TRAVEL: LpPbWhy = LpPbWhy::W4cSuspend(W4cSuspendAsk::Travel);
const LEAVE: Action = Action::Mode(0);
const ADD: Action = Action::Mode(1);
const REMOVE: Action = Action::Mode(2);

fn time(g: &Game, id: ObjId) -> u8 {
    g.obj(id).time_counters
}

/// The time travel question on now: (the player asked, the object it's about).
fn travels(g: &Game) -> Option<(usize, ObjId)> {
    match &g.decision {
        Some(Decision::LpPbAsk { source, player, why }) if *why == TRAVEL => Some((*player, *source)),
        _ => None,
    }
}

/// The Saga for seat 0 with `lore` chapters behind it, played on to seat 0's next first main phase
/// with the next chapter resolved.
fn saga_at(n: usize, lore: u8) -> (Game, ObjId) {
    let mut g = multi(n);
    let saga = put(&mut g, 0, FIREPLACE);
    g.objects[saga.0 as usize].lore = lore;
    turn_of(&mut g, 3 + n as u32, 0);
    (g, saga)
}

/// Chapter III has resolved, and seat 0 has a permanent with vanishing and five time counters.
fn chapter_three(n: usize) -> (Game, ObjId) {
    let (mut g, saga) = saga_at(n, 2);
    assert_eq!(g.obj(saga).zone, Zone::Graveyard, "sacrificed after III");
    let wurm = put(&mut g, 0, "Waning Wurm");
    g.objects[wurm.0 as usize].time_counters = 5;
    (g, wurm)
}

/// Combat damage: stops with the hits' triggers on the stack, or in the second main phase.
fn damage(g: &mut Game) -> usize {
    advance(g, |g| !g.items.is_empty() || g.step == Step::Main2);
    g.items.len()
}

/// Resolves the top time travel, whose one question is about `x`, with `answer`.
fn travel(g: &mut Game, x: ObjId, answer: Action) {
    let before = g.items.len();
    while travels(g).is_none() {
        assert_eq!(g.items.len(), before, "it resolved without asking");
        act(g, Action::PassPriority);
    }
    assert_eq!(travels(g), Some((0, x)), "seat 0 is asked, about its permanent");
    assert_eq!(g.legal_actions(), vec![LEAVE, ADD, REMOVE]);
    act(g, answer);
    assert_eq!(travels(g), None, "one question");
}

/// The blocks seat 1 may declare on `attacker` now.
fn blockers(g: &Game, attacker: ObjId) -> Vec<ObjId> {
    assert_eq!(g.pending, Pending::DeclareBlockers(1));
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker: x } if x == attacker => Some(blocker),
            _ => None,
        })
        .collect();
    v.sort_unstable_by_key(|x| x.0);
    v
}

fn to_blocks(g: &mut Game, attackers: &[ObjId]) {
    attack(g, attackers, 1, first);
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
}

// ---- I ----

#[test]
fn chapter_one_makes_a_human_noble_that_vanishes() {
    for n in [2, 4] {
        let mut g = multi(n);
        let saga = hand(&mut g, 0, FIREPLACE);
        cast_with(&mut g, saga, first);
        let made = tokens(&g, 0, "Human Noble");
        assert_eq!(made.len(), 1, "{n} seats");
        let noble = made[0];
        assert_eq!((g.power(noble), g.toughness(noble)), (1, 1));
        assert!(g.has_subtype(noble, "Human") && g.has_subtype(noble, "Noble"));
        assert_eq!(time(&g, noble), 3);
        // All damage to it is prevented.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(noble)]));
        assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
        assert_eq!(g.obj(noble).zone, Zone::Battlefield, "{n} seats");
        // A counter less at each of its controller's upkeeps, and only theirs.
        turn_of(&mut g, 4, 1);
        assert_eq!(time(&g, noble), 3);
        for (k, left) in [(1, 2), (2, 1)] {
            turn_of(&mut g, 3 + k * n as u32, 0);
            assert_eq!(time(&g, noble), left, "{n} seats");
        }
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
        turn_of(&mut g, 3 + 3 * n as u32, 0);
        assert!(tokens(&g, 0, "Human Noble").is_empty(), "{n} seats");
    }
}

// ---- II ----

#[test]
fn chapter_two_gives_your_doctors_horsemanship() {
    for n in [2, 4] {
        let (mut g, saga) = saga_at(n, 1);
        assert_eq!(g.obj(saga).zone, Zone::Battlefield);
        let horses = tokens(&g, 0, "Horse");
        assert_eq!(horses.len(), 1, "{n} seats");
        assert_eq!((g.power(horses[0]), g.toughness(horses[0])), (2, 2));
        assert!(g.has_subtype(horses[0], "Horse"));
        g.objects[horses[0].0 as usize].since_turn = 0;
        // A Doctor that came later has it too; the Horse and your other creatures don't.
        let doctor = put(&mut g, 0, "Indelicate Healer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put_n(&mut g, 1, "Grizzly Bears", 2);
        let their_doctor = put(&mut g, 1, "Indelicate Healer");
        let all = vec![theirs[0], theirs[1], their_doctor];
        to_blocks(&mut g, &[horses[0], doctor, bear]);
        assert_eq!(
            blockers(&g, doctor),
            vec![],
            "not even a Doctor of theirs, {n} seats"
        );
        assert_eq!(blockers(&g, horses[0]), all);
        assert_eq!(blockers(&g, bear), all);
        // Unblocked, the Doctor's damage goes through.
        let before = life(&g)[1];
        for (blocker, attacker) in [(theirs[0], horses[0]), (theirs[1], bear)] {
            act(&mut g, Action::Block { blocker, attacker });
        }
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(life(&g)[1], before - 3, "{n} seats");
    }
}

#[test]
fn a_doctor_with_horsemanship_can_block_one() {
    for n in [2, 4] {
        let (mut g, _) = saga_at(n, 1);
        let doctor = put(&mut g, 0, "Indelicate Healer");
        // Seat 1's own Horse gives it to seat 1's Doctor.
        let horse = g.obj(tokens(&g, 0, "Horse")[0]).def;
        g.add_card(1, horse, Zone::Battlefield);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let their_doctor = put(&mut g, 1, "Indelicate Healer");
        to_blocks(&mut g, &[doctor]);
        assert_eq!(blockers(&g, doctor), vec![their_doctor], "{n} seats");
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    }
}

#[test]
fn without_the_horse_its_gone() {
    for n in [2, 4] {
        let (mut g, _) = saga_at(n, 1);
        let doctor = put(&mut g, 0, "Indelicate Healer");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let horse = tokens(&g, 0, "Horse")[0];
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(horse)]));
        assert!(tokens(&g, 0, "Horse").is_empty());
        to_blocks(&mut g, &[doctor]);
        assert_eq!(blockers(&g, doctor), vec![bear], "{n} seats");
    }
}

// ---- III ----

#[test]
fn each_creature_that_hits_a_player_time_travels() {
    for n in [2, 4] {
        // The creatures come after chapter III resolved: "a creature you control" is read as it hits.
        let (mut g, wurm) = chapter_three(n);
        let bears = put_n(&mut g, 0, "Grizzly Bears", 2);
        attack(&mut g, &bears, n - 1, first);
        assert_eq!(damage(&mut g), 2, "once for each, {n} seats");
        assert!(g.items.iter().all(|i| i.controller == 0));
        travel(&mut g, wurm, ADD);
        assert_eq!((g.items.len(), time(&g, wurm)), (1, 6));
        travel(&mut g, wurm, REMOVE);
        assert_eq!((g.items.len(), time(&g, wurm)), (0, 5));
        assert_eq!(damage(&mut g), 0);
    }
}

#[test]
fn double_strike_travels_in_each_damage_step() {
    for n in [2, 4] {
        let (mut g, wurm) = chapter_three(n);
        let recruit = put(&mut g, 0, "Solemn Recruit");
        attack(&mut g, &[recruit], 1, first);
        for left in [4, 3] {
            assert_eq!(damage(&mut g), 1, "{n} seats");
            travel(&mut g, wurm, REMOVE);
            assert_eq!(time(&g, wurm), left);
        }
        assert_eq!(damage(&mut g), 0);
    }
}

#[test]
fn two_sagas_travel_twice() {
    for n in [2, 4] {
        let mut g = multi(n);
        for saga in put_n(&mut g, 0, FIREPLACE, 2) {
            g.objects[saga.0 as usize].lore = 2;
        }
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(named(&g, 0, FIREPLACE).is_empty());
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[bear], 1, first);
        assert_eq!(damage(&mut g), 2, "{n} seats");
    }
}

/// Picks `want` once it's offered, else says yes or takes the first answer.
fn picking(want: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Pick(want)) {
            Action::Pick(want)
        } else {
            yes_or_first(g)
        }
    }
}

#[test]
fn a_copy_of_the_saga_travels_after_it_has_left() {
    // The card in the graveyard is Copy Enchantment again, and has no such trigger.
    supported("Copy Enchantment");
    for n in [2, 4] {
        let mut g = multi(n);
        let saga = put(&mut g, 1, FIREPLACE);
        let copy = hand(&mut g, 0, "Copy Enchantment");
        cast_with(&mut g, copy, picking(saga));
        assert_eq!(g.def_of(copy).name, FIREPLACE);
        let noble = tokens(&g, 0, "Human Noble")[0];
        g.move_card(saga, Zone::Exile);
        g.objects[copy.0 as usize].lore = 2;
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(g.obj(copy).zone, Zone::Graveyard, "sacrificed after III");
        assert_eq!(g.def_of(copy).name, "Copy Enchantment");
        assert_eq!(time(&g, noble), 2);
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[bear], n - 1, first);
        assert_eq!(damage(&mut g), 1, "{n} seats");
        assert_eq!(g.items[0].controller, 0);
        travel(&mut g, noble, ADD);
        assert_eq!(time(&g, noble), 3, "{n} seats");
    }
}

#[test]
fn a_creature_you_gained_after_chapter_three_travels() {
    supported("Zealous Conscripts");
    for n in [2, 4] {
        let (mut g, wurm) = chapter_three(n);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let conscripts = hand(&mut g, 0, "Zealous Conscripts");
        cast_with(&mut g, conscripts, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(bear).controller, 0);
        attack(&mut g, &[bear], 1, first);
        assert_eq!(damage(&mut g), 1, "{n} seats");
        travel(&mut g, wurm, ADD);
        assert_eq!(time(&g, wurm), 6);
    }
}

#[test]
fn another_players_hits_dont_travel() {
    // Chapter III on the last seat's turn, by proliferating: "this turn" is that player's, whose
    // creatures aren't seat 0's.
    supported("Karn's Bastion");
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        turn_of(&mut g, 3 + q as u32, q);
        let saga = put(&mut g, 0, FIREPLACE);
        g.objects[saga.0 as usize].lore = 2;
        let bastion = put(&mut g, 0, "Karn's Bastion");
        let bear = put(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(0));
        act(&mut g, Action::Activate(bastion, 0));
        run(&mut g, picking(saga));
        assert_eq!(g.obj(saga).zone, Zone::Graveyard, "III resolved, {n} seats");
        assert_eq!(g.turn, 3 + q as u32);
        assert!(!g.delayed_this_turn.is_empty());
        let before = life(&g)[0];
        attack(&mut g, &[bear], 0, first);
        assert_eq!(damage(&mut g), 0, "{n} seats");
        assert_eq!(life(&g)[0], before - 2);
    }
}

#[test]
fn only_combat_damage_to_a_player_counts() {
    for n in [2, 4] {
        let (mut g, _) = chapter_three(n);
        // Not a spell's damage.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let before = life(&g)[1];
        act(&mut g, Action::Cast(bolt));
        run(&mut g, |g| {
            assert_eq!(travels(g), None);
            pick(vec![Target::Player(1)])(g)
        });
        assert_eq!(life(&g)[1], before - 3);
        // Not damage to a planeswalker, and not a blocked creature's.
        let bears = put_n(&mut g, 0, "Grizzly Bears", 2);
        let jace = put(&mut g, 1, "Jace Beleren");
        g.objects[jace.0 as usize].loyalty = 3;
        let wall = put(&mut g, 1, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlaneswalker(bears[0], jace));
        act(
            &mut g,
            if n > 2 {
                Action::AttackPlayer(bears[1], 1)
            } else {
                Action::Attack(bears[1])
            },
        );
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        act(
            &mut g,
            Action::Block {
                blocker: wall,
                attacker: bears[1],
            },
        );
        assert_eq!(damage(&mut g), 0, "{n} seats");
        assert_eq!(g.obj(jace).loyalty, 1, "Jace was hit");
        assert_eq!(g.obj(wall).zone, Zone::Graveyard);
        assert_eq!(life(&g)[1], before - 3);
    }
}

#[test]
fn its_over_when_the_turn_is() {
    for n in [2, 4] {
        let (mut g, _) = chapter_three(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        // Seat 1's turn, then seat 0's next one.
        for (turn, seat, x, at) in [(4 + n as u32, 1, theirs, 0), (3 + 2 * n as u32, 0, bear, 1)] {
            turn_of(&mut g, turn, seat);
            let before = life(&g)[at];
            attack(&mut g, &[x], at, first);
            assert_eq!(damage(&mut g), 0, "{n} seats, turn {turn}");
            assert_eq!(life(&g)[at], before - 2);
        }
    }
}

#[test]
fn the_whole_story() {
    // Cast on turn 3; the last chapter's time travel saves the Human Noble or lets her go.
    for n in [2, 4] {
        for answer in [LEAVE, ADD, REMOVE] {
            let mut g = multi(n);
            let saga = hand(&mut g, 0, FIREPLACE);
            cast_with(&mut g, saga, first);
            let noble = tokens(&g, 0, "Human Noble")[0];
            turn_of(&mut g, 3 + n as u32, 0);
            let horse = tokens(&g, 0, "Horse")[0];
            turn_of(&mut g, 3 + 2 * n as u32, 0);
            assert_eq!(g.obj(saga).zone, Zone::Graveyard);
            assert_eq!(time(&g, noble), 1);
            attack(&mut g, &[horse], 1, first);
            assert_eq!(damage(&mut g), 1, "{n} seats");
            travel(&mut g, noble, answer);
            if answer == REMOVE {
                // Vanishing's sacrifice is a trigger of its own.
                assert_eq!(g.obj(noble).zone, Zone::Battlefield);
                assert_eq!(g.items.len(), 1);
                settle(&mut g);
                assert!(tokens(&g, 0, "Human Noble").is_empty(), "{n} seats");
            } else {
                settle(&mut g);
                assert_eq!(time(&g, noble), if answer == ADD { 2 } else { 1 });
                assert_eq!(tokens(&g, 0, "Human Noble"), vec![noble], "{n} seats");
            }
        }
    }
}

#[test]
fn a_game_without_this_card_is_unchanged() {
    for n in [2, 4] {
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "Indelicate Healer");
        let bear = put(&mut g, 1, "Grizzly Bears");
        to_blocks(&mut g, &[doctor]);
        assert_eq!(blockers(&g, doctor), vec![bear], "no horsemanship, {n} seats");
        let before = life(&g)[1];
        assert_eq!(damage(&mut g), 0, "no trigger");
        assert_eq!(life(&g)[1], before - 3);
        assert!(g.delayed_this_turn.is_empty());
    }
}
