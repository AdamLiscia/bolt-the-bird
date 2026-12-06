//! Mac lane V: Edgar Markov's Vampires (NL 96). One behaviour test per card; engine pieces in
//! bolt-core/src/game/lp_v.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// A Commander game on the CMD pool (99 Plains each, `commanders` in the command zones) at player
/// 0's first main phase on turn 3, five of each basic for both players.
fn table_with(commanders: [&str; 2]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid(commanders[0]), cid(commanders[1])],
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

fn table() -> Game {
    table_with(["Bello, Bard of the Brambles", "Ms. Bumbleflower"])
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

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// The answer to whatever is pending that isn't priority or combat: a creature-type choice names
/// `ty`, a yes/no says yes, anything else takes the first legal answer.
fn answer(g: &Game, ty: &str) -> Action {
    let legal = g.legal_actions();
    if let (Pending::Decide(_), Some(d)) = (&g.pending, &g.decision) {
        let options = match d {
            Decision::ChooseCreatureType { options, .. } => Some(options),
            Decision::LpVPactCreatureType { options, .. } => Some(options),
            _ => None,
        };
        if let Some(options) = options {
            let i = options
                .iter()
                .position(|o| o == ty)
                .unwrap_or_else(|| panic!("{ty} not among {options:?}"));
            return Action::Mode(i as u8);
        }
    }
    if legal.contains(&Action::Yes) {
        return Action::Yes;
    }
    *legal.first().unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes until the stack is empty, answering anything else with `answer(.., ty)`.
fn settle(g: &mut Game, ty: &str) {
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) | Pending::DeclareBlockers(_) | Pending::GameOver => break,
            _ => answer(g, ty),
        };
        act(g, a);
    }
}

/// Passes (no attacks, no blocks, `answer` to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => answer(g, ""),
        };
        act(g, a);
    }
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

/// Untaps player 0's lands, casts `card` from their hand with `targets`, then settles (`ty` names
/// any creature type asked for).
fn cast_with(g: &mut Game, name: &str, targets: &[Target], ty: &str) -> ObjId {
    untap_lands(g, 0);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, ty);
    c
}

/// Casts a creature whose enters trigger targets `then`, then settles.
fn cast_then(g: &mut Game, name: &str, then: Target) -> ObjId {
    untap_lands(g, 0);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Target(then));
    settle(g, "");
    c
}

fn cast(g: &mut Game, name: &str, targets: &[Target]) -> ObjId {
    cast_with(g, name, targets, "")
}

/// Attacks with `attackers` (no blocks) and passes to the second main phase.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn kw(g: &Game, c: ObjId, k: Keywords) -> bool {
    g.keywords(c).has(k)
}

fn tokens(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&c| g.def_of(c).token).collect()
}

fn can_target(g: &mut Game, spell: ObjId, t: ObjId) -> bool {
    untap_lands(g, 0);
    if !g.legal_actions().contains(&Action::Cast(spell)) {
        return false;
    }
    let snapshot = g.clone();
    act(g, Action::Cast(spell));
    let ok = g.legal_actions().contains(&Action::Target(obj(t)));
    *g = snapshot;
    ok
}

fn bolt_opponent(g: &mut Game) {
    cast(g, "Lightning Bolt", &[Target::Player(1)]);
}

#[test]
fn every_lane_lp_v_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_V_SCRIPTED {
        supported(name);
    }
}

// ---- Blind Obedience, Tithe Drinker (extort) ----

#[test]
fn blind_obedience_taps_opponents_entering_artifacts_and_creatures() {
    let mut g = table();
    put(&mut g, 1, "Blind Obedience");
    let bears = cast(&mut g, "Grizzly Bears", &[]);
    let ring = cast(&mut g, "Sol Ring", &[]);
    assert!(g.obj(bears).tapped && g.obj(ring).tapped);
    // Its controller's own enter untapped.
    let mut g = table();
    put(&mut g, 0, "Blind Obedience");
    let bears = cast(&mut g, "Grizzly Bears", &[]);
    assert!(!g.obj(bears).tapped);
}

#[test]
fn extort_drains_one_for_each_spell_cast() {
    for name in ["Blind Obedience", "Tithe Drinker"] {
        let mut g = table();
        put(&mut g, 0, name);
        let (me, them) = (g.players[0].life, g.players[1].life);
        cast(&mut g, "Grizzly Bears", &[]);
        assert_eq!(g.players[1].life, them - 1, "{name}");
        assert_eq!(g.players[0].life, me + 1, "{name}");
    }
    let mut g = table();
    let drinker = put(&mut g, 0, "Tithe Drinker");
    assert!(kw(&g, drinker, Keywords::LIFELINK));
}

