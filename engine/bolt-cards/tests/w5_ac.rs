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

// ---- Batch 2 ----

fn activations(g: &Game, c: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) | Action::ActivateX { id: x, .. } if x == c))
        .collect()
}

#[test]
fn birthing_boughs_makes_a_changeling_shapeshifter() {
    supported("Birthing Boughs");
    let mut g = game2();
    let b = put(&mut g, 0, "Birthing Boughs");
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    let made = tokens(&g, 0, "Shapeshifter");
    assert_eq!(made.len(), 1);
    assert_eq!(pt(&g, made[0]), (2, 2));
    assert!(
        g.has_subtype(made[0], "Elf") && g.has_subtype(made[0], "Goblin"),
        "changeling"
    );
    assert!(g.obj(b).tapped);
}

#[test]
fn sunblade_samurai_channels_for_a_plains_and_two_life() {
    supported("Sunblade Samurai");
    let mut g = game2();
    let c = hand(&mut g, 0, "Sunblade Samurai");
    let n = hand_len(&g, 0);
    let life = g.players[0].life;
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Graveyard, "discarded as the cost");
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.def_of(*g.players[0].hand.last().unwrap()).name, "Plains");
    assert_eq!(g.players[0].life, life + 2);
}

#[test]
fn dragonsguard_elite_grows_on_instants_and_doubles() {
    supported("Dragonsguard Elite");
    let mut g = game2();
    let e = put(&mut g, 0, "Dragonsguard Elite");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, want(vec![face(1)]));
    assert_eq!(g.obj(e).counters, 1);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(e).counters, 1, "not a creature spell");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.obj(e).counters, 2);
}

#[test]
fn vermin_gorger_sacrifices_another_to_drain_each_opponent() {
    supported("Vermin Gorger");
    let mut g = multi(4);
    let v = put(&mut g, 0, "Vermin Gorger");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let l = activations(&g, v);
    assert!(l.contains(&Action::ActivateWith(v, 0, bear)));
    assert!(!l.contains(&Action::ActivateWith(v, 0, v)), "another creature");
    let before = life(&g);
    act(&mut g, Action::ActivateWith(v, 0, bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let after = life(&g);
    assert_eq!(after[0], before[0] + 2);
    for q in 1..4 {
        assert_eq!(after[q], before[q] - 2, "seat {q}");
    }
}

#[test]
fn squelching_leeches_counts_your_swamps() {
    supported("Squelching Leeches");
    let mut g = game2();
    let l = put(&mut g, 0, "Squelching Leeches");
    assert_eq!(pt(&g, l), (5, 5));
    put(&mut g, 1, "Swamp");
    put(&mut g, 0, "Swamp");
    assert_eq!(pt(&g, l), (6, 6));
}

#[test]
fn citanul_flute_finds_a_creature_with_mana_value_at_most_x() {
    supported("Citanul Flute");
    let mut g = game2();
    let f = put(&mut g, 0, "Citanul Flute");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let big = g.add_card(0, cid("Colossal Dreadmaw"), Zone::Library);
    act(
        &mut g,
        Action::ActivateX {
            id: f,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    let mut offered = vec![];
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Search { .. })) {
            offered = g.legal_actions();
            Action::Pick(bears)
        } else {
            first(g)
        }
    });
    assert!(offered.contains(&Action::Pick(bears)) && !offered.contains(&Action::Pick(big)));
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn owlbear_shepherd_draws_with_total_power_eight() {
    supported("Owlbear Shepherd");
    for big in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Owlbear Shepherd");
        put(&mut g, 0, "Grizzly Bears");
        if big {
            put(&mut g, 0, "Colossal Dreadmaw");
        }
        let n = hand_len(&g, 0);
        advance(&mut g, |g| g.step == Step::Cleanup || g.turn == 4);
        assert_eq!(hand_len(&g, 0), n + big as usize, "1 + 2 (+ 6)");
    }
}

#[test]
fn twisted_spider_clone_grows_only_your_creatures_with_counters() {
    supported("Twisted Spider-Clone");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Twisted Spider-Clone");
    cast_with(&mut g, c, first);
    assert_eq!(
        (
            g.obj(a).counters,
            g.obj(b).counters,
            g.obj(theirs).counters,
            g.obj(c).counters
        ),
        (2, 0, 1, 0)
    );
}

#[test]
fn maximize_altitude_pumps_and_grants_flying() {
    supported("Maximize Altitude");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Maximize Altitude");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::FLYING));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    hand(&mut g, 0, "Plains");
    assert!(
        g.legal_actions()
            .iter()
            .any(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY)),
        "jump-start from the graveyard"
    );
}

