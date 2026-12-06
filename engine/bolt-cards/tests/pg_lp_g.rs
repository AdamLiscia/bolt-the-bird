//! Mac lane G, The Gitrog Monster (NL 305): one behaviour test per card, plus the edges of the
//! engine pieces in game/lp_g.rs (Glacial Chasm's life payment, Rain of Filth's lands as it
//! resolved, Life from the Loam's dredge with too small a library, Realms Uncharted's two-or-fewer).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort();
    v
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

/// Whether some legal action activates an ability of `id`.
fn can_activate(g: &Game, id: ObjId) -> bool {
    g.legal_actions().into_iter().any(|a| match a {
        Action::Activate(x, _) | Action::ActivateWith(x, _, _) => x == id,
        Action::ActivateX { id: x, .. } => x == id,
        _ => false,
    })
}

#[test]
fn every_lane_lp_g_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_G_SCRIPTED {
        supported(name);
    }
}

fn lands_of(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// A creature that's been under its controller's control since the start of the turn.
fn veteran(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

/// Attacks with `attacker` (player 0), no blocks, and plays the turn out to its end step.
fn attack_with(g: &mut Game, attacker: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    act(g, Action::Attack(attacker));
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::End);
}

fn is_dredge(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::Dredge { .. })) && matches!(g.pending, Pending::Decide(_))
}

// ---- Constant Mists ----

#[test]
fn constant_mists_prevents_combat_damage_and_buyback_sacrifices_a_land_to_return_it() {
    let mut g = table();
    let bears = veteran(&mut g, 0, "Grizzly Bears");
    let mists = hand(&mut g, 0, "Constant Mists");
    let lands = lands_of(&g, 0);
    assert!(
        g.legal_actions().contains(&Action::CastKicked(mists)),
        "buyback is offered"
    );
    play(&mut g, mists, true, &[], &[]);
    assert_eq!(lands_of(&g, 0), lands - 1, "a land sacrificed for buyback");
    assert_eq!(g.obj(mists).zone, Zone::Hand, "bought back");
    let life = g.players[1].life;
    attack_with(&mut g, bears);
    assert_eq!(g.players[1].life, life, "combat damage prevented");

    // Without buyback it goes to the graveyard and no land is sacrificed.
    let mut g = table();
    let mists = hand(&mut g, 0, "Constant Mists");
    let lands = lands_of(&g, 0);
    play(&mut g, mists, false, &[], &[]);
    assert_eq!(lands_of(&g, 0), lands);
    assert_eq!(g.obj(mists).zone, Zone::Graveyard);
}

// ---- Culling Ritual ----

#[test]
fn culling_ritual_destroys_cheap_nonland_permanents_and_adds_b_or_g_for_each() {
    let mut g = table();
    let elves = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let stone = put(&mut g, 0, "Mind Stone");
    let ring = put(&mut g, 1, "Sol Ring");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let ritual = hand(&mut g, 0, "Culling Ritual");
    let lands = (lands_of(&g, 0), lands_of(&g, 1));
    play(&mut g, ritual, false, &[], &[]);
    for x in [elves, bears, stone, ring] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard, "{}", g.def_of(x).name);
    }
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield, "mana value 6 survives");
    assert_eq!((lands_of(&g, 0), lands_of(&g, 1)), lands, "lands survive");
    let either = g.players[0]
        .pool
        .iter()
        .filter(|m| m.colors == [false, false, true, false, true] && !m.colorless)
        .count();
    assert_eq!(either, 4, "one {{B}}-or-{{G}} per permanent destroyed");
}

// ---- Elvish Reclaimer ----