// ---- Blood Baron of Vizkopa ----

#[test]
fn blood_baron_grows_at_thirty_life_against_ten_and_has_protection() {
    let mut g = table();
    let baron = put(&mut g, 0, "Blood Baron of Vizkopa");
    assert!(kw(&g, baron, Keywords::LIFELINK));
    assert_eq!(pt(&g, baron), (4, 4));
    assert!(!kw(&g, baron, Keywords::FLYING));
    g.players[0].life = 30;
    g.players[1].life = 11;
    assert_eq!(pt(&g, baron), (4, 4), "the opponent has more than 10");
    g.players[1].life = 10;
    assert_eq!(pt(&g, baron), (10, 10));
    assert!(kw(&g, baron, Keywords::FLYING));
    g.players[0].life = 29;
    assert_eq!(pt(&g, baron), (4, 4), "under 30 life");
    // Protection from white and from black: no Swords to Plowshares or Hero's Downfall; Lightning Bolt is fine.
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(!can_target(&mut g, swords, baron));
    assert!(!can_target(&mut g, downfall, baron));
    assert!(can_target(&mut g, bolt, baron));
}

// ---- Bloodline Keeper // Lord of Lineage ----

#[test]
fn bloodline_keeper_makes_fliers_and_transforms_with_five_vampires() {
    let mut g = table();
    let keeper = ready(&mut g, 0, "Bloodline Keeper // Lord of Lineage");
    act(&mut g, Action::Activate(keeper, 0));
    settle(&mut g, "");
    let made = tokens(&g, 0);
    assert_eq!(made.len(), 1);
    let t = made[0];
    assert!(g.has_subtype(t, "Vampire") && kw(&g, t, Keywords::FLYING));
    assert_eq!(pt(&g, t), (2, 2));
    assert_eq!(g.colors_of(t), [false, false, true, false, false]);
    // Two Vampires: no transform.
    assert!(!g.legal_actions().contains(&Action::Activate(keeper, 1)));
    for _ in 0..3 {
        ready(&mut g, 0, "Vampire Nighthawk");
    }
    assert!(g.legal_actions().contains(&Action::Activate(keeper, 1)));
    act(&mut g, Action::Activate(keeper, 1));
    settle(&mut g, "");
    assert!(g.obj(keeper).transformed);
    assert_eq!(pt(&g, keeper), (5, 5));
    assert_eq!(pt(&g, t), (4, 4), "Lord of Lineage: other Vampires +2/+2");
    // The back face makes fliers too.
    g.objects[keeper.0 as usize].tapped = false;
    act(&mut g, Action::Activate(keeper, 0));
    settle(&mut g, "");
    assert_eq!(tokens(&g, 0).len(), 2);
}

// ---- Bloodlord of Vaasgoth ----

#[test]
fn bloodlord_has_bloodthirst_only_after_an_opponent_was_dealt_damage() {
    let mut g = table();
    let lord = cast(&mut g, "Bloodlord of Vaasgoth", &[]);
    assert_eq!(g.obj(lord).counters, 0);
    assert!(kw(&g, lord, Keywords::FLYING));
    let mut g = table();
    bolt_opponent(&mut g);
    let lord = cast(&mut g, "Bloodlord of Vaasgoth", &[]);
    assert_eq!(g.obj(lord).counters, 3);
    assert_eq!(pt(&g, lord), (6, 6));
}

#[test]
fn bloodlord_gives_vampire_creature_spells_bloodthirst_three() {
    let mut g = table();
    put(&mut g, 0, "Bloodlord of Vaasgoth");
    bolt_opponent(&mut g);
    let hawk = cast(&mut g, "Vampire Nighthawk", &[]);
    assert_eq!(g.obj(hawk).counters, 3);
    let bears = cast(&mut g, "Grizzly Bears", &[]);
    assert_eq!(g.obj(bears).counters, 0, "not a Vampire");
    // No damage this turn: the granted bloodthirst does nothing.
    let mut g = table();
    put(&mut g, 0, "Bloodlord of Vaasgoth");
    let hawk = cast(&mut g, "Vampire Nighthawk", &[]);
    assert_eq!(g.obj(hawk).counters, 0);
}

