//! Lane S (2026-11-30): a card put onto the battlefield "under your control" enters under that
//! player's control (CR 110.2a), not its owner's; and creatures entering at the same time see each
//! other enter (CR 603.6a).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Game, ObjId, Pending, Step, Target, Zone};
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

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

/// Both players have a Dazzling Angel ("whenever another creature you control enters, you gain 1
/// life"); player 1's graveyard has an Elvish Visionary ("when this creature enters, draw a card").
/// Returns the Visionary.
fn angels_and_their_visionary(g: &mut Game) -> ObjId {
    put(g, 0, "Dazzling Angel");
    put(g, 1, "Dazzling Angel");
    g.add_card(1, cid("Elvish Visionary"), Zone::Graveyard)
}

/// After `vis` (player 1's card) came back under player 0's control: only player 0's Angel
/// triggered, and the Visionary's own draw was player 0's.
fn entered_under_player_0(g: &Game, vis: ObjId, hands: [usize; 2]) {
    assert_eq!(g.obj(vis).zone, Zone::Battlefield);
    assert_eq!(g.obj(vis).controller, 0);
    assert_eq!(
        g.players[0].life, 41,
        "your Angel saw it enter under your control"
    );
    assert_eq!(g.players[1].life, 40, "its owner's Angel didn't trigger");
    assert_eq!(
        g.players[0].hand.len(),
        hands[0] + 1,
        "its enters trigger is yours: you drew"
    );
    assert_eq!(g.players[1].hand.len(), hands[1], "its owner didn't draw");
}

#[test]
fn rise_of_the_dark_realms_returns_an_opponents_creature_under_your_control() {
    let mut g = table();
    let vis = angels_and_their_visionary(&mut g);
    let rise = hand(&mut g, 0, "Rise of the Dark Realms");
    let hands = [g.players[0].hand.len() - 1, g.players[1].hand.len()];
    play(&mut g, rise, false, &[], &[]);
    entered_under_player_0(&g, vis, hands);
}

#[test]
fn animate_dead_on_an_opponents_creature_card_enters_under_your_control() {
    let mut g = table();
    let vis = angels_and_their_visionary(&mut g);
    let ad = hand(&mut g, 0, "Animate Dead");
    let hands = [g.players[0].hand.len() - 1, g.players[1].hand.len()];
    play(&mut g, ad, false, &[obj(vis)], &[]);
    assert_eq!(g.obj(ad).zone, Zone::Battlefield);
    entered_under_player_0(&g, vis, hands);
}

/// Casts `spell` (which may ask which creature type) and passes until the stack is empty, picking
/// `pick` for each Twilight Diviner trigger and declining its surveil. Returns the legal actions each
/// Diviner trigger offered.
fn cast_collecting_diviner_offers(
    g: &mut Game,
    spell: ObjId,
    pick: ObjId,
    others: &[ObjId],
) -> Vec<Vec<Action>> {
    act(g, Action::Cast(spell));
    let mut offers = Vec::new();
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        if !matches!(g.pending, Pending::Decide(_)) {
            act(g, Action::PassPriority);
            continue;
        }
        if let Some(bolt_core::Decision::ReanimateAllOfType { options }) = &g.decision {
            let i = options.iter().position(|t| t == "Elf").expect("Elf is offered");
            act(g, Action::Mode(i as u8));
            continue;
        }
        let legal = g.legal_actions();
        if others.iter().any(|&o| legal.contains(&Action::Pick(o))) {
            offers.push(legal);
            act(g, Action::Pick(pick));
        } else {
            act(g, Action::No); // the surveil 2
        }
    }
    offers
}

#[test]
fn bloodline_bidding_returning_twilight_diviner_with_two_others_gives_one_trigger_for_both() {
    // CR 603.6a: the Diviner and the two other Elves enter at the same time and see each other,
    // even the ones moved before it.
    let mut g = table();
    let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
    let mystic = g.add_card(0, cid("Elvish Mystic"), Zone::Graveyard);
    let d = g.add_card(0, cid("Twilight Diviner"), Zone::Graveyard); // moved last
    let bb = hand(&mut g, 0, "Bloodline Bidding");
    let offers = cast_collecting_diviner_offers(&mut g, bb, elves, &[elves, mystic]);
    for c in [elves, mystic, d] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
    assert_eq!(offers.len(), 1, "one trigger");
    let offered = &offers[0];
    assert_eq!(offered.len(), 2, "both others, not the Diviner: {offered:?}");
    assert!(offered.contains(&Action::Pick(elves)) && offered.contains(&Action::Pick(mystic)));
    assert_eq!(tokens(&g, 0, "Llanowar Elves").len(), 1);
}

