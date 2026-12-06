//! Mac lane H, Polukranos, Hail Hydra (RuricMo, NL 130): one behaviour test (or more) per card, the
//! engine pieces in game/lp_h.rs.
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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// A permanent that has been under its controller's control since their turn began.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

/// A ready creature with `n` +1/+1 counters (an X creature put straight onto the battlefield).
fn with_counters(g: &mut Game, p: usize, name: &str, n: i32) -> ObjId {
    let c = ready(g, p, name);
    g.objects[c.0 as usize].counters = n;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Casts `name` from `p`'s hand with these targets and answers, then passes until the stack is
/// empty.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target], answers: &[Action]) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
    c
}

/// Casts `name` from player 0's hand with X = `x`, then passes until the stack is empty.
fn cast_x(g: &mut Game, name: &str, x: u8, answers: &[Action]) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastX(c, x));
    resolve_all(g, answers);
    c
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

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

#[test]
fn every_lane_lp_h_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_H_SCRIPTED {
        supported(name);
    }
}

// ---- Cleansing Meditation ----

#[test]
fn cleansing_meditation_destroys_all_enchantments() {
    let mut g = table();
    let study = put(&mut g, 0, "Rhystic Study");
    let arena = put(&mut g, 1, "Phyrexian Arena");
    let ring = put(&mut g, 1, "Sol Ring");
    for _ in 0..6 {
        graveyard(&mut g, 0, "Opt"); // six: no threshold
    }
    let cm = cast(&mut g, 0, "Cleansing Meditation", &[], &[]);
    assert_eq!(zone(&g, study), Zone::Graveyard);
    assert_eq!(zone(&g, arena), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Battlefield, "enchantments only");
    assert_eq!(zone(&g, cm), Zone::Graveyard);
}

#[test]
fn cleansing_meditation_with_threshold_returns_your_destroyed_enchantments() {
    let mut g = table();
    let study = put(&mut g, 0, "Rhystic Study");
    let library = put(&mut g, 0, "Sylvan Library");
    let arena = put(&mut g, 1, "Phyrexian Arena");
    let old = graveyard(&mut g, 0, "Phyrexian Arena"); // in your graveyard, but not destroyed now
    for _ in 0..6 {
        graveyard(&mut g, 0, "Opt");
    }
    cast(&mut g, 0, "Cleansing Meditation", &[], &[]);
    for c in [study, library] {
        assert_eq!(zone(&g, c), Zone::Battlefield, "destroyed, then returned");
        assert_eq!(g.obj(c).controller, 0);
    }
    assert_eq!(zone(&g, arena), Zone::Graveyard, "only cards in your graveyard");
    assert_eq!(zone(&g, old), Zone::Graveyard, "only cards destroyed this way");
}

// ---- Ecological Appreciation ----

#[test]
fn ecological_appreciation_finds_four_names_and_the_opponent_shuffles_two_away() {
    let mut g = table();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let elves = library(&mut g, 0, "Llanowar Elves");
    let dragon = library(&mut g, 0, "Shivan Dragon"); // mana value 6: too big
    let ghoul = graveyard(&mut g, 0, "Hungry Ghoul");
    let bears_2 = graveyard(&mut g, 0, "Grizzly Bears");
    let mystic = graveyard(&mut g, 0, "Elvish Mystic");
    let visionary = library(&mut g, 0, "Llanowar Visionary");
    let ea = hand(&mut g, 0, "Ecological Appreciation");
    act(&mut g, Action::CastX(ea, 3));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    assert!(matches!(
        decision(&g),
        Decision::LpHAppreciationSearch { x: 3, .. }
    ));
    assert_eq!(
        picks(&g),
        sorted(vec![bears, elves, ghoul, bears_2, mystic, visionary]),
        "creature cards with mana value 3 or less, library and graveyard"
    );
    assert!(!picks(&g).contains(&dragon));
    act(&mut g, Action::Pick(bears));
    assert!(!picks(&g).contains(&bears_2), "different names");
    act(&mut g, Action::Pick(elves));
    act(&mut g, Action::Pick(ghoul));
    act(&mut g, Action::Pick(visionary)); // the fourth: the search ends
    assert_eq!(g.pending, Pending::Decide(1), "an opponent chooses");
    assert_eq!(picks(&g), sorted(vec![bears, elves, ghoul, visionary]));
    resolve_all(&mut g, &[Action::Pick(bears), Action::Pick(ghoul)]);
    assert_eq!(
        zone(&g, bears),
        Zone::Library,
        "chosen: shuffled into the library"
    );
    assert_eq!(zone(&g, ghoul), Zone::Library, "even from the graveyard");
    for c in [elves, visionary] {
        assert_eq!(zone(&g, c), Zone::Battlefield, "the rest enter");
        assert_eq!(g.obj(c).controller, 0);
    }
    assert_eq!(zone(&g, mystic), Zone::Graveyard);
    assert_eq!(zone(&g, bears_2), Zone::Graveyard);
    assert_eq!(zone(&g, ea), Zone::Exile, "Exile Ecological Appreciation");
}

