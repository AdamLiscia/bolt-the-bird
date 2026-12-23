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
        } else if let Some(bolt_core::Decision::ScryOrder { .. }) = &g.decision {
            act(g, legal[0]); // the surveil's kept cards, in the player's order (lane K)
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

// Liliana, Defiant Necromancer's −X ("return target nonlegendary creature card with mana value X"):
// offered only if some X up to her loyalty has a target, and `ChooseLoyaltyX` offers exactly those
// X (the farm's softlock: an X with no target left no legal action).

/// Liliana, Defiant Necromancer for player 0 with 3 loyalty.
fn liliana_with_3(g: &mut Game) -> ObjId {
    let l = put(g, 0, "Liliana, Heretical Healer // Liliana, Defiant Necromancer");
    g.objects[l.0 as usize].transformed = true;
    g.objects[l.0 as usize].loyalty = 3;
    l
}

const LILIANA_MINUS_X: usize = 1;

#[test]
fn liliana_minus_x_offers_only_an_x_with_a_target_she_can_pay() {
    let mut g = table();
    let l = liliana_with_3(&mut g);
    let elder = g.add_card(0, cid("Sakura-Tribe Elder"), Zone::Graveyard); // mana value 2
    g.add_card(0, cid("Serra Angel"), Zone::Graveyard); // 5: more than her loyalty
    let giada = g.add_card(0, cid("Giada, Font of Hope"), Zone::Graveyard); // 2, but legendary
    assert!(g.legal_actions().contains(&Action::Loyalty(l, LILIANA_MINUS_X)));
    act(&mut g, Action::Loyalty(l, LILIANA_MINUS_X));
    let answers = g.legal_actions();
    assert_eq!(answers, vec![Action::Amount(2)]);
    for &a in &answers {
        let mut h = g.clone();
        act(&mut h, a);
        assert!(!h.legal_actions().is_empty(), "a legal action after {a:?}");
    }
    act(&mut g, Action::Amount(2));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(Target::Object(elder))));
    assert!(
        !legal.contains(&Action::Target(Target::Object(giada))),
        "legendary"
    );
    act(&mut g, Action::Target(Target::Object(elder)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(elder).zone, Zone::Battlefield);
    assert_eq!(g.obj(l).loyalty, 1);
}

#[test]
fn liliana_minus_x_isnt_offered_with_no_usable_x() {
    let mut g = table();
    let l = liliana_with_3(&mut g);
    g.add_card(0, cid("Serra Angel"), Zone::Graveyard); // mana value 5 > 3 loyalty
    assert!(!g.legal_actions().contains(&Action::Loyalty(l, LILIANA_MINUS_X)));
}

#[test]
fn liliana_minus_x_doesnt_target_a_legendary_creature_card() {
    let mut g = table();
    let l = liliana_with_3(&mut g);
    g.add_card(0, cid("Giada, Font of Hope"), Zone::Graveyard); // mana value 2, legendary
    assert!(!g.legal_actions().contains(&Action::Loyalty(l, LILIANA_MINUS_X)));
}

// Chulane's deck: Prime Speaker Zegana (an enters-with replacement counting the greatest power among
// your other creatures, `Effect::DrawSourcePower`) and Progenitor Mimic (a copy exception that
// grants an upkeep trigger, `Object::upkeep_copy_token`, kept by copies of it: CR 707.9b).

#[test]
fn zegana_and_mimic_are_supported() {
    let s = set("CMD").unwrap();
    for name in ["Prime Speaker Zegana", "Progenitor Mimic"] {
        assert!(s.supported[cid(name)], "{name}");
    }
}

/// Casts `card` and passes priority until a decision or target is asked, or the stack is empty.
fn cast_until_asked(g: &mut Game, card: ObjId) {
    act(g, Action::Cast(card));
    while !g.items.is_empty() && !matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
}

/// Passes priority until the stack holds `source`'s enters trigger.
fn pass_until_trigger_of(g: &mut Game, source: ObjId) {
    while !g
        .items
        .iter()
        .any(|i| i.source == source && matches!(i.kind, bolt_core::StackKind::Trigger(_)))
    {
        act(g, Action::PassPriority);
    }
}

