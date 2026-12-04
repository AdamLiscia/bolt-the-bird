//! Mac lane T, Light-Paws (NL 160): the Auras and Aura helpers that needed engine pieces (game/lp_t.rs).
//! One behavior test per card, plus regressions for the shared paths they touch (umbra armor, aura
//! discounts, becoming the target of a spell).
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

/// `name` put onto the battlefield under `p`'s control attached to `on`.
fn enchant(g: &mut Game, p: usize, name: &str, on: ObjId) -> ObjId {
    let a = hand(g, p, name);
    let z = g.obj(on).zcc;
    assert!(g.put_aura_attached(a, on, z, p), "{name} attaches");
    a
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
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
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn attached(g: &Game, a: ObjId, to: ObjId) -> bool {
    g.obj(a).zone == Zone::Battlefield && g.obj(a).attached_to == Some((to, g.obj(to).zcc))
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

#[test]
fn every_lane_lp_t_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_T_SCRIPTED {
        supported(name);
    }
}

// ---- Auras put onto the battlefield without being cast ----

#[test]
fn retether_returns_each_aura_onto_a_creature_and_leaves_the_rest() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ws = grave(&mut g, 0, "Wingspan Stride");
    let sprawl = grave(&mut g, 0, "Utopia Sprawl"); // enchant Forest: not a creature
    let mantle = grave(&mut g, 0, "Spirit Mantle");
    let ret = hand(&mut g, 0, "Retether");
    act(&mut g, Action::Cast(ret));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0), "the Auras' owner chooses");
    assert!(matches!(
        decision(&g),
        Decision::GraveyardAuraEntersAttachedTo { aura, creatures_only: true, .. } if aura == ws
    ));
    let offered = picks(&g);
    assert!(offered.contains(&ghoul) && offered.contains(&bears));
    assert!(
        offered.iter().all(|&x| g.types_of(x).creature),
        "only creatures can be enchanted this way"
    );
    act(&mut g, Action::Pick(ghoul));
    // Utopia Sprawl could only enchant a Forest: it isn't asked about.
    assert!(matches!(
        decision(&g),
        Decision::GraveyardAuraEntersAttachedTo { aura, .. } if aura == mantle
    ));
    resolve_all(&mut g, &[Action::Pick(bears)]);
    assert!(attached(&g, ws, ghoul));
    assert!(attached(&g, mantle, bears));
    assert_eq!(g.obj(mantle).controller, 0, "under your control");
    assert_eq!(
        g.obj(sprawl).zone,
        Zone::Graveyard,
        "nothing it can enchant this way"
    );
    assert!(g.keywords(ghoul).has(Keywords::FLYING));
    assert_eq!(g.obj(ret).zone, Zone::Graveyard);
}

#[test]
fn retether_with_no_creature_leaves_every_aura_in_the_graveyard() {
    let mut g = table();
    let ws = grave(&mut g, 0, "Wingspan Stride");
    let ret = hand(&mut g, 0, "Retether");
    play(&mut g, ret, false, &[], &[]);
    assert_eq!(g.obj(ws).zone, Zone::Graveyard);
}

#[test]
fn open_the_vaults_returns_artifacts_and_enchantments_from_all_graveyards_to_their_owners() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let ring = grave(&mut g, 0, "Sol Ring");
    let ws = grave(&mut g, 0, "Wingspan Stride");
    let boots = grave(&mut g, 1, "Swiftfoot Boots");
    let armor = grave(&mut g, 1, "Blanchwood Armor");
    let bears = grave(&mut g, 1, "Grizzly Bears");
    let vaults = hand(&mut g, 0, "Open the Vaults");
    act(&mut g, Action::Cast(vaults));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(picks(&g), vec![ghoul], "only what's already on the battlefield");
    act(&mut g, Action::Pick(ghoul));
    assert_eq!(
        g.pending,
        Pending::Decide(1),
        "Blanchwood Armor's owner chooses for it"
    );
    resolve_all(&mut g, &[Action::Pick(ghoul)]);
    assert_eq!((g.obj(ring).zone, g.obj(ring).controller), (Zone::Battlefield, 0));
    assert_eq!(
        (g.obj(boots).zone, g.obj(boots).controller),
        (Zone::Battlefield, 1)
    );
    assert_eq!(g.obj(boots).attached_to, None);
    assert!(attached(&g, ws, ghoul) && attached(&g, armor, ghoul));
    assert_eq!(g.obj(armor).controller, 1, "under its owner's control");
    assert_eq!(
        g.power(ghoul),
        2 + 1 + 5,
        "Blanchwood Armor counts its controller's five Forests"
    );
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "creature cards stay");
}

