//! Lane T, round 9 (bolt-core game/t9.rs): deferred draws, so any draw during a resolution can stop
//! for a replacement the player chooses (dredge, CR 702.52; Out of the Tombs) and resume; and Out of
//! the Tombs itself.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ObjId, Pending, Step, Zone};
use common::{act, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) at player 0's first main phase on turn 3, with
/// 5 of each basic for both players.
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

/// Passes (no attacks or blocks) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => panic!("{:?}: {:?}", g.pending, g.decision),
        };
        act(g, a);
    }
}

/// Player `p`'s library and graveyard are emptied (the cards go to exile).
fn empty_library_and_graveyard(g: &mut Game, p: usize) {
    for c in std::mem::take(&mut g.players[p].library)
        .into_iter()
        .chain(std::mem::take(&mut g.players[p].graveyard))
    {
        g.objects[c.0 as usize].zone = Zone::Exile;
    }
}

fn decision_is(g: &Game, kind: &str) -> bool {
    g.decision
        .as_ref()
        .is_some_and(|d| format!("{d:?}").starts_with(kind))
}

#[test]
fn out_of_the_tombs_is_supported() {
    assert!(set("CMD").unwrap().supported[cid("Out of the Tombs")]);
}

// ---- Deferred draws: dredge from any draw ----

#[test]
fn a_draw_that_never_offered_dredge_now_does_and_the_effects_discard_waits_for_it() {
    // Champion of Wits draws with Effect::DrawSourcePower, which drew directly before: dredge
    // wasn't offered. Now each of its two draws asks, and the "discard two" comes after both.
    let mut g = table();
    put(&mut g, 0, "The Necrobloom");
    let forest = g.add_card(0, cid("Forest"), Zone::Graveyard);
    let champion = hand(&mut g, 0, "Champion of Wits");
    act(&mut g, Action::Cast(champion));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Yes); // "you may draw cards equal to its power"
    assert!(decision_is(&g, "Dredge"), "{:?}", g.decision);
    assert!(g.legal_actions().contains(&Action::Pick(forest)));
    let (library, hand_size) = (g.players[0].library.len(), g.players[0].hand.len());
    act(&mut g, Action::Pick(forest)); // dredge 2 instead of the first draw
    assert_eq!(g.obj(forest).zone, Zone::Hand);
    assert_eq!(g.players[0].library.len(), library - 2, "milled two");
    // The second draw asks too (the milled Plains have dredge now); draw it normally.
    assert!(decision_is(&g, "Dredge"), "{:?}", g.decision);
    act(&mut g, Action::No);
    assert_eq!(
        g.players[0].hand.len(),
        hand_size + 2,
        "the Forest and a drawn card"
    );
    assert_eq!(g.players[0].library.len(), library - 3);
    // Only now the discard.
    assert!(decision_is(&g, "Discard"), "{:?}", g.decision);
    let (a, b) = (g.players[0].hand[0], g.players[0].hand[1]);
    resolve_all(&mut g, &[Action::Discard(a), Action::Discard(b)]);
    assert_eq!(g.players[0].hand.len(), hand_size);
    assert!(g.t9.deferred.is_empty() && g.t9.stashed.is_none());
}

#[test]
fn without_a_replacement_draws_happen_at_once_as_before() {
    let mut g = table();
    g.add_card(0, cid("Forest"), Zone::Graveyard); // no Necrobloom: no dredge
    let champion = hand(&mut g, 0, "Champion of Wits");
    act(&mut g, Action::Cast(champion));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    let hand_size = g.players[0].hand.len();
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].hand.len(), hand_size + 2, "drawn as the effect ran");
    assert!(decision_is(&g, "Discard"));
    assert!(g.t9.deferred.is_empty() && g.t9.stashed.is_none());
}

// ---- Out of the Tombs ----

#[test]
fn out_of_the_tombs_adds_two_eon_counters_each_upkeep_and_mills_that_many() {
    let mut g = table();
    let tombs = put(&mut g, 0, "Out of the Tombs");
    let (library, graveyard) = (g.players[0].library.len(), g.players[0].graveyard.len());
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(tombs).kind_counters, 2);
    assert_eq!(g.players[0].graveyard.len(), graveyard + 2);
    assert_eq!(
        g.players[0].library.len(),
        library - 2 - 1,
        "two milled, one drawn"
    );
    let graveyard = g.players[0].graveyard.len();
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(tombs).kind_counters, 4);
    assert!(g.players[0].graveyard.len() >= graveyard + 4, "four more milled");
    // Not on the opponent's upkeep.
    g.start_turn(8, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(tombs).kind_counters, 4);
}