// ---- Champion of Dusk ----

#[test]
fn champion_of_dusk_draws_and_loses_per_vampire() {
    let mut g = table();
    put(&mut g, 0, "Vampire Nighthawk");
    put(&mut g, 0, "Vampire Nighthawk");
    put(&mut g, 0, "Grizzly Bears");
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    cast(&mut g, "Champion of Dusk", &[]);
    assert_eq!(g.players[0].life, life - 3, "itself and two Nighthawks");
    assert_eq!(g.players[0].hand.len(), cards + 3);
}

// ---- Coat of Arms ----

#[test]
fn coat_of_arms_counts_each_other_creature_sharing_a_type() {
    let mut g = table();
    put(&mut g, 0, "Coat of Arms");
    let b1 = put(&mut g, 0, "Grizzly Bears");
    let b2 = put(&mut g, 1, "Grizzly Bears");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let shaman = put(&mut g, 0, "Elvish Visionary");
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let lone = put(&mut g, 0, "Shivan Dragon");
    assert_eq!(pt(&g, b1), (3, 3), "the other Bear, anyone's");
    assert_eq!(pt(&g, b2), (3, 3));
    // Elf Druid shares Elf with the Elf Shaman; the Elf Shaman also shares Shaman with the Vampire
    // Shaman.
    assert_eq!(pt(&g, elf), (2, 2));
    assert_eq!(pt(&g, shaman), (3, 3));
    assert_eq!(pt(&g, hawk), (3, 4));
    assert_eq!(pt(&g, lone), (5, 5), "shares nothing");
}

// ---- Door of Destinies ----

#[test]
fn door_of_destinies_charges_for_spells_of_the_chosen_type() {
    let mut g = table();
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let door = cast_with(&mut g, "Door of Destinies", &[], "Vampire");
    assert_eq!(g.obj(door).chosen_type.as_deref(), Some("Vampire"));
    assert_eq!(pt(&g, hawk), (2, 3));
    cast(&mut g, "Grizzly Bears", &[]);
    assert_eq!(g.obj(door).kind_counters, 0, "not a Vampire spell");
    let hawk2 = cast(&mut g, "Vampire Nighthawk", &[]);
    assert_eq!(g.obj(door).kind_counters, 1);
    assert_eq!(pt(&g, hawk), (3, 4));
    assert_eq!(pt(&g, hawk2), (3, 4));
    assert_eq!(pt(&g, bears), (2, 2));
    // Any spell with the type counts: a Kindred Faerie enchantment for a Door naming Faerie.
    let mut g = table();
    let sprite = put(&mut g, 0, "Mocking Sprite"); // a Faerie, so player 0 can name it
    let door = cast_with(&mut g, "Door of Destinies", &[], "Faerie");
    cast(&mut g, "Bitterblossom", &[]);
    assert_eq!(g.obj(door).kind_counters, 1);
    assert_eq!(
        pt(&g, sprite),
        (g.def_of(sprite).power + 1, g.def_of(sprite).toughness + 1)
    );
}

// ---- Edgar Markov ----

#[test]
fn edgar_markov_eminence_works_from_the_command_zone() {
    let mut g = table_with(["Edgar Markov", "Ms. Bumbleflower"]);
    let edgar = g
        .command
        .iter()
        .copied()
        .find(|&c| g.def_of(c).name == "Edgar Markov")
        .unwrap();
    assert_eq!(g.obj(edgar).zone, Zone::Command);
    cast(&mut g, "Vampire Nighthawk", &[]);
    let made = tokens(&g, 0);
    assert_eq!(made.len(), 1);
    assert_eq!(g.def_of(made[0]).name, "Vampire");
    assert_eq!(pt(&g, made[0]), (1, 1));
    assert_eq!(g.colors_of(made[0]), [false, false, true, false, false]);
    cast(&mut g, "Grizzly Bears", &[]);
    assert_eq!(tokens(&g, 0).len(), 1, "not a Vampire spell");
}

#[test]
fn edgar_markov_on_the_battlefield_and_attacking() {
    let mut g = table();
    let edgar = ready(&mut g, 0, "Edgar Markov");
    assert!(kw(&g, edgar, Keywords::FIRST_STRIKE) && kw(&g, edgar, Keywords::HASTE));
    cast(&mut g, "Vampire Nighthawk", &[]);
    assert_eq!(tokens(&g, 0).len(), 1);
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[edgar]);
    assert_eq!(g.obj(edgar).counters, 1);
    assert_eq!(g.obj(hawk).counters, 1);
    assert_eq!(g.obj(bears).counters, 0);
}

