//! Mac lane GU: the missing cards of Adam's Gears of Urza (Urza, Chief Artificer, NL 5). Engine
//! pieces in game/lp_gu.rs.
//!
//! Parked (not scripted, so not in PG_LP_GU_SCRIPTED): Mindslaver (controlling another player's
//! turn, CR 722, as Emrakul) and Mycosynth Lattice (every permanent an artifact, every card
//! colorless in every zone, any-color mana for all players: a large engine-wide change).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3,
/// five of each basic for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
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

/// A card at the bottom of `p`'s library (the draw step doesn't draw it).
fn library_card(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    g.players[p].library.rotate_right(1);
    c
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        act(g, a);
    }
}

/// `p`'s tokens named `name`.
fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == name)
        .collect()
}

/// Player 0 declares these attackers at the player, then finishes; to the first priority after.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// The index of `id`'s activated ability whose effects match `pred`.
fn ability(g: &Game, id: ObjId, pred: impl Fn(&bolt_core::Activated) -> bool) -> usize {
    g.def_of(id).activated.iter().position(pred).expect("the ability")
}

/// A Commander table where player 0 has only the permanents named (no lands), at their first main
/// phase on turn 3; player 1 keeps five of each basic.
fn bare(names: &[&str]) -> (Game, Vec<ObjId>) {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            put(&mut g, 1, land);
        }
    }
    let ids = names.iter().map(|n| put(&mut g, 0, n)).collect();
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    (g, ids)
}

fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().contains(&Action::Cast(c))
}

#[test]
fn every_lane_lp_gu_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_GU_SCRIPTED {
        supported(name);
    }
}

// ---- artifact lands ----

#[test]
fn artifact_lands_are_artifacts_and_tap_for_their_color() {
    let (g, ids) = bare(&[
        "Ancient Den",
        "Seat of the Synod",
        "Vault of Whispers",
        "Darksteel Citadel",
    ]);
    for &l in &ids {
        assert!(
            g.types_of(l).artifact && g.types_of(l).land,
            "{}",
            g.def_of(l).name
        );
    }
    let colors = |i: usize| g.def_of(ids[i]).mana.expect("a mana ability").colors;
    assert_eq!(colors(0), [true, false, false, false, false]);
    assert_eq!(colors(1), [false, true, false, false, false]);
    assert_eq!(colors(2), [false, false, true, false, false]);
    assert!(g.def_of(ids[3]).mana.unwrap().colorless);
    assert!(
        g.keywords(ids[3]).has(Keywords::INDESTRUCTIBLE),
        "Darksteel Citadel"
    );
}

#[test]
fn bridges_enter_tapped_are_indestructible_and_tap_for_either_color() {
    let mut g = table();
    for (name, colors) in [
        ("Goldmire Bridge", [true, false, true, false, false]),
        ("Mistvault Bridge", [false, true, true, false, false]),
        ("Razortide Bridge", [true, true, false, false, false]),
    ] {
        let b = hand(&mut g, 0, name);
        g.players[0].lands_played = 0;
        act(&mut g, Action::PlayLand(b));
        assert!(g.objects[b.0 as usize].tapped, "{name} enters tapped");
        assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE), "{name}");
        assert!(g.types_of(b).artifact, "{name}");
        assert_eq!(g.def_of(b).mana.unwrap().colors, colors, "{name}");
    }
}

#[test]
fn academy_ruins_puts_an_artifact_card_from_your_graveyard_on_top() {
    let mut g = table();
    let ruins = put(&mut g, 0, "Academy Ruins");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let n = ability(&g, ruins, |a| a.tap && !a.ability.targets.is_empty());
    act(&mut g, Action::Activate(ruins, n));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Target(obj(bears))),
        "not a nonartifact card"
    );
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].library.last(), Some(&ring), "on top of the library");
}

// ---- affinity, cast triggers, statics ----

#[test]
fn thought_monitor_has_affinity_for_artifacts_and_draws_two() {
    let (mut g, _) = bare(&[
        "Island",
        "Ornithopter",
        "Memnite",
        "Ornithopter",
        "Memnite",
        "Ornithopter",
    ]);
    let tm = hand(&mut g, 0, "Thought Monitor");
    assert!(!castable(&g, tm), "five artifacts: {{1}}{{U}} left, one Island");
    let (mut g, _) = bare(&[
        "Island",
        "Ornithopter",
        "Memnite",
        "Ornithopter",
        "Memnite",
        "Ornithopter",
        "Memnite",
    ]);
    let tm = hand(&mut g, 0, "Thought Monitor");
    assert!(castable(&g, tm), "six artifacts: {{U}}");
    let before = g.players[0].hand.len();
    play(&mut g, tm, &[]);
    assert!(g.keywords(tm).has(Keywords::FLYING));
    assert_eq!(g.players[0].hand.len(), before - 1 + 2, "draws two");
}

fn play(g: &mut Game, c: ObjId, answers: &[Action]) {
    act(g, Action::Cast(c));
    resolve_all(g, answers);
}

#[test]
fn vedalken_archmage_draws_on_artifact_spells_only() {
    let mut g = table();
    put(&mut g, 0, "Vedalken Archmage");
    let ring = hand(&mut g, 0, "Sol Ring");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let n = g.players[0].hand.len();
    play(&mut g, ring, &[]);
    assert_eq!(g.players[0].hand.len(), n - 1 + 1, "Sol Ring: one card drawn");
    play(&mut g, bears, &[]);
    assert_eq!(g.players[0].hand.len(), n - 2 + 1, "Grizzly Bears: none");
}

