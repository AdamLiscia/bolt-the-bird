//! Mac lane GU: the missing cards of Adam's Gears of Urza (Urza, Chief Artificer, NL 5). Engine
//! pieces in game/lp_gu.rs.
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

// ---- batch 2 ----

#[test]
fn darksteel_forge_makes_your_artifacts_indestructible() {
    let mut g = table();
    let forge = put(&mut g, 0, "Darksteel Forge");
    let ring = put(&mut g, 0, "Sol Ring");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Mind Stone");
    for a in [forge, ring, memnite] {
        assert!(
            g.keywords(a).has(Keywords::INDESTRUCTIBLE),
            "{}",
            g.def_of(a).name
        );
    }
    assert!(
        !g.keywords(bears).has(Keywords::INDESTRUCTIBLE),
        "not a nonartifact"
    );
    assert!(
        !g.keywords(theirs).has(Keywords::INDESTRUCTIBLE),
        "not an opponent's"
    );
    let wrath = hand(&mut g, 0, "Wrath of God");
    play(&mut g, wrath, &[]);
    assert_eq!(
        g.objects[memnite.0 as usize].zone,
        Zone::Battlefield,
        "survives a wrath"
    );
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Graveyard);
}

#[test]
fn indomitable_archangel_gives_your_artifacts_shroud_with_metalcraft() {
    let mut g = table();
    put(&mut g, 0, "Indomitable Archangel");
    let ring = put(&mut g, 0, "Sol Ring");
    let stone = put(&mut g, 0, "Mind Stone");
    assert!(!g.keywords(ring).has(Keywords::SHROUD), "two artifacts");
    put(&mut g, 0, "Arcane Signet");
    assert!(g.keywords(ring).has(Keywords::SHROUD) && g.keywords(stone).has(Keywords::SHROUD));
    let theirs = put(&mut g, 1, "Ornithopter");
    assert!(!g.keywords(theirs).has(Keywords::SHROUD));
}

#[test]
fn urza_has_affinity_for_artifact_creatures_grants_menace_and_makes_a_construct() {
    // {3}{W}{U}{B}: three artifact creatures pay the generic part; Sol Ring isn't a creature.
    let (mut g, _) = bare(&["Plains", "Island", "Swamp", "Memnite", "Ornithopter", "Sol Ring"]);
    let urza = hand(&mut g, 0, "Urza, Chief Artificer");
    // Two artifact creatures leave {1}{W}{U}{B}: Sol Ring's {C}{C} pays the {1}.
    assert!(castable(&g, urza), "{{1}}{{W}}{{U}}{{B}} with Sol Ring");
    let (mut g, ids) = bare(&[
        "Plains",
        "Island",
        "Swamp",
        "Memnite",
        "Ornithopter",
        "Mind Stone",
    ]);
    let urza = hand(&mut g, 0, "Urza, Chief Artificer");
    assert!(castable(&g, urza), "Mind Stone pays the last {{1}}");
    g.objects[ids[5].0 as usize].tapped = true;
    assert!(!castable(&g, urza), "only two artifact creatures and three lands");
    let (mut g, ids) = bare(&[
        "Plains",
        "Island",
        "Swamp",
        "Memnite",
        "Ornithopter",
        "Solemn Simulacrum",
    ]);
    let urza = hand(&mut g, 0, "Urza, Chief Artificer");
    assert!(castable(&g, urza), "three artifact creatures: {{W}}{{U}}{{B}}");
    play(&mut g, urza, &[]);
    assert!(
        g.keywords(ids[3]).has(Keywords::MENACE),
        "artifact creatures have menace"
    );
    assert!(!g.keywords(urza).has(Keywords::MENACE), "Urza isn't an artifact");
    advance(&mut g, |g| g.step == Step::End);
    resolve_all(&mut g, &[]);
    let c = tokens(&g, 0, "Construct");
    assert_eq!(c.len(), 1, "a Construct at your end step");
    // Memnite, Ornithopter, Simulacrum, the Construct: 4/4.
    assert_eq!((g.power(c[0]), g.toughness(c[0])), (4, 4));
    assert!(g.keywords(c[0]).has(Keywords::MENACE));
}

#[test]
fn glimmervoid_is_sacrificed_at_an_end_step_without_artifacts() {
    let mut g = table();
    let gv = put(&mut g, 0, "Glimmervoid");
    assert_eq!(g.def_of(gv).mana.unwrap().colors, [true; 5]);
    put(&mut g, 0, "Sol Ring");
    advance(&mut g, |g| g.step == Step::End);
    resolve_all(&mut g, &[]);
    assert_eq!(
        g.objects[gv.0 as usize].zone,
        Zone::Battlefield,
        "an artifact: kept"
    );
    // The opponent's end step counts too ("the end step"): with no artifacts left, it goes.
    let mut g = table();
    let gv = put(&mut g, 0, "Glimmervoid");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::End);
    resolve_all(&mut g, &[]);
    assert_eq!(g.objects[gv.0 as usize].zone, Zone::Graveyard);
}

