//! Core lane ready2: nine Commander precon cards (scripts/w4_c_ready2.rs; bolt-core game/w4c_ready2.rs).
//! Helpers from tests/w4_c_defender.rs.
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Cards in the graveyards of seats 1, 2 and 3.
fn yards(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].graveyard.len()).collect()
}

/// Cards in the hands of seats 1, 2 and 3.
fn hands(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].hand.len()).collect()
}

/// Seat 0 attacks: each creature the player given. The attack triggers are on the stack after.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes (no blocks) until something is on the stack: a combat damage trigger, say.
fn until_stack(g: &mut Game) {
    advance(g, |g| {
        !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Seat 0 casts the instant `name` at `to` and only it resolves: what was on the stack stays.
fn respond(g: &mut Game, name: &str, to: ObjId) {
    assert_eq!(g.pending, Pending::Priority(0));
    let below = g.items.len();
    assert!(below > 0, "nothing to respond to");
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(at(to)));
    while g.items.len() > below {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "{name} resolved alone");
}

/// To seat 0's second main phase without blocks, the first legal answer to anything asked.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn to_attacks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.active == p && matches!(g.pending, Pending::DeclareAttackers(_))
    });
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// A nonland card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `run`, choosing player `q` wherever one can be chosen.
fn choosing(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = Action::ChoosePlayer(q);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

fn block(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    act(g, Action::Block { blocker, attacker });
}

fn to_blocks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(g, Action::PassPriority);
    }
}

/// Seat `q` casts the instant `name` as soon as it has priority, and everything resolves.
fn cast_by(g: &mut Game, q: usize, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let card = hand(g, q, name);
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    cast_with(g, card, f);
    card
}

/// `run`, taking this mode wherever one is chosen.
fn mode(m: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if g.decision == Some(Decision::ChooseMode) {
            Action::Mode(m)
        } else {
            first(g)
        }
    }
}

/// Passes until a choice of cards is asked, and returns them.
fn cards_offered(g: &mut Game) -> Vec<ObjId> {
    let picks = |g: &Game| -> Vec<ObjId> {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Pick(x) => Some(x),
                _ => None,
            })
            .collect()
    };
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_)) || picks(g).is_empty() {
        guard += 1;
        assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    assert!(legal(g, Action::No), "you may");
    picks(g)
}

#[test]
fn every_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_READY2_SCRIPTED {
        supported(name);
    }
}

// ---- Launch Mishap ----

#[test]
fn launch_mishap_counters_a_creature_or_planeswalker_spell() {
    for name in ["Grizzly Bears", "Jace Beleren"] {
        let mut g = multi(4);
        let spell = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(spell));
        cast_by(&mut g, 2, "Launch Mishap", pick(vec![at(spell)]));
        assert_eq!(zone(&g, spell), Zone::Graveyard, "{name}");
        let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Thopter").len()).collect();
        assert_eq!(made, [0, 0, 1, 0]);
        let thopter = tokens(&g, 2, "Thopter")[0];
        assert_eq!((g.power(thopter), g.toughness(thopter)), (1, 1));
        assert!(g.types_of(thopter).artifact && g.keywords(thopter).has(Keywords::FLYING));
    }
}

#[test]
fn launch_mishap_cannot_target_other_spells() {
    let mut g = multi(4);
    let mishap = hand(&mut g, 2, "Launch Mishap");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!legal(&g, Action::Cast(mishap)));
}

// ---- Pia Nalaar, Chief Mechanic ----

#[test]
fn pia_gets_energy_once_for_each_player_hit() {
    let mut g = multi(4);
    put(&mut g, 0, "Pia Nalaar, Chief Mechanic");
    let m: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Memnite")).collect();
    let bears = put(&mut g, 0, "Grizzly Bears");
    // Seat 1 is hit by two, seat 2 by one, seat 3 by no artifact.
    attack(&mut g, &[(m[0], 1), (m[1], 1), (m[2], 2), (bears, 3)]);
    to_main2(&mut g);
    assert_eq!(life(&g), [40, 38, 39, 38]);
    assert_eq!(g.players[0].energy, 4);
    assert!((1..4).all(|q| g.players[q].energy == 0));
}