#[test]
fn ecological_appreciation_with_two_found_puts_nothing_onto_the_battlefield() {
    let mut g = table();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let elves = library(&mut g, 0, "Llanowar Elves");
    let before = g.creatures(0).count();
    let ea = cast_x(
        &mut g,
        "Ecological Appreciation",
        2,
        &[Action::Pick(bears), Action::Pick(elves)],
    );
    assert_eq!(zone(&g, bears), Zone::Library);
    assert_eq!(zone(&g, elves), Zone::Library);
    assert_eq!(g.creatures(0).count(), before);
    assert_eq!(zone(&g, ea), Zone::Exile);
}

#[test]
fn ecological_appreciation_may_stop_searching_early() {
    let mut g = table();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let elves = library(&mut g, 0, "Llanowar Elves");
    let ea = cast_x(&mut g, "Ecological Appreciation", 2, &[Action::No]);
    assert_eq!(zone(&g, bears), Zone::Library);
    assert_eq!(zone(&g, elves), Zone::Library);
    assert_eq!(zone(&g, ea), Zone::Exile);
}

// ---- Gargos, Vicious Watcher ----

#[test]
fn gargos_fights_when_your_creature_becomes_the_target_of_a_spell() {
    let mut g = table();
    let gargos = ready(&mut g, 0, "Gargos, Vicious Watcher");
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Giant Growth", &[obj(elves)], &[obj_answer(bears)]);
    assert_eq!(zone(&g, bears), Zone::Graveyard, "Gargos fought it");
    assert_eq!(g.obj(gargos).damage, 2);
    assert_eq!(g.power(elves), 4);
}

/// A target chosen while resolving the stack (a trigger's).
fn obj_answer(id: ObjId) -> Action {
    Action::Target(obj(id))
}

#[test]
fn gargos_fights_up_to_one_creature_you_dont_control() {
    let mut g = table();
    let gargos = ready(&mut g, 0, "Gargos, Vicious Watcher");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(growth));
    act(&mut g, Action::Target(obj(gargos)));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let choices = g.legal_actions();
    assert!(choices.contains(&Action::Target(obj(bears))));
    assert!(
        !choices.contains(&Action::Target(obj(gargos))),
        "a creature you don't control"
    );
    resolve_all(&mut g, &[Action::No]); // up to one: none
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.obj(gargos).damage, 0);
    assert_eq!(g.power(gargos), 11, "Giant Growth still resolves");
}

#[test]
fn gargos_doesnt_trigger_on_a_spell_targeting_an_opponents_creature() {
    let mut g = table();
    let gargos = ready(&mut g, 0, "Gargos, Vicious Watcher");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let elves = ready(&mut g, 1, "Llanowar Elves");
    cast(&mut g, 0, "Lightning Bolt", &[obj(bears)], &[]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, elves), Zone::Battlefield, "no fight");
    assert_eq!(g.obj(gargos).damage, 0);
}

#[test]
fn gargos_makes_hydra_spells_cost_four_less() {
    let mut g = table();
    ready(&mut g, 0, "Gargos, Vicious Watcher");
    let hydra = cast_x(&mut g, "Hungering Hydra", 4, &[]);
    assert_eq!(zone(&g, hydra), Zone::Battlefield);
    assert_eq!(g.obj(hydra).counters, 4);
    assert_eq!(tapped_lands(&g, 0), 1, "{{4}}{{G}} paid with one land");
}