#[test]
fn scourglass_only_in_your_upkeep_destroys_all_but_artifacts_and_lands() {
    let mut g = table();
    let sg = put(&mut g, 0, "Scourglass");
    let n = ability(&g, sg, |a| a.sacrifice_self);
    assert!(
        !g.legal_actions().contains(&Action::Activate(sg, n)),
        "not in the main phase"
    );
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let memnite = put(&mut g, 1, "Memnite");
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Upkeep && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::Activate(sg, n));
    resolve_all(&mut g, &[]);
    assert_eq!(g.objects[sg.0 as usize].zone, Zone::Graveyard, "sacrificed");
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[angel.0 as usize].zone, Zone::Graveyard);
    assert_eq!(
        g.objects[memnite.0 as usize].zone,
        Zone::Battlefield,
        "an artifact stays"
    );
    assert!(g.permanents(0).any(|c| g.types_of(c).land), "lands stay");
}

#[test]
fn steel_overseer_counters_each_artifact_creature_you_control() {
    let mut g = table();
    let so = put(&mut g, 0, "Steel Overseer");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Ornithopter");
    act(&mut g, Action::Activate(so, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.power(so), 2, "itself too");
    assert_eq!(g.power(memnite), 2);
    assert_eq!(g.power(bears), 2, "not a nonartifact creature");
    assert_eq!(g.power(theirs), 0);
}

#[test]
fn memnarch_makes_a_permanent_an_artifact_for_good_and_steals_artifacts() {
    let mut g = table();
    let m = put(&mut g, 0, "Memnarch");
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Activate(m, 0));
    act(&mut g, Action::Target(obj(angel)));
    resolve_all(&mut g, &[]);
    assert!(g.types_of(angel).artifact && g.types_of(angel).creature);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(g.types_of(angel).artifact, "it lasts indefinitely");
    // Back on player 0's turn: take it.
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    act(&mut g, Action::Activate(m, 1));
    act(&mut g, Action::Target(obj(angel)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.objects[angel.0 as usize].controller, 0, "gained control");
    advance(&mut g, |g| g.turn == 6 && g.step == Step::Main1);
    assert_eq!(g.objects[angel.0 as usize].controller, 0, "for good");
}

#[test]
fn memnarchs_artifact_type_ends_when_the_permanent_changes_zones() {
    let mut g = table();
    let m = put(&mut g, 0, "Memnarch");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert!(g.types_of(bears).artifact);
    let wrath = hand(&mut g, 0, "Wrath of God");
    play(&mut g, wrath, &[]);
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Graveyard);
    assert!(!g.types_of(bears).artifact, "a new object (CR 400.7)");
}

#[test]
fn march_of_progress_copies_the_target_or_overloaded_each_artifact_creature() {
    let mut g = table();
    let memnite = put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Ornithopter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Solemn Simulacrum");
    let m = hand(&mut g, 0, "March of Progress");
    act(&mut g, Action::Cast(m));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Target(obj(bears))),
        "not a nonartifact creature"
    );
    assert!(!legal.contains(&Action::Target(obj(theirs))), "not an opponent's");
    act(&mut g, Action::Target(obj(memnite)));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Memnite").len(), 1);
    assert!(tokens(&g, 0, "Ornithopter").is_empty());
    // Overloaded: every artifact creature you control, the Memnite token included.
    let m = hand(&mut g, 0, "March of Progress");
    act(&mut g, Action::CastKicked(m));
    resolve_all(&mut g, &[]);
    assert_eq!(
        tokens(&g, 0, "Memnite").len(),
        3,
        "the card and the token each copied"
    );
    assert_eq!(tokens(&g, 0, "Ornithopter").len(), 1);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
    assert!(tokens(&g, 0, "Solemn Simulacrum").is_empty());
}

#[test]
fn arcum_dagsson_controller_sacrifices_and_may_search_a_noncreature_artifact() {
    let mut g = table();
    let arcum = put(&mut g, 0, "Arcum Dagsson");
    let memnite = put(&mut g, 0, "Memnite");
    let ring = library_card(&mut g, 0, "Sol Ring");
    let ballista = library_card(&mut g, 0, "Walking Ballista");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(arcum, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(bears))),
        "artifact creatures only"
    );
    act(&mut g, Action::Target(obj(memnite)));
    advance(&mut g, |g| g.decision.is_some());
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(ring)), "a noncreature artifact");
    assert!(
        !legal.contains(&Action::Pick(ballista)),
        "not an artifact creature"
    );
    assert!(legal.contains(&Action::No), "may");
    act(&mut g, Action::Pick(ring));
    resolve_all(&mut g, &[]);
    assert_eq!(g.objects[memnite.0 as usize].zone, Zone::Graveyard, "sacrificed");
    assert_eq!(g.objects[ring.0 as usize].zone, Zone::Battlefield);
}

