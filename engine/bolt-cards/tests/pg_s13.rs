//! Mac lane S, round 13: Kenrith (NL 426). One behavior test per card.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ManaSource, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool at player 0's first main phase on turn 3, five of each basic
/// for both players.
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
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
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

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

fn untap_all_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

fn tap_all_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
}

/// Activates ability `n` of `id` with these targets, then passes until the stack is empty.
fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target], answers: &[Action]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn pool(g: &Game, p: usize) -> Vec<ManaSource> {
    g.players[p].pool.clone()
}

fn one_color(c: usize) -> ManaSource {
    ManaSource::of(&[bolt_core::Color::ALL[c]])
}

// ---- Kenrith (NL 426), main deck ----

#[test]
fn agatha_discounts_creatures_abilities_by_her_power_and_pumps_the_others() {
    let mut g = table();
    let agatha = put(&mut g, 0, "Agatha of the Vile Cauldron");
    let bears = put(&mut g, 0, "Grizzly Bears");
    // {4}{R}{G} less {1} (her power): five lands.
    activate(&mut g, agatha, 0, &[], &[]);
    assert_eq!(tapped_lands(&g, 0), 5);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.keywords(bears).has(bolt_core::Keywords::TRAMPLE));
    assert!(g.keywords(bears).has(bolt_core::Keywords::HASTE));
    assert_eq!(g.power(agatha), 1, "other creatures only");
}

#[test]
fn biomancers_familiar_discounts_and_lets_a_creature_adapt_again() {
    let mut g = table();
    let fam = ready(&mut g, 0, "Biomancer's Familiar");
    let druid = put(&mut g, 0, "Incubation Druid");
    g.objects[druid.0 as usize].counters = 1;
    // Adapt 3 with a counter already on it does nothing.
    activate(&mut g, druid, 6, &[], &[]);
    assert_eq!(g.obj(druid).counters, 1);
    assert_eq!(tapped_lands(&g, 0), 3, "{{3}}{{G}}{{G}} less {{2}}");
    activate(&mut g, fam, 0, &[obj(druid)], &[]);
    activate(&mut g, druid, 6, &[], &[]);
    assert_eq!(g.obj(druid).counters, 4, "adapted as though it had none");
    untap_all_lands(&mut g, 0); // three adapts need six green
                                // Only the next time.
    activate(&mut g, druid, 6, &[], &[]);
    assert_eq!(g.obj(druid).counters, 4);
}

#[test]
fn faerie_mastermind_draws_when_an_opponent_draws_their_second_card() {
    let mut g = table();
    let fm = put(&mut g, 0, "Faerie Mastermind");
    let hands = [g.players[0].hand.len(), g.players[1].hand.len()];
    activate(&mut g, fm, 0, &[], &[]);
    assert_eq!(g.players[0].hand.len(), hands[0] + 1);
    assert_eq!(g.players[1].hand.len(), hands[1] + 1);
    activate(&mut g, fm, 0, &[], &[]);
    assert_eq!(g.players[1].hand.len(), hands[1] + 2);
    assert_eq!(
        g.players[0].hand.len(),
        hands[0] + 3,
        "the opponent's second card: you draw"
    );
}

#[test]
fn freed_from_the_real_taps_and_untaps_the_enchanted_creature() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Freed from the Real");
    play(&mut g, aura, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(bears));
    activate(&mut g, aura, 0, &[], &[]);
    assert!(g.obj(bears).tapped);
    activate(&mut g, aura, 1, &[], &[]);
    assert!(!g.obj(bears).tapped);
    assert_eq!(tapped_lands(&g, 0), 5, "an Aura's abilities aren't a creature's");
}

#[test]
fn incubation_druid_adds_one_land_type_or_three_with_a_counter() {
    let mut g = table();
    let druid = ready(&mut g, 0, "Incubation Druid");
    // The basics make the five colors; none makes {C}, so that ability isn't offered.
    let offered = g.legal_actions();
    for t in 0..5 {
        assert!(offered.contains(&Action::Activate(druid, t)));
    }
    assert!(
        !offered.contains(&Action::Activate(druid, 5)),
        "no land makes {{C}}"
    );
    act(&mut g, Action::Activate(druid, 1));
    assert_eq!(pool(&g, 0), vec![one_color(1)]);
    // With a +1/+1 counter: three of that type.
    let druid2 = ready(&mut g, 0, "Incubation Druid");
    g.objects[druid2.0 as usize].counters = 1;
    act(&mut g, Action::Activate(druid2, 4));
    assert_eq!(pool(&g, 0)[1..], vec![one_color(4); 3]);
}