// ---- Elenda, the Dusk Rose ----

#[test]
fn elenda_grows_as_creatures_die_and_leaves_that_many_vampires() {
    let mut g = table();
    let elenda = put(&mut g, 0, "Elenda, the Dusk Rose");
    assert!(kw(&g, elenda, Keywords::LIFELINK));
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, "Lightning Bolt", &[obj(bears)]);
    assert_eq!(g.obj(elenda).counters, 1);
    let elves = put(&mut g, 0, "Llanowar Elves");
    cast(&mut g, "Lightning Bolt", &[obj(elves)]);
    assert_eq!(pt(&g, elenda), (3, 3));
    cast(&mut g, "Hero's Downfall", &[obj(elenda)]);
    assert_eq!(g.obj(elenda).zone, Zone::Graveyard);
    let made = tokens(&g, 0);
    assert_eq!(made.len(), 3, "X is Elenda's last power");
    assert!(made
        .iter()
        .all(|&t| kw(&g, t, Keywords::LIFELINK) && g.has_subtype(t, "Vampire")));
}

// ---- Etchings of the Chosen ----

#[test]
fn etchings_of_the_chosen_pumps_the_type_and_sacrifices_only_it() {
    let mut g = table();
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let etchings = cast_with(&mut g, "Etchings of the Chosen", &[], "Vampire");
    assert_eq!(pt(&g, hawk), (3, 4));
    assert_eq!(pt(&g, bears), (2, 2));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::ActivateWith(etchings, 0, hawk)));
    assert!(
        !legal.contains(&Action::ActivateWith(etchings, 0, bears)),
        "not the chosen type"
    );
    act(&mut g, Action::ActivateWith(etchings, 0, hawk));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g, "");
    assert_eq!(g.obj(hawk).zone, Zone::Graveyard);
    assert!(kw(&g, bears, Keywords::INDESTRUCTIBLE));
}

// ---- Guul Draz Assassin ----

#[test]
fn guul_draz_assassin_levels_into_each_tier() {
    let mut g = table();
    let a = ready(&mut g, 0, "Guul Draz Assassin");
    let target = put(&mut g, 1, "Shivan Dragon");
    assert_eq!(pt(&g, a), (1, 1));
    assert!(!g.legal_actions().contains(&Action::Activate(a, 1)), "level 0");
    for _ in 0..2 {
        act(&mut g, Action::Activate(a, 0));
        settle(&mut g, "");
    }
    assert_eq!(pt(&g, a), (2, 2));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Activate(a, 1)));
    assert!(!legal.contains(&Action::Activate(a, 2)));
    act(&mut g, Action::Activate(a, 1));
    act(&mut g, Action::Target(obj(target)));
    settle(&mut g, "");
    assert_eq!(pt(&g, target), (3, 3));
    g.objects[a.0 as usize].tapped = false;
    untap_lands(&mut g, 0);
    for _ in 0..2 {
        act(&mut g, Action::Activate(a, 0));
        settle(&mut g, "");
    }
    assert_eq!(pt(&g, a), (4, 4));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Activate(a, 1)), "LEVEL 2-3 only");
    assert!(legal.contains(&Action::Activate(a, 2)));
    act(&mut g, Action::Activate(a, 2));
    act(&mut g, Action::Target(obj(target)));
    settle(&mut g, "");
    assert_eq!(g.obj(target).zone, Zone::Graveyard, "-2/-2 then -4/-4 on a 5/5");
}

// ---- Immersturm Predator ----

#[test]
fn immersturm_predator_sacrifices_for_indestructible_taps_and_eats_a_card() {
    let mut g = table();
    let pred = ready(&mut g, 0, "Immersturm Predator");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dead = grave(&mut g, 1, "Shivan Dragon");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(pred, 0, pred)),
        "another creature"
    );
    act(&mut g, Action::ActivateWith(pred, 0, bears));
    settle(&mut g, ""); // the tapped trigger targets the first legal card
    assert_ne!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.obj(pred).tapped);
    assert!(kw(&g, pred, Keywords::INDESTRUCTIBLE));
    assert_eq!(g.obj(pred).counters, 1);
    let exiled = [dead, bears]
        .iter()
        .filter(|&&c| g.obj(c).zone == Zone::Exile)
        .count();
    assert_eq!(exiled, 1, "one card exiled from a graveyard");
}