#[test]
fn arcum_dagsson_on_an_opponents_creature_lets_them_search() {
    let mut g = table();
    let arcum = put(&mut g, 0, "Arcum Dagsson");
    let theirs = put(&mut g, 1, "Memnite");
    act(&mut g, Action::Activate(arcum, 0));
    act(&mut g, Action::Target(obj(theirs)));
    advance(&mut g, |g| g.decision.is_some());
    assert!(
        matches!(g.pending, Pending::Decide(1)),
        "their search: {:?}",
        g.pending
    );
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert_eq!(g.objects[theirs.0 as usize].zone, Zone::Graveyard);
}

// ---- batch 3: the player's picks ----

#[test]
fn metalworker_adds_two_colorless_per_artifact_card_the_player_reveals() {
    let mut g = table();
    let mw = put(&mut g, 0, "Metalworker");
    let ring = hand(&mut g, 0, "Sol Ring");
    let stone = hand(&mut g, 0, "Mind Stone");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(mw, 0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(ring)) && legal.contains(&Action::Pick(stone)));
    assert!(!legal.contains(&Action::Pick(bears)), "artifact cards only");
    assert!(!legal.contains(&Action::Yes), "nothing chosen yet");
    act(&mut g, Action::Pick(ring));
    assert!(!g.legal_actions().contains(&Action::Pick(ring)), "not twice");
    act(&mut g, Action::Yes); // reveals only Sol Ring
    assert_eq!(g.players[0].pool.len(), 2, "{{C}}{{C}}");
    assert!(g.players[0].pool.iter().all(|m| m.colorless));
    assert!(g.items.is_empty(), "a mana ability: no stack");
    assert_eq!(g.objects[ring.0 as usize].zone, Zone::Hand, "revealed, not moved");
}

#[test]
fn metalworker_reveals_two_or_none() {
    let mut g = table();
    let mw = put(&mut g, 0, "Metalworker");
    let ring = hand(&mut g, 0, "Sol Ring");
    let stone = hand(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(mw, 0));
    act(&mut g, Action::Pick(stone));
    act(&mut g, Action::Pick(ring));
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].pool.len(), 4);
    let mut g = table();
    let mw = put(&mut g, 0, "Metalworker");
    hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(mw, 0));
    act(&mut g, Action::No);
    assert!(g.players[0].pool.is_empty(), "revealed none");
    assert!(g.objects[mw.0 as usize].tapped);
}

#[test]
fn myr_battlesphere_makes_four_myr_and_taps_the_chosen_ones_when_attacking() {
    let mut g = table();
    let mbs = hand(&mut g, 0, "Myr Battlesphere");
    play(&mut g, mbs, &[]);
    let myr = tokens(&g, 0, "Myr");
    assert_eq!(myr.len(), 4);
    assert!(myr
        .iter()
        .all(|&m| g.types_of(m).artifact && g.types_of(m).creature && g.power(m) == 1));
    for &c in myr.iter().chain([&mbs]) {
        g.objects[c.0 as usize].since_turn = 0; // no summoning sickness
    }
    let opp = g.players[1].life;
    attack_with(&mut g, &[mbs, myr[0]]);
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::LpGuTapMyr { .. }))
    });
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Pick(myr[0])),
        "an attacking Myr is tapped"
    );
    assert!(
        !legal.contains(&Action::Pick(mbs)),
        "the Battlesphere itself is tapped"
    );
    assert!(legal.contains(&Action::Pick(myr[1])));
    act(&mut g, Action::Pick(myr[1]));
    act(&mut g, Action::Pick(myr[2]));
    act(&mut g, Action::Yes);
    assert!(g.objects[myr[1].0 as usize].tapped && g.objects[myr[2].0 as usize].tapped);
    assert!(!g.objects[myr[3].0 as usize].tapped, "not chosen");
    assert_eq!(g.power(mbs), 6, "+2/+0");
    assert_eq!(g.players[1].life, opp - 2, "2 damage to the defending player");
}

#[test]
fn myr_battlesphere_may_tap_none() {
    let mut g = table();
    let mbs = put(&mut g, 0, "Myr Battlesphere");
    let m = put(&mut g, 0, "Memnite"); // a Construct, not a Myr
    let opp = g.players[1].life;
    attack_with(&mut g, &[mbs]);
    resolve_all(&mut g, &[]); // no untapped Myr: no question
    assert_eq!(g.power(mbs), 4);
    assert!(!g.objects[m.0 as usize].tapped);
    assert_eq!(g.players[1].life, opp);
}

#[test]
fn muzzio_looks_at_greatest_artifact_mana_value_and_may_put_an_artifact() {
    let mut g = table();
    let mz = put(&mut g, 0, "Muzzio, Visionary Architect");
    put(&mut g, 0, "Mind Stone"); // mana value 2
    put(&mut g, 0, "Sol Ring"); // 1
                                // Top of the library, top first: Grizzly Bears, Solemn Simulacrum, (then) Ornithopter.
    let orni = g.add_card(0, cid("Ornithopter"), Zone::Library);
    let solemn = g.add_card(0, cid("Solemn Simulacrum"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    act(&mut g, Action::Activate(mz, 0));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
    let Decision::LookPick { cards, .. } = decision(&g) else {
        unreachable!()
    };
    assert_eq!(cards.len(), 2, "X = 2: {cards:?}");
    assert!(!cards.contains(&orni));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Pick(bears)), "artifact cards only");
    assert!(legal.contains(&Action::No), "may");
    act(&mut g, Action::Pick(solemn));
    resolve_all(&mut g, &[Action::No]); // Solemn's own "may search" trigger
    assert_eq!(g.objects[solemn.0 as usize].zone, Zone::Battlefield);
    assert_eq!(
        g.players[0].library.first(),
        Some(&bears),
        "the rest on the bottom"
    );
}