#[test]
fn explosive_entry_may_use_either_target_or_both() {
    supported("Explosive Entry");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Explosive Entry");
    act(&mut g, Action::CastModal(c, 3));
    run(&mut g, want(vec![at(ring), at(bear)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(g.obj(bear).counters, 1);
    let c = hand(&mut g, 0, "Explosive Entry");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(g.obj(bear).counters, 2, "the counter alone");
}

#[test]
fn scrapwork_mutt_loots_and_unearths() {
    supported("Scrapwork Mutt");
    let mut g = game2();
    hand(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Scrapwork Mutt");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(hand_len(&g, 0), n - 1);
    assert_eq!(g.players[0].graveyard.len(), 1, "one card discarded");
    g.move_card(c, Zone::Graveyard);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(g.keywords(c).has(Keywords::HASTE));
}

#[test]
fn simian_simulacrum_puts_two_counters_on_your_creature() {
    supported("Simian Simulacrum");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Simian Simulacrum");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(g.obj(bear).counters, 2);
    g.move_card(c, Zone::Graveyard);
    assert!(activations(&g, c).contains(&Action::Activate(c, 0)), "unearth");
}

#[test]
fn drogskol_cavalry_gains_for_spirits_and_makes_them() {
    supported("Drogskol Cavalry");
    let mut g = game2();
    let d = put(&mut g, 0, "Drogskol Cavalry");
    let life = g.players[0].life;
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert_eq!(pt(&g, spirits[0]), (1, 1));
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    assert_eq!(g.def_of(spirits[0]).colors, [true, false, false, false, false]);
    assert_eq!(g.players[0].life, life + 2);
    put(&mut g, 1, "Harbinger of Spring");
    settle(&mut g);
    assert_eq!(g.players[0].life, life + 2, "only Spirits you control");
}

#[test]
fn kaervek_shrinks_every_other_creature() {
    supported("Kaervek, the Spiteful");
    let mut g = game2();
    let k = put(&mut g, 0, "Kaervek, the Spiteful");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(
        (pt(&g, k), pt(&g, mine), pt(&g, theirs)),
        ((3, 2), (1, 1), (1, 1))
    );
}

#[test]
fn beyeen_veil_weakens_only_opponents_creatures() {
    supported("Beyeen Veil // Beyeen Coast");
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let near = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Beyeen Veil // Beyeen Coast");
    cast_with(&mut g, c, first);
    assert_eq!(
        (pt(&g, mine), pt(&g, far), pt(&g, near)),
        ((2, 2), (0, 2), (0, 2))
    );
}

#[test]
fn coalhauler_swine_deals_damage_taken_to_each_player() {
    supported("Coalhauler Swine");
    let mut g = multi(4);
    let s = put(&mut g, 0, "Coalhauler Swine");
    let before = life(&g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, want(vec![at(s)]));
    let after = life(&g);
    for q in 0..4 {
        assert_eq!(after[q], before[q] - 3, "seat {q}");
    }
}

#[test]
fn needletooth_raptor_hits_an_opponents_creature_when_damaged() {
    supported("Needletooth Raptor");
    let mut g = game2();
    let r = put(&mut g, 0, "Needletooth Raptor");
    let mine = put(&mut g, 0, "Glacial Wall");
    let wall = put(&mut g, 1, "Glacial Wall");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, at(r));
    let mut offered = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        want(vec![at(wall)])(g)
    });
    assert!(offered.contains(&wall) && !offered.contains(&mine));
    assert_eq!(g.obj(wall).damage, 5);
}

#[test]
fn justice_strike_makes_a_creature_hit_itself() {
    supported("Justice Strike");
    let mut g = game2();
    let wurm = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Justice Strike");
    cast_with(&mut g, c, want(vec![at(wurm)]));
    assert_eq!(zone(&g, wurm), Zone::Graveyard, "6 damage to a 6/6");
}

#[test]
fn taigams_scheming_surveils_five() {
    supported("Taigam's Scheming");
    let mut g = game2();
    let c = hand(&mut g, 0, "Taigam's Scheming");
    act(&mut g, Action::Cast(c));
    let mut asked = 0;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Surveil { .. })) {
            asked += 1;
        }
        first(g)
    });
    assert!(asked >= 1, "a surveil decision");
}

#[test]
fn magus_of_the_future_casts_from_the_top() {
    supported("Magus of the Future");
    let mut g = game2();
    put(&mut g, 0, "Magus of the Future");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let top = *g.players[0].library.last().unwrap();
    assert_eq!(top, bears);
    assert!(g.legal_actions().contains(&Action::Cast(bears)));
}

#[test]
fn dokuchi_has_ninjutsu() {
    supported("Dokuchi Shadow-Walker");
    let g = game2();
    let d = &set("CMD").unwrap().defs[cid("Dokuchi Shadow-Walker")];
    assert!(d.activated[0].lpcl_ninjutsu);
    assert_eq!(g.n_players(), 2);
}

#[test]
fn lantern_bearer_disturbs_into_a_flying_aura() {
    supported("Lantern Bearer // Lanterns' Lift");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = graveyard(&mut g, 0, "Lantern Bearer // Lanterns' Lift");
    act(
        &mut g,
        Action::CastFromGraveyardAs(c, bolt_core::game::DISTURB_CAST),
    );
    run(&mut g, want(vec![at(bear)]));
    assert!(g.obj(c).transformed);
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(bear));
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::FLYING));
    murder(&mut g, bear, first);
    assert_eq!(zone(&g, c), Zone::Exile, "exiled instead of the graveyard");
}

#[test]
fn jugan_may_distribute_five_counters() {
    supported("Jugan, the Rising Star");
    let mut g = game2();
    let j = put(&mut g, 0, "Jugan, the Rising Star");
    let bear = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, j, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&at(bear)) {
            at(bear)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(bear).counters, 5);
}

#[test]
fn insufferable_balladeer_stops_a_block_and_goads() {
    supported("Insufferable Balladeer");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Insufferable Balladeer");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert!(g.keywords(bear).has(Keywords::CANT_BLOCK));
    assert!(g.is_goaded(bear));
}

#[test]
fn insufferable_balladeer_goads_a_far_creature_until_your_next_turn() {
    let mut g = multi(4);
    let near = put(&mut g, 1, "Grizzly Bears");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Insufferable Balladeer");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert!(g.keywords(bear).has(Keywords::CANT_BLOCK));
    assert!(g.is_goaded(bear));
    assert!(!g.is_goaded(near) && !g.keywords(near).has(Keywords::CANT_BLOCK));
    turn_of(&mut g, 5, 2);
    assert!(g.is_goaded(bear), "still goaded on seat 2's turn");
    assert!(
        !g.keywords(bear).has(Keywords::CANT_BLOCK),
        "can't block was this turn only"
    );
    g.objects[bear.0 as usize].tapped = true; // keeps it home so the walk to turn 7 has no forced attack
    turn_of(&mut g, 7, 0);
    assert!(!g.is_goaded(bear), "goad ends at your next turn");
}

#[test]
fn agent_of_the_fates_makes_each_opponent_sacrifice() {
    supported("Agent of the Fates");
    let mut g = multi(4);
    let a = put(&mut g, 0, "Agent of the Fates");
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Homestead Courage");
    cast_with(&mut g, c, want(vec![at(a)]));
    for (i, &x) in theirs.iter().enumerate() {
        assert_eq!(zone(&g, x), Zone::Graveyard, "seat {}", i + 1);
    }
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    let c = hand(&mut g, 0, "Homestead Courage");
    let bear = put(&mut g, 2, "Grizzly Bears");
    cast_with(&mut g, c, want(vec![at(mine)]));
    assert_eq!(
        zone(&g, bear),
        Zone::Battlefield,
        "only spells that target the Agent"
    );
}

#[test]
fn shades_form_grants_a_pump_and_brings_the_creature_back() {
    supported("Shade's Form");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shade's Form");
    cast_with(&mut g, c, want(vec![at(bear)]));
    murder(&mut g, bear, first);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(g.obj(bear).controller, 0, "under your control");
}