#[test]
fn immersturm_predator_attacking_grows_even_with_no_card_to_exile() {
    let mut g = table();
    let pred = ready(&mut g, 0, "Immersturm Predator");
    attack(&mut g, &[pred]);
    assert_eq!(g.obj(pred).counters, 1);
}

// ---- Indulgent Aristocrat ----

#[test]
fn indulgent_aristocrat_sacrifices_for_counters_on_each_vampire() {
    let mut g = table();
    let ari = put(&mut g, 0, "Indulgent Aristocrat");
    assert!(kw(&g, ari, Keywords::LIFELINK));
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(ari, 0, elves));
    settle(&mut g, "");
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    let counters = (g.obj(ari).counters, g.obj(hawk).counters, g.obj(bears).counters);
    assert_eq!(counters, (1, 1, 0));
}

// ---- Legion Lieutenant, Stromkirk Captain ----

#[test]
fn legion_lieutenant_pumps_other_vampires() {
    let mut g = table();
    let lt = put(&mut g, 0, "Legion Lieutenant");
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let theirs = put(&mut g, 1, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, lt), (2, 2));
    assert_eq!(pt(&g, hawk), (3, 4));
    assert_eq!(pt(&g, theirs), (2, 3));
    assert_eq!(pt(&g, bears), (2, 2));
}

#[test]
fn stromkirk_captain_gives_other_vampires_plus_one_and_first_strike() {
    let mut g = table();
    let cap = put(&mut g, 0, "Stromkirk Captain");
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(kw(&g, cap, Keywords::FIRST_STRIKE));
    assert_eq!(pt(&g, cap), (2, 2));
    assert_eq!(pt(&g, hawk), (3, 4));
    assert!(kw(&g, hawk, Keywords::FIRST_STRIKE));
    assert!(!kw(&g, bears, Keywords::FIRST_STRIKE));
}

// ---- Legion's Landing // Adanto, the First Fort ----

#[test]
fn legions_landing_makes_a_lifelinker_and_flips_on_a_three_creature_attack() {
    let mut g = table();
    let landing = cast(&mut g, "Legion's Landing // Adanto, the First Fort", &[]);
    let made = tokens(&g, 0);
    assert_eq!(made.len(), 1);
    assert!(kw(&g, made[0], Keywords::LIFELINK));
    assert_eq!(g.colors_of(made[0]), [true, false, false, false, false]);
    g.objects[made[0].0 as usize].since_turn = 0;
    let b1 = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[made[0], b1]);
    assert!(!g.obj(landing).transformed, "two attackers");
    let mut g = table();
    let landing = cast(&mut g, "Legion's Landing // Adanto, the First Fort", &[]);
    let attackers = [
        ready(&mut g, 0, "Grizzly Bears"),
        ready(&mut g, 0, "Grizzly Bears"),
        ready(&mut g, 0, "Grizzly Bears"),
    ];
    attack(&mut g, &attackers);
    assert!(g.obj(landing).transformed);
    assert!(g.types_of(landing).land && !g.types_of(landing).enchantment);
    let mana = g.def_of(landing).mana.expect("{T}: Add {W}.");
    assert_eq!(mana.colors, [true, false, false, false, false]);
    untap_lands(&mut g, 0);
    act(&mut g, Action::Activate(landing, 0));
    settle(&mut g, "");
    assert_eq!(tokens(&g, 0).len(), 2);
}

// ---- Markov Blademaster ----

#[test]
fn markov_blademaster_grows_with_each_hit() {
    let mut g = table();
    let blade = ready(&mut g, 0, "Markov Blademaster");
    attack(&mut g, &[blade]);
    assert_eq!(g.obj(blade).counters, 2, "double strike: two hits");
}

// ---- Nighthawk Scavenger ----