#[test]
fn muzzio_puts_the_rest_on_the_bottom_in_the_players_order() {
    let mut g = table();
    let mz = put(&mut g, 0, "Muzzio, Visionary Architect");
    put(&mut g, 0, "Mind Stone"); // mana value 2
    let a = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let b = g.add_card(0, cid("Typhoid Rats"), Zone::Library);
    act(&mut g, Action::Activate(mz, 0));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
    act(&mut g, Action::No);
    assert!(
        matches!(decision(&g), Decision::BottomOrder { .. }),
        "the player orders them"
    );
    act(&mut g, Action::Pick(b));
    if g.decision.is_some() {
        act(&mut g, Action::Pick(a));
    }
    resolve_all(&mut g, &[]);
    // Each goes under the one before: Typhoid Rats first, then Grizzly Bears beneath it.
    assert_eq!(&g.players[0].library[..2], &[a, b]);
}

// ---- Emergency Regeneration, Cybermen Squadron ----

#[test]
fn emergency_regeneration_protects_your_artifacts_until_end_of_turn() {
    let mut g = table();
    let memnite = put(&mut g, 0, "Memnite");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let er = hand(&mut g, 0, "Emergency Regeneration");
    play(&mut g, er, &[]);
    for a in [memnite, ring] {
        assert!(g.keywords(a).has(Keywords::HEXPROOF) && g.keywords(a).has(Keywords::INDESTRUCTIBLE));
    }
    assert!(
        !g.keywords(bears).has(Keywords::INDESTRUCTIBLE),
        "not a nonartifact"
    );
    // Cast on the opponent's turn: their targeted spell can't target the artifact, only the Bears.
    let mut g2 = table();
    let memnite = put(&mut g2, 0, "Memnite");
    let bears = put(&mut g2, 0, "Grizzly Bears");
    g2.start_turn(4, 1);
    advance(&mut g2, |g| g.step == Step::Main1);
    act(&mut g2, Action::PassPriority);
    let er = hand(&mut g2, 0, "Emergency Regeneration");
    act(&mut g2, Action::Cast(er));
    resolve_all(&mut g2, &[]);
    let bolt = hand(&mut g2, 1, "Lightning Bolt");
    act(&mut g2, Action::Cast(bolt));
    let legal = g2.legal_actions();
    assert!(
        !legal.contains(&Action::Target(obj(memnite))),
        "hexproof from their spell"
    );
    assert!(legal.contains(&Action::Target(obj(bears))));
    act(&mut g2, Action::Target(obj(bears)));
    resolve_all(&mut g2, &[]);
    // A destroy-all spell leaves the artifact.
    let wrath = hand(&mut g2, 1, "Wrath of God");
    g2.start_turn(5, 1);
    advance(&mut g2, |g| g.step == Step::Main1);
    let er = hand(&mut g2, 0, "Emergency Regeneration");
    act(&mut g2, Action::PassPriority);
    act(&mut g2, Action::Cast(er));
    resolve_all(&mut g2, &[]);
    let bears2 = put(&mut g2, 0, "Grizzly Bears");
    act(&mut g2, Action::Cast(wrath));
    resolve_all(&mut g2, &[]);
    assert_eq!(
        g2.objects[memnite.0 as usize].zone,
        Zone::Battlefield,
        "indestructible"
    );
    assert_eq!(g2.objects[bears2.0 as usize].zone, Zone::Graveyard);
}

#[test]
fn cybermen_squadron_is_a_five_five_that_attacks_normally() {
    let mut g = table();
    let cs = put(&mut g, 0, "Cybermen Squadron");
    let memnite = put(&mut g, 0, "Memnite");
    assert_eq!((g.power(cs), g.toughness(cs)), (5, 5));
    let opp = g.players[1].life;
    attack_with(&mut g, &[cs, memnite]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, opp - 6, "no myriad copies with one opponent");
    assert!(tokens(&g, 0, "Cybermen Squadron").is_empty() && tokens(&g, 0, "Memnite").is_empty());
}

// ---- engine-wide: artifact spell discounts (Etherium Sculptor, Foundry Inspector, Mycosynth Golem) ----

