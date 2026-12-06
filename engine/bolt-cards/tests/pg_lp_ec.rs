//! Mac lane EC (engine-wide): the player, not the engine, chooses mana or life for K'rrik's {B}
//! and for Phyrexian pips in activated abilities, and the creatures Demon of Death's Gate's
//! alternative cost sacrifices (game/lp_ec.rs; CR 601.2f-h, 602.2b, 107.4f).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

/// The cards whose costs this lane makes the player's choice (no new scripts).
const LANE_CARDS: &[&str] = &[
    "K'rrik, Son of Yawgmoth",
    "Demon of Death's Gate",
    "Sephara, Sky's Blade",
    "Gush",
    "Thwart",
    "Ensnare",
    "Spellskite",
    "Birthing Pod",
    "Mondrak, Glory Dominus",
    "Tekuthal, Inquiry Dominus",
    "Skrelv, Defector Mite",
    "Rona, Herald of Invasion // Rona, Tolarian Obliterator",
    "Polukranos Reborn // Polukranos, Engine of Ruin",
    "Heliod, the Radiant Dawn // Heliod, the Warped Eclipse",
];

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool at player 0's first main phase on turn 3: player 0 has
/// `lands` (every basic five times if `None`), player 1 every basic five times.
fn game(lands: Option<&[&str]>) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    let basics: Vec<&str> = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .flat_map(|&l| std::iter::repeat_n(l, 5))
        .collect();
    for &l in lands.unwrap_or(&basics) {
        put(&mut g, 0, l);
    }
    for &l in &basics {
        put(&mut g, 1, l);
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

fn tapped_lands(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// The counts a pending `Decision::LpEcPipsAsLife` offers, and whether it's about Phyrexian pips.
fn pips_asked(g: &Game) -> Option<(Vec<u8>, bool)> {
    match (&g.pending, &g.decision) {
        (
            Pending::Decide(_),
            Some(Decision::LpEcPipsAsLife {
                options, phyrexian, ..
            }),
        ) => Some((options.clone(), *phyrexian)),
        _ => None,
    }
}

#[test]
fn every_lane_lp_ec_card_is_supported() {
    for &name in LANE_CARDS {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- K'rrik, Son of Yawgmoth ----

#[test]
fn krrik_lets_the_player_pay_a_black_pip_with_life_even_when_mana_could() {
    let mut g = game(None);
    put(&mut g, 0, "K'rrik, Son of Yawgmoth");
    let nw = hand(&mut g, 0, "Night's Whisper"); // {1}{B}: draw two, lose 2 life
    act(&mut g, Action::Cast(nw));
    assert_eq!(pips_asked(&g), Some((vec![0, 1], false)), "mana or 2 life");
    assert_eq!(g.obj(nw).zone, Zone::Stack, "asked as its costs are paid");
    act(&mut g, Action::Amount(1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(nw).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 40 - 2 - 2, "the {{B}} with 2 life");
    assert_eq!(tapped_lands(&g), 1, "only the {{1}} with mana");

    let mut g = game(None);
    put(&mut g, 0, "K'rrik, Son of Yawgmoth");
    let nw = hand(&mut g, 0, "Night's Whisper");
    play(&mut g, nw, false, &[], &[Action::Amount(0)]);
    assert_eq!(g.players[0].life, 38, "the {{B}} with mana");
    assert_eq!(tapped_lands(&g), 2);
}

#[test]
fn krrik_asks_nothing_when_only_one_way_pays() {
    // One land: the {B} can only be paid with life.
    let mut g = game(Some(&["Swamp"]));
    put(&mut g, 0, "K'rrik, Son of Yawgmoth");
    let nw = hand(&mut g, 0, "Night's Whisper");
    play(&mut g, nw, false, &[], &[]);
    assert_eq!(g.players[0].life, 36);
    // One life: the {B} can only be paid with mana (CR 119.4).
    let mut g = game(None);
    put(&mut g, 0, "K'rrik, Son of Yawgmoth");
    g.players[0].life = 1;
    let nw = hand(&mut g, 0, "Night's Whisper");
    act(&mut g, Action::Cast(nw));
    assert_eq!(pips_asked(&g), None);
    resolve_all(&mut g, &[]);
    assert_eq!(tapped_lands(&g), 2);
    // No K'rrik: nothing new.
    let mut g = game(None);
    let nw = hand(&mut g, 0, "Night's Whisper");
    act(&mut g, Action::Cast(nw));
    assert_eq!(pips_asked(&g), None);
}

// ---- Phyrexian mana in activated abilities ----

#[test]
fn a_phyrexian_pip_in_an_ability_is_mana_or_2_life_by_choice() {
    let mut g = game(None);
    let skite = put(&mut g, 0, "Spellskite"); // {U/P}: change a target to this creature
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Activate(skite, 0));
    act(&mut g, Action::Target(obj(bolt)));
    assert_eq!(pips_asked(&g), Some((vec![0, 1], true)));
    act(&mut g, Action::Amount(1));
    assert_eq!(g.players[0].life, 38, "2 life for {{U/P}}");
    assert_eq!(tapped_lands(&g), 1, "the Bolt's {{R}} only");
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, 40, "redirected to Spellskite");
}

#[test]
fn a_phyrexian_pip_asks_nothing_when_only_one_way_pays() {
    // No Island: the {U/P} with life.
    let mut g = game(Some(&["Plains"; 4]));
    let heliod = put(
        &mut g,
        0,
        "Heliod, the Radiant Dawn // Heliod, the Warped Eclipse",
    );
    act(&mut g, Action::Activate(heliod, 0)); // {3}{U/P}
    assert_eq!(pips_asked(&g), None);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 38);
    assert_eq!(tapped_lands(&g), 3);
    // One life: the {U/P} with mana (CR 119.4).
    let mut g = game(None);
    let heliod = put(
        &mut g,
        0,
        "Heliod, the Radiant Dawn // Heliod, the Warped Eclipse",
    );
    g.players[0].life = 1;
    act(&mut g, Action::Activate(heliod, 0));
    assert_eq!(pips_asked(&g), None);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 1);
    assert_eq!(tapped_lands(&g), 4);
}

#[test]
fn two_phyrexian_pips_can_be_split_between_mana_and_life() {
    // Tekuthal: {1}{U/P}{U/P}. One Island, one Plains and 3 life: one pip with mana, one with
    // life is the only way to pay (the engine used to offer no activation at all).
    let mut g = game(Some(&["Island", "Plains"]));
    let tek = put(&mut g, 0, "Tekuthal, Inquiry Dominus");
    let elf = put(&mut g, 0, "Llanowar Elves");
    g.objects[elf.0 as usize].counters = 3;
    g.players[0].life = 3;
    act(&mut g, Action::Activate(tek, 0));
    for _ in 0..3 {
        act(&mut g, Action::Pick(elf));
    }
    assert_eq!(pips_asked(&g), None, "one way to pay");
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 1);
    assert_eq!(tapped_lands(&g), 2);

    // With plenty of mana and life, each count is offered.
    let mut g = game(None);
    let tek = put(&mut g, 0, "Tekuthal, Inquiry Dominus");
    let elf = put(&mut g, 0, "Llanowar Elves");
    g.objects[elf.0 as usize].counters = 3;
    act(&mut g, Action::Activate(tek, 0));
    for _ in 0..3 {
        act(&mut g, Action::Pick(elf));
    }
    assert_eq!(pips_asked(&g), Some((vec![0, 1, 2], true)));
    resolve_all(&mut g, &[Action::Amount(1)]);
    assert_eq!(g.players[0].life, 38);
    assert_eq!(tapped_lands(&g), 2, "{{1}}{{U}}");
}