#[test]
fn shades_form_pump_is_activated_by_the_enchanted_creatures_controller() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shade's Form");
    cast_with(&mut g, c, want(vec![at(bear)]));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(pt(&g, bear), (3, 3));
}

#[test]
fn elvish_dreadlord_shrinks_non_elves_when_it_dies() {
    supported("Elvish Dreadlord");
    let mut g = game2();
    let d = put(&mut g, 0, "Elvish Dreadlord");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let wall = put(&mut g, 1, "Glacial Wall");
    murder(&mut g, d, first);
    assert_eq!(zone(&g, elf), Zone::Battlefield);
    assert_eq!(pt(&g, wall), (-3, 4));
}

#[test]
fn elvish_dreadlord_encores_one_token_per_opponent() {
    let mut g = multi(4);
    let c = graveyard(&mut g, 0, "Elvish Dreadlord");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    let made = tokens(&g, 0, "Elvish Dreadlord");
    assert_eq!(made.len(), 3);
    assert!(made.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
}

// ---- Batch 3 ----

/// Passes to seat `q`'s turn `turn` at its upkeep, with that turn's upkeep triggers on the stack.
fn to_upkeep(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        (g.turn, g.active) == (turn, q) && g.step == Step::Upkeep && !g.items.is_empty()
    });
}

#[test]
fn packsong_pup_grows_beside_a_wolf_and_gains_its_power_when_it_dies() {
    supported("Packsong Pup");
    let mut g = game2();
    let pup = put(&mut g, 0, "Packsong Pup");
    advance(&mut g, |g| {
        g.step == Step::DeclareAttackers || matches!(g.pending, Pending::DeclareAttackers(_))
    });
    assert_eq!(g.obj(pup).counters, 0, "no other Wolf");
    let mut g = game2();
    let pup = put(&mut g, 0, "Packsong Pup");
    put(&mut g, 0, "Bounding Wolf");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert_eq!(g.obj(pup).counters, 1);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    let life = g.players[0].life;
    murder(&mut g, pup, first);
    assert_eq!(g.players[0].life, life + 2, "its last power, 2");
}

#[test]
fn chilling_trap_draws_only_with_a_wizard() {
    supported("Chilling Trap");
    for wizard in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 1, "Grizzly Bears");
        if wizard {
            put(&mut g, 0, "Puresight Merrow");
        }
        let c = hand(&mut g, 0, "Chilling Trap");
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, want(vec![at(bear)]));
        assert_eq!(pt(&g, bear), (-2, 2));
        assert_eq!(hand_len(&g, 0), n - 1 + wizard as usize);
    }
}

#[test]
fn spawn_of_mayhem_pings_each_player_and_grows_at_ten_life() {
    supported("Spawn of Mayhem");
    let mut g = multi(4);
    let s = put(&mut g, 0, "Spawn of Mayhem");
    let before = life(&g);
    turn_of(&mut g, 7, 0);
    let after = life(&g);
    for q in 0..4 {
        assert_eq!(after[q], before[q] - 1, "seat {q}");
    }
    assert_eq!(g.obj(s).counters, 0, "39 life");
    g.players[0].life = 11;
    turn_of(&mut g, 11, 0);
    assert_eq!(g.players[0].life, 10);
    assert_eq!(g.obj(s).counters, 1, "10 or less after the damage");
}

#[test]
fn chandras_pyreling_gets_double_strike_from_noncombat_damage_to_an_opponent() {
    supported("Chandra's Pyreling");
    let mut g = multi(4);
    let p = put(&mut g, 0, "Chandra's Pyreling");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, want(vec![face(2)]));
    assert_eq!(pt(&g, p), (2, 3));
    assert!(g.keywords(p).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn arcbound_shikari_grows_other_artifact_creatures_and_is_modular() {
    supported("Arcbound Shikari");
    let mut g = game2();
    let myr = put(&mut g, 0, "Palladium Myr");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Arcbound Shikari");
    cast_with(&mut g, c, first);
    assert_eq!(
        (g.obj(c).counters, g.obj(myr).counters, g.obj(bear).counters),
        (2, 1, 0)
    );
    murder(&mut g, c, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&at(myr)) {
            at(myr)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(myr).counters, 3, "its two counters moved");
}

#[test]
fn cartouche_of_ambition_may_shrink_and_grants_lifelink() {
    supported("Cartouche of Ambition");
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Cartouche of Ambition");
    act(&mut g, Action::Cast(c));
    assert!(
        !object_targets(&g).contains(&theirs),
        "enchant creature you control"
    );
    run(&mut g, want(vec![at(theirs), at(mine), Action::Yes]));
    assert_eq!(zone(&g, theirs), Zone::Graveyard, "a -1/-1 counter on the 1/1");
    assert_eq!(pt(&g, mine), (3, 3));
    assert!(g.keywords(mine).has(Keywords::LIFELINK));
}

#[test]
fn bloodline_culling_kills_a_creature_or_shrinks_tokens() {
    supported("Bloodline Culling");
    let mut g = game2();
    let wurm = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Bloodline Culling");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, want(vec![at(wurm)]));
    assert_eq!(pt(&g, wurm), (1, 1));
    let b = put(&mut g, 0, "Birthing Boughs");
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    let shifter = tokens(&g, 0, "Shapeshifter")[0];
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Bloodline Culling");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Battlefield, "not a token");
    assert!(g.obj(shifter).zone != Zone::Battlefield, "the 2/2 token died");
}

#[test]
fn spread_the_sickness_destroys_then_proliferates() {
    supported("Spread the Sickness");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.objects[mine.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Spread the Sickness");
    act(&mut g, Action::Cast(c));
    act(&mut g, at(bear));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(mine)) {
            Action::Pick(mine)
        } else {
            l[l.len() - 1]
        }
    });
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.obj(mine).counters, 2);
}