#[test]
fn etherium_sculptor_and_foundry_inspector_each_make_artifact_spells_cost_one_less() {
    // Solemn Simulacrum costs {4}: three lands pay it with one discount, two with both.
    let (mut g, _) = bare(&["Island", "Island", "Island", "Etherium Sculptor"]);
    let solemn = hand(&mut g, 0, "Solemn Simulacrum");
    let bears = hand(&mut g, 0, "Grizzly Bears"); // {1}{G}: no Forest, and not an artifact
    assert!(castable(&g, solemn), "{{3}} with one discount");
    assert!(!castable(&g, bears));
    let (mut g, _) = bare(&["Island", "Island", "Etherium Sculptor"]);
    let solemn = hand(&mut g, 0, "Solemn Simulacrum");
    assert!(!castable(&g, solemn), "{{3}} with two lands");
    let (mut g, _) = bare(&["Island", "Island", "Etherium Sculptor", "Foundry Inspector"]);
    let solemn = hand(&mut g, 0, "Solemn Simulacrum");
    assert!(castable(&g, solemn), "{{2}} with both");
    let ring = hand(&mut g, 0, "Sol Ring");
    play(&mut g, ring, &[]); // {1} - 2: free
    assert_eq!(g.objects[ring.0 as usize].zone, Zone::Battlefield);
    assert!(
        g.permanents(0)
            .filter(|&c| g.types_of(c).land)
            .all(|l| !g.objects[l.0 as usize].tapped),
        "paid nothing"
    );
}

#[test]
fn artifact_discounts_dont_reach_nonartifact_spells_or_the_opponent() {
    let (mut g, _) = bare(&["Forest", "Etherium Sculptor"]);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(!castable(&g, bears), "{{1}}{{G}} stays {{1}}{{G}}");
    // An opponent's Foundry Inspector doesn't make your artifact spells cheaper.
    let (mut g, _) = bare(&["Island", "Island", "Island"]);
    put(&mut g, 1, "Foundry Inspector");
    let solemn = hand(&mut g, 0, "Solemn Simulacrum");
    assert!(!castable(&g, solemn), "{{4}} with three lands");
}

#[test]
fn mycosynth_golem_gives_artifact_creature_spells_affinity_for_artifacts() {
    // Myr Battlesphere {7}: Golem + 4 more artifacts (5) leave {2}: two Islands.
    let (mut g, _) = bare(&[
        "Island",
        "Island",
        "Mycosynth Golem",
        "Sol Ring",
        "Mind Stone",
        "Arcane Signet",
        "Ornithopter",
    ]);
    for c in g.permanents(0).collect::<Vec<_>>() {
        if g.def_of(c).name != "Island" {
            g.objects[c.0 as usize].tapped = true; // their mana doesn't count
        }
    }
    let mbs = hand(&mut g, 0, "Myr Battlesphere");
    assert!(castable(&g, mbs), "{{7}} - 5 = {{2}}");
    let (mut g, _) = bare(&[
        "Island",
        "Mycosynth Golem",
        "Sol Ring",
        "Mind Stone",
        "Arcane Signet",
        "Ornithopter",
    ]);
    for c in g.permanents(0).collect::<Vec<_>>() {
        if g.def_of(c).name != "Island" {
            g.objects[c.0 as usize].tapped = true;
        }
    }
    let mbs = hand(&mut g, 0, "Myr Battlesphere");
    assert!(!castable(&g, mbs), "{{2}} left, one Island");
    let stone = hand(&mut g, 0, "Mind Stone");
    assert!(
        !castable(&g, stone),
        "a noncreature artifact spell gets no affinity: {{2}}"
    );
}

#[test]
fn mycosynth_golem_has_affinity_itself() {
    // {11}: ten artifacts and one Island.
    let mut names = vec!["Island"];
    names.extend(std::iter::repeat_n("Ornithopter", 10));
    let (mut g, _) = bare(&names);
    let golem = hand(&mut g, 0, "Mycosynth Golem");
    assert!(castable(&g, golem));
}

// ---- engine-wide: convoke for artifact spells (Chief Engineer) ----

#[test]
fn chief_engineer_lets_creatures_convoke_artifact_spells_only() {
    // Solemn Simulacrum {4}: one Island, Chief Engineer and two Bears tap for the other three.
    let (mut g, ids) = bare(&["Island", "Chief Engineer", "Grizzly Bears", "Grizzly Bears"]);
    let solemn = hand(&mut g, 0, "Solemn Simulacrum");
    assert!(castable(&g, solemn), "convoke pays {{3}}");
    let sorcery = hand(&mut g, 0, "Divination"); // {2}{U}: not an artifact, no convoke
    assert!(!castable(&g, sorcery));
    act(&mut g, Action::Cast(solemn));
    resolve_all(&mut g, &[Action::No]); // Solemn's may-search
    assert_eq!(g.objects[solemn.0 as usize].zone, Zone::Battlefield);
    assert!(
        ids.iter().all(|&c| g.objects[c.0 as usize].tapped),
        "the Island and three creatures tapped"
    );
}

#[test]
fn without_chief_engineer_artifact_spells_have_no_convoke() {
    let (mut g, _) = bare(&["Island", "Grizzly Bears", "Grizzly Bears", "Grizzly Bears"]);
    let solemn = hand(&mut g, 0, "Solemn Simulacrum");
    assert!(!castable(&g, solemn));
}

// ---- engine-wide: ward for other artifacts (Bronze Guardian) ----