#[test]
fn teferi_time_raveler_limits_the_opponent_flashes_sorceries_and_bounces() {
    let mut g = table();
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let teferi = put(&mut g, 0, "Teferi, Time Raveler");
    g.objects[teferi.0 as usize].loyalty = 4;
    // Player 0 casts a flash creature; player 1 can't respond with an instant.
    let fm = hand(&mut g, 0, "Faerie Mastermind");
    act(&mut g, Action::Cast(fm));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(
        !g.legal_actions().contains(&Action::Cast(bolt)),
        "only as a sorcery"
    );
    resolve_all(&mut g, &[]);
    // +1: sorceries as though they had flash, with a spell on the stack.
    act(&mut g, Action::Loyalty(teferi, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(teferi).loyalty, 5);
    let wrath = hand(&mut g, 0, "Wrath of God");
    untap_all_lands(&mut g, 0);
    let fm2 = hand(&mut g, 0, "Faerie Mastermind");
    act(&mut g, Action::Cast(fm2));
    assert!(
        g.legal_actions().contains(&Action::Cast(wrath)),
        "a sorcery with a spell on the stack"
    );
    resolve_all(&mut g, &[]);
    // -3: return up to one target artifact, creature, or enchantment, and draw.
    let bears = put(&mut g, 1, "Grizzly Bears");
    let n = g.players[0].hand.len();
    g.objects[teferi.0 as usize].loyalty_turn = 0;
    act(&mut g, Action::Loyalty(teferi, 1));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn vigean_graftmage_grafts_and_untaps_creatures_with_counters() {
    let mut g = table();
    let gm = hand(&mut g, 0, "Vigean Graftmage");
    play(&mut g, gm, false, &[], &[]);
    assert_eq!(g.obj(gm).counters, 2, "Graft 2");
    // Another creature enters: you may move a counter onto it.
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[Action::Yes]);
    assert_eq!((g.obj(gm).counters, g.obj(bears).counters), (1, 1));
    // Untap target creature with a +1/+1 counter on it.
    g.objects[bears.0 as usize].tapped = true;
    let plain = put(&mut g, 0, "Grizzly Bears");
    g.objects[plain.0 as usize].tapped = true;
    act(&mut g, Action::Activate(gm, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(plain))),
        "no counter: not a target"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert!(!g.obj(bears).tapped);
}

#[test]
fn vivi_ornitier_adds_mana_by_power_once_and_grows_on_noncreature_spells() {
    let mut g = table();
    let vivi = put(&mut g, 0, "Vivi Ornitier");
    g.objects[vivi.0 as usize].counters = 2;
    act(&mut g, Action::Activate(vivi, 0));
    let either = ManaSource::of(&[bolt_core::Color::Blue, bolt_core::Color::Red]);
    assert_eq!(pool(&g, 0), vec![either; 2]);
    assert!(
        !g.legal_actions().contains(&Action::Activate(vivi, 0)),
        "once each turn"
    );
    let ring = hand(&mut g, 0, "Sol Ring");
    play(&mut g, ring, false, &[], &[]);
    assert_eq!(g.obj(vivi).counters, 3);
    assert_eq!(g.players[1].life, 39);
}

// ---- Kenrith (NL 426), sideboard ----

#[test]
fn accomplished_alchemist_adds_the_life_gained_this_turn_in_one_color() {
    let mut g = table();
    let al = ready(&mut g, 0, "Accomplished Alchemist");
    g.life_gained_this_turn[0] = 3;
    act(&mut g, Action::Activate(al, 0));
    act(&mut g, Action::Mode(4));
    assert_eq!(pool(&g, 0), vec![one_color(4); 3]);
}

#[test]
fn approach_of_the_second_sun_goes_seventh_then_wins_the_second_time() {
    let mut g = table();
    let a1 = hand(&mut g, 0, "Approach of the Second Sun");
    play(&mut g, a1, false, &[], &[]);
    assert_eq!(g.players[0].life, 47);
    let lib = &g.players[0].library;
    assert_eq!(lib[lib.len() - 7], a1, "seventh from the top");
    untap_all_lands(&mut g, 0);
    let a2 = hand(&mut g, 0, "Approach of the Second Sun");
    play(&mut g, a2, false, &[], &[]);
    assert_eq!(g.result, Some(bolt_core::Outcome::Winner(0)));
}

#[test]
fn arbor_adherent_adds_the_greatest_other_toughness_in_one_color() {
    let mut g = table();
    let a = ready(&mut g, 0, "Arbor Adherent");
    put(&mut g, 0, "Arbor Adherent");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(a, 0));
    act(&mut g, Action::Mode(0));
    assert_eq!(pool(&g, 0), vec![one_color(0); 4]);
}

