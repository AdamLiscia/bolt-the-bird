//! Star Trek precons, lane TB. Scripts in src/scripts/trc_tb.rs. Helpers copied from
//! tests/wanted_a.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

// Parked (need bolt-core pieces; see the lane report). Klingon Fury: the Battlefront cards (The
// Beacon of Kahless, Galvanizing Tenor, Korok, Kurn, Martok, Own the Day, Rite of Ascension),
// Glory to the Empire!, Alexander, Ambassador K'Ehleyr, Concerted Effort, Curzon Dax, Gnarling
// Targ, Grilka, I.K.S. Negh'Var, Imperial Hullbreachers, Kang, Koloth, Kor, Merciful Mandate, Pest Control, Qo'noS Quartermaster,
// Right of Vengeance, Rite of Oblivion, Sins of the Father, The Promise of Kahless, The Sword of
// Kahless, Valorous Stance, Voq. We Are the Borg: the assimilate cards (Assimilate the Wounded,
// Assimilation Assessor, Gift of Perfection, The Best of Both Worlds), the granted combat-damage
// triggers (Co-Option Adjutant, Hive Mind Coprocessor, Locutus of Borg, Supplementation Node,
// Extraction Integrant), Ambulatory Reactor, Battle of Wolf 359, Borg Incursion, Collective
// Override, Conquest Mission, Deliver from Chaos, Hugh, Join the Collective, Jurati, One, Optimization Annex, Queen's Diamond, Reclamation Specialist, Seven of Nine, Shore Leave Planet, Thirst for Knowledge,
// Transwarp Hub, Võx. Lane TA's token parks: U.S.S. Stargazer.
#[test]
fn every_lane_trc_tb_card_is_supported() {
    for &name in bolt_cards::scripts::TRC_TB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn ferocious_colonist_gets_melee_and_double_strikes() {
    let mut g = game2();
    let c = put(&mut g, 0, "Ferocious Colonist");
    let before = life(&g)[1];
    attack(&mut g, c, 1);
    assert_eq!(life(&g)[1], before - 2, "0/1 + melee 1 = 1/2, double strike");
}

#[test]
fn blood_sport_champion_gives_deathtouch_only_when_kicked() {
    let mut g = game2();
    let other = put(&mut g, 0, "Mycosynth Fiend");
    let c = hand(&mut g, 0, "Blood-Sport Champion");
    cast_with(&mut g, c, first);
    assert!(!g.keywords(other).has(Keywords::DEATHTOUCH), "not kicked");
    let mut g = game2();
    let other = put(&mut g, 0, "Mycosynth Fiend");
    let theirs = put(&mut g, 1, "Thunderbreak Regent");
    let c = hand(&mut g, 0, "Blood-Sport Champion");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, first);
    assert!(g.keywords(other).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(theirs).has(Keywords::DEATHTOUCH), "yours only");
}

#[test]
fn chadich_investigator_makes_a_hasty_klingon_warrior() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cha'DIch Investigator");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 1));
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
    assert_eq!(g.def_of(t[0]).colors, [false, false, false, true, false]);
    assert!(g.has_subtype(t[0], "Klingon") && g.has_subtype(t[0], "Warrior"));
}

#[test]
fn chancellor_gorkon_exiles_up_to_two_creatures_when_it_dies() {
    let mut g = game2();
    let gorkon = put(&mut g, 0, "Chancellor Gorkon");
    let a = put(&mut g, 1, "Thunderbreak Regent");
    let b = put(&mut g, 1, "Mycosynth Fiend");
    murder(&mut g, gorkon, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Exile);
}

#[test]
fn gagh_slinger_discounts_klingons_and_pings_on_each_klingon_or_warrior() {
    let mut g = game_with(2, 0);
    for _ in 0..4 {
        put(&mut g, 0, "Swamp");
    }
    put(&mut g, 0, "Gagh Slinger");
    let c = hand(&mut g, 0, "Cha'DIch Investigator");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "{{4}}{{B}} costs {{3}}{{B}}"
    );
    let before = life(&g)[1];
    cast_with(&mut g, c, first);
    assert_eq!(
        life(&g)[1],
        before - 2,
        "the Investigator and its Klingon Warrior token"
    );
}

#[test]
fn indelicate_healer_gives_your_creatures_lifelink_when_a_klingon_enters() {
    let mut g = game2();
    let other = put(&mut g, 0, "Mycosynth Fiend");
    let h = hand(&mut g, 0, "Indelicate Healer");
    cast_with(&mut g, h, first);
    assert!(g.keywords(other).has(Keywords::LIFELINK));
    assert!(g.keywords(h).has(Keywords::LIFELINK));
}