#[test]
fn elvish_reclaimer_grows_with_three_lands_in_the_graveyard_and_fetches_a_land_tapped() {
    let mut g = table();
    let rec = veteran(&mut g, 0, "Elvish Reclaimer");
    grave(&mut g, 0, "Forest");
    grave(&mut g, 0, "Island");
    assert_eq!((g.power(rec), g.toughness(rec)), (1, 2));
    grave(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        (g.power(rec), g.toughness(rec)),
        (1, 2),
        "a creature card doesn't count"
    );
    grave(&mut g, 0, "Swamp");
    assert_eq!((g.power(rec), g.toughness(rec)), (3, 4), "three land cards");

    let target = library(&mut g, 0, "Command Tower");
    let victim = put(&mut g, 0, "Command Tower");
    act(&mut g, Action::ActivateWith(rec, 0, victim));
    assert_eq!(
        g.obj(victim).zone,
        Zone::Graveyard,
        "the land is sacrificed as a cost"
    );
    assert!(g.obj(rec).tapped);
    resolve_all(&mut g, &[Action::Pick(target)]);
    assert_eq!(g.obj(target).zone, Zone::Battlefield);
    assert!(g.obj(target).tapped, "onto the battlefield tapped");
}

// ---- Glacial Chasm ----

#[test]
fn glacial_chasm_sacrifices_a_land_stops_attacks_and_prevents_damage_to_you() {
    let mut g = table();
    let bears = veteran(&mut g, 0, "Grizzly Bears");
    let chasm = hand(&mut g, 0, "Glacial Chasm");
    let forest = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let lands = lands_of(&g, 0);
    act(&mut g, Action::PlayLand(chasm));
    resolve_all(&mut g, &[Action::Pick(forest)]);
    assert_eq!(g.obj(forest).zone, Zone::Graveyard, "sacrificed as it entered");
    assert_eq!(lands_of(&g, 0), lands, "one in, one out");

    let life = g.players[0].life;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, false, &[Target::Player(0)], &[]);
    assert_eq!(g.players[0].life, life, "damage to its controller is prevented");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "damage to creatures isn't");

    let bears = veteran(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| {
        g.step == Step::DeclareAttackers || g.step == Step::End
    });
    assert!(
        !g.legal_actions().contains(&Action::Attack(bears)),
        "creatures you control can't attack"
    );
    let theirs = veteran(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    assert!(
        g.legal_actions().contains(&Action::Attack(theirs)),
        "the opponent's creatures still can"
    );
}

#[test]
fn glacial_chasm_cumulative_upkeep_pays_two_life_per_age_counter_or_is_sacrificed() {
    let mut g = table();
    let chasm = put(&mut g, 0, "Glacial Chasm");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!(g.turn, 5);
    assert_eq!(
        decision(&g),
        Decision::LpGPayLifeUpkeep {
            life: 2,
            source: chasm
        }
    );
    let life = g.players[0].life;
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].life, life - 2);
    assert_eq!(g.obj(chasm).kind_counters, 1, "an age counter");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!(
        decision(&g),
        Decision::LpGPayLifeUpkeep {
            life: 4,
            source: chasm
        }
    );
    act(&mut g, Action::No);
    assert_eq!(g.obj(chasm).zone, Zone::Graveyard, "not paid: sacrificed");

    // With less life than the payment, only "don't pay" is offered (CR 119.4).
    let mut g = table();
    let chasm = put(&mut g, 0, "Glacial Chasm");
    g.objects[chasm.0 as usize].kind_counters = 4;
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    g.players[0].life = 9;
    assert_eq!(
        decision(&g),
        Decision::LpGPayLifeUpkeep {
            life: 10,
            source: chasm
        }
    );
    assert_eq!(g.legal_actions(), vec![Action::No]);
}

// ---- Life from the Loam ----