#[test]
fn cinder_elemental_sacrifices_for_x_damage() {
    supported("Cinder Elemental");
    let mut g = game2();
    let c = put(&mut g, 0, "Cinder Elemental");
    let life = g.players[1].life;
    act(
        &mut g,
        Action::ActivateX {
            id: c,
            n: 0,
            victim: None,
            x: 3,
        },
    );
    run(&mut g, want(vec![face(1)]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(g.players[1].life, life - 3);
}

#[test]
fn mandibular_kite_brings_a_germ_that_flies() {
    supported("Mandibular Kite");
    let mut g = game2();
    let c = hand(&mut g, 0, "Mandibular Kite");
    cast_with(&mut g, c, first);
    let germ = g.obj(c).attached_to.map(|a| a.0).expect("attached");
    assert_eq!(pt(&g, germ), (1, 1));
    assert!(g.keywords(germ).has(Keywords::FLYING));
}

#[test]
fn hunting_grounds_drops_a_creature_when_an_opponent_casts_with_threshold() {
    supported("Hunting Grounds");
    let mut g = multi(4);
    put(&mut g, 0, "Hunting Grounds");
    let wurm = hand(&mut g, 0, "Colossal Dreadmaw");
    for _ in 0..7 {
        graveyard(&mut g, 0, "Plains");
    }
    turn_of(&mut g, 5, 2);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Pick(wurm)) {
            Action::Pick(wurm)
        } else if l.contains(&face(3)) {
            face(3)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, wurm), Zone::Battlefield);
}

#[test]
fn hunting_grounds_does_nothing_without_threshold() {
    let mut g = game2();
    put(&mut g, 0, "Hunting Grounds");
    let wurm = hand(&mut g, 0, "Colossal Dreadmaw");
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(wurm)));
        if l.contains(&face(0)) {
            face(0)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, wurm), Zone::Hand);
}