#[test]
fn nighthawk_scavenger_counts_card_types_in_opponents_graveyards() {
    let mut g = table();
    let hawk = put(&mut g, 0, "Nighthawk Scavenger");
    assert_eq!(pt(&g, hawk), (1, 3));
    for k in [Keywords::FLYING, Keywords::DEATHTOUCH, Keywords::LIFELINK] {
        assert!(kw(&g, hawk, k));
    }
    grave(&mut g, 1, "Grizzly Bears");
    grave(&mut g, 1, "Grizzly Bears");
    grave(&mut g, 1, "Lightning Bolt");
    grave(&mut g, 1, "Ornithopter"); // artifact and creature
    grave(&mut g, 0, "Sol Ring"); // its own graveyard doesn't count
    assert_eq!(pt(&g, hawk), (4, 3), "creature, instant, artifact");
}

// ---- Olivia Voldaren ----

#[test]
fn olivia_voldaren_pings_turns_vampire_and_steals_vampires() {
    let mut g = table();
    let olivia = ready(&mut g, 0, "Olivia Voldaren");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    act(&mut g, Action::Activate(olivia, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(olivia))),
        "another creature"
    );
    act(&mut g, Action::Target(obj(dragon)));
    settle(&mut g, "");
    assert_eq!(g.obj(dragon).damage, 1);
    assert!(g.has_subtype(dragon, "Vampire") && g.has_subtype(dragon, "Dragon"));
    assert_eq!(g.obj(olivia).counters, 1);
    untap_lands(&mut g, 0);
    act(&mut g, Action::Activate(olivia, 1));
    act(&mut g, Action::Target(obj(dragon)));
    settle(&mut g, "");
    assert_eq!(g.obj(dragon).controller, 0);
    // Losing Olivia ends it; the Dragon stays a Vampire.
    cast(&mut g, "Hero's Downfall", &[obj(olivia)]);
    assert_eq!(g.obj(dragon).controller, 1);
    assert!(g.has_subtype(dragon, "Vampire"));
}

// ---- Pact of the Serpent ----

#[test]
fn pact_of_the_serpent_draws_and_drains_per_creature_of_the_type() {
    let mut g = table();
    put(&mut g, 0, "Vampire Nighthawk");
    put(&mut g, 0, "Vampire Nighthawk");
    put(&mut g, 0, "Grizzly Bears");
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    cast_with(&mut g, "Pact of the Serpent", &[Target::Player(0)], "Vampire");
    assert_eq!(g.players[0].life, life - 2);
    assert_eq!(g.players[0].hand.len(), cards + 2);
    // At an opponent, naming their creatures' type.
    put(&mut g, 1, "Shivan Dragon");
    let (life, cards) = (g.players[1].life, g.players[1].hand.len());
    cast_with(&mut g, "Pact of the Serpent", &[Target::Player(1)], "Dragon");
    assert_eq!(g.players[1].life, life - 1);
    assert_eq!(g.players[1].hand.len(), cards + 1);
}

// ---- Patron of the Vein ----

#[test]
fn patron_of_the_vein_kills_and_feeds_on_opponents_creatures() {
    let mut g = table();
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let patron = cast_then(&mut g, "Patron of the Vein", obj(dragon));
    assert_eq!(
        g.obj(dragon).zone,
        Zone::Exile,
        "destroyed, then exiled by the death trigger"
    );
    assert_eq!((g.obj(patron).counters, g.obj(hawk).counters), (1, 1));
    let mine = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Lightning Bolt", &[obj(mine)]);
    assert_eq!(g.obj(hawk).counters, 1, "only opponents' creatures");
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    cast(&mut g, "Lightning Bolt", &[obj(bears)]);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(hawk).counters, 2);
}

#[test]
fn patron_of_the_vein_counts_a_dying_token_with_no_card_to_exile() {
    let mut g = table();
    let patron = put(&mut g, 0, "Patron of the Vein");
    let def = set("CMD")
        .unwrap()
        .defs
        .iter()
        .position(|d| d.token && d.name == "Vampire")
        .unwrap();
    let token = g.add_card(1, def, Zone::Battlefield);
    cast(&mut g, "Lightning Bolt", &[obj(token)]);
    assert_eq!(g.obj(patron).counters, 1);
}

// ---- Rally the Ranks ----

#[test]
fn rally_the_ranks_pumps_your_creatures_of_the_chosen_type() {
    let mut g = table();
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Vampire Nighthawk");
    cast_with(&mut g, "Rally the Ranks", &[], "Vampire");
    assert_eq!(pt(&g, hawk), (3, 4));
    assert_eq!(pt(&g, bears), (2, 2));
    assert_eq!(pt(&g, theirs), (2, 3));
}

// ---- Sanctum Seeker ----