/// Player 1 casts `spell` at `target` in their own main phase; then everything resolves with
/// `answers` (the ward payment question is theirs).
fn opponent_targets(g: &mut Game, spell: &str, target: ObjId, answers: &[Action]) -> ObjId {
    g.start_turn(4, 1);
    advance(g, |g| g.step == Step::Main1);
    let c = hand(g, 1, spell);
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(target)));
    resolve_all(g, answers);
    c
}

#[test]
fn bronze_guardian_double_strike_ward_and_power() {
    let mut g = table();
    let bg = put(&mut g, 0, "Bronze Guardian");
    assert!(g.keywords(bg).has(Keywords::DOUBLE_STRIKE));
    assert_eq!((g.power(bg), g.toughness(bg)), (1, 5), "itself");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Mind Stone");
    assert_eq!(g.power(bg), 2, "your artifacts only");
}

#[test]
fn bronze_guardian_gives_other_artifacts_ward_two() {
    let mut g = table();
    put(&mut g, 0, "Bronze Guardian");
    let memnite = put(&mut g, 0, "Memnite");
    // Player 1 doesn't pay {2}: the Bolt is countered.
    opponent_targets(&mut g, "Lightning Bolt", memnite, &[Action::No]);
    assert_eq!(
        g.objects[memnite.0 as usize].zone,
        Zone::Battlefield,
        "countered by ward"
    );
    // Paying {2} lets it resolve.
    let mut g = table();
    put(&mut g, 0, "Bronze Guardian");
    let memnite = put(&mut g, 0, "Memnite");
    opponent_targets(&mut g, "Lightning Bolt", memnite, &[Action::Yes]);
    assert_eq!(g.objects[memnite.0 as usize].zone, Zone::Graveyard);
}

#[test]
fn bronze_guardians_grant_skips_nonartifacts_and_your_own_spells() {
    let mut g = table();
    put(&mut g, 0, "Bronze Guardian");
    let bears = put(&mut g, 0, "Grizzly Bears");
    opponent_targets(&mut g, "Lightning Bolt", bears, &[]); // no ward question
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Graveyard);
    // Your own spell targeting your artifact: ward only triggers on an opponent's.
    let mut g = table();
    put(&mut g, 0, "Bronze Guardian");
    let memnite = put(&mut g, 0, "Memnite");
    let growth = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(growth));
    act(&mut g, Action::Target(obj(memnite)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.power(memnite), 4);
}

// ---- engine-wide: untap during other players' untap steps (Unwinding Clock) ----

#[test]
fn unwinding_clock_untaps_your_artifacts_in_the_opponents_untap_step() {
    let mut g = table();
    put(&mut g, 0, "Unwinding Clock");
    let ring = put(&mut g, 0, "Sol Ring");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    for c in [ring, memnite, bears] {
        g.objects[c.0 as usize].tapped = true;
    }
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    assert!(
        !g.objects[ring.0 as usize].tapped && !g.objects[memnite.0 as usize].tapped,
        "artifacts untap"
    );
    assert!(g.objects[bears.0 as usize].tapped, "a nonartifact stays tapped");
}

#[test]
fn unwinding_clock_doesnt_untap_the_opponents_artifacts_on_your_turn() {
    let mut g = table();
    put(&mut g, 0, "Unwinding Clock");
    let theirs = put(&mut g, 1, "Mind Stone");
    g.objects[theirs.0 as usize].tapped = true;
    // Player 1's own untap step untaps it; tapped again, player 0's untap step leaves it.
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    g.objects[theirs.0 as usize].tapped = true;
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Upkeep);
    assert!(g.objects[theirs.0 as usize].tapped, "not yours");
}

// ---- engine-wide: each player's first main phase (Blinkmoth Urn) ----

#[test]
fn blinkmoth_urn_gives_each_player_colorless_per_artifact_in_their_first_main_phase() {
    let mut g = table();
    put(&mut g, 0, "Blinkmoth Urn");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Mind Stone");
    // Player 1's turn: they add {C} for their one artifact.
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(
        !g.items.is_empty() || !g.players[1].pool.is_empty(),
        "the trigger"
    );
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].pool.len(), 1, "{{C}} for Mind Stone");
    assert!(g.players[1].pool.iter().all(|m| m.colorless));
    assert!(g.players[0].pool.is_empty());
    // Player 0's turn: two artifacts (the Urn and Sol Ring).
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].pool.len(), 2);
}

#[test]
fn blinkmoth_urn_tapped_does_nothing() {
    let mut g = table();
    let urn = put(&mut g, 0, "Blinkmoth Urn");
    put(&mut g, 1, "Mind Stone");
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    g.objects[urn.0 as usize].tapped = true;
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    resolve_all(&mut g, &[]);
    assert!(g.players[1].pool.is_empty());
}

// ---- engine-wide: casting restriction (Ethersworn Canonist) ----