// ---- Genesis Hydra ----

#[test]
fn genesis_hydra_reveals_x_and_puts_a_small_nonland_permanent_onto_the_battlefield() {
    let mut g = table();
    let deep = library(&mut g, 0, "Llanowar Elves"); // fourth from the top: not revealed
    let bears = library(&mut g, 0, "Grizzly Bears");
    let dragon = library(&mut g, 0, "Shivan Dragon");
    let forest = library(&mut g, 0, "Forest");
    let genesis = hand(&mut g, 0, "Genesis Hydra");
    act(&mut g, Action::CastX(genesis, 3));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(matches!(decision(&g), Decision::LpHGenesisPick { x: 3, .. }));
    assert_eq!(
        picks(&g),
        vec![bears],
        "nonland permanent, mana value 3 or less, among the top 3"
    );
    assert!(g.legal_actions().contains(&Action::No));
    resolve_all(&mut g, &[Action::Pick(bears)]);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    for c in [deep, dragon, forest] {
        assert_eq!(zone(&g, c), Zone::Library);
    }
    assert_eq!(zone(&g, genesis), Zone::Battlefield);
    assert_eq!(g.obj(genesis).counters, 3, "enters with X counters");
}

// ---- Grand Crescendo ----

#[test]
fn grand_crescendo_makes_x_citizens_and_your_creatures_indestructible() {
    let mut g = table();
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let before = g.creatures(0).count();
    cast_x(&mut g, "Grand Crescendo", 3, &[]);
    let citizens: Vec<ObjId> = g
        .creatures(0)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == "Citizen")
        .collect();
    assert_eq!(citizens.len(), 3);
    assert_eq!(g.creatures(0).count(), before + 3);
    for c in citizens.iter().copied().chain([elves]) {
        assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    }
    assert!(!g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    cast(&mut g, 0, "Wrath of God", &[], &[]);
    assert_eq!(zone(&g, elves), Zone::Battlefield);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

// ---- Hungering Hydra ----

#[test]
fn hungering_hydra_enters_with_x_counters_and_grows_from_damage() {
    let mut g = table();
    let hydra = cast_x(&mut g, "Hungering Hydra", 4, &[]);
    assert_eq!(g.obj(hydra).counters, 4);
    cast(&mut g, 0, "Lightning Bolt", &[obj(hydra)], &[]);
    assert_eq!(zone(&g, hydra), Zone::Battlefield);
    assert_eq!(g.obj(hydra).counters, 7, "three damage, three counters");
}

#[test]
fn hungering_hydra_cant_be_blocked_by_more_than_one_creature() {
    let mut g = table();
    let hydra = with_counters(&mut g, 0, "Hungering Hydra", 3);
    let b1 = ready(&mut g, 1, "Grizzly Bears");
    let b2 = ready(&mut g, 1, "Grizzly Bears");
    let elves = ready(&mut g, 0, "Llanowar Elves");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(hydra));
    act(&mut g, Action::Attack(elves));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
    let block = |b, a| Action::Block {
        blocker: b,
        attacker: a,
    };
    assert!(g.legal_actions().contains(&block(b1, hydra)));
    act(&mut g, block(b1, hydra));
    assert!(!g.legal_actions().contains(&block(b2, hydra)), "a second blocker");
    assert!(
        g.legal_actions().contains(&block(b2, elves)),
        "other attackers are unaffected"
    );
}

// ---- Hydra Broodmaster ----

#[test]
fn hydra_broodmaster_monstrosity_x_makes_x_hydras_once() {
    let mut g = table();
    let brood = ready(&mut g, 0, "Hydra Broodmaster");
    act(
        &mut g,
        Action::ActivateX {
            id: brood,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(brood).counters, 2);
    assert_eq!(g.power(brood), 9);
    let hydras: Vec<ObjId> = g
        .creatures(0)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == "Hydra")
        .collect();
    assert_eq!(hydras.len(), 2, "X X/X Hydras");
    for &h in &hydras {
        assert_eq!((g.power(h), g.toughness(h)), (2, 2));
    }
    // Already monstrous: monstrosity does nothing, and it doesn't become monstrous again.
    act(
        &mut g,
        Action::ActivateX {
            id: brood,
            n: 0,
            victim: None,
            x: 1,
        },
    );
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(brood).counters, 2);
    let n = g.creatures(0).filter(|&c| g.def_of(c).name == "Hydra").count();
    assert_eq!(n, 2);
}

