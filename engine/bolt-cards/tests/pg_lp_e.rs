//! Mac lane E: Light-Paws (NL 160)'s rules cards. Damage redirection (Pariah, Saving Grace), combat
//! damage by toughness (Solid Footing), protection that doesn't remove its own Aura (Cho-Manno's
//! Blessing, Flickering Ward, Ward of Lights, Benevolent Blessing). One behavior test per card,
//! plus regressions: ordinary damage, ordinary combat damage by power, and an ordinary Aura still
//! removed by protection.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

const WHITE: Action = Action::Mode(0);
const BLUE: Action = Action::Mode(1);
const RED: Action = Action::Mode(3);
const GREEN: Action = Action::Mode(4);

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

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// Casts `card` from `p`'s hand with these targets and answers, then passes until the stack is empty.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target], answers: &[Action]) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
    c
}

/// Activates ability `n` of `id` with these targets, then passes until the stack is empty.
fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target], answers: &[Action]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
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

/// Player 0 attacks with `attackers`, nobody blocks, and the game goes on to the second main phase.
fn attack_unblocked(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

fn life(g: &Game, p: usize) -> i32 {
    g.players[p].life
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn attached(g: &Game, aura: ObjId, to: ObjId) -> bool {
    g.obj(aura).zone == Zone::Battlefield && g.obj(aura).attached_to.map(|a| a.0) == Some(to)
}

// ---------------------------------------------------------------- Pariah

#[test]
fn pariah_redirects_damage_to_you_to_enchanted_creature() {
    let mut g = table();
    let angel = put(&mut g, 1, "Serra Angel");
    let pariah = put(&mut g, 1, "Pariah");
    g.objects[pariah.0 as usize].attached_to = Some((angel, g.obj(angel).zcc));
    let before = (life(&g, 0), life(&g, 1));
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(1)], &[]);
    assert_eq!(life(&g, 1), before.1, "Pariah's controller is dealt nothing");
    assert_eq!(
        g.obj(angel).damage,
        3,
        "the enchanted creature is dealt it instead"
    );
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(0)], &[]);
    assert_eq!(life(&g, 0), before.0 - 3, "only Pariah's controller is covered");
    // The creature gone: nothing is redirected.
    cast(&mut g, 0, "Swords to Plowshares", &[obj(angel)], &[]);
    assert_eq!(zone(&g, pariah), Zone::Graveyard);
    let now = life(&g, 1);
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(1)], &[]);
    assert_eq!(life(&g, 1), now - 3);
}

#[test]
fn pariah_redirected_combat_damage_keeps_its_source_and_is_not_combat_damage_to_a_player() {
    let mut g = table();
    let hawk = ready(&mut g, 0, "Vampire Nighthawk"); // flying, deathtouch, lifelink
    g.commanders[0] = Some(hawk); // as if it were player 0's commander
    let angel = put(&mut g, 1, "Serra Angel");
    let pariah = put(&mut g, 1, "Pariah");
    g.objects[pariah.0 as usize].attached_to = Some((angel, g.obj(angel).zcc));
    let before = (life(&g, 0), life(&g, 1));
    attack_unblocked(&mut g, &[hawk]);
    assert_eq!(life(&g, 1), before.1, "redirected to the Angel");
    assert_eq!(zone(&g, angel), Zone::Graveyard, "deathtouch follows the source");
    assert_eq!(life(&g, 0), before.0 + 2, "lifelink follows the source");
    assert_eq!(
        g.commander_damage[1], 0,
        "commander damage counts only when dealt to a player"
    );
    assert!(g.commander_damage_from.iter().all(|e| e.2 == 0));
}

#[test]
fn pariah_redirected_damage_is_prevented_by_the_new_recipients_protection() {
    let mut g = table();
    let angel = put(&mut g, 1, "Serra Angel");
    let pariah = put(&mut g, 1, "Pariah");
    g.objects[pariah.0 as usize].attached_to = Some((angel, g.obj(angel).zcc));
    g.protection_grants.push((
        angel,
        g.obj(angel).zcc,
        [false, false, false, true, false],
        g.turn,
    ));
    let before = life(&g, 1);
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(1)], &[]);
    assert_eq!(life(&g, 1), before);
    assert_eq!(g.obj(angel).damage, 0, "protection from red prevents it");
}