#[test]
fn mantle_of_the_ancients_returns_auras_and_equipment_attached_and_counts_them() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ws = grave(&mut g, 0, "Wingspan Stride");
    let boots = grave(&mut g, 0, "Swiftfoot Boots");
    let sprawl = grave(&mut g, 0, "Utopia Sprawl");
    let ring = grave(&mut g, 0, "Sol Ring");
    let theirs = grave(&mut g, 1, "Blanchwood Armor");
    let mantle = hand(&mut g, 0, "Mantle of the Ancients");
    act(&mut g, Action::Cast(mantle));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(ghoul))));
    assert!(
        !legal.contains(&Action::Target(obj(bears))),
        "enchant creature you control"
    );
    act(&mut g, Action::Target(obj(ghoul)));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let legal = g.legal_actions();
    for c in [ws, boots, sprawl] {
        assert!(
            legal.contains(&Action::Target(obj(c))),
            "an Aura or Equipment card"
        );
    }
    assert!(
        !legal.contains(&Action::Target(obj(ring))),
        "not an Aura or Equipment"
    );
    assert!(
        !legal.contains(&Action::Target(obj(theirs))),
        "from your graveyard"
    );
    act(&mut g, Action::Target(obj(ws)));
    act(&mut g, Action::Target(obj(boots)));
    act(&mut g, Action::Target(obj(sprawl)));
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert!(attached(&g, mantle, ghoul) && attached(&g, ws, ghoul) && attached(&g, boots, ghoul));
    assert_eq!(
        g.obj(sprawl).zone,
        Zone::Graveyard,
        "can't enchant a creature: stays"
    );
    // Mantle, Wingspan Stride and the Boots: +3/+3, and Wingspan Stride's own +1/+1.
    assert_eq!((g.power(ghoul), g.toughness(ghoul)), (2 + 3 + 1, 2 + 3 + 1));
    assert!(
        g.keywords(ghoul).has(Keywords::HEXPROOF),
        "the Boots are attached"
    );
}

#[test]
fn flickerform_exiles_the_creature_with_its_auras_and_returns_them_together_at_the_end_step() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let ff = enchant(&mut g, 0, "Flickerform", ghoul);
    let ws = enchant(&mut g, 0, "Wingspan Stride", ghoul);
    let armor = enchant(&mut g, 1, "Blanchwood Armor", ghoul); // an opponent's Aura on it
    g.objects[ghoul.0 as usize].counters = 2;
    act(&mut g, Action::Activate(ff, 0));
    resolve_all(&mut g, &[]);
    for c in [ghoul, ff, ws, armor] {
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
    advance(&mut g, |g| g.step == Step::End);
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield, "back at the next end step");
    assert_eq!(g.obj(ghoul).counters, 0, "a new object");
    for a in [ff, ws, armor] {
        assert!(attached(&g, a, ghoul), "returned attached to it");
    }
    assert_eq!(g.obj(armor).controller, 1, "under its owner's control");
    assert_eq!(g.power(ghoul), 2 + 1 + 5);
}

#[test]
fn flickerform_on_a_token_leaves_the_auras_in_exile() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    g.objects[ghoul.0 as usize].copy_token = true; // a token copy: it can't come back
    let ff = enchant(&mut g, 0, "Flickerform", ghoul);
    act(&mut g, Action::Activate(ff, 0));
    resolve_all(&mut g, &[]);
    advance(&mut g, |g| g.step == Step::End);
    assert_eq!(g.obj(ff).zone, Zone::Exile, "\"If you do\": it didn't");
}