// ---- Demon of Death's Gate ----

#[test]
fn demon_of_deaths_gate_sacrifices_the_three_the_player_picks() {
    let mut g = game(None);
    let striders = [
        put(&mut g, 0, "Woe Strider"),
        put(&mut g, 0, "Woe Strider"),
        put(&mut g, 0, "Woe Strider"),
    ];
    let merchant = put(&mut g, 0, "Gray Merchant of Asphodel"); // the engine would keep this one
    let d = hand(&mut g, 0, "Demon of Death's Gate");
    act(&mut g, Action::CastAlternative(d));
    assert!(matches!(
        g.decision,
        Some(Decision::PayWithObjects { need: 3, .. })
    ));
    for c in [merchant, striders[0], striders[1]] {
        assert!(g.legal_actions().contains(&Action::Pick(c)));
        act(&mut g, Action::Pick(c));
    }
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert_eq!(g.players[0].life, 34);
    for c in [merchant, striders[0], striders[1]] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(striders[2]).zone, Zone::Battlefield, "not picked");
}

#[test]
fn demon_of_deaths_gate_can_be_declined_while_picking() {
    let mut g = game(None);
    let creatures: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Woe Strider")).collect();
    let d = hand(&mut g, 0, "Demon of Death's Gate");
    act(&mut g, Action::CastAlternative(d));
    act(&mut g, Action::Pick(creatures[0]));
    act(&mut g, Action::No);
    assert_eq!(g.obj(d).zone, Zone::Hand);
    assert_eq!(g.players[0].life, 40);
    assert!(creatures.iter().all(|&c| g.obj(c).zone == Zone::Battlefield));
}

#[test]
fn sephara_taps_the_four_fliers_the_player_picks_leaving_its_white_payable() {
    // No lands: the {W} must come from the Birds, so the Birds can't be picked.
    let mut g = game(Some(&[]));
    let angels: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, "Serra Angel")).collect();
    let birds = put(&mut g, 0, "Birds of Paradise");
    let s = hand(&mut g, 0, "Sephara, Sky's Blade");
    act(&mut g, Action::CastAlternative(s));
    assert!(matches!(
        g.decision,
        Some(Decision::PayWithObjects { need: 4, .. })
    ));
    assert!(!g.legal_actions().contains(&Action::Pick(birds)), "its {{W}}");
    for &a in &angels[1..] {
        act(&mut g, Action::Pick(a));
    }
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    assert!(angels[1..].iter().all(|&a| g.obj(a).tapped));
    assert!(!g.obj(angels[0]).tapped, "not picked");
    assert!(g.obj(birds).tapped, "made the {{W}}");
}

#[test]
fn gush_returns_the_islands_the_player_picks() {
    let mut g = game(Some(&["Island", "Island", "Island"]));
    let isl: Vec<ObjId> = g.permanents(0).filter(|&x| g.has_subtype(x, "Island")).collect();
    let c = hand(&mut g, 0, "Gush");
    act(&mut g, Action::CastAlternative(c));
    act(&mut g, Action::Pick(isl[1]));
    act(&mut g, Action::Pick(isl[2]));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(isl[0]).zone, Zone::Battlefield);
    assert_eq!((g.obj(isl[1]).zone, g.obj(isl[2]).zone), (Zone::Hand, Zone::Hand));
    // Exactly two Islands: nothing to choose.
    let mut g = game(Some(&["Island", "Island"]));
    let c = hand(&mut g, 0, "Gush");
    act(&mut g, Action::CastAlternative(c));
    assert!(!matches!(g.pending, Pending::Decide(_)));
}