#[test]
fn chromatic_orrery_spends_any_mana_as_any_color_and_draws_per_color() {
    let mut g = table();
    let orrery = put(&mut g, 0, "Chromatic Orrery");
    let islands: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Island")
        .collect();
    for i in islands {
        g.objects[i.0 as usize].tapped = true;
    }
    let fm = hand(&mut g, 0, "Faerie Mastermind");
    assert!(g.legal_actions().contains(&Action::Cast(fm)), "no Island needed");
    play(&mut g, fm, false, &[], &[]);
    assert_eq!(g.obj(fm).zone, Zone::Battlefield);
    put(&mut g, 0, "Grizzly Bears");
    let n = g.players[0].hand.len();
    g.objects[orrery.0 as usize].since_turn = 0;
    activate(&mut g, orrery, 0, &[], &[]);
    assert_eq!(g.players[0].hand.len(), n + 2, "green and blue");
}

#[test]
fn composite_golem_sacrifices_for_wubrg() {
    let mut g = table();
    let golem = put(&mut g, 0, "Composite Golem");
    act(&mut g, Action::Activate(golem, 0));
    assert_eq!(g.obj(golem).zone, Zone::Graveyard);
    assert_eq!(pool(&g, 0), (0..5).map(one_color).collect::<Vec<_>>());
}

#[test]
fn crab_umbra_untaps_and_saves_the_creature() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let umbra = hand(&mut g, 0, "Crab Umbra");
    play(&mut g, umbra, false, &[obj(bears)], &[]);
    g.objects[bears.0 as usize].tapped = true;
    activate(&mut g, umbra, 0, &[], &[]);
    assert!(!g.obj(bears).tapped);
    let wrath = hand(&mut g, 0, "Wrath of God");
    play(&mut g, wrath, false, &[], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "umbra armor");
    assert_eq!(g.obj(umbra).zone, Zone::Graveyard);
}

#[test]
fn pemmins_aura_untaps_grants_and_shifts_power() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Pemmin's Aura");
    play(&mut g, aura, false, &[obj(bears)], &[]);
    g.objects[bears.0 as usize].tapped = true;
    activate(&mut g, aura, 0, &[], &[]);
    assert!(!g.obj(bears).tapped);
    activate(&mut g, aura, 1, &[], &[]);
    activate(&mut g, aura, 2, &[], &[]);
    assert!(g.keywords(bears).has(bolt_core::Keywords::FLYING));
    assert!(g.keywords(bears).has(bolt_core::Keywords::SHROUD));
    activate(&mut g, aura, 3, &[], &[]);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 1));
    activate(&mut g, aura, 4, &[], &[]);
    activate(&mut g, aura, 4, &[], &[]);
    assert_eq!((g.power(bears), g.toughness(bears)), (1, 3));
}

#[test]
fn redshift_mana_pays_only_abilities_and_exhaust_puts_permanents_in() {
    let mut g = table();
    let red = ready(&mut g, 0, "Redshift, Rocketeer Chief");
    let gm = put(&mut g, 0, "Vigean Graftmage");
    g.objects[gm.0 as usize].counters = 2;
    g.objects[gm.0 as usize].tapped = true;
    let div = hand(&mut g, 0, "Faerie Mastermind");
    tap_all_lands(&mut g, 0);
    act(&mut g, Action::Activate(red, 1)); // two blue, for abilities
    assert!(pool(&g, 0).is_empty());
    assert!(!g.legal_actions().contains(&Action::Cast(div)), "not for spells");
    activate(&mut g, gm, 0, &[obj(gm)], &[]);
    assert!(!g.obj(gm).tapped, "{{1}}{{U}} paid with it");
    // Exhaust: any number of permanent cards from your hand.
    let mut g = table();
    let red = put(&mut g, 0, "Redshift, Rocketeer Chief");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    activate(
        &mut g,
        red,
        5,
        &[],
        &[Action::Pick(bears), Action::Pick(ring), Action::No],
    );
    assert_eq!(
        (g.obj(bears).zone, g.obj(ring).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert!(
        !g.legal_actions().contains(&Action::Activate(red, 5)),
        "only once"
    );
}

#[test]
fn training_grounds_discounts_creatures_abilities_to_at_least_one_mana() {
    let mut g = table();
    put(&mut g, 0, "Training Grounds");
    let druid = put(&mut g, 0, "Incubation Druid");
    activate(&mut g, druid, 6, &[], &[]);
    assert_eq!(tapped_lands(&g, 0), 3, "{{3}}{{G}}{{G}} less {{2}}");
    let gm = put(&mut g, 0, "Vigean Graftmage");
    g.objects[gm.0 as usize].counters = 1;
    g.objects[gm.0 as usize].tapped = true;
    activate(&mut g, gm, 0, &[obj(gm)], &[]);
    assert_eq!(tapped_lands(&g, 0), 4, "{{1}}{{U}} less {{2}} is {{U}}: one mana");
}
