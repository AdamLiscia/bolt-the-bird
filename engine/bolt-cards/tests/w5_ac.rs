//! Cards push 5, lane AC: the next most-used Commander cards (pool round 5). Scripts in src/scripts/w5_ac.rs.
//! Helpers from handoff/push4/test_helpers.rs.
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

// ---- Helpers of this lane ----

fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---- Batch 1 ----

#[test]
fn locust_miser_shrinks_only_opponents_hands() {
    supported("Locust Miser");
    let mut g = multi(4);
    put(&mut g, 0, "Locust Miser");
    while hand_len(&g, 0) < 9 {
        hand(&mut g, 0, "Plains");
    }
    while hand_len(&g, 2) < 9 {
        hand(&mut g, 2, "Plains");
    }
    turn_of(&mut g, 4, 1);
    assert_eq!(hand_len(&g, 0), 7, "your own maximum stays seven");
    turn_of(&mut g, 6, 3);
    assert_eq!(hand_len(&g, 2), 5, "seat 2 discards down to five");
}

#[test]
fn vraskas_contempt_exiles_a_planeswalker_or_creature_and_gains_two() {
    supported("Vraska's Contempt");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vraska's Contempt");
    let life = g.players[0].life;
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(g.players[0].life, life + 2);
}

#[test]
fn library_larcenist_draws_when_it_attacks() {
    supported("Library Larcenist");
    let mut g = game2();
    let l = put(&mut g, 0, "Library Larcenist");
    let n = hand_len(&g, 0);
    attack_with(&mut g, &[l], 1, first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn homestead_courage_counters_and_grants_vigilance_then_flashes_back() {
    supported("Homestead Courage");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Homestead Courage");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(g.obj(bear).counters, 1);
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert!(
        g.legal_actions().contains(&Action::CastFlashback(c)),
        "flashback {{W}}"
    );
}

#[test]
fn tremor_hits_only_creatures_without_flying() {
    supported("Tremor");
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let bird = put(&mut g, 1, "Birds of Paradise");
    let c = hand(&mut g, 0, "Tremor");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!(zone(&g, bird), Zone::Battlefield);
}

#[test]
fn unhallowed_phalanx_enters_tapped() {
    supported("Unhallowed Phalanx");
    let mut g = game2();
    let c = hand(&mut g, 0, "Unhallowed Phalanx");
    cast_with(&mut g, c, first);
    assert!(g.obj(c).tapped);
}

#[test]
fn myr_kinsmith_may_find_a_myr() {
    supported("Myr Kinsmith");
    for yes in [true, false] {
        let mut g = game2();
        let myr = g.add_card(0, cid("Palladium Myr"), Zone::Library);
        let c = hand(&mut g, 0, "Myr Kinsmith");
        let a = if yes { Action::Yes } else { Action::No };
        cast_with(&mut g, c, want(vec![a, Action::Pick(myr)]));
        assert_eq!(zone(&g, myr) == Zone::Hand, yes);
    }
}

#[test]
fn relearn_returns_an_instant_or_sorcery() {
    supported("Relearn");
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Relearn");
    cast_with(&mut g, c, want(vec![at(bolt)]));
    assert_eq!(zone(&g, bolt), Zone::Hand);
}

#[test]
fn strangle_and_thundering_rebuke_deal_three_and_four() {
    supported("Strangle");
    supported("Thundering Rebuke");
    for (name, n) in [("Strangle", 3), ("Thundering Rebuke", 4)] {
        let mut g = game2();
        let wall = put(&mut g, 1, "Glacial Wall");
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, want(vec![at(wall)]));
        assert_eq!(g.obj(wall).damage, n, "{name}");
    }
}

#[test]
fn angels_mercy_gains_seven_and_succumb_draws_two_for_two() {
    supported("Angel's Mercy");
    supported("Succumb to Temptation");
    let mut g = game2();
    let life = g.players[0].life;
    let c = hand(&mut g, 0, "Angel's Mercy");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, life + 7);
    let c = hand(&mut g, 0, "Succumb to Temptation");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
    assert_eq!(g.players[0].life, life + 5);
}