#[test]
fn living_death_returns_from_exile_so_twilight_diviner_doesnt_trigger() {
    // Living Death exiles the creature cards, then puts the exiled cards onto the battlefield: they
    // enter from exile, not from a graveyard, so the Diviner's "if they entered or were cast from a
    // graveyard" isn't met. All three still enter together (CR 603.6a).
    let mut g = table();
    let lions = g.add_card(0, cid("Savannah Lions"), Zone::Graveyard);
    let d = g.add_card(0, cid("Twilight Diviner"), Zone::Graveyard);
    let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
    let ld = hand(&mut g, 0, "Living Death");
    let offers = cast_collecting_diviner_offers(&mut g, ld, lions, &[lions, elves]);
    for c in [lions, d, elves] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
    assert!(offers.is_empty(), "{offers:?}");
    assert!(tokens(&g, 0, "Savannah Lions").is_empty());
}

// Deep Space 9 (Zhulodok's deck): `Effect::ExileTopPutAllPermanents`, `StaticCondition::
// KindCountersAtLeast` and Station.

/// Puts `names` on top of player `p`'s library, the first name on top. Returns them in that order.
fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let ids: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    ids.into_iter().rev().collect()
}

/// Passes priority until `active`'s first main phase (resolving whatever goes on the stack).
fn pass_to_main(g: &mut Game, active: usize) {
    while !(g.step == Step::Main1 && g.active == active) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn deep_space_9_enters_and_puts_every_exiled_permanent_card_onto_the_battlefield_together() {
    let mut g = table();
    put(&mut g, 0, "Dazzling Angel"); // "whenever another creature you control enters, gain 1 life"
    let top = on_top(
        &mut g,
        0,
        &[
            "Savannah Lions",
            "Lightning Bolt",
            "Forest",
            "Sol Ring",
            "Divination",
        ],
    );
    let [lions, bolt, forest, ring, div] = top[..] else {
        unreachable!()
    };
    let ds9 = hand(&mut g, 0, "Deep Space 9");
    let (lib, life) = (g.players[0].library.len(), g.players[0].life);
    play(&mut g, ds9, false, &[], &[]);
    assert_eq!(g.obj(ds9).zone, Zone::Battlefield);
    assert!(!g.types_of(ds9).creature, "never a creature");
    for c in [lions, forest, ring] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{}", g.def_of(c).name);
        assert_eq!(g.obj(c).controller, 0);
    }
    assert_eq!(g.obj(bolt).zone, Zone::Exile, "an instant stays exiled");
    assert_eq!(g.obj(div).zone, Zone::Library, "only the top four");
    assert_eq!(g.players[0].library.len(), lib - 4);
    assert_eq!(
        g.players[0].life,
        life + 1,
        "the Angel saw the Lions enter under your control"
    );
}

#[test]
fn deep_space_9_triggers_on_your_upkeep_only() {
    let mut g = table();
    let ds9 = put(&mut g, 0, "Deep Space 9");
    let top = on_top(
        &mut g,
        0,
        &["Grizzly Bears", "Divination", "Forest", "Savannah Lions", "Opt"],
    );
    let theirs = on_top(
        &mut g,
        1,
        &["Grizzly Bears", "Forest", "Lightning Bolt", "Sol Ring"],
    );
    g.start_turn(4, 1);
    pass_to_main(&mut g, 1);
    assert!(
        top.iter().all(|&c| g.obj(c).zone == Zone::Library),
        "not on the opponent's upkeep"
    );
    assert_eq!(g.obj(theirs[0]).zone, Zone::Hand, "their draw, nothing exiled");
    assert!(theirs[1..].iter().all(|&c| g.obj(c).zone == Zone::Library));
    g.start_turn(5, 0);
    pass_to_main(&mut g, 0);
    let [bears, div, forest, lions, opt] = top[..] else {
        unreachable!()
    };
    for c in [bears, forest, lions] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{}", g.def_of(c).name);
    }
    assert_eq!(g.obj(div).zone, Zone::Exile);
    assert_eq!(
        g.obj(opt).zone,
        Zone::Hand,
        "upkeep first, then the draw step's card"
    );
    assert_eq!(g.obj(ds9).zone, Zone::Battlefield);
}