#[test]
fn zegana_enters_with_the_greatest_power_among_your_other_creatures_and_draws_that_many_plus_one() {
    let mut g = table();
    put(&mut g, 0, "Savannah Lions"); // 2
    put(&mut g, 0, "Shivan Dragon"); // 5: the greatest among yours
    put(&mut g, 1, "Colossal Dreadmaw"); // 6, but an opponent's
    let z = hand(&mut g, 0, "Prime Speaker Zegana");
    let hand0 = g.players[0].hand.len() - 1;
    play(&mut g, z, false, &[], &[]);
    assert_eq!(g.obj(z).zone, Zone::Battlefield);
    assert_eq!(g.obj(z).counters, 5, "X = 5, the Dragon's power");
    assert_eq!((g.power(z), g.toughness(z)), (6, 6));
    assert_eq!(
        g.players[0].hand.len(),
        hand0 + 6,
        "drew cards equal to its power"
    );
}

#[test]
fn zegana_with_no_other_creatures_enters_as_a_1_1_and_draws_one() {
    let mut g = table();
    put(&mut g, 1, "Shivan Dragon"); // an opponent's doesn't count
    let z = hand(&mut g, 0, "Prime Speaker Zegana");
    let hand0 = g.players[0].hand.len() - 1;
    play(&mut g, z, false, &[], &[]);
    assert_eq!(g.obj(z).counters, 0);
    assert_eq!(g.power(z), 1);
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
}

#[test]
fn zegana_draws_its_power_as_the_trigger_resolves() {
    // Pumped in response: the power counts on resolution, not as it triggered.
    let mut g = table();
    put(&mut g, 0, "Savannah Lions"); // Zegana enters 3/3
    let z = hand(&mut g, 0, "Prime Speaker Zegana");
    let growth = hand(&mut g, 0, "Giant Growth");
    let hand0 = g.players[0].hand.len() - 2;
    act(&mut g, Action::Cast(z));
    pass_until_trigger_of(&mut g, z);
    assert_eq!(g.power(z), 3);
    play(&mut g, growth, false, &[obj(z)], &[]);
    assert_eq!(g.players[0].hand.len(), hand0 + 6, "3 + 3 from Giant Growth");
}

#[test]
fn zegana_gone_before_its_trigger_resolves_draws_its_last_known_power() {
    let mut g = table();
    let z = hand(&mut g, 0, "Prime Speaker Zegana"); // a 1/1: nothing else
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let hand0 = g.players[0].hand.len() - 2;
    act(&mut g, Action::Cast(z));
    pass_until_trigger_of(&mut g, z);
    play(&mut g, bolt, false, &[obj(z)], &[]);
    assert_eq!(g.obj(z).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), hand0 + 1, "its last known power, 1");
}

#[test]
fn progenitor_mimic_asks_what_to_copy_and_any_creature_may_be_copied() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Progenitor Mimic");
    cast_until_asked(&mut g, m);
    assert!(matches!(
        g.decision,
        Some(bolt_core::Decision::EnterAsCopy { card }) if card == m
    ));
    let legal = g.legal_actions();
    for a in [Action::Pick(lions), Action::Pick(bears), Action::No] {
        assert!(legal.contains(&a), "{a:?} in {legal:?}");
    }
    resolve_all(&mut g, &[Action::Pick(bears)]);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert_eq!(g.obj(m).controller, 0);
    assert_eq!(g.def_of(m).name, "Grizzly Bears");
    assert_eq!(g.obj(m).upkeep_copy_token, Some(g.obj(m).zcc));
    assert!(!g.is_token(m));
}