#[test]
fn ethersworn_canonist_allows_one_nonartifact_spell_per_player_per_turn() {
    let mut g = table();
    put(&mut g, 0, "Ethersworn Canonist");
    let a = hand(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Typhoid Rats");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(castable(&g, a) && castable(&g, b));
    play(&mut g, a, &[]);
    assert!(!castable(&g, b), "a second nonartifact spell");
    assert!(castable(&g, ring), "artifact spells are fine");
    play(&mut g, ring, &[]);
    assert!(!castable(&g, b));
    // Next turn (player 1's) and then player 0's again: allowed once more.
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert!(castable(&g, b));
}

#[test]
fn ethersworn_canonist_counts_spells_cast_before_it_arrived() {
    let mut g = table();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let rats = hand(&mut g, 0, "Typhoid Rats");
    play(&mut g, bears, &[]);
    assert!(castable(&g, rats));
    let canonist = hand(&mut g, 0, "Ethersworn Canonist"); // an artifact spell
    play(&mut g, canonist, &[]);
    assert!(!castable(&g, rats), "Grizzly Bears was cast this turn");
}

#[test]
fn without_canonist_nonartifact_spells_are_unlimited() {
    let mut g = table();
    let a = hand(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Typhoid Rats");
    play(&mut g, a, &[]);
    assert!(castable(&g, b));
}

// ---- engine-wide: Losheel, Clockwork Scholar ----

#[test]
fn losheel_prevents_combat_damage_to_your_attacking_artifact_creatures() {
    let mut g = table();
    put(&mut g, 0, "Losheel, Clockwork Scholar");
    let solemn = put(&mut g, 0, "Solemn Simulacrum"); // 2/2 artifact creature
    let bears = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Serra Angel"); // 4/4
    let blocker2 = put(&mut g, 1, "Serra Angel");
    attack_with(&mut g, &[solemn, bears]);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
    act(
        &mut g,
        Action::Block {
            blocker,
            attacker: solemn,
        },
    );
    act(
        &mut g,
        Action::Block {
            blocker: blocker2,
            attacker: bears,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        g.objects[solemn.0 as usize].zone,
        Zone::Battlefield,
        "damage prevented"
    );
    assert_eq!(
        g.objects[bears.0 as usize].zone,
        Zone::Graveyard,
        "not an artifact"
    );
}

#[test]
fn losheel_doesnt_protect_blocking_artifact_creatures() {
    let mut g = table();
    put(&mut g, 0, "Losheel, Clockwork Scholar");
    let solemn = put(&mut g, 0, "Solemn Simulacrum");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
    act(
        &mut g,
        Action::Block {
            blocker: solemn,
            attacker: bears,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        g.objects[solemn.0 as usize].zone,
        Zone::Graveyard,
        "blocking, not attacking"
    );
}

#[test]
fn losheel_draws_once_each_turn_when_artifact_creatures_enter() {
    let mut g = table();
    put(&mut g, 0, "Losheel, Clockwork Scholar");
    let n = g.players[0].hand.len();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, &[]);
    assert_eq!(g.players[0].hand.len(), n, "not an artifact creature");
    let ring = hand(&mut g, 0, "Sol Ring");
    play(&mut g, ring, &[]);
    assert_eq!(g.players[0].hand.len(), n, "not a creature");
    let mbs = hand(&mut g, 0, "Myr Battlesphere");
    play(&mut g, mbs, &[]); // the Battlesphere, then four Myr: one draw
    assert_eq!(g.players[0].hand.len(), n + 1);
    let memnite = hand(&mut g, 0, "Memnite");
    play(&mut g, memnite, &[]);
    assert_eq!(g.players[0].hand.len(), n + 1, "only once each turn");
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    let n = g.players[0].hand.len();
    let memnite = hand(&mut g, 0, "Memnite");
    play(&mut g, memnite, &[]);
    assert_eq!(g.players[0].hand.len(), n + 1, "a new turn: it triggers again");
}

// ---- engine-wide: land mana (River of Tears) ----

#[test]
fn river_of_tears_adds_blue_until_you_play_a_land() {
    let (mut g, _) = bare(&["River of Tears"]);
    let opt = hand(&mut g, 0, "Opt");
    let ritual = hand(&mut g, 0, "Dark Ritual");
    assert!(castable(&g, opt), "{{U}}");
    assert!(!castable(&g, ritual));
    let island = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(island));
    g.objects[island.0 as usize].tapped = true; // only the River's mana counts
    assert!(castable(&g, ritual), "{{B}} instead");
    assert!(!castable(&g, opt));
    play(&mut g, ritual, &[]);
    assert_eq!(g.players[0].pool.len(), 3, "{{B}}{{B}}{{B}}");
}

#[test]
fn river_of_tears_on_the_opponents_turn_adds_blue() {
    let (mut g, _) = bare(&["River of Tears"]);
    let island = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(island));
    g.objects[island.0 as usize].tapped = true;
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    g.pending = Pending::Priority(0); // player 0 holds priority in player 1's turn
    let opt = hand(&mut g, 0, "Opt");
    let ritual = hand(&mut g, 0, "Dark Ritual");
    assert!(castable(&g, opt), "{{U}}: you didn't play a land this turn");
    assert!(!castable(&g, ritual));
}

// ---- engine-wide: named costs (Kuldotha Forgemaster, Master Transmuter) ----

fn activate_with(g: &Game, id: ObjId) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(s, _, v) if s == id => Some(v),
            _ => None,
        })
        .collect()
}