#[test]
fn life_from_the_loam_returns_up_to_three_lands_and_dredges_three() {
    let mut g = table();
    let a = grave(&mut g, 0, "Forest");
    let b = grave(&mut g, 0, "Swamp");
    let c = grave(&mut g, 0, "Command Tower");
    let bears = grave(&mut g, 0, "Grizzly Bears");
    let loam = hand(&mut g, 0, "Life from the Loam");
    act(&mut g, Action::Cast(loam));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(bears))),
        "only land cards"
    );
    for x in [a, b, c] {
        act(&mut g, Action::Target(obj(x)));
    }
    resolve_all(&mut g, &[]);
    for x in [a, b, c] {
        assert_eq!(g.obj(x).zone, Zone::Hand);
    }
    assert_eq!(g.obj(loam).zone, Zone::Graveyard);

    // Its next draw: dredge 3 instead.
    advance(&mut g, |g| is_dredge(g) || g.turn > 5);
    assert!(is_dredge(&g), "dredge is offered for the draw");
    assert!(g.legal_actions().contains(&Action::Pick(loam)));
    let library = g.players[0].library.len();
    act(&mut g, Action::Pick(loam));
    assert_eq!(g.obj(loam).zone, Zone::Hand, "returned instead of drawing");
    assert_eq!(g.players[0].library.len(), library - 3, "milled three");
}

#[test]
fn life_from_the_loam_cant_dredge_from_a_library_of_two() {
    let mut g = table();
    let loam = grave(&mut g, 0, "Life from the Loam");
    let keep = g.players[0].library.len() - 2;
    for _ in 0..keep {
        let top = *g.players[0].library.last().unwrap();
        g.move_card(top, Zone::Exile);
    }
    advance(&mut g, |g| is_dredge(g) || (g.turn == 5 && g.step == Step::Main1));
    assert!(!is_dredge(&g), "dredge 3 needs three cards in the library");
    assert_eq!(g.obj(loam).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), 1, "drew normally");
}

// ---- Lotus Field ----

#[test]
fn lotus_field_enters_tapped_sacrifices_two_lands_and_taps_for_three_of_one_color() {
    let mut g = table();
    let field = hand(&mut g, 0, "Lotus Field");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).take(2).collect();
    let before = lands_of(&g, 0);
    act(&mut g, Action::PlayLand(field));
    assert!(g.obj(field).tapped, "enters tapped");
    resolve_all(&mut g, &[Action::Pick(lands[0]), Action::Pick(lands[1])]);
    assert_eq!(lands_of(&g, 0), before + 1 - 2);
    assert!(g.keywords(field).has(Keywords::HEXPROOF));
    let d = g.def_of(field);
    assert_eq!(d.mana_amount, 3);
    assert_eq!(d.mana.map(|m| m.colors), Some([true; 5]));
}

// ---- Nissa, Resurgent Animist ----

#[test]
fn nissa_adds_mana_on_landfall_and_the_second_time_reveals_until_an_elf_or_elemental() {
    let mut g = table();
    put(&mut g, 0, "Nissa, Resurgent Animist");
    let elf = library(&mut g, 0, "Llanowar Elves");
    let above = library(&mut g, 0, "Grizzly Bears");
    let first = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(first));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].pool.len(), 1);
    assert_eq!(g.players[0].pool[0].colors, [true; 5], "one mana of any color");
    assert_eq!(
        g.obj(elf).zone,
        Zone::Library,
        "the first resolution doesn't reveal"
    );

    g.players[0].lands_played = 0;
    let second = hand(&mut g, 0, "Swamp");
    act(&mut g, Action::PlayLand(second));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].pool.len(), 2);
    assert_eq!(
        g.obj(elf).zone,
        Zone::Hand,
        "the second: the first Elf into the hand"
    );
    assert_eq!(
        g.players[0].library.first(),
        Some(&above),
        "the rest on the bottom"
    );

    g.players[0].lands_played = 0;
    let third = hand(&mut g, 0, "Island");
    let hand_size = g.players[0].hand.len();
    act(&mut g, Action::PlayLand(third));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), hand_size - 1, "the third doesn't reveal");
}

// ---- Nurturing Peatland ----

#[test]
fn nurturing_peatland_taps_for_b_or_g_for_a_life_and_sacrifices_to_draw() {
    let mut g = table();
    let peat = put(&mut g, 0, "Nurturing Peatland");
    let life = g.players[0].life;
    act(&mut g, Action::Activate(peat, 0));
    assert_eq!(g.players[0].life, life - 1);
    assert_eq!(
        g.players[0].pool.last().map(|m| m.colors),
        Some([false, false, true, false, true])
    );
    assert!(g.obj(peat).tapped);

    let peat = put(&mut g, 0, "Nurturing Peatland");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Activate(peat, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(peat).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), cards + 1, "drew a card");
}