#[test]
fn progenitor_mimic_declined_or_with_nothing_to_copy_enters_as_a_0_0() {
    let mut g = table();
    put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Progenitor Mimic");
    play(&mut g, m, false, &[], &[Action::No]);
    assert_eq!(g.obj(m).zone, Zone::Graveyard, "a 0/0 dies");

    let mut g = table();
    let m = hand(&mut g, 0, "Progenitor Mimic");
    play(&mut g, m, false, &[], &[]); // nothing to copy: not asked
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

/// Player 0 casts Progenitor Mimic copying a Grizzly Bears of player 1's. Returns the Mimic.
fn mimic_as_bears(g: &mut Game) -> ObjId {
    let bears = put(g, 1, "Grizzly Bears");
    let m = hand(g, 0, "Progenitor Mimic");
    play(g, m, false, &[], &[Action::Pick(bears)]);
    m
}

#[test]
fn progenitor_mimic_makes_a_token_copy_each_of_your_upkeeps_and_the_tokens_make_none() {
    let mut g = table();
    let m = mimic_as_bears(&mut g);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
    g.start_turn(4, 0);
    pass_to_main(&mut g, 0);
    let first = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(first.len(), 1, "your upkeep: one token copy");
    let t = first[0];
    assert_eq!(g.obj(t).controller, 0);
    assert_eq!((g.power(t), g.toughness(t)), (2, 2));
    assert_eq!(
        g.obj(t).upkeep_copy_token,
        Some(g.obj(t).zcc),
        "the token copies the exception too (CR 707.9b)"
    );
    g.start_turn(5, 1);
    pass_to_main(&mut g, 1);
    assert_eq!(
        tokens(&g, 0, "Grizzly Bears").len(),
        1,
        "not on an opponent's upkeep"
    );
    g.start_turn(6, 0);
    pass_to_main(&mut g, 0);
    assert_eq!(
        tokens(&g, 0, "Grizzly Bears").len(),
        2,
        "the Mimic made one more; the token isn't a nontoken creature, so it made none"
    );
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
}

#[test]
fn a_token_copy_of_progenitor_mimic_alone_makes_no_tokens() {
    let mut g = table();
    let m = mimic_as_bears(&mut g);
    g.start_turn(4, 0);
    pass_to_main(&mut g, 0);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    // The Mimic leaves: only the token, with the granted trigger, remains.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, false, &[obj(m)], &[]);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert_eq!(g.def_of(m).name, "Progenitor Mimic", "its own card again");
    g.start_turn(6, 0);
    pass_to_main(&mut g, 0);
    assert_eq!(
        tokens(&g, 0, "Grizzly Bears").len(),
        1,
        "the intervening 'if': no trigger"
    );
}

#[test]
fn a_clone_copying_a_progenitor_mimic_copy_gets_its_upkeep_trigger() {
    // CR 707.9b: the exception is part of the Mimic's copiable values.
    let mut g = table();
    let m = mimic_as_bears(&mut g);
    let image = hand(&mut g, 0, "Phantasmal Image");
    play(&mut g, image, false, &[], &[Action::Pick(m)]);
    assert_eq!(g.def_of(image).name, "Grizzly Bears");
    assert_eq!(g.obj(image).upkeep_copy_token, Some(g.obj(image).zcc));
    g.start_turn(4, 0);
    pass_to_main(&mut g, 0);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 2, "one from each");
}

#[test]
fn progenitor_mimic_copying_zegana_enters_with_her_counters_and_draws() {
    // The copied card's enters-with replacement applies to the clone entering as it (CR 614.1c).
    let mut g = table();
    put(&mut g, 0, "Shivan Dragon"); // 5
    let z = put(&mut g, 1, "Prime Speaker Zegana"); // an opponent's: no legend rule
    let m = hand(&mut g, 0, "Progenitor Mimic");
    let hand0 = g.players[0].hand.len() - 1;
    play(&mut g, m, false, &[], &[Action::Pick(z)]);
    assert_eq!(g.def_of(m).name, "Prime Speaker Zegana");
    assert_eq!(g.obj(m).counters, 5);
    assert_eq!(g.power(m), 6);
    assert_eq!(g.players[0].hand.len(), hand0 + 6);
}

// ---- Commander tax on a commander whose cost reads the board (Karador, Emry) ----

/// Player 0's commander is `commander`, already cast once from the command zone and back there
/// (so its tax is {2}), at player 0's first main phase with no lands.
fn commander_cast_once(commander: &str) -> (Game, ObjId) {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid(commander), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..2 {
            put(&mut g, 0, land);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    let c = g.commanders[0].unwrap();
    act(&mut g, Action::Cast(c));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    g.move_card(c, Zone::Graveyard); // a commander goes to the command zone instead
    assert_eq!(g.obj(c).zone, Zone::Command);
    assert_eq!(g.commander_casts[0], 1);
    for land in g.permanents(0).collect::<Vec<_>>() {
        g.move_card(land, Zone::Exile);
    }
    (g, c)
}

#[test]
fn karador_from_the_command_zone_is_offered_only_when_its_tax_can_be_paid() {
    // {5}{W}{B}{G}, two creature cards in the graveyard: {3}, plus {2} tax (CR 903.8): 8 mana.
    let (mut g, k) = commander_cast_once("Karador, Ghost Chieftain");
    g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    g.add_card(0, cid("Savannah Lions"), Zone::Graveyard);
    for land in [
        "Plains", "Swamp", "Forest", "Wastes", "Wastes", "Wastes", "Wastes",
    ] {
        put(&mut g, 0, land);
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(k)),
        "seven mana can't pay {{5}}{{W}}{{B}}{{G}}"
    );
    put(&mut g, 0, "Wastes");
    assert!(g.legal_actions().contains(&Action::Cast(k)), "eight can");
    act(&mut g, Action::Cast(k));
    assert_eq!(g.obj(k).zone, Zone::Stack, "cast, not rolled back");
    assert!(g.permanents(0).all(|x| g.obj(x).tapped), "all eight paid");
}