// ---- Hydra Omnivore ----

#[test]
fn hydra_omnivore_deals_its_combat_damage_and_has_no_other_opponent_to_hit() {
    let mut g = table();
    let omnivore = ready(&mut g, 0, "Hydra Omnivore");
    let life = g.players[1].life;
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(omnivore));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, life - 8, "1v1: only the defending opponent");
}

// ---- Kodama of the West Tree ----

#[test]
fn kodama_gives_modified_creatures_trample() {
    let mut g = table();
    ready(&mut g, 0, "Kodama of the West Tree");
    let countered = with_counters(&mut g, 0, "Grizzly Bears", 1);
    let plain = ready(&mut g, 0, "Grizzly Bears");
    let equipped = ready(&mut g, 0, "Grizzly Bears");
    let greaves = put(&mut g, 0, "Lightning Greaves");
    g.objects[greaves.0 as usize].attached_to = Some((equipped, g.obj(equipped).zcc));
    let enchanted = ready(&mut g, 0, "Grizzly Bears");
    let armor = put(&mut g, 0, "Blanchwood Armor");
    g.objects[armor.0 as usize].attached_to = Some((enchanted, g.obj(enchanted).zcc));
    let theirs_on_mine = ready(&mut g, 0, "Grizzly Bears");
    let their_armor = put(&mut g, 1, "Blanchwood Armor");
    g.objects[their_armor.0 as usize].attached_to = Some((theirs_on_mine, g.obj(theirs_on_mine).zcc));
    let opp = with_counters(&mut g, 1, "Grizzly Bears", 1);
    for c in [countered, equipped, enchanted] {
        assert!(g.keywords(c).has(Keywords::TRAMPLE), "modified");
    }
    assert!(!g.keywords(plain).has(Keywords::TRAMPLE));
    assert!(
        !g.keywords(theirs_on_mine).has(Keywords::TRAMPLE),
        "an Aura another player controls doesn't modify it"
    );
    assert!(!g.keywords(opp).has(Keywords::TRAMPLE), "creatures you control");
}

#[test]
fn kodama_fetches_a_basic_land_when_a_modified_creature_hits_a_player() {
    let mut g = table();
    ready(&mut g, 0, "Kodama of the West Tree");
    let modified = with_counters(&mut g, 0, "Grizzly Bears", 1);
    let plain = ready(&mut g, 0, "Grizzly Bears");
    let lands = g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
    let size = g.players[0].library.len();
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(modified));
    act(&mut g, Action::Attack(plain));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    let now: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
    assert_eq!(now.len(), lands + 1, "one land, for the modified creature only");
    assert_eq!(g.players[0].library.len(), size - 1);
    assert_eq!(tapped_lands(&g, 0), 1, "it enters tapped");
}

// ---- Mistcutter Hydra ----

#[test]
fn mistcutter_hydra_cant_be_countered_and_has_haste_and_protection_from_blue() {
    let mut g = table();
    let m = hand(&mut g, 0, "Mistcutter Hydra");
    act(&mut g, Action::CastX(m, 2));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let scatter = hand(&mut g, 1, "Essence Scatter");
    act(&mut g, Action::Cast(scatter));
    act(&mut g, Action::Target(obj(m)));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, m), Zone::Battlefield, "this spell can't be countered");
    assert_eq!(g.obj(m).counters, 2);
    assert!(g.keywords(m).has(Keywords::HASTE));
    let blur = hand(&mut g, 0, "Blur");
    assert!(
        !g.legal_actions().contains(&Action::Cast(blur)),
        "protection from blue: no blue spell can target it"
    );
}

// ---- Moorland Rescuer ----