// ---- Aura spells cost {1} less; heroic ----

#[test]
fn hero_of_iroas_makes_auras_cheaper_and_grows_when_you_target_it() {
    let mut g = table();
    let hero = put(&mut g, 0, "Hero of Iroas");
    let destiny = hand(&mut g, 0, "Angelic Destiny");
    play(&mut g, destiny, false, &[obj(hero)], &[]);
    assert_eq!(tapped_lands(&g, 0), 3, "{{2}}{{W}}{{W}} for {{1}}{{W}}{{W}}");
    assert_eq!(g.obj(hero).counters, 1, "heroic: an Aura spell that targets it");
    let gg = hand(&mut g, 0, "Giant Growth");
    play(&mut g, gg, false, &[obj(hero)], &[]);
    assert_eq!(g.obj(hero).counters, 2);
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let gg = hand(&mut g, 0, "Giant Growth");
    play(&mut g, gg, false, &[obj(ghoul)], &[]);
    assert_eq!(g.obj(hero).counters, 2, "a spell that targets something else");
    // A non-Aura spell isn't cheaper.
    let tapped = tapped_lands(&g, 0);
    let murder = hand(&mut g, 0, "Hero's Downfall");
    play(&mut g, murder, false, &[obj(ghoul)], &[]);
    assert_eq!(tapped_lands(&g, 0), tapped + 3);
}

#[test]
fn heroic_ignores_an_opponents_spell_that_targets_it() {
    let mut g = table();
    let hero = put(&mut g, 0, "Hero of Iroas");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    g.objects[hero.0 as usize].counters = 2; // survives the Bolt as a 4/4
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(hero)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(hero).zone, Zone::Battlefield);
    assert_eq!(g.obj(hero).counters, 2, "\"you cast\": not the opponent");
}

#[test]
fn transcendent_envoy_and_hero_of_iroas_each_take_one_off_an_aura() {
    let mut g = table();
    put(&mut g, 0, "Transcendent Envoy");
    let hero = put(&mut g, 0, "Hero of Iroas");
    let destiny = hand(&mut g, 0, "Angelic Destiny");
    play(&mut g, destiny, false, &[obj(hero)], &[]);
    assert_eq!(tapped_lands(&g, 0), 2, "{{W}}{{W}}: the colored part stays");
}

#[test]
fn transcendent_envoy_makes_aura_spells_cost_one_less() {
    let mut g = table();
    let envoy = put(&mut g, 0, "Transcendent Envoy");
    assert!(g.keywords(envoy).has(Keywords::FLYING));
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let destiny = hand(&mut g, 0, "Angelic Destiny");
    play(&mut g, destiny, false, &[obj(ghoul)], &[]);
    assert_eq!(tapped_lands(&g, 0), 3);
    assert_eq!(g.obj(ghoul).counters, 0, "no heroic here");
}

// ---- Angelic Destiny, Sunbond, Light of Promise, Spirit Mantle ----

#[test]
fn angelic_destiny_makes_an_angel_and_returns_to_hand_when_it_dies() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let destiny = hand(&mut g, 0, "Angelic Destiny");
    play(&mut g, destiny, false, &[obj(ghoul)], &[]);
    assert_eq!((g.power(ghoul), g.toughness(ghoul)), (6, 6));
    let k = g.keywords(ghoul);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE));
    assert!(
        g.has_subtype(ghoul, "Angel") && g.has_subtype(ghoul, "Zombie"),
        "in addition"
    );
    let murder = hand(&mut g, 0, "Hero's Downfall");
    play(&mut g, murder, false, &[obj(ghoul)], &[]);
    assert_eq!(g.obj(ghoul).zone, Zone::Graveyard);
    assert_eq!(g.obj(destiny).zone, Zone::Hand, "back to its owner's hand");
}

#[test]
fn sunbond_puts_that_many_counters_when_you_gain_life() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sb = hand(&mut g, 0, "Sunbond");
    play(&mut g, sb, false, &[obj(ghoul)], &[]);
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    play(&mut g, swords, false, &[obj(bears)], &[]); // its controller (you) gains 2
    assert_eq!(g.players[0].life, 42);
    assert_eq!(g.obj(ghoul).counters, 2, "that many +1/+1 counters");
}