// ---- Rain of Filth ----

#[test]
fn rain_of_filth_gives_lands_you_control_sacrifice_for_black_until_end_of_turn() {
    let mut g = table();
    let swamp = put(&mut g, 0, "Plains");
    let theirs = put(&mut g, 1, "Plains");
    assert!(
        !can_activate(&g, swamp),
        "a basic Plains has no activated ability"
    );
    let rain = hand(&mut g, 0, "Rain of Filth");
    play(&mut g, rain, false, &[], &[]);
    assert!(can_activate(&g, swamp));
    let later = put(&mut g, 0, "Plains");
    assert!(
        !can_activate(&g, later),
        "only the lands you controlled as it resolved"
    );
    let pool = g.players[0].pool.len();
    act(&mut g, Action::Activate(swamp, 0));
    assert_eq!(g.obj(swamp).zone, Zone::Graveyard, "sacrificed");
    assert_eq!(g.players[0].pool.len(), pool + 1);
    assert_eq!(
        g.players[0].pool.last().map(|m| m.colors),
        Some([false, false, true, false, false])
    );
    assert!(g.items.is_empty(), "a mana ability: no stack");
    let _ = theirs;

    let other = g.permanents(0).find(|&x| g.def_of(x).name == "Island").unwrap();
    assert!(can_activate(&g, other));
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(!can_activate(&g, other), "gone at end of turn");
}

// ---- Realms Uncharted ----

#[test]
fn realms_uncharted_finds_four_differently_named_lands_and_the_opponent_bins_two() {
    let mut g = table();
    let forest = library(&mut g, 0, "Forest");
    let forest2 = library(&mut g, 0, "Forest");
    let tower = library(&mut g, 0, "Command Tower");
    let field = library(&mut g, 0, "Lotus Field");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let realms = hand(&mut g, 0, "Realms Uncharted");
    act(&mut g, Action::Cast(realms));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(matches!(decision(&g), Decision::LpGRealmsSearch { .. }));
    assert!(!picks(&g).contains(&bears), "land cards only");
    act(&mut g, Action::Pick(forest));
    assert!(!picks(&g).contains(&forest2), "different names");
    act(&mut g, Action::Pick(tower));
    act(&mut g, Action::Pick(field));
    let plains = picks(&g)[0];
    assert_eq!(g.def_of(plains).name, "Plains");
    act(&mut g, Action::Pick(plains));
    assert_eq!(g.pending, Pending::Decide(1), "the opponent chooses");
    assert_eq!(sorted(picks(&g)), sorted(vec![forest, tower, field, plains]));
    resolve_all(&mut g, &[Action::Pick(field), Action::Pick(tower)]);
    assert_eq!(g.obj(field).zone, Zone::Graveyard);
    assert_eq!(g.obj(tower).zone, Zone::Graveyard);
    assert_eq!(g.obj(forest).zone, Zone::Hand);
    assert_eq!(g.obj(plains).zone, Zone::Hand);
    assert_eq!(g.obj(forest2).zone, Zone::Library);
}

#[test]
fn realms_uncharted_with_two_found_puts_both_into_the_graveyard() {
    let mut g = table();
    let forest = library(&mut g, 0, "Forest");
    let tower = library(&mut g, 0, "Command Tower");
    let realms = hand(&mut g, 0, "Realms Uncharted");
    act(&mut g, Action::Cast(realms));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    resolve_all(&mut g, &[Action::Pick(forest), Action::Pick(tower), Action::No]);
    assert_eq!(g.obj(forest).zone, Zone::Graveyard);
    assert_eq!(g.obj(tower).zone, Zone::Graveyard);
}

// ---- Skirge Familiar ----

