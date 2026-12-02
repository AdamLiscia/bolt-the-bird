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

// ---- The Mimeoplasm (NL 49), lane S's half ----

/// Cards on top of `p`'s library, the first named on top.
fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let ids: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    ids.into_iter().rev().collect()
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Passes until a decision is asked (resolving what's on the stack).
fn pass_to_decision(g: &mut Game) {
    while !matches!(g.pending, Pending::Decide(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn the_mimeoplasm_exiles_two_graveyard_creatures_copying_one_with_the_others_power_in_counters() {
    let mut g = table();
    let bears = grave(&mut g, 0, "Grizzly Bears");
    let maw = grave(&mut g, 1, "Colossal Dreadmaw");
    let lions = grave(&mut g, 1, "Savannah Lions");
    let bolt = grave(&mut g, 0, "Lightning Bolt");
    let m = hand(&mut g, 0, "The Mimeoplasm");
    act(&mut g, Action::Cast(m));
    pass_to_decision(&mut g);
    assert_eq!(decision(&g), Decision::EnterAsCopy { card: m });
    let first = g.legal_actions();
    for c in [bears, maw, lions] {
        assert!(
            first.contains(&Action::Pick(c)),
            "creature cards in both graveyards"
        );
    }
    assert!(!first.contains(&Action::Pick(bolt)), "creature cards only");
    assert!(first.contains(&Action::No), "you may");
    act(&mut g, Action::Pick(maw)); // the card to copy
    assert_eq!(decision(&g), Decision::EnterAsCopy { card: m });
    let second = g.legal_actions();
    assert!(
        !second.contains(&Action::Pick(maw)) && !second.contains(&Action::No),
        "another one, no backing out"
    );
    assert!(second.contains(&Action::Pick(bears)) && second.contains(&Action::Pick(lions)));
    act(&mut g, Action::Pick(bears)); // its power: two counters
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert_eq!(g.def_of(m).name, "Colossal Dreadmaw");
    assert_eq!((g.power(m), g.toughness(m)), (8, 8));
    assert_eq!(g.obj(maw).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);

    // Declined: it enters as itself, a 0/0, and dies; the cards stay.
    untap_all_lands(&mut g, 0);
    grave(&mut g, 0, "Grizzly Bears");
    let m2 = hand(&mut g, 0, "The Mimeoplasm");
    act(&mut g, Action::Cast(m2));
    pass_to_decision(&mut g);
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(m2).zone, Zone::Graveyard);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
}

#[test]
fn the_mimeoplasm_with_one_creature_card_in_graveyards_asks_nothing() {
    let mut g = table();
    grave(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "The Mimeoplasm");
    play(&mut g, m, false, &[], &[]);
    assert_eq!(g.obj(m).zone, Zone::Graveyard, "a 0/0 The Mimeoplasm");
}

#[test]
fn hermit_druid_reveals_to_a_basic_land_and_mills_the_rest() {
    let mut g = table();
    let druid = ready(&mut g, 0, "Hermit Druid");
    let top = on_top(&mut g, 0, &["Grizzly Bears", "Lightning Bolt", "Forest", "Opt"]);
    activate(&mut g, druid, 0, &[], &[]);
    assert_eq!(g.obj(top[0]).zone, Zone::Graveyard);
    assert_eq!(g.obj(top[1]).zone, Zone::Graveyard);
    assert_eq!(g.obj(top[2]).zone, Zone::Hand, "the first basic land");
    assert_eq!(g.obj(top[3]).zone, Zone::Library, "nothing past it");
    assert!(g.obj(druid).tapped);
}

#[test]
fn grisly_salvage_takes_a_creature_or_land_or_nothing_and_mills_the_rest() {
    let mut g = table();
    let top = on_top(
        &mut g,
        0,
        &[
            "Lightning Bolt",
            "Grizzly Bears",
            "Forest",
            "Opt",
            "Sol Ring",
            "Divination",
        ],
    );
    let gs = hand(&mut g, 0, "Grisly Salvage");
    act(&mut g, Action::Cast(gs));
    pass_to_decision(&mut g);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(top[1])) && legal.contains(&Action::Pick(top[2])));
    assert!(!legal.contains(&Action::Pick(top[0])) && !legal.contains(&Action::Pick(top[4])));
    assert!(legal.contains(&Action::No), "you may");
    assert!(!legal.contains(&Action::Pick(top[5])), "only the top five");
    act(&mut g, Action::Pick(top[1]));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(top[1]).zone, Zone::Hand);
    for &c in [top[0], top[2], top[3], top[4]].iter() {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(top[5]).zone, Zone::Library);
}