#[test]
fn emry_from_the_command_zone_is_offered_only_when_its_tax_can_be_paid() {
    // {2}{U}, affinity for artifacts with one artifact: {1}{U}, plus {2} tax: 4 mana.
    let (mut g, e) = commander_cast_once("Emry, Lurker of the Loch");
    put(&mut g, 0, "Ornithopter");
    for land in ["Island", "Wastes", "Wastes"] {
        put(&mut g, 0, land);
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(e)),
        "three mana can't pay {{3}}{{U}}"
    );
    put(&mut g, 0, "Wastes");
    assert!(g.legal_actions().contains(&Action::Cast(e)), "four can");
    act(&mut g, Action::Cast(e));
    assert_eq!(g.obj(e).zone, Zone::Stack, "cast, not rolled back");
    assert!(
        g.permanents(0).all(|x| g.obj(x).tapped || g.types_of(x).artifact),
        "all four lands paid"
    );
}

// ---- A player who loses by declining a Pact's upkeep payment loses the game (CR 104.3a) ----

/// Plays on until player `p` is asked to pay a Pact's upkeep cost, answering everything else
/// with the first legal action.
fn until_pact_upkeep(g: &mut Game, p: usize) {
    for _ in 0..500 {
        if g.is_over() {
            panic!("the game ended first: {:?}", g.result);
        }
        let legal = g.legal_actions();
        if g.pending == Pending::Decide(p) && g.step == Step::Upkeep && legal == vec![Action::Yes, Action::No]
        {
            return;
        }
        act(g, legal[0]);
    }
    panic!("no Pact upkeep payment was asked");
}

#[test]
fn declining_summoners_pacts_upkeep_payment_ends_the_game() {
    let mut g = table();
    let pact = hand(&mut g, 0, "Summoner's Pact");
    act(&mut g, Action::Cast(pact));
    until_pact_upkeep(&mut g, 0);
    assert_eq!(g.turn, 5, "player 0's next upkeep");
    act(&mut g, Action::No); // don't pay {2}{G}{G}
    assert!(g.players[0].lost);
    assert_eq!(g.result, Some(bolt_core::Outcome::Winner(1)));
    assert!(g.is_over() && g.legal_actions().is_empty());
}

// ---- A lured attacker that can't be blocked by what's untapped (CR 509.1c) ----

/// Plays on until player 1 declares blockers (true) or combat is over (false), never finding the
/// game without a legal action. Sacrifices player 1 is asked for take a noncreature where there is
/// one; anything else takes the first legal action, passing priority where it can.
fn on_to_blocks(g: &mut Game) -> bool {
    for _ in 0..100 {
        if g.pending == Pending::DeclareBlockers(1) {
            return true;
        }
        if g.step == Step::Main2 {
            return false;
        }
        let legal = g.legal_actions();
        assert!(!legal.is_empty(), "softlock at {:?} {:?}", g.step, g.pending);
        let a = if legal.contains(&Action::PassPriority) {
            Action::PassPriority
        } else {
            *legal
                .iter()
                .find(|a| matches!(a, Action::Pick(x) if !g.types_of(*x).creature))
                .unwrap_or(&legal[0])
        };
        act(g, a);
    }
    panic!(
        "combat never ended: {:?} {:?} {:?}",
        g.step,
        g.pending,
        g.legal_actions()
    );
}

/// Player 0 attacks with `attackers` on turn 5; play goes on as in `on_to_blocks`.
fn attack_to_blocks(g: &mut Game, attackers: &[ObjId]) -> bool {
    g.start_turn(5, 0);
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    on_to_blocks(g)
}