#[test]
fn pia_builds_a_vehicle_as_big_as_the_energy_paid() {
    let mut g = multi(4);
    let pia = put(&mut g, 0, "Pia Nalaar, Chief Mechanic");
    g.players[0].energy = 4;
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!((g.step, g.active), (Step::End, 0));
    assert_eq!(g.legal_actions().len(), 5, "1 to 4, or none");
    let mut declined = g.clone();
    act(&mut g, Action::Mode(3));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    let jets = tokens(&g, 0, "Nalaar Aetherjet");
    assert_eq!(jets.len(), 1);
    let jet = jets[0];
    assert!(g.types_of(jet).artifact && !g.types_of(jet).creature);
    act(&mut g, Action::ActivateWith(jet, 0, pia));
    settle(&mut g);
    assert!(g.types_of(jet).creature && g.obj(pia).tapped);
    assert_eq!((g.power(jet), g.toughness(jet)), (3, 3));
    assert!(g.keywords(jet).has(Keywords::FLYING));
    act(&mut declined, Action::No);
    settle(&mut declined);
    assert!(tokens(&declined, 0, "Nalaar Aetherjet").is_empty());
    assert_eq!(declined.players[0].energy, 4);
}

#[test]
fn pia_without_energy_or_on_another_turn_asks_nothing() {
    let mut g = multi(4);
    put(&mut g, 0, "Pia Nalaar, Chief Mechanic");
    turn_of(&mut g, 4, 1);
    g.players[0].energy = 4;
    turn_of(&mut g, 5, 2);
    assert_eq!(g.players[0].energy, 4);
    assert!(tokens(&g, 0, "Nalaar Aetherjet").is_empty());
}

// ---- Seraph of the Sword ----

#[test]
fn seraph_of_the_sword_takes_no_combat_damage() {
    let mut g = multi(4);
    let seraph = put(&mut g, 2, "Seraph of the Sword");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 2)]);
    to_blocks(&mut g);
    block(&mut g, seraph, bears);
    act(&mut g, Action::FinishBlocks);
    to_main2(&mut g);
    assert_eq!(g.obj(seraph).damage, 0);
    assert_eq!(zone(&g, bears), Zone::Graveyard, "it still deals its own");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![at(seraph)]));
    assert_eq!(g.obj(seraph).damage, 2, "not combat damage");
}

// ---- Dread Tiller ----

#[test]
fn dread_tiller_puts_a_land_from_hand_or_graveyard_when_a_shrunken_creature_dies() {
    let mut g = multi(4);
    let memnite = put(&mut g, 2, "Memnite");
    let held = hand(&mut g, 0, "Forest");
    let buried = graveyard(&mut g, 0, "Swamp");
    hand(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 2, "Island");
    let tiller = hand(&mut g, 0, "Dread Tiller");
    act(&mut g, Action::Cast(tiller));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Target(at(memnite)));
    let offered = cards_offered(&mut g);
    assert_eq!(zone(&g, memnite), Zone::Graveyard);
    assert!(offered.contains(&held) && offered.contains(&buried));
    let yours = |x: &ObjId| g.def_of(*x).types.land && g.obj(*x).owner == 0;
    assert!(offered.iter().all(yours), "your land cards only");
    let mut declined = g.clone();
    act(&mut g, Action::Pick(buried));
    settle(&mut g);
    assert_eq!(
        (zone(&g, buried), zone(&g, held)),
        (Zone::Battlefield, Zone::Hand)
    );
    assert!(g.obj(buried).tapped && g.obj(buried).controller == 0);
    act(&mut declined, Action::No);
    settle(&mut declined);
    assert_eq!(zone(&declined, buried), Zone::Graveyard);
}