#[test]
fn moorland_rescuer_returns_creatures_with_total_power_up_to_its_own_then_exiles_itself() {
    let mut g = table();
    let rescuer = ready(&mut g, 0, "Moorland Rescuer");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let elves = graveyard(&mut g, 0, "Llanowar Elves");
    let ghoul = graveyard(&mut g, 0, "Hungry Ghoul");
    let dragon = graveyard(&mut g, 0, "Shivan Dragon");
    let blade = hand(&mut g, 0, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    act(&mut g, Action::Target(obj(rescuer)));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(matches!(decision(&g), Decision::LpHRescuerPick { left: 4, .. }));
    assert_eq!(
        picks(&g),
        sorted(vec![bears, elves, ghoul]),
        "power 4 or less, others only"
    );
    act(&mut g, Action::Pick(bears));
    assert_eq!(picks(&g), sorted(vec![elves, ghoul]));
    resolve_all(&mut g, &[Action::Pick(ghoul)]); // total 4: nothing else fits
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, ghoul), Zone::Battlefield);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!(zone(&g, dragon), Zone::Graveyard);
    assert_eq!(zone(&g, rescuer), Zone::Exile, "Exile this card.");
}

// ---- Oblivion Ring ----

#[test]
fn oblivion_ring_exiles_until_it_leaves() {
    let mut g = table();
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let ring = cast(&mut g, 0, "Oblivion Ring", &[], &[obj_answer(bears)]);
    assert_eq!(zone(&g, bears), Zone::Exile);
    cast(&mut g, 0, "Beast Within", &[obj(ring)], &[]);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(
        zone(&g, bears),
        Zone::Battlefield,
        "back under its owner's control"
    );
    assert_eq!(g.obj(bears).controller, 1);
}

#[test]
fn oblivion_ring_targets_another_nonland_permanent() {
    let mut g = table();
    let sol = put(&mut g, 0, "Sol Ring");
    let ring = hand(&mut g, 0, "Oblivion Ring");
    act(&mut g, Action::Cast(ring));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let choices = g.legal_actions();
    assert!(
        choices.contains(&Action::Target(obj(sol))),
        "any nonland permanent, yours too"
    );
    assert!(!choices.contains(&Action::Target(obj(ring))), "another");
    let forest = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    assert!(!choices.contains(&Action::Target(obj(forest))), "nonland");
}

#[test]
fn oblivion_ring_gone_before_its_enters_trigger_resolves_exiles_for_good() {
    let mut g = table();
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Oblivion Ring");
    act(&mut g, Action::Cast(ring));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(bears)));
    assert_eq!(
        g.pending,
        Pending::Priority(0),
        "the enters trigger is on the stack"
    );
    let within = hand(&mut g, 0, "Beast Within");
    act(&mut g, Action::Cast(within));
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(
        zone(&g, bears),
        Zone::Exile,
        "its leaves trigger had nothing to return"
    );
}

// ---- Ondu Inversion // Ondu Skyruins ----

#[test]
fn ondu_inversion_destroys_all_nonland_permanents() {
    let mut g = table();
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let sol = put(&mut g, 0, "Sol Ring");
    let theirs = ready(&mut g, 1, "Llanowar Elves");
    let arena = put(&mut g, 1, "Phyrexian Arena");
    let lands = |g: &Game| g.battlefield.iter().filter(|&&x| g.def_of(x).types.land).count();
    let before = lands(&g);
    cast(&mut g, 0, "Ondu Inversion // Ondu Skyruins", &[], &[]);
    for c in [mine, sol, theirs, arena] {
        assert_eq!(zone(&g, c), Zone::Graveyard);
    }
    assert_eq!(lands(&g), before, "lands stay");
    let defs = &set("CMD").unwrap().defs;
    let skyruins = defs[cid("Ondu Inversion // Ondu Skyruins")]
        .back
        .as_ref()
        .unwrap();
    assert!(skyruins.enters_tapped);
    assert!(skyruins.types.land);
}

// ---- Polukranos Reborn // Polukranos, Engine of Ruin ----

fn hydra_tokens(g: &Game, p: usize) -> Vec<ObjId> {
    g.creatures(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == "Phyrexian Hydra")
        .collect()
}