#[test]
fn skirge_familiar_discards_a_card_for_black_mana() {
    let mut g = table();
    let skirge = put(&mut g, 0, "Skirge Familiar");
    assert!(g.keywords(skirge).has(Keywords::FLYING));
    let card = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(skirge, 0, card));
    assert_eq!(g.obj(card).zone, Zone::Graveyard, "discarded");
    assert_eq!(
        g.players[0].pool.last().map(|m| m.colors),
        Some([false, false, true, false, false])
    );
    assert!(!g.obj(skirge).tapped);
}

// ---- Squandered Resources ----

#[test]
fn squandered_resources_sacrifices_a_land_for_a_mana_it_could_produce() {
    let mut g = table();
    let sq = put(&mut g, 0, "Squandered Resources");
    let peat = put(&mut g, 0, "Nurturing Peatland");
    act(&mut g, Action::ActivateWith(sq, 0, peat));
    assert_eq!(g.obj(peat).zone, Zone::Graveyard);
    assert_eq!(
        g.players[0].pool.last().map(|m| m.colors),
        Some([false, false, true, false, true]),
        "{{B}} or {{G}}"
    );
    let tower = put(&mut g, 0, "Command Tower");
    let island = g.permanents(0).find(|&x| g.def_of(x).name == "Island").unwrap();
    act(&mut g, Action::ActivateWith(sq, 0, island));
    let m = *g.players[0].pool.last().unwrap();
    assert_eq!(
        (m.colors, m.colorless),
        ([false, true, false, false, false], false),
        "an Island: {{U}}"
    );
    assert!(g.items.is_empty(), "a mana ability");
    let _ = tower;
}

// ---- Titania, Protector of Argoth ----

#[test]
fn titania_returns_a_land_and_makes_an_elemental_for_each_land_put_into_the_graveyard() {
    let mut g = table();
    let forest = grave(&mut g, 0, "Command Tower");
    let titania = hand(&mut g, 0, "Titania, Protector of Argoth");
    play(&mut g, titania, false, &[], &[Action::Target(obj(forest))]);
    assert_eq!(
        g.obj(forest).zone,
        Zone::Battlefield,
        "returned to the battlefield"
    );
    assert_eq!(g.obj(forest).controller, 0);

    let orb = put(&mut g, 0, "Zuran Orb");
    act(&mut g, Action::ActivateWith(orb, 0, forest));
    resolve_all(&mut g, &[]);
    let elementals: Vec<ObjId> = g
        .creatures(0)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == "Elemental")
        .collect();
    assert_eq!(elementals.len(), 1);
    let e = elementals[0];
    assert_eq!((g.power(e), g.toughness(e)), (5, 3));
    assert_eq!(g.colors_of(e), [false, false, false, false, true], "green");

    // An opponent's land doesn't count, nor a land card milled.
    let theirs = put(&mut g, 1, "Forest");
    g.move_card(theirs, Zone::Graveyard);
    let _ = library(&mut g, 0, "Forest");
    let top = *g.players[0].library.last().unwrap();
    g.move_card(top, Zone::Graveyard);
    resolve_all(&mut g, &[]);
    assert_eq!(g.creatures(0).filter(|&c| g.def_of(c).token).count(), 1);
}

// ---- Undergrowth Recon ----

#[test]
fn undergrowth_recon_returns_a_land_card_tapped_each_upkeep() {
    let mut g = table();
    put(&mut g, 0, "Undergrowth Recon");
    let land = grave(&mut g, 0, "Command Tower");
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert_eq!(g.obj(land).controller, 0);
    assert!(g.obj(land).tapped, "returned tapped");
}

// ---- Zuran Orb ----

#[test]
fn zuran_orb_sacrifices_a_land_to_gain_two_life() {
    let mut g = table();
    let orb = put(&mut g, 0, "Zuran Orb");
    let land = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let life = g.players[0].life;
    act(&mut g, Action::ActivateWith(orb, 0, land));
    assert_eq!(g.obj(land).zone, Zone::Graveyard, "sacrificed as a cost");
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, life + 2);
}