#[test]
fn deep_space_9_station_adds_the_tapped_creatures_power_at_sorcery_speed() {
    let mut g = table();
    let ds9 = put(&mut g, 0, "Deep Space 9");
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let lions = put(&mut g, 0, "Savannah Lions");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(ds9, 0, ds9)),
        "another creature"
    );
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(ds9, 0, dragon)),
        "not with a spell on the stack"
    );
    resolve_all(&mut g, &[]);
    act(&mut g, Action::ActivateWith(ds9, 0, dragon));
    resolve_all(&mut g, &[]);
    assert!(g.obj(dragon).tapped);
    assert_eq!(g.obj(ds9).kind_counters, 5, "the Dragon's power");
    act(&mut g, Action::ActivateWith(ds9, 0, lions));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ds9).kind_counters, 7);
    assert!(!g.types_of(ds9).creature);
}

#[test]
fn deep_space_9_gives_your_creatures_plus_three_at_nine_counters() {
    let mut g = table();
    let ds9 = put(&mut g, 0, "Deep Space 9");
    let mine = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Savannah Lions");
    g.objects[ds9.0 as usize].kind_counters = 8;
    assert_eq!((g.power(mine), g.toughness(mine)), (2, 1), "8 counters: no bonus");
    g.objects[ds9.0 as usize].kind_counters = 9;
    assert_eq!((g.power(mine), g.toughness(mine)), (5, 4), "9+: +3/+3");
    assert_eq!((g.power(theirs), g.toughness(theirs)), (2, 1), "only yours");
    assert!(
        !g.types_of(ds9).creature,
        "the Spacecraft itself isn't a creature"
    );
}

#[test]
fn deep_space_9_with_fewer_than_four_cards_exiles_what_there_is() {
    let mut g = table();
    g.players[0].library.clear();
    let top = on_top(&mut g, 0, &["Grizzly Bears", "Lightning Bolt"]);
    let ds9 = hand(&mut g, 0, "Deep Space 9");
    play(&mut g, ds9, false, &[], &[]);
    assert_eq!(g.obj(top[0]).zone, Zone::Battlefield);
    assert_eq!(g.obj(top[1]).zone, Zone::Exile);
    assert!(g.players[0].library.is_empty());
    assert_eq!(g.obj(ds9).zone, Zone::Battlefield);
}

#[test]
fn deep_space_9_asks_what_an_exiled_aura_enters_attached_to() {
    // CR 303.4f: the player chooses, among what's already on the battlefield (the Lions entering
    // at the same time can't be chosen).
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let top = on_top(
        &mut g,
        0,
        &["Eel Umbra", "Savannah Lions", "Forest", "Divination"],
    );
    let ds9 = hand(&mut g, 0, "Deep Space 9");
    act(&mut g, Action::Cast(ds9));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.legal_actions(), vec![Action::Pick(bears)]);
    act(&mut g, Action::Pick(bears));
    resolve_all(&mut g, &[]);
    let [umbra, lions, forest, div] = top[..] else {
        unreachable!()
    };
    assert_eq!(g.obj(umbra).zone, Zone::Battlefield);
    assert_eq!(g.obj(umbra).attached_to.map(|(x, _)| x), Some(bears));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3), "Eel Umbra's +1/+1");
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert_eq!(g.obj(div).zone, Zone::Exile);
}

#[test]
fn deep_space_9_leaves_an_aura_with_nothing_to_enchant_in_exile() {
    let mut g = table();
    let top = on_top(&mut g, 0, &["Eel Umbra", "Savannah Lions"]);
    let ds9 = hand(&mut g, 0, "Deep Space 9");
    play(&mut g, ds9, false, &[], &[]);
    assert_eq!(
        g.obj(top[0]).zone,
        Zone::Exile,
        "no creature on the battlefield to enchant"
    );
    assert_eq!(g.obj(top[1]).zone, Zone::Battlefield);
}