#[test]
fn deluge_taps_creatures_without_flying() {
    supported("Deluge");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let bird = put(&mut g, 1, "Birds of Paradise");
    let c = hand(&mut g, 0, "Deluge");
    cast_with(&mut g, c, first);
    assert!(g.obj(bear).tapped && !g.obj(bird).tapped);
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
    // Sphere of the Suns: [needs:counters] mana that always removes a charge counter, with no free {C} (colored_removes_kind_counter assumes one).
    // The Fall of Lord Konda // Fragment of Konda: [needs:other] chapter II "each player gains control of all permanents they own" (only creatures exist).
    // Apocalypse Demon: [needs:other] "tap this creature unless you sacrifice another creature" in the upkeep.
    // Nimrodel Watcher: [needs:keyword-trigger] "whenever you scry" (only scry-or-surveil exists).
    // Archmage's Newt: [needs:other] flashback {0} instead while it's saddled.
    // Hoarder's Overflow: [needs:counters][needs:keyword-trigger] stash counters; "enters or you expend 4".
    // Curse of Obsession: [needs:keyword-trigger] the enchanted player's draw step and end step.
    // Blackbloom Rogue // Blackbloom Bog: [needs:other] +3/+0 while an opponent has eight or more cards in their graveyard.
    // Giant Ox: [needs:other] crews using its toughness rather than its power.
    // Lovisa Coldeyes: [needs:other] a lord for Barbarians, Warriors and Berserkers of every player.
    // MACH-1, Swooping Scoundrel: [needs:keyword-trigger] once-each-turn trigger on entering and on life gain.
    // Rakdos's Return: [needs:other] X damage to target opponent or planeswalker, then that player or its controller discards X.
    // Cloudpiercer: [needs:other] mutate.
    // Porcuparrot: [needs:other] mutate and its mutate count.
    // Careful Consideration: [needs:branch] casting it during your main phase changes the discard.
    // Scepter of Empires: [needs:branch] "if you control artifacts named ..." changes the damage.
    // Rally for the Throne: [needs:branch] adamant on an instant (mana spent to cast a spell).
    // Mythos of Brokkos: [needs:branch] "if {U}{B} was spent to cast this spell" on a sorcery.
    // Casey Jones, Asphalt Hooligan: [needs:other] an ability any player may activate.
    // Diregraf Rebirth: [needs:cost] {1} less for each creature that died this turn.
    // Sonar Strike: [needs:other] "attacking, blocking, or tapped creature" target; [needs:branch] "if you control a Bat".
    // Back for More: [needs:other] reflexive "when you do, it fights up to one target creature".
    // Grunn, the Lonely King: [needs:keyword-trigger] "attacks alone".
    // Sway of the Stars: [needs:other] each player shuffles hand, graveyard and permanents into their library, draws seven, life becomes 7.
    // Heedless One: [needs:other] its Elf count must include changelings (the CDA count reads printed subtypes).
    // Act of Heroism: [needs:other] "can block an additional creature this turn".
    // Liar's Pendulum: [needs:other] naming a card and an opponent guessing.
    // Feldon, Ronom Excavator: [needs:other] "whenever it's dealt damage, exile that many cards, play them".
    // Icefall Regent: [needs:other] "doesn't untap for as long as you control this" and its spell tax.
    // Lathnu Hellion: [needs:cost] "sacrifice it unless you pay {E}{E}".
    // Paragon of Open Graves: [needs:other] "other black creatures you control" lord.
    // Trailblazer's Torch: [needs:keyword-trigger] "whenever equipped creature becomes blocked", damage to each blocker.
    // Disintegrate: [needs:other] "can't be regenerated this turn" and exile-instead.
    // Chronozoa: [needs:copy] two token copies when it dies.
    // Thorn Elemental: [needs:other] assigns combat damage as though it weren't blocked.
    // Detritivore: [needs:zone-cast][needs:keyword-trigger] suspend X and "whenever a time counter is removed".
    // Arena: [needs:choice] a creature of an opponent's choice it fights.
    // Soulcatcher: [needs:keyword-trigger] "whenever a creature with flying you control dies".
    // Brain Gorgers: [needs:other][needs:madness] "any player may sacrifice a creature" to counter it.
    // Shimmering Mirage: [needs:other] "becomes the basic land type of your choice".
    // Rebbec, Architect of Ascension: [needs:other] protection from each mana value among artifacts you control.
    // Iconic Shield: [needs:other] grants an attack trigger to the equipped creature.
    // High Ground: [needs:other] "each creature you control can block an additional creature".
    // Imperial Subduer: [needs:keyword-trigger] "a Samurai or Warrior you control attacks alone".
    // Master of the Wild Hunt: [needs:other] Wolves deal damage divided by the target's controller.
    // Three Tree Scribe: [needs:keyword-trigger] "leaves the battlefield without dying".
    // Crush Underfoot: [needs:choice] an untargeted Giant you choose deals damage by its power.
    // Dollhouse of Horrors: [needs:copy] a token copy of a Construct card from your graveyard.
    // Oko, the Ringleader: [needs:copy] becomes a copy of a creature.
    // Snag: [needs:cost] alternative cost "discard a Forest card".
    // Expose the Culprit: [needs:other] turning face-down creatures face up and cloak.
    // Chandra, Pyromaster: [needs:choice][needs:multiplayer] the +1's second target is controlled by the first target player.
    // Harbinger of Spring: [needs:other] protection from non-Spirit creatures and soulshift.
    // Grudge Keeper: [needs:other] voting.
    // Fateful Handoff: [needs:choice] which opponent gains control.
    // Case of the Shattered Pact: [needs:count] five colors among permanents you control.
    // Ordeal of Thassa: [needs:keyword-trigger] "when you sacrifice this Aura".
    // Gearbane Orangutan: [needs:branch] "you may sacrifice an artifact; if you do".
    // Leech Bonder: [needs:cost] {Q}; [needs:choice] its two target slots can be the same creature.
    // Aspirant's Ascent: [needs:other] toxic until end of turn.
    // Fear of Abduction: [needs:cost] "exile a creature you control" additional cost, returned when this leaves.
    // Triumph of Gerrard: [needs:other] "creature you control with the greatest power" target.
    // Psemilla, Meletian Poet: [needs:keyword-trigger] "your first enchantment spell each turn"; [needs:token=2/2 white Nymph enchantment creature token].
    // Iron Mastiff: [needs:random] a d20 for each player being attacked, keeping only the highest.
    // The Pride of Hull Clade: [needs:cost] {X} less for the total toughness; [needs:other] its granted toughness draw and attacking as though it lacked defender.
    // Krenko's Buzzcrusher: [needs:multiplayer] up to one nonbasic land per player, each controller may search.
    // Guild Globe: [needs:other] "add two mana of different colors".
    // Niv-Mizzet, Supreme: [needs:other] hexproof from monocolored; [needs:zone-cast] jump-start for two-colour graveyard cards.
    // Hyperion, Supreme Hero: [needs:other] "prevent all but 1 of that damage" to you or a Hero.
    // In Bolas's Clutches: [needs:other] controlling any enchanted permanent, which becomes legendary.
    // Priest of the Haunted Edge: [needs:count] the number of snow lands you control.
    // Gaea's Touch: [needs:other] put a basic Forest card from your hand onto the battlefield, once each turn.
    // Discontinuity: [needs:cost] {2}{U}{U} less during your turn.
    // Knacksaw Clique: [needs:cost] {Q}; [needs:zone-cast] playing the card it exiles from an opponent's library.
    // Loki, God of Lies: [needs:keyword-trigger] "cast a spell that targets only a single creature".
    // Eivor, Wolf-Kissed: [needs:other] mill that many and put a Saga and/or a land from among them onto the battlefield.
    // Sonic the Hedgehog: [needs:other] creatures "with flash or haste"; [needs:keyword-trigger] one of them is dealt damage.
    // Rimefeather Owl: [needs:count] snow permanents; [needs:counters] ice counters that make permanents snow.
    // Flourishing Fox: [needs:keyword-trigger] "whenever you cycle another card".
    // Zagras, Thief of Heartbeats: [needs:keyword-trigger] "a creature you control deals combat damage to a planeswalker".
    // Collective Restraint: [needs:cost] attack tax of {X} per creature, X by domain.
    // Ignite the Beacon: [needs:other] searching for up to two planeswalker cards.
    // Spore Cloud: [needs:other] tap all blockers, prevent combat damage, no untap next untap step.
    // Fade Away: [needs:choice] for each creature its controller sacrifices a permanent of their choice unless they pay {1}.
    // Lodestone Myr: [needs:cost] "tap an untapped artifact you control".
    // Sculptor of Winter: [needs:other] a "target snow land" filter.
    // Simic Manipulator: [needs:other] evolve and "remove one or more +1/+1 counters" with control by that count.
    // Valor Made Real: [needs:other] "can block any number of creatures this turn".
    // The Trickster-God's Heist: [needs:other] exchanging control of two targets.
    // Johann, Apprentice Sorcerer: [needs:zone-cast] an instant or sorcery from the top of your library once each turn.
    // Rune of Speed: [needs:other] enchant permanent with creature and Equipment branches.
    // Elsewhere Flask: [needs:choice] a basic land type every land you control becomes.
    // Undermountain Adventurer: [needs:other] "add six {G} instead" after completing a dungeon.
    // Barroom Brawl: [needs:multiplayer] "the opponent to your left"; [needs:copy] that player may copy it.
    // Hazoret the Fervent: [needs:other] can't attack or block unless you have one or fewer cards in hand.
    // Sporogenic Infection: [needs:other] "a creature of their choice other than enchanted creature" and the dealt-damage destroy trigger.
    // Spinning Wheel Kick: [needs:other] damage by its power to each of X targets.
    // Speedway Fanatic: [needs:keyword-trigger] "whenever this creature crews a Vehicle".
    // Chancellor of the Forge: [needs:other] revealing it from the opening hand; [needs:token=1/1 red Phyrexian Goblin creature token with haste].
    // Compelled Duel: [needs:other] "must be blocked this turn if able".
    // Wild Defiance: [needs:keyword-trigger] "a creature you control becomes the target of an instant or sorcery spell".
    // Flourishing Bloom-Kin: [needs:other] disguise and its turned-face-up trigger.
    // Consulate Crackdown: [needs:other] exile all artifacts your opponents control until this leaves.
    // Commune with Spirits: [needs:other] a look-at-top pick of an enchantment or land card.
    // Chandra, Flame's Catalyst: [needs:zone-cast] casting a red instant or sorcery from your graveyard, and the −8's free casts.
    // Tempered in Solitude: [needs:keyword-trigger] "a creature you control attacks alone".
    // Intrude on the Mind: [needs:choice] an opponent chooses one of two piles.
    // Blinding Angel: [needs:other] "that player skips their next combat phase".
    // Calamity's Wake: [needs:other] "players can't cast noncreature spells this turn".
    // Stunning Reversal: [needs:other] "the next time you would lose the game this turn".
    // Stream of Thought: [needs:other] shuffling up to four graveyard cards into your library, and replicate.
    // Volatile Rig: [needs:random] coin flips when it's dealt damage and when it dies.
    // Corrupted Resolve: [needs:other] "if its controller is poisoned".
    // Halana, Kessig Ranger: [needs:other] reflexive "you may pay {2}. When you do" from an entering creature.
    // Burning Anger: [needs:other] a granted ability dealing damage equal to the enchanted creature's power.
    // Cathartic Parting: [needs:other] its owner shuffles the target into their library, and up to four graveyard cards shuffled back.
    // Azorius Arrester: [needs:other] detain.
    // Puresight Merrow: [needs:cost] {Q}.
    // Intervene: [needs:other] a "spell that targets a creature" filter.
    // Grasping Shadows // Shadows' Lair: [needs:keyword-trigger] "a creature you control attacks alone"; dread counters and transform.
    // Mogg Infestation: [needs:other] "for each creature that died this way, that player creates two Goblins".
    // Hellion Crucible: [needs:token=4/4 red Hellion creature token with haste].
    // Mikey & Mona, Mutant Sitters: [needs:multiplayer] each mode targets a different player; [needs:choice] the target player chooses.
    // Nashi, Searcher in the Dark: [needs:other] mill that many, put legendary and/or enchantment cards into your hand, else a +1/+1 counter.
    // Elderscale Wurm: [needs:other] "damage that would reduce your life total to less than 7 reduces it to 7 instead".
    for name in bolt_cards::scripts::W5_AC_SCRIPTED {
        supported(name);
    }
}