#[test]
fn dread_tiller_sees_its_own_death_only_with_a_counter() {
    for with_counter in [true, false] {
        let mut g = multi(4);
        let old = put(&mut g, 0, "Dread Tiller");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let land = graveyard(&mut g, 0, "Swamp");
        let to = if with_counter { old } else { bears };
        let new = hand(&mut g, 3, "Dread Tiller");
        turn_of(&mut g, 6, 3);
        cast_with(&mut g, new, pick(vec![at(to)]));
        let murder = hand(&mut g, 3, "Murder");
        // Seat 3's own Tiller sees it too: it may put any land.
        cast_with(&mut g, murder, |g| {
            let l = g.legal_actions();
            [Action::Target(at(old)), Action::Pick(land)]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(zone(&g, old), Zone::Graveyard);
        assert_eq!(zone(&g, land) == Zone::Battlefield, with_counter);
    }
}

// ---- Ant-Man, Elusive Avenger ----

#[test]
fn ant_man_slips_past_bigger_creatures_and_brings_treasure() {
    let mut g = multi(4);
    let ant = put(&mut g, 0, "Ant-Man, Elusive Avenger");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let memnite = put(&mut g, 2, "Memnite");
    attack(&mut g, &[(ant, 2)]);
    to_blocks(&mut g);
    let blocks = |b: ObjId| Action::Block {
        blocker: b,
        attacker: ant,
    };
    assert!(!legal(&g, blocks(bears)), "power 2 against 1");
    assert!(legal(&g, blocks(memnite)));
    // Three damage: three Treasures.
    g.objects[ant.0 as usize].counters = 2;
    assert!(legal(&g, blocks(bears)), "power 2 against 3");
    act(&mut g, Action::FinishBlocks);
    to_main2(&mut g);
    assert_eq!(life(&g), [40, 40, 37, 40]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
}

// ---- Avengers Quinjet ----

const HERO: &str = "Iron Man, Armored Avenger";

#[test]
fn avengers_quinjet_enters_with_a_hero_from_hand() {
    let mut g = multi(4);
    let hero = hand(&mut g, 0, HERO);
    hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 1, HERO);
    let buried = graveyard(&mut g, 0, HERO);
    let jet = hand(&mut g, 0, "Avengers Quinjet");
    act(&mut g, Action::Cast(jet));
    while g.decision != Some(Decision::ChooseMode) {
        act(&mut g, Action::PassPriority);
    }
    assert!(legal(&g, Action::Mode(0)) && legal(&g, Action::Mode(1)));
    act(&mut g, Action::Mode(0));
    assert_eq!(cards_offered(&mut g), [hero]);
    act(&mut g, Action::Pick(hero));
    settle(&mut g);
    assert_eq!(zone(&g, hero), Zone::Battlefield);
    assert_eq!(zone(&g, buried), Zone::Graveyard);
}

#[test]
fn avengers_quinjet_attacks_for_a_hero_in_the_graveyard() {
    let mut g = multi(4);
    let jet = put(&mut g, 0, "Avengers Quinjet");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let crewed = |g: &Game, x| legal(g, Action::ActivateWith(jet, 0, x));
    assert!(!crewed(&g, bears), "crew 3");
    let engine = put(&mut g, 0, "Wurmcoil Engine");
    act(&mut g, Action::ActivateWith(jet, 0, engine));
    settle(&mut g);
    let hero = graveyard(&mut g, 0, HERO);
    let bear_card = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 3, HERO);
    attack(&mut g, &[(jet, 3)]);
    assert_eq!(g.decision, Some(Decision::ChooseMode));
    act(&mut g, Action::Mode(1));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), [hero]);
    }
    settle(&mut g);
    assert_eq!(zone(&g, hero), Zone::Hand);
    assert!([bear_card, theirs]
        .iter()
        .all(|&x| zone(&g, x) == Zone::Graveyard));
}

// ---- Vision, Synthezoid Avenger ----

#[test]
fn vision_triggers_for_any_player_not_on_their_own_turn() {
    let mut g = multi(4);
    let vision = put(&mut g, 0, "Vision, Synthezoid Avenger");
    let grown = |g: &Game| g.obj(vision).counters;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, mode(0));
    assert_eq!(grown(&g), 0, "seat 0's own turn");
    for q in 1..4 {
        cast_by(&mut g, q, "Opt", mode(0));
        assert_eq!(grown(&g), q as i32, "seat {q}");
    }
    turn_of(&mut g, 4, 1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, bears, mode(0));
    assert_eq!(grown(&g), 3, "seat 1's own turn");
    cast_by(&mut g, 0, "Opt", mode(0));
    assert_eq!(grown(&g), 4, "its controller, on seat 1's");
}