// A modal X spell is offered in a mode only if some X its `ChooseCastX` accepts is both affordable
// and targetable (seed 275's softlock: Kozilek's Command's "exile a creature with mana value X or
// less" mode offered with two {C} sources, where only X 0 was affordable and no creature had mana
// value 0, so `ChooseCastX` had no legal answer).

/// A Commander game on the CMD pool at player 0's first main phase on turn 3, where player 0
/// controls exactly `lands` and player 1 controls nothing.
fn bare_table(lands: &[&str]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for land in lands {
        put(&mut g, 0, land);
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Kozilek's Command's modes: 0 is spawn + scry (players), 5 is exile a creature with mana value
/// X or less + up to X graveyard cards.
const KC_SPAWN_SCRY: u8 = 0;
const KC_EXILE_CREATURE_AND_CARDS: u8 = 5;

#[test]
fn kozileks_command_isnt_offered_in_a_mode_no_affordable_x_can_target() {
    let mut g = bare_table(&["Wastes", "Wastes"]); // {C}{C}: only X 0 is affordable
    put(&mut g, 1, "Savannah Lions"); // mana value 1
    let kc = hand(&mut g, 0, "Kozilek's Command");
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::CastModal(kc, KC_EXILE_CREATURE_AND_CARDS)),
        "no creature has mana value 0: {legal:?}"
    );
    assert!(
        legal.contains(&Action::CastModal(kc, KC_SPAWN_SCRY)),
        "no X target needed"
    );
    act(&mut g, Action::CastModal(kc, KC_SPAWN_SCRY));
    assert_eq!(g.legal_actions(), vec![Action::Amount(0)]);
}

#[test]
fn kozileks_command_is_offered_when_some_affordable_x_can_target() {
    let mut g = bare_table(&["Wastes", "Wastes", "Wastes"]); // X 1 is affordable
    let lions = put(&mut g, 1, "Savannah Lions"); // mana value 1
    let kc = hand(&mut g, 0, "Kozilek's Command");
    assert!(g
        .legal_actions()
        .contains(&Action::CastModal(kc, KC_EXILE_CREATURE_AND_CARDS)));
    act(&mut g, Action::CastModal(kc, KC_EXILE_CREATURE_AND_CARDS));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Amount(1)],
        "X 0 targets nothing; X 2+ isn't affordable"
    );
    act(&mut g, Action::Amount(1));
    assert!(g.legal_actions().contains(&Action::Target(Target::Object(lions))));
}

// ---- Exotic Orchard, Fellwar Stone, Reflecting Pool: "could produce" (CR 106.7) ----
//
// Live game g_1c69e712ff78 (2026-11-30), turn 8: Adam (Xenagos) had Stomping Ground, Mountain and
// Exotic Orchard untapped against Shadowblood Ridge, Gruul Turf and Deserted Temple, all tapped,
// and Kodama's Reach in hand wasn't castable. The Orchard only read each land's fixed `mana`, so
// the karoo and the {1}: B/R land showed it no colors.

/// Player 0's Main 1 in a Commander game with only the lands named, each untapped for player 0
/// and tapped for player 1 (CR 106.7: tapped lands still count).
fn lands_table(mine: &[&str], theirs: &[&str]) -> Game {
    let filler = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&filler, &filler],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    g.start_turn(8, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    for name in mine {
        put(&mut g, 0, name);
    }
    for name in theirs {
        let l = put(&mut g, 1, name);
        g.objects[l.0 as usize].tapped = true;
    }
    g
}

/// The colors (and {C}) player 0's `src` can make, from its mana sources.
fn makes(g: &Game, src: ObjId) -> ([bool; 5], bool) {
    let mut colors = [false; 5];
    let mut c = false;
    for (id, m) in g.mana_sources(0) {
        if id == src {
            for (x, has) in colors.iter_mut().zip(m.colors) {
                *x |= has;
            }
            c |= m.colorless;
        }
    }
    (colors, c)
}