#[test]
fn light_of_promise_on_an_opponents_creature_counts_its_controllers_life_gain() {
    let mut g = table();
    let theirs = put(&mut g, 1, "Hungry Ghoul");
    let their_bears = put(&mut g, 1, "Grizzly Bears");
    let my_bears = put(&mut g, 0, "Grizzly Bears");
    let lop = hand(&mut g, 0, "Light of Promise");
    play(&mut g, lop, false, &[obj(theirs)], &[]);
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    play(&mut g, swords, false, &[obj(my_bears)], &[]);
    assert_eq!(g.obj(theirs).counters, 0, "\"you\" is the creature's controller");
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    play(&mut g, swords, false, &[obj(their_bears)], &[]);
    assert_eq!(g.players[1].life, 42);
    assert_eq!(g.obj(theirs).counters, 2);
}

#[test]
fn spirit_mantle_pumps_and_gives_protection_from_creatures() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let sm = hand(&mut g, 0, "Spirit Mantle");
    play(&mut g, sm, false, &[obj(ghoul)], &[]);
    assert_eq!((g.power(ghoul), g.toughness(ghoul)), (3, 3));
    assert!(g.attached_type_protected(ghoul, bears), "from creatures");
    let murder = hand(&mut g, 1, "Hero's Downfall");
    assert!(!g.attached_type_protected(ghoul, murder), "not from an instant");
}

// ---- Umbra Mystic (and umbra armor as before) ----

#[test]
fn umbra_mystic_gives_your_enchanted_permanents_auras_umbra_armor() {
    let mut g = table();
    put(&mut g, 0, "Umbra Mystic");
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let ws = enchant(&mut g, 0, "Wingspan Stride", ghoul);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let on_theirs = enchant(&mut g, 0, "Spirit Mantle", theirs); // my Aura, their creature
    let plain = put(&mut g, 0, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Hero's Downfall");
    play(&mut g, murder, false, &[obj(ghoul)], &[]);
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield, "umbra armor");
    assert_eq!(g.obj(ws).zone, Zone::Graveyard, "the Aura is destroyed instead");
    let murder = hand(&mut g, 0, "Hero's Downfall");
    play(&mut g, murder, false, &[obj(theirs)], &[]);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "not a permanent you control");
    assert_eq!(g.obj(on_theirs).zone, Zone::Graveyard);
    untap_lands(&mut g, 0); // a third {B}{B}
    let murder = hand(&mut g, 0, "Hero's Downfall");
    play(&mut g, murder, false, &[obj(plain)], &[]);
    assert_eq!(g.obj(plain).zone, Zone::Graveyard, "no Aura on it");
}

#[test]
fn without_umbra_mystic_a_plain_aura_saves_nothing_and_bear_umbra_still_does() {
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let ws = enchant(&mut g, 0, "Wingspan Stride", ghoul);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let umbra = enchant(&mut g, 0, "Bear Umbra", bears);
    let damnation = hand(&mut g, 0, "Damnation");
    play(&mut g, damnation, false, &[], &[]);
    assert_eq!(g.obj(ghoul).zone, Zone::Graveyard);
    assert_eq!(g.obj(ws).zone, Zone::Graveyard);
    assert_eq!(
        g.obj(bears).zone,
        Zone::Battlefield,
        "Bear Umbra's own umbra armor"
    );
    assert_eq!(g.obj(umbra).zone, Zone::Graveyard);
}

#[test]
fn a_spell_targeting_a_creature_without_heroic_adds_no_counter() {
    // The cast-path hook only fires heroic: Ajani's Pridemate-style counters stay as they were.
    let mut g = table();
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let gg = hand(&mut g, 0, "Giant Growth");
    play(&mut g, gg, false, &[obj(ghoul)], &[]);
    assert_eq!(g.obj(ghoul).counters, 0);
    assert_eq!(g.power(ghoul), 5);
}