/// Vinebred Brawler ("must be blocked if able") wearing Gisa's Favorite Shovel (menace) attacks.
/// Player 1 starts with `lions` Savannah Lions; the Shovel's trigger has them sacrifice one.
/// Returns whether player 1 was asked to declare blockers.
fn lured_menace(lions: usize) -> (Game, ObjId, bool) {
    let mut g = table();
    let shovel = put(&mut g, 0, "Gisa's Favorite Shovel");
    let brawler = put(&mut g, 0, "Vinebred Brawler");
    for _ in 0..lions {
        put(&mut g, 1, "Savannah Lions");
    }
    act(&mut g, Action::Activate(shovel, 0));
    act(&mut g, Action::Target(obj(brawler)));
    resolve_all(&mut g, &[]);
    let asked = attack_to_blocks(&mut g, &[brawler]);
    assert!(g.keywords(brawler).has(bolt_core::Keywords::MENACE));
    assert!(g.must_be_blocked.iter().any(|e| e.0 == brawler));
    (g, brawler, asked)
}

#[test]
fn a_lured_menace_attacker_with_one_possible_blocker_can_go_unblocked() {
    let (mut g, _, asked) = lured_menace(2);
    if asked {
        assert_eq!(g.creatures(1).count(), 1, "the Shovel's sacrifice");
        let legal = g.legal_actions();
        assert!(
            legal.contains(&Action::FinishBlocks),
            "one creature can't block menace alone"
        );
        act(&mut g, Action::FinishBlocks);
        assert!(!on_to_blocks(&mut g));
    }
    assert_eq!(g.step, Step::Main2);
    assert!(g.players[1].life < 40, "unblocked, it hit");
}

#[test]
fn a_lured_menace_attacker_with_two_possible_blockers_must_be_blocked_by_both() {
    let (mut g, brawler, asked) = lured_menace(3);
    assert!(asked);
    let lions: Vec<ObjId> = g.creatures(1).collect();
    assert_eq!(lions.len(), 2, "the Shovel's sacrifice");
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::FinishBlocks), "the requirement applies");
    for &l in &lions {
        assert!(legal.contains(&Action::Block {
            blocker: l,
            attacker: brawler
        }));
    }
    act(
        &mut g,
        Action::Block {
            blocker: lions[0],
            attacker: brawler,
        },
    );
    assert!(
        !g.legal_actions().contains(&Action::FinishBlocks),
        "menace: one blocker isn't enough"
    );
    act(
        &mut g,
        Action::Block {
            blocker: lions[1],
            attacker: brawler,
        },
    );
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
}

#[test]
fn a_lured_attacker_needing_three_blockers_with_two_possible_can_go_unblocked() {
    // Pathrazer of Ulamog: "can't be blocked except by three or more creatures", lured this turn.
    let mut g = table();
    let pathrazer = put(&mut g, 0, "Pathrazer of Ulamog");
    for _ in 0..2 {
        put(&mut g, 1, "Savannah Lions");
    }
    g.start_turn(5, 0);
    g.must_be_blocked.push((pathrazer, g.obj(pathrazer).zcc, 5));
    while g.pending != Pending::DeclareAttackers(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(pathrazer));
    act(&mut g, Action::FinishAttacks);
    if on_to_blocks(&mut g) {
        assert!(
            g.legal_actions().contains(&Action::FinishBlocks),
            "two can't block it"
        );
        act(&mut g, Action::FinishBlocks);
        assert!(!on_to_blocks(&mut g));
    }
    assert_eq!(g.creatures(1).count(), 2, "annihilator took noncreatures");
    assert!(g.players[1].life < 40, "unblocked, it hit");
}