// ---- Batch 4 ----

#[test]
fn soul_read_draws_two_in_its_second_mode() {
    supported("Soul Read");
    let mut g = game2();
    let c = hand(&mut g, 0, "Soul Read");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
}

#[test]
fn salvage_scout_returns_only_an_artifact_card() {
    supported("Salvage Scout");
    let mut g = game2();
    let c = put(&mut g, 0, "Salvage Scout");
    let pendant = graveyard(&mut g, 0, "Darksteel Pendant");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&pendant) && !offered.contains(&bear));
    run(&mut g, want(vec![at(pendant)]));
    assert_eq!(zone(&g, pendant), Zone::Hand);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn goblin_fireslinger_pings_any_player() {
    supported("Goblin Fireslinger");
    let mut g = multi(4);
    let c = put(&mut g, 0, "Goblin Fireslinger");
    let before = life(&g);
    act(&mut g, Action::Activate(c, 0));
    assert!(g.legal_actions().contains(&face(2)), "the non-adjacent opponent");
    run(&mut g, want(vec![face(2)]));
    let after = life(&g);
    assert_eq!(after[2], before[2] - 1);
    assert_eq!((after[1], after[3]), (before[1], before[3]));
}

#[test]
fn sugar_rush_pumps_and_draws() {
    supported("Sugar Rush");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sugar Rush");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (5, 2));
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn darksteel_pendant_scries_one() {
    supported("Darksteel Pendant");
    let mut g = game2();
    let c = put(&mut g, 0, "Darksteel Pendant");
    act(&mut g, Action::Activate(c, 0));
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Scry { .. })) {
            asked = true;
        }
        first(g)
    });
    assert!(asked && g.obj(c).tapped);
}

#[test]
fn thermal_navigator_sacrifices_an_artifact_for_flying() {
    supported("Thermal Navigator");
    let mut g = game2();
    let c = put(&mut g, 0, "Thermal Navigator");
    let pendant = put(&mut g, 0, "Darksteel Pendant");
    assert!(!g.keywords(c).has(Keywords::FLYING));
    act(&mut g, Action::ActivateWith(c, 0, pendant));
    settle(&mut g);
    assert_eq!(zone(&g, pendant), Zone::Graveyard);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn study_enters_tapped_and_investigates() {
    supported("Study");
    let mut g = game2();
    let c = hand(&mut g, 0, "Study");
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    g.objects[c.0 as usize].tapped = false;
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn rishadan_port_taps_a_land() {
    supported("Rishadan Port");
    let mut g = game2();
    let c = put(&mut g, 0, "Rishadan Port");
    let forest = put(&mut g, 1, "Forest");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(forest)]));
    assert!(g.obj(forest).tapped);
}

#[test]
fn blossom_dryad_untaps_a_land() {
    supported("Blossom Dryad");
    let mut g = game2();
    let c = put(&mut g, 0, "Blossom Dryad");
    let forest = put(&mut g, 0, "Forest");
    g.objects[forest.0 as usize].tapped = true;
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(forest)]));
    assert!(!g.obj(forest).tapped);
}

#[test]
fn madame_hydra_grows_with_creature_cards_and_mills_two() {
    supported("Madame Hydra, Reanimated");
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Madame Hydra, Reanimated");
    let before = g.players[0].graveyard.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].graveyard.len(), before + 2);
    assert_eq!(pt(&g, c), (4, 4));
}

#[test]
fn sylvok_replica_destroys_an_enchantment() {
    supported("Sylvok Replica");
    let mut g = game2();
    let c = put(&mut g, 0, "Sylvok Replica");
    let grounds = put(&mut g, 1, "Hunting Grounds");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(grounds)]));
    assert_eq!(zone(&g, grounds), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn big_bertha_enters_with_x_counters_and_grows() {
    supported("Big Bertha");
    let mut g = game2();
    let c = hand(&mut g, 0, "Big Bertha");
    act(&mut g, Action::CastX(c, 3));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 3);
    g.objects[c.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 4);
}

#[test]
fn join_the_dance_makes_two_white_humans_and_flashes_back() {
    supported("Join the Dance");
    let mut g = game2();
    let c = hand(&mut g, 0, "Join the Dance");
    cast_with(&mut g, c, first);
    let humans = tokens(&g, 0, "Human");
    assert_eq!(humans.len(), 2);
    assert_eq!(pt(&g, humans[0]), (1, 1));
    assert_eq!(g.colors_of(humans[0]), [true, false, false, false, false]);
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Human").len(), 4);
    assert_eq!(zone(&g, c), Zone::Exile);
}

// ---- Batch 5 ----