// ---------------------------------------------------------------- Saving Grace

#[test]
fn saving_grace_redirects_damage_to_you_and_your_permanents_this_turn() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let grace = cast(&mut g, 0, "Saving Grace", &[obj(angel)], &[]);
    assert!(attached(&g, grace, angel));
    assert_eq!(g.toughness(angel), 7, "+0/+3");
    let me = life(&g, 0);
    cast(&mut g, 0, "Lightning Bolt", &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).damage, 0, "a permanent you control: redirected");
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(0)], &[]);
    assert_eq!(life(&g, 0), me, "you: redirected");
    assert_eq!(g.obj(angel).damage, 6);
    // The opponent and their permanents aren't covered.
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let them = life(&g, 1);
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(1)], &[]);
    cast(&mut g, 0, "Lightning Bolt", &[obj(theirs)], &[]);
    assert_eq!(life(&g, 1), them - 3);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    // Only this turn.
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let me = life(&g, 0);
    cast(&mut g, 1, "Lightning Bolt", &[Target::Player(0)], &[]);
    assert_eq!(life(&g, 0), me - 3, "the effect ended with the turn");
}

#[test]
fn saving_grace_redirects_nothing_once_its_creature_is_gone() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    cast(&mut g, 0, "Saving Grace", &[obj(angel)], &[]);
    cast(&mut g, 0, "Swords to Plowshares", &[obj(angel)], &[]);
    let me = life(&g, 0);
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(0)], &[]);
    assert_eq!(life(&g, 0), me - 3);
}

// ---------------------------------------------------------------- Solid Footing

#[test]
fn solid_footing_vigilant_creature_assigns_combat_damage_equal_to_toughness() {
    let mut g = table();
    let baird = ready(&mut g, 0, "Baird, Steward of Argive"); // 2/4 vigilance
    let footing = cast(&mut g, 0, "Solid Footing", &[obj(baird)], &[]);
    assert!(attached(&g, footing, baird));
    assert_eq!((g.power(baird), g.toughness(baird)), (3, 5));
    let them = life(&g, 1);
    attack_unblocked(&mut g, &[baird]);
    assert_eq!(life(&g, 1), them - 5, "its toughness, not its power");
}

#[test]
fn solid_footing_on_a_creature_without_vigilance_assigns_by_power() {
    let mut g = table();
    let dancer = ready(&mut g, 0, "Vampire Nighthawk"); // 2/3, no vigilance
    cast(&mut g, 0, "Solid Footing", &[obj(dancer)], &[]);
    assert_eq!((g.power(dancer), g.toughness(dancer)), (3, 4));
    let them = life(&g, 1);
    attack_unblocked(&mut g, &[dancer]);
    assert_eq!(life(&g, 1), them - 3);
}

// ---------------------------------------------------------------- the protection Auras

#[test]
fn cho_mannos_blessing_gives_protection_and_doesnt_remove_itself() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let footing = cast(&mut g, 0, "Solid Footing", &[obj(angel)], &[]);
    let blessing = cast(&mut g, 0, "Cho-Manno's Blessing", &[obj(angel)], &[WHITE]);
    assert_eq!(g.obj(blessing).chosen_color, Some(0));
    assert_eq!(g.protection(angel), [true, false, false, false, false]);
    assert!(attached(&g, blessing, angel), "the Blessing stays");
    assert_eq!(
        zone(&g, footing),
        Zone::Graveyard,
        "another white Aura is removed"
    );
    // Protection from white: a white spell can't target it.
    put(&mut g, 1, "Grizzly Bears");
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    act(&mut g, Action::Cast(swords));
    assert!(!g.legal_actions().contains(&Action::Target(obj(angel))));
}

#[test]
fn cho_mannos_blessing_is_still_removed_by_other_protection_from_its_color() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let blessing = cast(&mut g, 0, "Cho-Manno's Blessing", &[obj(angel)], &[BLUE]);
    assert!(attached(&g, blessing, angel));
    let mother = ready(&mut g, 0, "Mother of Runes");
    activate(&mut g, mother, 0, &[obj(angel)], &[WHITE]);
    assert_eq!(
        zone(&g, blessing),
        Zone::Graveyard,
        "Mother's protection from white removes it"
    );
}