#[test]
fn sanctum_seeker_drains_for_each_attacking_vampire() {
    let mut g = table();
    let seeker = ready(&mut g, 0, "Sanctum Seeker");
    let hawk = ready(&mut g, 0, "Vampire Nighthawk");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let (me, them) = (g.players[0].life, g.players[1].life);
    attack(&mut g, &[seeker, hawk, bears]);
    // Drains 2; combat: 3 + 2 (lifelink) + 2.
    assert_eq!(g.players[1].life, them - 2 - 7);
    assert_eq!(g.players[0].life, me + 2 + 2);
}

// ---- Shared Animosity ----

#[test]
fn shared_animosity_pumps_attackers_per_other_attacker_sharing_a_type() {
    let mut g = table();
    put(&mut g, 0, "Shared Animosity");
    let h1 = ready(&mut g, 0, "Vampire Nighthawk");
    let h2 = ready(&mut g, 0, "Vampire Nighthawk");
    let seeker = ready(&mut g, 0, "Sanctum Seeker"); // Vampire Knight
    let bears = ready(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    for a in [h1, h2, seeker, bears] {
        act(&mut g, Action::Attack(a));
    }
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.step, Step::DeclareBlockers | Step::CombatDamage)
    });
    assert_eq!(g.power(h1), 4, "two other Vampires attacking");
    assert_eq!(g.power(seeker), 5);
    assert_eq!(g.power(bears), 2);
    assert_eq!(g.toughness(h1), 3, "+1/+0");
}

// ---- Stensia Masquerade ----

#[test]
fn stensia_masquerade_first_strike_for_attackers_and_counters_for_vampire_hits() {
    let mut g = table();
    let masq = put(&mut g, 0, "Stensia Masquerade");
    assert!(g.def_of(masq).mana_ext.madness.is_some(), "madness {{2}}{{R}}");
    let hawk = ready(&mut g, 0, "Vampire Nighthawk");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    assert!(!kw(&g, hawk, Keywords::FIRST_STRIKE), "only while attacking");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(hawk));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    assert!(kw(&g, hawk, Keywords::FIRST_STRIKE) && kw(&g, bears, Keywords::FIRST_STRIKE));
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(g.obj(hawk).counters, 1);
    assert_eq!(g.obj(bears).counters, 0, "not a Vampire");
}

// ---- Vampire Nocturnus ----

#[test]
fn vampire_nocturnus_boosts_vampires_while_the_top_card_is_black() {
    let mut g = table();
    let noc = put(&mut g, 0, "Vampire Nocturnus");
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, noc), (3, 3), "a Plains on top");
    let top = g.add_card(0, cid("Hero's Downfall"), Zone::Library); // added on top
    assert_eq!(*g.players[0].library.last().unwrap(), top);
    assert_eq!(pt(&g, noc), (5, 4));
    assert!(kw(&g, noc, Keywords::FLYING));
    assert_eq!(pt(&g, hawk), (4, 4));
    assert_eq!(pt(&g, bears), (2, 2));
}

// ---- Vona, Butcher of Magan ----

#[test]
fn vona_pays_seven_life_to_destroy_a_nonland_permanent_on_your_turn() {
    let mut g = table();
    let vona = ready(&mut g, 0, "Vona, Butcher of Magan");
    assert!(kw(&g, vona, Keywords::VIGILANCE) && kw(&g, vona, Keywords::LIFELINK));
    let ring = put(&mut g, 1, "Sol Ring");
    let life = g.players[0].life;
    act(&mut g, Action::Activate(vona, 0));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g, "");
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, life - 7);
    // Not on the opponent's turn (player 0 with priority there).
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    g.objects[vona.0 as usize].tapped = false;
    let acts = g.legal_actions();
    assert!(!acts.is_empty());
    assert!(!acts.contains(&Action::Activate(vona, 0)));
}

// ---- Welcoming Vampire ----

#[test]
fn welcoming_vampire_draws_once_a_turn_for_small_creatures() {
    let mut g = table();
    put(&mut g, 0, "Welcoming Vampire");
    let cards = g.players[0].hand.len();
    cast(&mut g, "Shivan Dragon", &[]);
    assert_eq!(g.players[0].hand.len(), cards, "power 5");
    cast(&mut g, "Grizzly Bears", &[]);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    cast(&mut g, "Llanowar Elves", &[]);
    assert_eq!(g.players[0].hand.len(), cards + 1, "once each turn");
}