#[test]
fn vision_phases_out_before_the_spell_resolves() {
    for n in [2, 4] {
        let mut g = multi(n);
        let vision = put(&mut g, 0, "Vision, Synthezoid Avenger");
        let axe = put(&mut g, 0, "Bonesplitter");
        let zcc = g.obj(vision).zcc;
        g.objects[axe.0 as usize].attached_to = Some((vision, zcc));
        cast_by(&mut g, n - 1, "Murder", |g| {
            if g.decision == Some(Decision::ChooseMode) {
                Action::Mode(1)
            } else {
                pick(vec![at(vision)])(g)
            }
        });
        assert!(g.phased_out_now(vision) && g.phased_out_now(axe), "{n} seats");
        turn_of(&mut g, 2 + n as u32, n - 1);
        assert!(g.phased_out_now(vision));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.phased_out_now(vision) && !g.phased_out_now(axe));
        assert_eq!(zone(&g, vision), Zone::Battlefield);
        assert_eq!(g.obj(axe).attached_to, Some((vision, zcc)));
    }
}

// ---- Batroc the Leaper ----

#[test]
fn batroc_kicked_twice_hits_two_targets_for_four() {
    let mut g = multi(4);
    let wurm = put(&mut g, 1, "Wurmcoil Engine");
    let batroc = hand(&mut g, 0, "Batroc the Leaper");
    act(&mut g, Action::CastX(batroc, 2));
    run(&mut g, |g| {
        if !matches!(g.pending, Pending::ChooseTarget(_)) {
            return first(g);
        }
        assert_eq!(g.obj(batroc).counters, 2, "he entered with them");
        pick(vec![at(wurm), Target::Player(3)])(g)
    });
    assert_eq!((g.power(batroc), g.toughness(batroc)), (4, 4));
    assert_eq!(g.obj(wurm).damage, 4);
    assert_eq!(life(&g), [40, 40, 40, 36]);
}

#[test]
fn batroc_may_choose_fewer_targets_and_none_unkicked() {
    let mut g = multi(4);
    let batroc = hand(&mut g, 0, "Batroc the Leaper");
    let mut unkicked = g.clone();
    act(&mut g, Action::CastX(batroc, 2));
    let mut done = false;
    run(&mut g, |g| {
        if !matches!(g.pending, Pending::ChooseTarget(_)) {
            return first(g);
        }
        let a = if done {
            Action::No
        } else {
            Action::Target(Target::Player(1))
        };
        done = true;
        a
    });
    assert_eq!(life(&g), [40, 36, 40, 40]);
    let g = &mut unkicked;
    let cast = if legal(g, Action::Cast(batroc)) {
        Action::Cast(batroc)
    } else {
        Action::CastX(batroc, 0)
    };
    act(g, cast);
    run(g, no_or_first);
    assert_eq!((g.power(batroc), g.obj(batroc).counters), (2, 0));
    assert_eq!(life(g), [40; 4]);
}

// ---- Everett K. Ross, Hapless Attaché ----

const ROSS: &str = "Everett K. Ross, Hapless Attaché";

#[test]
fn ross_strengthens_the_commander_creatures_you_control() {
    let mut g = multi(4);
    let commander = put(&mut g, 0, "Tuktuk the Explorer");
    let theirs = put(&mut g, 1, "Tuktuk the Explorer");
    g.commanders[0] = Some(commander);
    g.commanders[1] = Some(theirs);
    let ross = put(&mut g, 0, ROSS);
    let pt = |g: &Game, x| (g.power(x), g.toughness(x));
    let lifelink = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::LIFELINK);
    assert_eq!(
        [commander, theirs, ross].map(|x| pt(&g, x)),
        [(2, 2), (1, 1), (1, 3)]
    );
    assert_eq!(
        [commander, theirs, ross].map(|x| lifelink(&g, x)),
        [true, false, false]
    );
    g.objects[theirs.0 as usize].controller = 0;
    assert_eq!(
        pt(&g, theirs),
        (2, 2),
        "any player's commander, if you control it"
    );
}

#[test]
fn ross_draws_when_two_creatures_attack_you() {
    let mut g = multi(4);
    put(&mut g, 0, ROSS);
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    to_attacks(&mut g, 1);
    let mut split = g.clone();
    let before = g.players[0].hand.len();
    for (x, q) in [(bears[0], 0), (bears[1], 0), (bears[2], 2)] {
        act(&mut g, Action::AttackPlayer(x, q));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 1);
    for (x, q) in [(bears[0], 0), (bears[1], 2), (bears[2], 2)] {
        act(&mut split, Action::AttackPlayer(x, q));
    }
    act(&mut split, Action::FinishAttacks);
    settle(&mut split);
    assert_eq!(split.players[0].hand.len(), before, "one at you");
}