#[test]
fn polukranos_transforms_at_sorcery_speed() {
    let mut g = table();
    let pk = ready(&mut g, 0, "Polukranos Reborn // Polukranos, Engine of Ruin");
    assert_eq!(g.power(pk), 4);
    assert!(g.keywords(pk).has(Keywords::REACH));
    act(&mut g, Action::Activate(pk, 0));
    resolve_all(&mut g, &[Action::Amount(0)]); // lane EC: {W/P} paid with mana
    assert!(g.obj(pk).transformed);
    assert_eq!(g.def_of(pk).name, "Polukranos, Engine of Ruin");
    assert_eq!((g.power(pk), g.toughness(pk)), (6, 6));
    assert!(g.keywords(pk).has(Keywords::LIFELINK));
    assert!(g.keywords(pk).has(Keywords::REACH));
}

#[test]
fn polukranos_engine_of_ruin_makes_two_hydras_when_another_nontoken_hydra_dies() {
    let mut g = table();
    let pk = ready(&mut g, 0, "Polukranos Reborn // Polukranos, Engine of Ruin");
    g.objects[pk.0 as usize].transformed = true;
    let hydra = with_counters(&mut g, 0, "Hungering Hydra", 2);
    cast(&mut g, 0, "Doom Blade", &[obj(hydra)], &[]);
    let tokens = hydra_tokens(&g, 0);
    assert_eq!(tokens.len(), 2);
    let reach = tokens
        .iter()
        .filter(|&&t| g.keywords(t).has(Keywords::REACH))
        .count();
    let lifelink = tokens
        .iter()
        .filter(|&&t| g.keywords(t).has(Keywords::LIFELINK))
        .count();
    assert_eq!((reach, lifelink), (1, 1));
    for &t in &tokens {
        assert_eq!((g.power(t), g.toughness(t)), (3, 3));
    }
    // A Hydra token dying isn't a nontoken Hydra.
    cast(&mut g, 0, "Doom Blade", &[obj(tokens[0])], &[]);
    assert_eq!(hydra_tokens(&g, 0).len(), 1);
    // Nor is a non-Hydra.
    let bears = ready(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Doom Blade", &[obj(bears)], &[]);
    assert_eq!(hydra_tokens(&g, 0).len(), 1);
}

#[test]
fn polukranos_engine_of_ruin_makes_two_hydras_when_it_dies() {
    let mut g = table();
    let pk = ready(&mut g, 0, "Polukranos Reborn // Polukranos, Engine of Ruin");
    g.objects[pk.0 as usize].transformed = true;
    cast(&mut g, 0, "Doom Blade", &[obj(pk)], &[]);
    assert_eq!(zone(&g, pk), Zone::Graveyard);
    assert_eq!(hydra_tokens(&g, 0).len(), 2);
}

#[test]
fn polukranos_reborn_front_face_has_no_dies_trigger() {
    let mut g = table();
    let pk = ready(&mut g, 0, "Polukranos Reborn // Polukranos, Engine of Ruin");
    let hydra = with_counters(&mut g, 0, "Hungering Hydra", 2);
    cast(&mut g, 0, "Doom Blade", &[obj(hydra)], &[]);
    cast(&mut g, 0, "Doom Blade", &[obj(pk)], &[]);
    assert!(hydra_tokens(&g, 0).is_empty());
}

// ---- Primordial Hydra ----

#[test]
fn primordial_hydra_doubles_its_counters_each_upkeep_and_tramples_at_ten() {
    let mut g = table();
    let hydra = with_counters(&mut g, 0, "Primordial Hydra", 3);
    assert!(!g.keywords(hydra).has(Keywords::TRAMPLE));
    let turn = g.turn;
    advance(&mut g, |g| {
        g.turn > turn && g.active == 1 && g.step == Step::Main1
    });
    assert_eq!(g.obj(hydra).counters, 3, "your upkeep only");
    advance(&mut g, |g| g.active == 0 && g.step == Step::Draw);
    assert_eq!(g.obj(hydra).counters, 6);
    assert!(!g.keywords(hydra).has(Keywords::TRAMPLE), "six counters");
    g.objects[hydra.0 as usize].counters = 10;
    assert!(g.keywords(hydra).has(Keywords::TRAMPLE), "ten or more");
}

#[test]
fn primordial_hydra_enters_with_x_counters() {
    let mut g = table();
    let hydra = cast_x(&mut g, "Primordial Hydra", 3, &[]);
    assert_eq!(g.obj(hydra).counters, 3);
    assert_eq!(g.power(hydra), 3);
}

// ---- Protean Hydra ----

#[test]
fn protean_hydra_prevents_damage_by_losing_counters_and_regrows_two_each_at_end_step() {
    let mut g = table();
    let hydra = cast_x(&mut g, "Protean Hydra", 5, &[]);
    assert_eq!(g.obj(hydra).counters, 5);
    cast(&mut g, 0, "Lightning Bolt", &[obj(hydra)], &[]);
    assert_eq!(zone(&g, hydra), Zone::Battlefield);
    assert_eq!(g.obj(hydra).damage, 0, "the damage is prevented");
    assert_eq!(g.obj(hydra).counters, 2, "three counters removed");
    advance(&mut g, |g| g.step == Step::Cleanup || g.active == 1);
    assert_eq!(
        g.obj(hydra).counters,
        8,
        "two for each counter removed, at the end step"
    );
    let turn = g.turn;
    advance(&mut g, |g| {
        g.turn > turn && g.active == 0 && g.step == Step::Main1
    });
    assert_eq!(g.obj(hydra).counters, 8, "once");
}

#[test]
fn protean_hydra_regrows_counters_removed_any_way() {
    let mut g = table();
    let hydra = with_counters(&mut g, 0, "Protean Hydra", 3);
    act(&mut g, Action::PassPriority); // seen with three
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    g.objects[hydra.0 as usize].counters = 1; // two removed by something else
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(hydra).counters, 5);
}