#[test]
fn chief_of_the_foundry_pumps_other_artifact_creatures() {
    let mut g = table();
    let chief = put(&mut g, 0, "Chief of the Foundry");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Ornithopter");
    assert_eq!((g.power(memnite), g.toughness(memnite)), (2, 2));
    assert_eq!((g.power(chief), g.toughness(chief)), (2, 3), "not itself");
    assert_eq!(g.power(bears), 2, "not a nonartifact creature");
    assert_eq!(g.power(theirs), 0, "not an opponent's");
}

#[test]
fn filigree_attendant_power_counts_your_artifacts() {
    let mut g = table();
    let fa = put(&mut g, 0, "Filigree Attendant");
    assert_eq!((g.power(fa), g.toughness(fa)), (1, 3), "itself");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Mind Stone");
    assert_eq!((g.power(fa), g.toughness(fa)), (2, 3), "yours only");
    assert!(g.keywords(fa).has(Keywords::FLYING));
}

#[test]
fn master_of_etherium_counts_artifacts_and_pumps_others() {
    let mut g = table();
    let m = put(&mut g, 0, "Master of Etherium");
    let memnite = put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Sol Ring");
    assert_eq!(
        (g.power(m), g.toughness(m)),
        (3, 3),
        "three artifacts, no self-pump"
    );
    assert_eq!((g.power(memnite), g.toughness(memnite)), (2, 2));
}

#[test]
fn etched_champion_has_protection_from_each_color_with_metalcraft() {
    let mut g = table();
    let ec = put(&mut g, 0, "Etched Champion");
    put(&mut g, 0, "Sol Ring");
    assert_eq!(g.protection(ec), [false; 5], "two artifacts");
    put(&mut g, 0, "Mind Stone");
    assert_eq!(g.protection(ec), [true; 5], "three artifacts");
    // An opponent's Lightning Bolt can't target it.
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(!g.legal_actions().contains(&Action::Target(obj(ec))));
}

#[test]
fn shimmer_dragon_hexproof_with_four_artifacts_and_taps_two_to_draw() {
    let mut g = table();
    let dragon = put(&mut g, 0, "Shimmer Dragon");
    let a: Vec<ObjId> = ["Sol Ring", "Mind Stone", "Arcane Signet"]
        .iter()
        .map(|n| put(&mut g, 0, n))
        .collect();
    assert!(!g.keywords(dragon).has(Keywords::HEXPROOF), "three artifacts");
    let d = put(&mut g, 0, "Memnite");
    assert!(g.keywords(dragon).has(Keywords::HEXPROOF), "four artifacts");
    let n = ability(&g, dragon, |a| a.tap_named_count == 2);
    let offered: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|x| matches!(x, Action::ActivateWith(s, m, _) if *s == dragon && *m == n))
        .collect();
    assert_eq!(
        offered.len(),
        4,
        "each artifact, never the Dragon or a land: {offered:?}"
    );
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(dragon, n, a[0]));
    assert!(matches!(decision(&g), Decision::TapNamedForCost { .. }));
    act(&mut g, Action::Pick(d));
    resolve_all(&mut g, &[]);
    assert!(g.objects[a[0].0 as usize].tapped && g.objects[d.0 as usize].tapped);
    assert!(!g.objects[a[1].0 as usize].tapped);
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
}

#[test]
fn digsite_engineer_may_pay_two_for_a_construct() {
    let mut g = table();
    put(&mut g, 0, "Digsite Engineer");
    let ring = hand(&mut g, 0, "Sol Ring");
    let stone = hand(&mut g, 0, "Mind Stone");
    play(&mut g, ring, &[Action::No]);
    assert!(tokens(&g, 0, "Construct").is_empty(), "declined");
    play(&mut g, stone, &[Action::Yes]);
    let c = tokens(&g, 0, "Construct");
    assert_eq!(c.len(), 1, "paid {{2}}");
    // Sol Ring, Mind Stone and itself: 3/3.
    assert_eq!((g.power(c[0]), g.toughness(c[0])), (3, 3));
}

#[test]
fn vedalken_humiliator_with_metalcraft_shrinks_opponents_creatures_until_end_of_turn() {
    let mut g = table();
    let h = put(&mut g, 0, "Vedalken Humiliator");
    let angel = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    for n in ["Sol Ring", "Mind Stone", "Arcane Signet"] {
        put(&mut g, 0, n);
    }
    attack_with(&mut g, &[h]);
    resolve_all(&mut g, &[]);
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 1));
    assert!(!g.keywords(angel).has(Keywords::FLYING), "loses all abilities");
    assert_eq!(g.power(mine), 2, "yours are untouched");
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!((g.power(angel), g.toughness(angel)), (4, 4), "until end of turn");
}

#[test]
fn vedalken_humiliator_without_metalcraft_does_nothing() {
    let mut g = table();
    let h = put(&mut g, 0, "Vedalken Humiliator");
    let angel = put(&mut g, 1, "Serra Angel");
    put(&mut g, 0, "Sol Ring");
    attack_with(&mut g, &[h]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.power(angel), 4);
}

#[test]
fn unbreakable_formation_in_main_phase_adds_counters_and_vigilance() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Typhoid Rats");
    let uf = hand(&mut g, 0, "Unbreakable Formation");
    play(&mut g, uf, &[]);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE) && g.keywords(bears).has(Keywords::VIGILANCE));
    assert_eq!(g.power(bears), 3, "a +1/+1 counter");
    assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn unbreakable_formation_outside_main_phase_only_grants_indestructible() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let uf = hand(&mut g, 0, "Unbreakable Formation");
    // Cast in player 1's turn.
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    act(&mut g, Action::PassPriority); // to player 0
    act(&mut g, Action::Cast(uf));
    resolve_all(&mut g, &[]);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(bears).has(Keywords::VIGILANCE));
    assert_eq!(g.power(bears), 2, "no counter");
}