#[test]
fn forbidden_alchemy_takes_one_of_four_and_has_flashback() {
    let mut g = table();
    let top = on_top(
        &mut g,
        0,
        &["Lightning Bolt", "Grizzly Bears", "Forest", "Opt", "Sol Ring"],
    );
    let fa = hand(&mut g, 0, "Forbidden Alchemy");
    act(&mut g, Action::Cast(fa));
    pass_to_decision(&mut g);
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::No), "one of them must be taken");
    assert!(top[..4].iter().all(|&c| legal.contains(&Action::Pick(c))));
    act(&mut g, Action::Pick(top[3]));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(top[3]).zone, Zone::Hand);
    assert!(top[..3].iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!(g.obj(top[4]).zone, Zone::Library);
    assert_eq!(g.obj(fa).zone, Zone::Graveyard);
    // Flashback {6}{B}: seven more lands.
    untap_all_lands(&mut g, 0);
    act(&mut g, Action::CastFlashback(fa));
    pass_to_decision(&mut g);
    act(&mut g, Action::Pick(top[4]));
    resolve_all(&mut g, &[]);
    assert_eq!(tapped_lands(&g, 0), 7);
    assert_eq!(g.obj(fa).zone, Zone::Exile);
}

/// Cemetery Tampering on the battlefield with Grizzly Bears hidden away, `in_grave` cards in your
/// graveyard, then on to your next upkeep's "you may mill three cards", answered `mill`.
fn tampering_upkeep(in_grave: usize, mill: Action) -> (Game, ObjId) {
    let mut g = table();
    let top = on_top(
        &mut g,
        0,
        &["Opt", "Grizzly Bears", "Forest", "Sol Ring", "Divination"],
    );
    let ct = hand(&mut g, 0, "Cemetery Tampering");
    act(&mut g, Action::Cast(ct));
    pass_to_decision(&mut g);
    assert_eq!(g.legal_actions().len(), 5, "hideaway 5");
    act(&mut g, Action::Pick(top[1]));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(top[1]).zone, Zone::Exile);
    for _ in 0..in_grave {
        grave(&mut g, 0, "Plains");
    }
    g.start_turn(5, 0);
    pass_to_decision(&mut g);
    assert_eq!(decision(&g), Decision::May, "the mill is asked first");
    act(&mut g, mill);
    (g, top[1])
}

#[test]
fn cemetery_tampering_mills_then_plays_the_hidden_card_free_at_twenty() {
    let (mut g, bears) = tampering_upkeep(18, Action::Yes);
    while !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.players[0].graveyard.len(), 21);
    act(&mut g, Action::Cast(bears));
    while g.obj(bears).zone == Zone::Stack || !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), 0, "without paying its mana cost");

    // Declining the mill still checks: twenty already there.
    let (mut g, bears) = tampering_upkeep(20, Action::No);
    while !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.players[0].graveyard.len(), 20, "not milled");
    assert!(g.legal_actions().contains(&Action::Cast(bears)));

    // Too few: no window.
    let (mut g, bears) = tampering_upkeep(10, Action::Yes);
    while g.step == Step::Upkeep {
        assert!(!matches!(g.pending, Pending::FreeCast(_)));
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(bears).zone, Zone::Exile);
}

#[test]
fn midnight_tilling_mills_four_and_may_return_a_permanent_card() {
    let mut g = table();
    let top = on_top(
        &mut g,
        0,
        &["Lightning Bolt", "Grizzly Bears", "Sol Ring", "Opt", "Divination"],
    );
    let mt = hand(&mut g, 0, "Midnight Tilling");
    act(&mut g, Action::Cast(mt));
    pass_to_decision(&mut g);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(top[1])) && legal.contains(&Action::Pick(top[2])));
    assert!(!legal.contains(&Action::Pick(top[0])) && !legal.contains(&Action::Pick(top[3])));
    assert!(legal.contains(&Action::No));
    act(&mut g, Action::Pick(top[2]));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(top[2]).zone, Zone::Hand);
    for c in [top[0], top[1], top[3]] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(top[4]).zone, Zone::Library);
}