#[test]
fn out_of_the_tombs_returns_a_chosen_creature_instead_of_the_draw_steps_draw() {
    let mut g = table();
    put(&mut g, 0, "Out of the Tombs");
    empty_library_and_graveyard(&mut g, 0);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let ancients = g.add_card(0, cid("Indomitable Ancients"), Zone::Graveyard);
    let land = g.add_card(0, cid("Forest"), Zone::Graveyard);
    g.start_turn(5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert!(matches!(
        g.decision,
        Some(Decision::ReturnCreatureInsteadOfDraw { draw_step: true, .. })
    ));
    let legal = g.legal_actions();
    assert_eq!(legal.len(), 2, "the two creature cards, no declining: {legal:?}");
    assert!(legal.contains(&Action::Pick(bears)) && legal.contains(&Action::Pick(ancients)));
    assert!(!legal.contains(&Action::Pick(land)));
    act(&mut g, Action::Pick(ancients));
    assert_eq!(g.obj(ancients).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(!g.players[0].lost && !g.players[0].drew_from_empty);
    assert_eq!(g.draws_this_turn[0], 0, "a replaced draw isn't a draw");
}

#[test]
fn out_of_the_tombs_with_no_creature_card_loses_the_game() {
    let mut g = table();
    put(&mut g, 0, "Out of the Tombs");
    empty_library_and_graveyard(&mut g, 0);
    g.add_card(0, cid("Forest"), Zone::Graveyard);
    g.start_turn(5, 0);
    while !g.is_over() && g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    assert!(g.players[0].lost);
    assert!(g.is_over());
}

#[test]
fn out_of_the_tombs_replaces_each_draw_of_a_spell_in_turn() {
    // Night's Whisper draws two: each draw is replaced, each with its own choice.
    let mut g = table();
    put(&mut g, 0, "Out of the Tombs");
    empty_library_and_graveyard(&mut g, 0);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let ancients = g.add_card(0, cid("Indomitable Ancients"), Zone::Graveyard);
    let div = hand(&mut g, 0, "Night's Whisper");
    act(&mut g, Action::Cast(div));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert!(decision_is(&g, "ReturnCreatureInsteadOfDraw"));
    act(&mut g, Action::Pick(bears));
    assert!(decision_is(&g, "ReturnCreatureInsteadOfDraw"));
    assert_eq!(g.legal_actions(), vec![Action::Pick(ancients)]);
    act(&mut g, Action::Pick(ancients));
    resolve_all(&mut g, &[]);
    assert_eq!(
        (g.obj(bears).zone, g.obj(ancients).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert!(!g.players[0].drew_from_empty);
}

#[test]
fn out_of_the_tombs_replaces_a_draw_from_an_effect_that_used_to_draw_directly() {
    // Champion of Wits' DrawSourcePower: two draws from an empty library, both replaced, then the
    // discard.
    let mut g = table();
    put(&mut g, 0, "Out of the Tombs");
    empty_library_and_graveyard(&mut g, 0);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let ancients = g.add_card(0, cid("Indomitable Ancients"), Zone::Graveyard);
    let champion = hand(&mut g, 0, "Champion of Wits");
    hand(&mut g, 0, "Island");
    act(&mut g, Action::Cast(champion));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Yes);
    assert!(decision_is(&g, "ReturnCreatureInsteadOfDraw"), "{:?}", g.decision);
    act(&mut g, Action::Pick(bears));
    assert!(decision_is(&g, "ReturnCreatureInsteadOfDraw"), "{:?}", g.decision);
    act(&mut g, Action::Pick(ancients));
    assert!(decision_is(&g, "Discard"), "then the discard: {:?}", g.decision);
    let (a, b) = (g.players[0].hand[0], g.players[0].hand[1]);
    resolve_all(&mut g, &[Action::Discard(a), Action::Discard(b)]);
    assert_eq!(
        (g.obj(bears).zone, g.obj(ancients).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert!(!g.players[0].drew_from_empty && !g.players[0].lost);
}

#[test]
fn out_of_the_tombs_leaves_draws_alone_while_the_library_has_cards() {
    let mut g = table();
    put(&mut g, 0, "Out of the Tombs");
    g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let div = hand(&mut g, 0, "Night's Whisper");
    let hand_size = g.players[0].hand.len();
    act(&mut g, Action::Cast(div));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), hand_size - 1 + 2);
    assert!(g.t9.deferred.is_empty());
}