#[test]
fn tempered_steel_pumps_your_artifact_creatures_only() {
    let mut g = game2();
    put(&mut g, 0, "Tempered Steel");
    let mine = put(&mut g, 0, "Memnite");
    let plain = put(&mut g, 0, "Mycosynth Fiend");
    let theirs = put(&mut g, 1, "Memnite");
    assert_eq!((g.power(mine), g.toughness(mine)), (3, 3));
    assert_eq!(g.power(theirs), 1);
    assert_eq!(g.power(plain), g.def_of(plain).power);
}

#[test]
fn command_subadjunct_gives_your_artifact_creatures_vigilance() {
    let mut g = game2();
    put(&mut g, 0, "Command Subadjunct");
    let mine = put(&mut g, 0, "Memnite");
    let theirs = put(&mut g, 1, "Memnite");
    assert!(g.keywords(mine).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
}

#[test]
fn darksteel_plate_is_indestructible_and_so_is_the_equipped_creature() {
    let mut g = game2();
    let plate = put(&mut g, 0, "Darksteel Plate");
    let c = put(&mut g, 0, "Mycosynth Fiend");
    assert!(g.keywords(plate).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    attach(&mut g, plate, c);
    assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn locutus_the_one_who_speaks_pumps_artifacts_and_is_discarded_for_2_damage_and_2_life() {
    let mut g = game2();
    let l = put(&mut g, 0, "Locutus, the One Who Speaks");
    let m = put(&mut g, 0, "Memnite");
    assert_eq!(g.power(m), 2);
    assert_eq!(g.power(l), 2, "itself too: an artifact creature");
    let card = hand(&mut g, 0, "Locutus, the One Who Speaks");
    let victim = put(&mut g, 1, "Memnite");
    let before = life(&g)[0];
    act(&mut g, Action::Activate(card, 0));
    run(&mut g, pick(vec![Target::Object(victim)]));
    assert_eq!(g.obj(card).zone, Zone::Graveyard, "discarded");
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], before + 2);
}

#[test]
fn stratagem_emulator_makes_borg_equal_to_its_power_when_it_dies() {
    let mut g = game2();
    put(&mut g, 0, "Tempered Steel");
    let e = put(&mut g, 0, "Stratagem Emulator");
    assert_eq!(g.power(e), 4);
    murder(&mut g, e, first);
    let borg = tokens(&g, 0, "Borg");
    assert_eq!(borg.len(), 4, "last known power 4");
    assert!(g.types_of(borg[0]).artifact);
    assert_eq!(
        (g.power(borg[0]), g.toughness(borg[0])),
        (3, 3),
        "1/1 under Tempered Steel"
    );
}

#[test]
fn class4_tactical_cube_makes_two_borg_and_pumps_only_from_seven_counters() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Class-4 Tactical Cube");
    cast_with(&mut g, c, first);
    let borg = tokens(&g, 0, "Borg");
    assert_eq!(borg.len(), 2);
    assert_eq!(g.power(borg[0]), 1, "under 7 counters: no anthem");
    assert!(!g.types_of(c).creature);
    g.objects[c.0 as usize].kind_counters = 7;
    assert!(g.types_of(c).creature);
    assert_eq!(g.power(borg[0]), 2);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn mress_makes_two_officers_on_landfall_and_worf_pumps_other_officers() {
    let mut g = game2();
    let worf = put(&mut g, 0, "Worf, Son of Mogh");
    put(&mut g, 0, "M'Ress, Crew Coordinator");
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let o = tokens(&g, 0, "Officer");
    assert_eq!(o.len(), 2);
    assert_eq!(g.def_of(o[0]).colors, [false, false, false, true, false]);
    assert_eq!((g.power(o[0]), g.toughness(o[0])), (2, 2), "1/1 + Worf");
    assert_eq!(g.power(worf), 3, "other Officers only");
}

#[test]
fn worf_son_of_mogh_makes_an_officer_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Worf, Son of Mogh");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(tokens(&g, 0, "Officer").len(), 1);
}

#[test]
fn tribble_cluster_grows_each_combat_and_leaves_tribbles_that_cant_block() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tribble Cluster");
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(g.power(t), 2, "a +1/+1 counter at the beginning of combat");
    murder(&mut g, t, first);
    let tr = tokens(&g, 0, "Tribble");
    assert_eq!(tr.len(), 2);
    assert!(g.def_of(tr[0]).cant_block);
    assert_eq!(g.def_of(tr[0]).colors, [true, false, false, false, false]);
}

#[test]
fn captain_janeway_taps_a_creature_to_be_unblockable_and_officers_draw_and_make_officers() {
    let mut g = game2();
    let j = put(&mut g, 0, "Captain Janeway, Endgame");
    let other = put(&mut g, 0, "Memnite");
    assert!(
        g.legal_actions().contains(&Action::ActivateWith(j, 0, j)),
        "Janeway herself may tap"
    );
    act(&mut g, Action::ActivateWith(j, 0, other));
    settle(&mut g);
    assert!(g.obj(other).tapped);
    assert!(g.keywords(j).has(Keywords::UNBLOCKABLE));
    let hand_before = g.players[0].hand.len();
    attack(&mut g, j, 1);
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
    assert_eq!(tokens(&g, 0, "Officer").len(), 1);
}
/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