#[test]
fn protean_hydra_dies_when_damage_takes_its_last_counters() {
    let mut g = table();
    let hydra = with_counters(&mut g, 0, "Protean Hydra", 2);
    cast(&mut g, 0, "Lightning Bolt", &[obj(hydra)], &[]);
    assert_eq!(zone(&g, hydra), Zone::Graveyard, "a 0/0 with no counters left");
}

// ---- Radiant Grove ----

#[test]
fn radiant_grove_enters_tapped_and_taps_for_green_or_white() {
    let mut g = table();
    let grove = hand(&mut g, 0, "Radiant Grove");
    act(&mut g, Action::PlayLand(grove));
    assert_eq!(zone(&g, grove), Zone::Battlefield);
    assert!(g.obj(grove).tapped);
    let mana = g.def_of(grove).mana.expect("a mana ability");
    assert_eq!(mana.colors, [true, false, false, false, true], "{{G}} or {{W}}");
    assert!(!mana.colorless);
}

// ---- Steelbane Hydra ----

#[test]
fn steelbane_hydra_removes_a_counter_to_destroy_an_artifact_or_enchantment() {
    let mut g = table();
    let hydra = with_counters(&mut g, 0, "Steelbane Hydra", 2);
    let sol = put(&mut g, 1, "Sol Ring");
    let arena = put(&mut g, 1, "Phyrexian Arena");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(hydra, 0));
    assert!(!g.legal_actions().contains(&Action::Target(obj(bears))));
    act(&mut g, Action::Target(obj(sol)));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, sol), Zone::Graveyard);
    assert_eq!(g.obj(hydra).counters, 1);
    act(&mut g, Action::Activate(hydra, 0));
    act(&mut g, Action::Target(obj(arena)));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, arena), Zone::Graveyard);
    assert_eq!(zone(&g, hydra), Zone::Graveyard, "its last counter: a 0/0");
}

// ---- The Wind Crystal ----

#[test]
fn the_wind_crystal_discounts_white_spells_and_doubles_life_gain() {
    let mut g = table();
    let crystal = ready(&mut g, 0, "The Wind Crystal");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let tapped = tapped_lands(&g, 0);
    cast(&mut g, 0, "Wrath of God", &[], &[]);
    assert_eq!(tapped_lands(&g, 0), tapped + 3, "{{2}}{{W}}{{W}} for three");
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(crystal, 0));
    resolve_all(&mut g, &[]);
    assert!(g.obj(crystal).tapped);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
    let (mine, theirs) = (g.players[0].life, g.players[1].life);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, theirs - 2);
    assert_eq!(g.players[0].life, mine + 4, "lifelink's 2, doubled");
}