#[test]
fn ruin_rat_exiles_a_card_from_any_opponents_graveyard() {
    supported("Ruin Rat");
    let mut g = multi(4);
    let rat = put(&mut g, 0, "Ruin Rat");
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(rat)));
    let mut offered = vec![];
    run(&mut g, |g| {
        if offered.is_empty() {
            offered = object_targets(g);
        }
        want(vec![at(theirs)])(g)
    });
    assert!(offered.contains(&theirs) && !offered.contains(&mine));
    assert_eq!(zone(&g, theirs), Zone::Exile);
}

#[test]
fn phoenix_of_ash_firebreathes_and_escapes_with_a_counter() {
    supported("Phoenix of Ash");
    let mut g = game2();
    let c = put(&mut g, 0, "Phoenix of Ash");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(pt(&g, c), (4, 2));
    g.move_card(c, Zone::Graveyard);
    let gy: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Plains")).collect();
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        *gy.iter()
            .map(|&x| Action::Pick(x))
            .find(|a| l.contains(a))
            .as_ref()
            .unwrap_or(&l[0])
    });
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(g.obj(c).counters, 1);
    assert!(gy.iter().all(|&x| zone(&g, x) == Zone::Exile));
}

#[test]
fn the_immortal_weapons_regrows_a_spell_and_pumps_on_noncreature_spells() {
    supported("The Immortal Weapons");
    let mut g = game2();
    let strangle = graveyard(&mut g, 0, "Strangle");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "The Immortal Weapons");
    cast_with(&mut g, c, want(vec![at(strangle)]));
    assert_eq!(zone(&g, strangle), Zone::Hand);
    let pendant = hand(&mut g, 0, "Darksteel Pendant");
    cast_with(&mut g, pendant, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (4, 2));
    assert!(g.keywords(bear).has(Keywords::MENACE));
}

#[test]
fn resolute_blademaster_gives_double_strike_on_rally() {
    supported("Resolute Blademaster");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Resolute Blademaster");
    cast_with(&mut g, c, first);
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(theirs).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn minotaur_makes_villains_when_nontoken_creatures_die() {
    supported("Minotaur, Roxxon CEO");
    let mut g = game2();
    put(&mut g, 0, "Minotaur, Roxxon CEO");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, theirs, first);
    let v = tokens(&g, 0, "Villain");
    assert_eq!(v.len(), 1);
    assert_eq!(pt(&g, v[0]), (2, 1));
    assert!(g.colors_of(v[0])[2] && g.keywords(v[0]).has(Keywords::MENACE));
    murder(&mut g, v[0], first);
    assert_eq!(tokens(&g, 0, "Villain").len(), 0, "a token dying makes none");
}

#[test]
fn molten_monstrosity_costs_less_by_your_greatest_power() {
    supported("Molten Monstrosity");
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Molten Monstrosity");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "eight mana, five lands"
    );
    put(&mut g, 0, "Molten Monstrosity");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "{{2}}{{R}} with a 5/5"
    );
}

#[test]
fn bandage_prevents_one_and_draws() {
    supported("Bandage");
    let mut g = game2();
    let c = hand(&mut g, 0, "Bandage");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![face(0)]));
    assert_eq!(hand_len(&g, 0), before);
    let f = put(&mut g, 0, "Goblin Fireslinger");
    let life_before = life(&g)[0];
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, want(vec![face(0)]));
    assert_eq!(life(&g)[0], life_before);
}

#[test]
fn rush_of_blood_doubles_power() {
    supported("Rush of Blood");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rush of Blood");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (4, 2));
}

#[test]
fn tidecaller_mentor_bounces_only_with_threshold() {
    supported("Tidecaller Mentor");
    for threshold in [true, false] {
        let mut g = game2();
        let n = if threshold { 7 } else { 6 };
        for _ in 0..n {
            graveyard(&mut g, 0, "Plains");
        }
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Tidecaller Mentor");
        cast_with(&mut g, c, want(vec![at(theirs)]));
        let z = if threshold { Zone::Hand } else { Zone::Battlefield };
        assert_eq!(zone(&g, theirs), z);
    }
}

#[test]
fn arc_lightning_divides_three_damage() {
    supported("Arc Lightning");
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Arc Lightning");
    let before = life(&g)[1];
    act(&mut g, Action::Cast(c));
    let mut left = vec![at(a), at(b), face(1)];
    run(&mut g, |g| {
        let l = g.legal_actions();
        if let Pending::Divide(_) = g.pending {
            return if l.contains(&Action::Amount(1)) {
                Action::Amount(1)
            } else {
                l[0]
            };
        }
        match left.iter().position(|t| l.contains(t)) {
            Some(i) => left.remove(i),
            None => l[0],
        }
    });
    assert_eq!(life(&g)[1], before - 1);
    assert_eq!((g.obj(a).damage, g.obj(b).damage), (1, 1));
}

#[test]
fn perilous_myr_deals_two_when_it_dies() {
    supported("Perilous Myr");
    let mut g = game2();
    let c = put(&mut g, 0, "Perilous Myr");
    let before = life(&g)[1];
    murder(&mut g, c, want(vec![face(1)]));
    assert_eq!(life(&g)[1], before - 2);
}

#[test]
fn oversoul_of_dusk_cant_be_targeted_by_red() {
    supported("Oversoul of Dusk");
    let mut g = game2();
    let c = put(&mut g, 1, "Oversoul of Dusk");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Strangle");
    act(&mut g, Action::Cast(s));
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && !offered.contains(&c));
}

#[test]
fn haazda_marshal_makes_a_lifelink_soldier_on_battalion() {
    supported("Haazda Marshal");
    let mut g = game2();
    let c = put(&mut g, 0, "Haazda Marshal");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[c, a, b], 1, first);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!(pt(&g, s[0]), (1, 1));
    assert!(g.colors_of(s[0])[0] && g.keywords(s[0]).has(Keywords::LIFELINK));
}

#[test]
fn felonious_rage_pumps_and_leaves_a_detective_if_it_dies() {
    supported("Felonious Rage");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Felonious Rage");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (4, 2));
    assert!(g.keywords(bear).has(Keywords::HASTE));
    murder(&mut g, bear, first);
    let d = tokens(&g, 0, "Detective");
    assert_eq!(d.len(), 1);
    assert_eq!(pt(&g, d[0]), (2, 2));
    assert_eq!(g.colors_of(d[0]), [true, true, false, false, false]);
}

