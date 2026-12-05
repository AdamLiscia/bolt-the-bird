//! Mac lane K, Kynaios and Tiro: Bribery (searching an opponent's library) and Selvala's Stampede
//! (council's dilemma, wild or free), the engine pieces in game/lp_k.rs. One behaviour test per
//! path: the chosen creature, finding nothing, and each vote outcome.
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

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn every_lane_lp_k_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_K_SCRIPTED {
        supported(name);
    }
}

// ---- Bribery ----

#[test]
fn bribery_puts_the_chosen_creature_from_the_opponents_library_under_your_control() {
    let mut g = table();
    let bears = library(&mut g, 1, "Grizzly Bears");
    let dragon = library(&mut g, 1, "Shivan Dragon");
    let size = g.players[1].library.len();
    let bribery = hand(&mut g, 0, "Bribery");
    act(&mut g, Action::Cast(bribery));
    act(&mut g, Action::Target(Target::Player(1)));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0), "the caster searches");
    assert_eq!(
        decision(&g),
        Decision::SearchOpponentLibraryCreature { opponent: 1 }
    );
    let mut offered = picks(&g);
    offered.sort();
    let mut want = vec![bears, dragon];
    want.sort();
    assert_eq!(offered, want, "only the creature cards");
    assert!(g.legal_actions().contains(&Action::No), "may find nothing");
    resolve_all(&mut g, &[Action::Pick(dragon)]);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(g.obj(dragon).controller, 0, "under your control");
    assert_eq!(g.obj(dragon).owner, 1, "the opponent still owns it");
    assert_eq!(g.obj(bears).zone, Zone::Library);
    assert_eq!(g.players[1].library.len(), size - 1);
    assert_eq!(g.obj(bribery).zone, Zone::Graveyard);
}

#[test]
fn bribery_finds_nothing_when_the_opponent_has_no_creature_card() {
    let mut g = table();
    let size = g.players[1].library.len();
    let before = g.permanents(0).count();
    let bribery = hand(&mut g, 0, "Bribery");
    play(&mut g, bribery, false, &[Target::Player(1)], &[]);
    assert_eq!(g.players[1].library.len(), size);
    assert_eq!(g.permanents(0).count(), before);
    assert_eq!(g.obj(bribery).zone, Zone::Graveyard);
}

#[test]
fn bribery_may_find_nothing_even_with_a_creature_there() {
    let mut g = table();
    let bears = library(&mut g, 1, "Grizzly Bears");
    let bribery = hand(&mut g, 0, "Bribery");
    play(&mut g, bribery, false, &[Target::Player(1)], &[Action::No]);
    assert_eq!(g.obj(bears).zone, Zone::Library);
    assert_eq!(g.obj(bears).owner, 1);
}

#[test]
fn bribery_can_only_target_an_opponent() {
    let mut g = table();
    let bribery = hand(&mut g, 0, "Bribery");
    act(&mut g, Action::Cast(bribery));
    let targets: Vec<Action> = g.legal_actions();
    assert!(targets.contains(&Action::Target(Target::Player(1))));
    assert!(!targets.contains(&Action::Target(Target::Player(0))));
}

// ---- Selvala's Stampede ----

/// Casts Selvala's Stampede for player 0 and answers both votes (`true` for wild), the caster
/// first, then `rest` for anything after.
fn stampede(g: &mut Game, mine: bool, theirs: bool, rest: &[Action]) -> ObjId {
    let s = hand(g, 0, "Selvala's Stampede");
    act(g, Action::Cast(s));
    advance(g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0), "starting with you");
    assert!(matches!(decision(g), Decision::WildOrFreeVote { voter: 0, .. }));
    act(g, if mine { Action::Yes } else { Action::No });
    assert_eq!(g.pending, Pending::Decide(1), "then the opponent votes");
    assert!(matches!(decision(g), Decision::WildOrFreeVote { voter: 1, .. }));
    let v = if theirs { Action::Yes } else { Action::No };
    let mut answers = vec![v];
    answers.extend_from_slice(rest);
    resolve_all(g, &answers);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    s
}

#[test]
fn selvalas_stampede_two_wild_votes_put_the_next_two_creature_cards_onto_the_battlefield() {
    let mut g = table();
    let deep = library(&mut g, 0, "Llanowar Elves"); // third creature from the top: stays
    let bears = library(&mut g, 0, "Grizzly Bears");
    let opt = library(&mut g, 0, "Opt");
    let dragon = library(&mut g, 0, "Shivan Dragon");
    let ring = library(&mut g, 0, "Sol Ring"); // top
    let size = g.players[0].library.len();
    let sol = hand(&mut g, 0, "Sol Ring");
    stampede(&mut g, true, true, &[]);
    for c in [dragon, bears] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        assert_eq!(g.obj(c).controller, 0);
    }
    for c in [deep, opt, ring] {
        assert_eq!(g.obj(c).zone, Zone::Library, "the rest are shuffled in");
    }
    assert_eq!(g.players[0].library.len(), size - 2);
    assert_eq!(g.obj(sol).zone, Zone::Hand, "no free vote, nothing from hand");
}

#[test]
fn selvalas_stampede_one_wild_and_one_free_vote() {
    let mut g = table();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let opt = library(&mut g, 0, "Opt");
    let ring = hand(&mut g, 0, "Sol Ring");
    let ghoul = hand(&mut g, 0, "Hungry Ghoul");
    let counter = hand(&mut g, 0, "Counterspell");
    // The caster votes wild, the opponent free: then the caster may put one permanent card from
    // hand onto the battlefield.
    let s = hand(&mut g, 0, "Selvala's Stampede");
    act(&mut g, Action::Cast(s));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Yes);
    act(&mut g, Action::No);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(opt).zone, Zone::Library);
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(decision(&g), Decision::PermanentsFromHandUpTo { left: 1 });
    let offered = picks(&g);
    assert!(offered.contains(&ring) && offered.contains(&ghoul));
    assert!(!offered.contains(&counter), "permanent cards only");
    resolve_all(&mut g, &[Action::Pick(ghoul)]);
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).zone, Zone::Hand, "one free vote, one card");
}

#[test]
fn selvalas_stampede_two_free_votes_put_up_to_two_permanents_and_reveal_nothing() {
    let mut g = table();
    let top = library(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    let ghoul = hand(&mut g, 0, "Hungry Ghoul");
    stampede(&mut g, false, false, &[Action::Pick(ring), Action::Pick(ghoul)]);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
    assert_eq!(g.obj(top).zone, Zone::Library, "no wild vote: nothing revealed");
    assert_eq!(
        g.players[0].library.last(),
        Some(&top),
        "and the library isn't shuffled"
    );
}

#[test]
fn selvalas_stampede_wild_with_no_creature_card_left_finds_nothing() {
    let mut g = table();
    let before = g.creatures(0).count();
    let size = g.players[0].library.len();
    stampede(&mut g, true, true, &[]);
    assert_eq!(g.creatures(0).count(), before);
    assert_eq!(g.players[0].library.len(), size);
}