#[test]
fn cho_mannos_blessing_protection_from_red_stops_red_targeting() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    cast(&mut g, 0, "Cho-Manno's Blessing", &[obj(angel)], &[RED]);
    assert!(g.protection(angel)[3]);
    put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(angel))),
        "can't be targeted by red"
    );
}

#[test]
fn flickering_ward_protects_and_returns_to_hand_for_w() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let ward = cast(&mut g, 0, "Flickering Ward", &[obj(angel)], &[WHITE]);
    assert!(
        attached(&g, ward, angel),
        "protection from white doesn't remove it"
    );
    assert!(g.protection(angel)[0]);
    activate(&mut g, ward, 0, &[], &[]);
    assert_eq!(zone(&g, ward), Zone::Hand);
    assert!(!g.protection(angel)[0], "the protection left with it");
}

#[test]
fn ward_of_lights_stays_when_cast_at_sorcery_speed() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let ward = cast(&mut g, 0, "Ward of Lights", &[obj(angel)], &[WHITE]);
    assert!(attached(&g, ward, angel));
    assert!(g.protection(angel)[0]);
    assert!(!g.obj(ward).sacrifice_at_end);
}

#[test]
fn ward_of_lights_cast_at_instant_speed_is_sacrificed_at_end_of_turn() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    let ward = cast(&mut g, 0, "Ward of Lights", &[obj(angel)], &[GREEN]);
    assert!(attached(&g, ward, angel));
    assert!(g.protection(angel)[4]);
    assert!(
        g.obj(ward).sacrifice_at_end,
        "cast when a sorcery couldn't have been"
    );
    advance(&mut g, |g| g.turn == 5);
    assert_eq!(zone(&g, ward), Zone::Graveyard);
}

#[test]
fn benevolent_blessing_spares_your_auras_already_attached_but_not_an_opponents() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let footing = cast(&mut g, 0, "Solid Footing", &[obj(angel)], &[]);
    let pariah = put(&mut g, 1, "Pariah"); // an opponent's white Aura on it
    g.objects[pariah.0 as usize].attached_to = Some((angel, g.obj(angel).zcc));
    let blessing = cast(&mut g, 0, "Benevolent Blessing", &[obj(angel)], &[WHITE]);
    assert!(g.protection(angel)[0]);
    assert!(attached(&g, blessing, angel), "itself");
    assert!(attached(&g, footing, angel), "your Aura already attached");
    assert_eq!(zone(&g, pariah), Zone::Graveyard, "an opponent's Aura is removed");
}

// ---------------------------------------------------------------- regressions

#[test]
fn ordinary_damage_to_players_and_creatures_is_unchanged() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let them = life(&g, 1);
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(1)], &[]);
    assert_eq!(life(&g, 1), them - 3);
    cast(&mut g, 0, "Lightning Bolt", &[obj(angel)], &[]);
    assert_eq!(g.obj(angel).damage, 3);
    cast(&mut g, 0, "Lightning Bolt", &[obj(bears)], &[]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn ordinary_combat_damage_is_power_and_counts_as_commander_damage() {
    let mut g = table();
    let baird = ready(&mut g, 0, "Baird, Steward of Argive"); // 2/4 vigilance, no Solid Footing
    g.commanders[0] = Some(baird);
    let them = life(&g, 1);
    attack_unblocked(&mut g, &[baird]);
    assert_eq!(life(&g, 1), them - 2);
    assert_eq!(g.commander_damage[1], 2);
}

#[test]
fn an_ordinary_aura_is_removed_by_protection_from_its_color_and_kept_otherwise() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let footing = cast(&mut g, 0, "Solid Footing", &[obj(angel)], &[]); // white
    let mother = ready(&mut g, 0, "Mother of Runes");
    activate(&mut g, mother, 0, &[obj(angel)], &[GREEN]);
    assert!(
        attached(&g, footing, angel),
        "protection from green: a white Aura stays"
    );
    g.objects[mother.0 as usize].tapped = false;
    activate(&mut g, mother, 0, &[obj(angel)], &[WHITE]);
    assert_eq!(
        zone(&g, footing),
        Zone::Graveyard,
        "protection from white removes it"
    );
}