fn find(g: &Game, p: usize, name: &str) -> ObjId {
    g.permanents(p)
        .find(|&x| g.def_of(x).name == name)
        .unwrap_or_else(|| panic!("no {name}"))
}

const W: usize = 0;
const U: usize = 1;
const B: usize = 2;
const R: usize = 3;
const G: usize = 4;

#[test]
fn orchard_sees_the_karoo_and_the_paid_land_kodamas_reach_is_castable() {
    let mut g = lands_table(
        &["Stomping Ground", "Mountain", "Exotic Orchard"],
        &["Shadowblood Ridge", "Gruul Turf", "Deserted Temple"],
    );
    let reach = hand(&mut g, 0, "Kodama's Reach");
    let empath = hand(&mut g, 0, "Fierce Empath");
    let orchard = find(&g, 0, "Exotic Orchard");
    let (colors, c) = makes(&g, orchard);
    assert!(
        colors[R] && colors[G] && colors[B],
        "R/G from Gruul Turf, B/R from Shadowblood Ridge: {colors:?}"
    );
    assert!(!colors[W] && !colors[U]);
    assert!(!c, "Exotic Orchard makes colors only");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Cast(reach)), "Kodama's Reach: {legal:?}");
    assert!(legal.contains(&Action::Cast(empath)), "Fierce Empath: {legal:?}");
}

#[test]
fn orchard_sees_a_karoo_only_opponent() {
    let g = lands_table(&["Exotic Orchard"], &["Gruul Turf"]);
    let (colors, _) = makes(&g, find(&g, 0, "Exotic Orchard"));
    assert_eq!(colors, [false, false, false, true, true]);
}

#[test]
fn orchard_sees_a_paid_mana_only_opponent() {
    let g = lands_table(&["Exotic Orchard"], &["Shadowblood Ridge"]);
    let (colors, _) = makes(&g, find(&g, 0, "Exotic Orchard"));
    assert_eq!(colors, [false, false, true, true, false]);
}

#[test]
fn fellwar_stone_sees_a_karoo_too() {
    let g = lands_table(&["Fellwar Stone"], &["Gruul Turf"]);
    let (colors, _) = makes(&g, find(&g, 0, "Fellwar Stone"));
    assert_eq!(colors, [false, false, false, true, true]);
}

#[test]
fn orchard_makes_nothing_against_colorless_lands() {
    let mut g = lands_table(&["Exotic Orchard"], &["Deserted Temple"]);
    let orchard = find(&g, 0, "Exotic Orchard");
    assert!(
        !g.mana_sources(0).iter().any(|&(id, _)| id == orchard),
        "colorless doesn't count for \"any color\""
    );
    let reach = hand(&mut g, 0, "Kodama's Reach");
    assert!(!g.legal_actions().contains(&Action::Cast(reach)));
}

#[test]
fn reflecting_pool_sees_your_karoo_and_paid_land() {
    let g = lands_table(&["Reflecting Pool", "Gruul Turf", "Shadowblood Ridge"], &[]);
    let (colors, _) = makes(&g, find(&g, 0, "Reflecting Pool"));
    assert_eq!(colors, [false, false, true, true, true]);
}

#[test]
fn reflecting_pool_makes_colorless_from_a_colorless_land() {
    let g = lands_table(&["Reflecting Pool", "Deserted Temple"], &[]);
    let (colors, c) = makes(&g, find(&g, 0, "Reflecting Pool"));
    assert_eq!(colors, [false; 5]);
    assert!(c, "Reflecting Pool makes any type, {{C}} included");
}

#[test]
fn two_orchards_dont_feed_each_other() {
    // Each looks at the other's lands: with nothing else there, neither makes mana.
    let g = lands_table(&["Exotic Orchard"], &["Exotic Orchard"]);
    let orchard = find(&g, 0, "Exotic Orchard");
    assert!(!g.mana_sources(0).iter().any(|&(id, _)| id == orchard));
}

#[test]
fn orchard_sees_through_an_opponents_reflecting_pool() {
    let g = lands_table(&["Exotic Orchard"], &["Reflecting Pool", "Gruul Turf"]);
    let (colors, _) = makes(&g, find(&g, 0, "Exotic Orchard"));
    assert_eq!(colors, [false, false, false, true, true]);
}