#[test]
fn brotherhood_patriarch_drains_each_opponent_when_it_dies() {
    supported("Brotherhood Patriarch");
    let mut g = multi(4);
    let p = put(&mut g, 0, "Brotherhood Patriarch");
    let before = life(&g);
    murder(&mut g, p, first);
    let after = life(&g);
    assert_eq!(after[0], before[0] + 2);
    for q in 1..4 {
        assert_eq!(after[q], before[q] - 2, "seat {q}");
    }
}

#[test]
fn thorn_of_the_black_rose_makes_you_the_monarch() {
    supported("Thorn of the Black Rose");
    let mut g = game2();
    let c = hand(&mut g, 0, "Thorn of the Black Rose");
    cast_with(&mut g, c, first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
}

#[test]
fn galadhrim_guide_scries_two() {
    supported("Galadhrim Guide");
    let mut g = game2();
    let c = hand(&mut g, 0, "Galadhrim Guide");
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Scry { .. })) {
            asked = true;
        }
        first(g)
    });
    assert!(asked, "a scry decision");
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn skittering_surveyor_may_find_a_basic_land() {
    supported("Skittering Surveyor");
    for yes in [true, false] {
        let mut g = game2();
        let forest = g.add_card(0, cid("Forest"), Zone::Library);
        let c = hand(&mut g, 0, "Skittering Surveyor");
        let a = if yes { Action::Yes } else { Action::No };
        cast_with(&mut g, c, want(vec![a, Action::Pick(forest)]));
        assert_eq!(zone(&g, forest) == Zone::Hand, yes);
    }
}

#[test]
fn death_ward_regenerates_a_creature() {
    supported("Death Ward");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Death Ward");
    cast_with(&mut g, c, want(vec![at(bear)]));
    murder(&mut g, bear, first);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert!(g.obj(bear).tapped);
}

#[test]
fn rend_flesh_cant_target_a_spirit() {
    supported("Rend Flesh");
    let mut g = game2();
    let spirit = put(&mut g, 1, "Harbinger of Spring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rend Flesh");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(!offered.contains(&spirit) && offered.contains(&bear));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn stern_dismissal_bounces_an_opponents_creature_or_enchantment() {
    supported("Stern Dismissal");
    let mut g = game2();
    let ench = put(&mut g, 1, "High Ground");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stern Dismissal");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&ench) && !offered.contains(&mine));
    run(&mut g, want(vec![at(ench)]));
    assert_eq!(zone(&g, ench), Zone::Hand);
}

#[test]
fn nyleas_forerunner_gives_others_trample() {
    supported("Nylea's Forerunner");
    let mut g = game2();
    let f = put(&mut g, 0, "Nylea's Forerunner");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    assert!(g.keywords(f).has(Keywords::TRAMPLE), "printed trample");
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
}

#[test]
fn forsake_the_worldly_exiles_and_cycles() {
    supported("Forsake the Worldly");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Forsake the Worldly");
    cast_with(&mut g, c, want(vec![at(ring)]));
    assert_eq!(zone(&g, ring), Zone::Exile);
    let c = hand(&mut g, 0, "Forsake the Worldly");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn frenzied_rage_and_prodigious_growth_pump_the_enchanted_creature() {
    supported("Frenzied Rage");
    supported("Prodigious Growth");
    for (name, p, k) in [
        ("Frenzied Rage", (4, 3), Keywords::MENACE),
        ("Prodigious Growth", (9, 9), Keywords::TRAMPLE),
    ] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, want(vec![at(bear)]));
        assert_eq!(pt(&g, bear), p, "{name}");
        assert!(g.keywords(bear).has(k));
    }
}

#[test]
fn every_lane_w5_ac_card_is_supported() {
    // Already supported (keyword-only or vanilla): Prickly Boggart, Hovermyr, Bounding Wolf, Hitchclaw Recluse, Glacial Wall.
    for name in [
        "Prickly Boggart",
        "Hovermyr",
        "Bounding Wolf",
        "Hitchclaw Recluse",
        "Glacial Wall",
    ] {
        supported(name);
    }
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_AC_SCRIPTED {
        supported(name);
    }
}