#[test]
fn kuldotha_forgemaster_sacrifices_the_three_artifacts_the_player_names() {
    let mut g = table();
    let forge = put(&mut g, 0, "Kuldotha Forgemaster");
    let a = put(&mut g, 0, "Sol Ring");
    let b = put(&mut g, 0, "Mind Stone");
    let c = put(&mut g, 0, "Memnite");
    let keep = put(&mut g, 0, "Ornithopter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let target = library_card(&mut g, 0, "Myr Battlesphere");
    let mut offered = activate_with(&g, forge);
    offered.sort();
    let mut want = vec![forge, a, b, c, keep];
    want.sort();
    assert_eq!(offered, want, "each artifact, itself too; never the Bears");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|x| matches!(x, Action::Activate(s, _) if *s == forge)));
    let n = g.legal_actions().iter().find_map(|x| match x {
        Action::ActivateWith(s, n, _) if *s == forge => Some(*n),
        _ => None,
    });
    act(&mut g, Action::ActivateWith(forge, n.unwrap(), a));
    assert!(matches!(decision(&g), Decision::PayWithObjects { need: 3, .. }));
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Pick(c));
    for x in [a, b, c] {
        assert_eq!(g.objects[x.0 as usize].zone, Zone::Graveyard);
    }
    assert_eq!(g.objects[keep.0 as usize].zone, Zone::Battlefield);
    assert!(g.objects[forge.0 as usize].tapped);
    // Solemn-free: the Battlesphere has no "may" on entering; its Myr tokens just arrive.
    resolve_all(&mut g, &[Action::Pick(target)]);
    assert_eq!(g.objects[target.0 as usize].zone, Zone::Battlefield);
    let _ = bears;
}

#[test]
fn kuldotha_forgemaster_needs_three_artifacts_and_no_midway_pays_nothing() {
    let mut g = table();
    let forge = put(&mut g, 0, "Kuldotha Forgemaster");
    let a = put(&mut g, 0, "Sol Ring");
    assert!(activate_with(&g, forge).is_empty(), "two artifacts");
    let b = put(&mut g, 0, "Mind Stone");
    let n = g.legal_actions().iter().find_map(|x| match x {
        Action::ActivateWith(s, n, _) if *s == forge => Some(*n),
        _ => None,
    });
    act(&mut g, Action::ActivateWith(forge, n.unwrap(), forge));
    act(&mut g, Action::Pick(a));
    act(&mut g, Action::No);
    for x in [forge, a, b] {
        assert_eq!(g.objects[x.0 as usize].zone, Zone::Battlefield);
    }
    assert!(!g.objects[forge.0 as usize].tapped, "nothing paid");
}

#[test]
fn master_transmuter_returns_the_named_artifact_then_may_put_one_from_hand() {
    let mut g = table();
    let mt = put(&mut g, 0, "Master Transmuter");
    put(&mut g, 0, "Island");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mbs = hand(&mut g, 0, "Myr Battlesphere");
    let mut offered = activate_with(&g, mt);
    offered.sort();
    let mut want = vec![mt, ring];
    want.sort();
    assert_eq!(offered, want, "any artifact you control; not the Bears");
    let n = g.legal_actions().iter().find_map(|x| match x {
        Action::ActivateWith(s, n, _) if *s == mt => Some(*n),
        _ => None,
    });
    act(&mut g, Action::ActivateWith(mt, n.unwrap(), ring));
    assert_eq!(g.objects[ring.0 as usize].zone, Zone::Hand);
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(matches!(decision(&g), Decision::LpGuArtifactFromHand));
    let picks: Vec<Action> = g.legal_actions();
    assert!(
        picks.contains(&Action::Pick(mbs))
            && picks.contains(&Action::Pick(ring))
            && picks.contains(&Action::No)
    );
    resolve_all(&mut g, &[Action::Pick(mbs)]);
    assert_eq!(g.objects[mbs.0 as usize].zone, Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Battlefield);
}

/// Declining Master Transmuter's "you may put" is legal and puts nothing (it used to panic, found by
/// w3_c_f's random games in the push 5 train).
#[test]
fn master_transmuter_may_decline_the_artifact_from_hand() {
    let mut g = table();
    let mt = put(&mut g, 0, "Master Transmuter");
    put(&mut g, 0, "Island");
    let ring = put(&mut g, 0, "Sol Ring");
    let mbs = hand(&mut g, 0, "Myr Battlesphere");
    let n = g.legal_actions().iter().find_map(|x| match x {
        Action::ActivateWith(s, n, _) if *s == mt => Some(*n),
        _ => None,
    });
    act(&mut g, Action::ActivateWith(mt, n.unwrap(), ring));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(matches!(decision(&g), Decision::LpGuArtifactFromHand));
    act(&mut g, Action::No);
    assert_eq!(g.objects[mbs.0 as usize].zone, Zone::Hand);
    assert_eq!(g.objects[ring.0 as usize].zone, Zone::Hand);
}
