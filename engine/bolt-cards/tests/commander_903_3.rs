//! CR 903.3 as of Edge of Eternities: a commander is a legendary creature card, or a legendary Vehicle
//! or Spacecraft card with a power/toughness box, or a card whose text says it can be your commander.
//! And a Spacecraft commander plays like any other: cast from the command zone, commander tax, and
//! combat damage once it's stationed into a creature counts as commander damage.

mod common;

use bolt_cards::{can_be_commander, commander_deck_problems, set};
use bolt_core::{Action, Game, Pending, Step, Zone};
use common::{act, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// `commander` with 99 Wastes (no color identity, any number allowed).
fn problems(commander: &str) -> Vec<String> {
    commander_deck_problems(set("CMD").unwrap(), cid(commander), &vec![cid("Wastes"); 99])
}

#[test]
fn hearthhull_a_legendary_spacecraft_with_a_pt_box_is_a_legal_commander() {
    assert!(
        problems("Hearthhull, the Worldseed").is_empty(),
        "{:?}",
        problems("Hearthhull, the Worldseed")
    );
}

#[test]
fn a_legendary_vehicle_with_a_pt_box_is_a_legal_commander() {
    for name in ["Esika's Chariot", "Golden Argosy"] {
        assert!(problems(name).is_empty(), "{name}: {:?}", problems(name));
    }
}

#[test]
fn a_legendary_artifact_without_a_pt_box_is_still_not_a_commander() {
    for name in ["Deep Space 9", "Mox Amber"] {
        // Deep Space 9 is a legendary Spacecraft with no power/toughness box; Mox Amber a plain legendary artifact.
        let p = problems(name);
        assert!(
            p.iter().any(|m| m.contains("isn't a legendary creature")),
            "{name}: {p:?}"
        );
        assert!(
            !can_be_commander(set("CMD").unwrap().oracle_of(cid(name)).unwrap()),
            "{name}"
        );
    }
}

#[test]
fn legendary_creatures_still_are_and_a_card_that_says_so_can_be() {
    assert!(problems("Bello, Bard of the Brambles").is_empty());
    assert!(
        problems("Freyalise, Llanowar's Fury").is_empty(),
        "\"can be your commander\""
    );
    let p = problems("Savannah Lions");
    assert!(
        p.iter().any(|m| m.contains("isn't a legendary creature")),
        "not legendary: {p:?}"
    );
}

/// A Commander game on the CMD pool (99 Wastes each): Hearthhull for player 0, Bello for player 1,
/// at player 0's first main phase on turn 3 with 5 each of Swamp, Mountain and Forest.
fn hearthhull_game() -> Game {
    let wastes = vec![cid("Wastes"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&wastes, &wastes],
        [
            cid("Hearthhull, the Worldseed"),
            cid("Bello, Bard of the Brambles"),
        ],
        7,
        0,
    );
    g.auto_pass = false;
    for land in ["Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            g.add_card(0, cid(land), Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn untapped_lands(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

#[test]
fn a_spacecraft_commander_is_cast_from_the_command_zone_with_commander_tax() {
    let mut g = hearthhull_game();
    let hh = g.commanders[0].expect("Hearthhull is the commander");
    assert_eq!(g.obj(hh).zone, Zone::Command);
    assert!(g.legal_actions().contains(&Action::Cast(hh)));
    let before = untapped_lands(&g);
    act(&mut g, Action::Cast(hh));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(hh).zone, Zone::Battlefield);
    assert_eq!(
        before - untapped_lands(&g),
        4,
        "{{1}}{{B}}{{R}}{{G}} the first time"
    );
    assert!(!g.types_of(hh).creature, "not a creature until stationed to 8");
    assert_eq!(g.commander_casts[0], 1);
    // Bounced (or destroyed) as a noncreature artifact, it still goes to the command zone.
    g.move_card(hh, Zone::Hand);
    assert_eq!(g.obj(hh).zone, Zone::Command);
    let before = untapped_lands(&g);
    act(&mut g, Action::Cast(hh));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(hh).zone, Zone::Battlefield);
    assert_eq!(before - untapped_lands(&g), 6, "the second cast costs {{2}} more");
    assert_eq!(g.commander_casts[0], 2);
}

#[test]
fn a_stationed_spacecraft_commander_deals_commander_damage() {
    let mut g = hearthhull_game();
    let hh = g.commanders[0].unwrap();
    act(&mut g, Action::Cast(hh));
    resolve_all(&mut g, &[]);
    g.objects[hh.0 as usize].kind_counters = 8; // stationed: a 6/7 artifact creature with flying, vigilance, haste
    assert!(g.types_of(hh).creature);
    g.players[1].life = 100; // only commander damage can end it
    g.commander_damage[1] = 15;
    g.start_turn(5, 0);
    while g.pending != Pending::DeclareAttackers(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(hh));
    act(&mut g, Action::FinishAttacks);
    for _ in 0..20 {
        if g.is_over() {
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.commander_damage[1], 21, "15 + Hearthhull's 6");
    assert!(
        g.players[1].lost,
        "21 commander damage from a Spacecraft loses the game"
    );
}