#[test]
fn kvort_class_raider_gives_hexproof_during_your_turn_only() {
    let mut g = game2();
    let r = put(&mut g, 0, "K'Vort-Class Raider");
    let m = put(&mut g, 0, "Memnite");
    let theirs = put(&mut g, 1, "Memnite");
    assert!(
        g.keywords(r).has(Keywords::HEXPROOF),
        "the Spacecraft, creature or not"
    );
    assert!(g.keywords(m).has(Keywords::HEXPROOF));
    assert!(!g.keywords(theirs).has(Keywords::HEXPROOF));
    assert!(!g.types_of(r).creature);
    g.objects[r.0 as usize].kind_counters = 4;
    assert!(g.types_of(r).creature);
    assert!(g.keywords(r).has(Keywords::HASTE) && g.keywords(r).has(Keywords::MENACE));
    turn_of(&mut g, 4, 1);
    assert!(
        !g.keywords(m).has(Keywords::HEXPROOF),
        "not on an opponent's turn"
    );
    assert!(!g.keywords(r).has(Keywords::HEXPROOF));
}

#[test]
fn ktinga_class_battle_cruiser_gives_a_klingon_or_warrior_flying_on_enter() {
    let mut g = game2();
    let k = put(&mut g, 0, "Gagh Slinger");
    let m = put(&mut g, 0, "Memnite");
    let c = hand(&mut g, 0, "K't'inga-Class Battle Cruiser");
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(
        offered.contains(&k) && !offered.contains(&m),
        "Klingons and Warriors only"
    );
    run(&mut g, pick(vec![Target::Object(k)]));
    assert!(g.keywords(k).has(Keywords::FLYING));
    assert!(!g.keywords(m).has(Keywords::FLYING));
}

#[test]
fn type03_borg_vessel_discounts_artifacts_and_makes_borg_on_casts_from_seven_counters() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains");
    let v = put(&mut g, 0, "Type-03 Borg Vessel");
    let plate = hand(&mut g, 0, "Darksteel Plate");
    assert!(
        g.legal_actions().contains(&Action::Cast(plate)),
        "{{3}} costs {{2}}"
    );
    cast_with(&mut g, plate, first);
    assert!(tokens(&g, 0, "Borg").is_empty(), "under 7 counters");
    g.objects[v.0 as usize].kind_counters = 7;
    let m = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, m, first);
    assert_eq!(tokens(&g, 0, "Borg").len(), 1);
}

#[test]
fn maturation_chamber_counts_artifact_casts_and_makes_that_many_borg() {
    let mut g = game2();
    let c = put(&mut g, 0, "Maturation Chamber");
    for _ in 0..2 {
        let m = hand(&mut g, 0, "Memnite");
        cast_with(&mut g, m, first);
    }
    let f = hand(&mut g, 0, "Mycosynth Fiend");
    cast_with(&mut g, f, first);
    assert_eq!(g.obj(c).kind_counters, 2, "artifact spells only");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Borg").len(), 2);
}

#[test]
fn shuttlecraft_galileo_makes_officers_on_landfall_and_gives_attackers_flying() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shuttlecraft Galileo");
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Officer").len(), 1);
    g.objects[s.0 as usize].kind_counters = 6;
    let m = put(&mut g, 0, "Memnite");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(s));
    act(&mut g, Action::Attack(m));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(m)]));
    assert!(g.keywords(m).has(Keywords::FLYING));
}

#[test]
fn reconnaissance_partition_spends_its_two_counters_on_a_land_or_a_card() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Reconnaissance Partition");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(r).kind_counters, 2);
    g.objects[r.0 as usize].since_turn = 0;
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
    assert_eq!(g.obj(r).kind_counters, 1);
    g.objects[r.0 as usize].tapped = false;
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::Activate(r, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
    g.objects[r.0 as usize].tapped = false;
    assert!(
        !g.legal_actions().contains(&Action::Activate(r, 0)),
        "no counters left"
    );
}

#[test]
fn stonespeaker_crystal_exiles_the_chosen_graveyards_and_draws() {
    let mut g = game2();
    let c = put(&mut g, 0, "Stonespeaker Crystal");
    let theirs = graveyard(&mut g, 1, "Memnite");
    let mine = graveyard(&mut g, 0, "Memnite");
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else if let Some(&a) = l.iter().find(|a| !matches!(a, Action::Target(Target::Player(0)))) {
            a
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "not chosen");
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
}