#[test]
fn squirming_emergence_returns_a_nonland_permanent_up_to_the_permanent_count() {
    let mut g = table();
    let bears = grave(&mut g, 0, "Grizzly Bears");
    let angel = grave(&mut g, 0, "Serra Angel");
    let forest = grave(&mut g, 0, "Forest");
    grave(&mut g, 0, "Lightning Bolt"); // not a permanent card
    let theirs = grave(&mut g, 1, "Savannah Lions");
    let se = hand(&mut g, 0, "Squirming Emergence");
    act(&mut g, Action::Cast(se));
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::Target(obj(bears))),
        "mana value 2, three permanent cards"
    );
    assert!(!legal.contains(&Action::Target(obj(angel))), "mana value 5");
    assert!(!legal.contains(&Action::Target(obj(forest))), "nonland");
    assert!(!legal.contains(&Action::Target(obj(theirs))), "your graveyard");
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);
}

#[test]
fn terror_tide_shrinks_all_creatures_by_your_permanent_cards_in_graveyard() {
    let mut g = table();
    for n in ["Grizzly Bears", "Forest", "Sol Ring"] {
        grave(&mut g, 0, n);
    }
    grave(&mut g, 0, "Lightning Bolt");
    grave(&mut g, 1, "Serra Angel"); // the opponent's don't count
    let mine = put(&mut g, 0, "Grizzly Bears");
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    let tt = hand(&mut g, 0, "Terror Tide");
    play(&mut g, tt, false, &[], &[]);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!((g.power(maw), g.toughness(maw)), (3, 3), "-3/-3");
}

#[test]
fn titanoth_rex_cycles_and_puts_a_trample_counter_on_your_creature() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let rex = hand(&mut g, 0, "Titanoth Rex");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(rex, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(theirs))),
        "a creature you control"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(rex).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n, "discarded it, drew one");
    assert!(g.keywords(bears).has(bolt_core::Keywords::TRAMPLE));
    assert_eq!(tapped_lands(&g, 0), 2);
}

#[test]
fn tyrranax_rex_cant_be_countered_and_has_trample_ward_haste_toxic() {
    let mut g = table();
    let rex = hand(&mut g, 0, "Tyrranax Rex");
    let d = g.def_of(rex);
    assert!(d.uncounterable);
    assert!(d.keywords.has(bolt_core::Keywords::TRAMPLE) && d.keywords.has(bolt_core::Keywords::HASTE));
    assert_eq!(d.ward, bolt_core::ManaCost::parse("{4}"));
    assert_eq!(d.toxic, 4);
    act(&mut g, Action::Cast(rex));
    // The opponent's Counterspell resolves and does nothing to it.
    let cs = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(cs));
    act(&mut g, Action::Target(obj(rex)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(cs).zone, Zone::Graveyard);
    assert_eq!(g.obj(rex).zone, Zone::Battlefield);
}

#[test]
fn thirst_for_identity_discards_one_creature_or_two_cards() {
    let mut g = table();
    let creature = hand(&mut g, 0, "Grizzly Bears");
    let ti = hand(&mut g, 0, "Thirst for Identity");
    let n = g.players[0].hand.len();
    play(&mut g, ti, false, &[], &[Action::Discard(creature)]);
    assert_eq!(
        g.players[0].hand.len(),
        n - 1 + 3 - 1,
        "a creature card: just one"
    );

    untap_all_lands(&mut g, 0);
    let ti2 = hand(&mut g, 0, "Thirst for Identity");
    let spell = hand(&mut g, 0, "Lightning Bolt");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Cast(ti2));
    pass_to_decision(&mut g);
    act(&mut g, Action::Discard(spell));
    assert!(
        matches!(g.pending, Pending::Decide(_)),
        "a noncreature card: discard another"
    );
    let other = g.players[0].hand[0];
    act(&mut g, Action::Discard(other));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), n - 1 + 3 - 2);
}