#[test]
fn a_lured_menace_attacker_under_silent_arbiter_can_go_unblocked() {
    // Silent Arbiter allows one blocker each combat, so menace can't be blocked at all.
    let mut g = table();
    put(&mut g, 0, "Silent Arbiter"); // the attacker's, so the Shovel's sacrifice can't take it
    let (mut g, _, asked) = {
        let shovel = put(&mut g, 0, "Gisa's Favorite Shovel");
        let brawler = put(&mut g, 0, "Vinebred Brawler");
        for _ in 0..3 {
            put(&mut g, 1, "Savannah Lions");
        }
        act(&mut g, Action::Activate(shovel, 0));
        act(&mut g, Action::Target(obj(brawler)));
        resolve_all(&mut g, &[]);
        let asked = attack_to_blocks(&mut g, &[brawler]);
        assert!(g.must_be_blocked.iter().any(|e| e.0 == brawler));
        (g, brawler, asked)
    };
    if asked {
        assert!(
            g.legal_actions().contains(&Action::FinishBlocks),
            "{:?}",
            g.legal_actions()
        );
        act(&mut g, Action::FinishBlocks);
        assert!(!on_to_blocks(&mut g));
    }
    assert!(g.players[1].life < 40, "unblocked, it hit");
}

// ---- The game ends at the first state-based check after a loss (farm: Oloro vs Kenrith) ----

/// Plays on, answering with the first legal action except that "may pay" is declined, until the
/// game ends or a Pact's upkeep payment is asked. Returns how many player targets were chosen.
fn drain_loop(g: &mut Game, steps: usize) -> usize {
    let mut player_targets = 0;
    for _ in 0..steps {
        if g.is_over() || matches!(g.decision, Some(bolt_core::Decision::PayOrLoseGame { .. })) {
            break;
        }
        let legal = g.legal_actions();
        assert!(!legal.is_empty(), "softlock at {:?} {:?}", g.step, g.pending);
        let a = if matches!(g.decision, Some(bolt_core::Decision::MayPay { .. })) {
            Action::No
        } else {
            legal[0]
        };
        if matches!(a, Action::Target(Target::Player(_))) {
            player_targets += 1;
        }
        act(g, a);
    }
    player_targets
}

/// Player 0 has Oloro, Sanguine Bond and Exquisite Blood: each life gain targets player 1 for a
/// loss, and each loss gains life again.
fn oloro_bond_blood(g: &mut Game) {
    put(g, 0, "Oloro, Ageless Ascetic");
    put(g, 0, "Sanguine Bond");
    put(g, 0, "Exquisite Blood");
}

#[test]
fn a_player_who_declined_a_pact_payment_has_lost_before_any_drain_targets_them() {
    // Oloro's side (player 1) drains on its own upkeep (turn 4); player 0 (Kenrith's side in the
    // farm game) declines the Pact on turn 5, and no drain targets them after that.
    let mut g = table();
    put(&mut g, 1, "Oloro, Ageless Ascetic");
    put(&mut g, 1, "Sanguine Bond");
    let pact = hand(&mut g, 0, "Summoner's Pact");
    act(&mut g, Action::Cast(pact));
    assert_eq!(
        drain_loop(&mut g, 2000),
        1,
        "Sanguine Bond targeted player 0 on turn 4"
    );
    assert!(matches!(
        g.decision,
        Some(bolt_core::Decision::PayOrLoseGame { .. })
    ));
    assert_eq!((g.turn, g.step), (5, Step::Upkeep));
    act(&mut g, Action::No);
    assert!(g.players[0].lost);
    assert_eq!(g.result, Some(bolt_core::Outcome::Winner(1)));
    assert!(
        g.is_over() && g.legal_actions().is_empty(),
        "nothing else is asked"
    );
    assert_eq!(drain_loop(&mut g, 100), 0, "no drain targets anyone");
    assert_eq!(g.turn, 5, "no Oloro upkeep comes");
    assert_eq!(
        g.apply(Action::Target(Target::Player(1))),
        Err(bolt_core::RulesError::GameOver)
    );
}

#[test]
fn a_drain_to_zero_ends_the_game_before_the_next_trigger_targets() {
    let mut g = table();
    oloro_bond_blood(&mut g);
    g.players[1].life = 2;
    // Turn 5 upkeep: Oloro gains 2, Sanguine Bond targets player 1 for 2. Exquisite Blood would
    // trigger on that loss and Sanguine Bond would target again, forever, if the game went on.
    g.start_turn(5, 0);
    let targets = drain_loop(&mut g, 2000);
    assert!(
        g.is_over(),
        "{:?} {:?} life {}",
        g.step,
        g.pending,
        g.players[1].life
    );
    assert_eq!(g.result, Some(bolt_core::Outcome::Winner(0)));
    assert!(g.players[1].life <= 0);
    assert_eq!(targets, 1, "one Sanguine Bond target, then the game is over");
    assert!(g.legal_actions().is_empty());
}