#[test]
fn thieving_magpie_draws_when_it_hits_any_opponent() {
    supported("Thieving Magpie");
    let mut g = multi(4);
    let c = put(&mut g, 0, "Thieving Magpie");
    let before = hand_len(&g, 0);
    attack_with(&mut g, &[c], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g)[2], 39);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn adventurous_impulse_may_take_a_creature_or_land() {
    supported("Adventurous Impulse");
    let mut g = game2();
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let strangle = g.add_card(0, cid("Strangle"), Zone::Library);
    let c = hand(&mut g, 0, "Adventurous Impulse");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in &l {
            if let Action::Pick(x) = a {
                offered.push(*x);
            }
        }
        if l.contains(&Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            l[0]
        }
    });
    assert!(!offered.contains(&strangle) || zone(&g, strangle) == Zone::Library);
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(zone(&g, strangle), Zone::Library);
    assert_ne!(g.players[0].library.last(), Some(&strangle), "to the bottom");
}

#[test]
fn rustvine_cultivator_stores_oil_to_untap_a_land() {
    supported("Rustvine Cultivator");
    let mut g = game2();
    let c = put(&mut g, 0, "Rustvine Cultivator");
    let forest = put(&mut g, 0, "Forest");
    assert!(
        !activations(&g, c).contains(&Action::Activate(c, 1)),
        "no oil yet"
    );
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).kind_counters, 1);
    g.objects[c.0 as usize].tapped = false;
    g.objects[forest.0 as usize].tapped = true;
    act(&mut g, Action::Activate(c, 1));
    run(&mut g, want(vec![at(forest)]));
    assert!(!g.obj(forest).tapped);
    assert_eq!(g.obj(c).kind_counters, 0);
}

#[test]
fn arcbound_reclaimer_puts_an_artifact_on_top_for_a_counter() {
    supported("Arcbound Reclaimer");
    let mut g = game2();
    let c = hand(&mut g, 0, "Arcbound Reclaimer");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 2);
    let pendant = graveyard(&mut g, 0, "Darksteel Pendant");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(pendant)]));
    assert_eq!(g.players[0].library.last(), Some(&pendant));
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn agent_of_erebos_exiles_any_players_graveyard() {
    supported("Agent of Erebos");
    let mut g = multi(4);
    let far = graveyard(&mut g, 2, "Grizzly Bears");
    let next = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Agent of Erebos");
    cast_with(&mut g, c, want(vec![face(2)]));
    assert_eq!(zone(&g, far), Zone::Exile);
    assert_eq!(zone(&g, next), Zone::Graveyard);
}

#[test]
fn just_the_wind_bounces_and_has_madness() {
    supported("Just the Wind");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Just the Wind");
    let bt = hand(&mut g, 0, "Bitter Triumph");
    let victim = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastWith(bt, c));
    act(&mut g, Action::Target(obj(victim)));
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        act(
            &mut g,
            if l.contains(&Action::PassPriority) {
                Action::PassPriority
            } else {
                l[0]
            },
        );
    }
    assert_eq!(zone(&g, c), Zone::Exile);
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, want(vec![at(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Hand);
}

#[test]
fn foggy_nelson_counters_and_hexproofs_another_creature() {
    supported("Foggy Nelson, On Retainer");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Foggy Nelson, On Retainer");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        want(vec![at(bear)])(g)
    });
    assert!(!offered.contains(&c), "another");
    assert_eq!(g.obj(bear).counters, 1);
    assert!(g.keywords(bear).has(Keywords::HEXPROOF));
}

// ---- Batch 6 ----

#[test]
fn thundersteel_colossus_becomes_a_creature_when_crewed() {
    supported("Thundersteel Colossus");
    let mut g = game2();
    let v = put(&mut g, 0, "Thundersteel Colossus");
    let crew = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    assert!(!object_targets(&g).contains(&v), "not a creature yet");
    act(&mut g, Action::Target(obj(crew)));
    settle(&mut g);
    let other = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(v, 0, other));
    settle(&mut g);
    assert!(g.obj(other).tapped);
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    assert!(object_targets(&g).contains(&v), "crewed");
}

#[test]
fn hope_ender_coatl_taxes_an_opponents_spell_as_its_cast() {
    supported("Hope-Ender Coatl");
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let mercy = hand(&mut g, 1, "Angel's Mercy");
    let c = hand(&mut g, 0, "Hope-Ender Coatl");
    let before = life(&g)[1];
    act(&mut g, Action::Cast(mercy));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(g.colors_of(c) == [false; 5], "devoid");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(mercy), Action::No]));
    assert_eq!(zone(&g, mercy), Zone::Graveyard);
    assert_eq!(life(&g)[1], before, "countered");
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn ferocification_gives_menace_and_haste_at_combat() {
    supported("Ferocification");
    let mut g = game2();
    put(&mut g, 0, "Ferocification");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let mut guard = 0;
    while !g.legal_actions().contains(&Action::Mode(1)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Mode(1));
    run(&mut g, want(vec![at(bear)]));
    assert!(g.keywords(bear).has(Keywords::MENACE) && g.keywords(bear).has(Keywords::HASTE));
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn case_of_the_crimson_pulse_loots_then_refills_once_solved() {
    supported("Case of the Crimson Pulse");
    let mut g = game2();
    let c = hand(&mut g, 0, "Case of the Crimson Pulse");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before - 1 - 1 + 2);
    let cards: Vec<ObjId> = g.players[0].hand.clone();
    for x in cards {
        g.move_card(x, Zone::Graveyard);
    }
    turn_of(&mut g, 5, 0);
    assert_eq!(hand_len(&g, 0), 3, "two in the upkeep, one in the draw step");
}

#[test]
fn contact_other_plane_draws_two_or_three() {
    supported("Contact Other Plane");
    let mut g = game2();
    let c = hand(&mut g, 0, "Contact Other Plane");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    let drawn = hand_len(&g, 0) + 1 - before;
    assert!(drawn == 2 || drawn == 3, "drew {drawn}");
}

#[test]
fn bosk_banneret_discounts_treefolk_and_shaman_spells() {
    supported("Bosk Banneret");
    let mut g = game_with(2, 0);
    let forest = put(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Bosk Banneret");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "{{1}}{{G}} with one land"
    );
    put(&mut g, 0, "Bosk Banneret");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "{{G}}: once, not twice"
    );
    cast_with(&mut g, c, first);
    assert!(g.obj(forest).tapped);
}
