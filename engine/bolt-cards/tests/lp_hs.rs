//! Lane HS: counter replacement effects on the +1/+1 counters a permanent enters with (CR 614.1c,
//! 122.6), in the order game/lp_hs.rs documents: every "plus one", then every doubler, then
//! Vorinclex (halving last).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// Casts `name` from player 0's hand, then passes until the stack is empty.
fn cast(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    resolve_all(g, &[]);
    c
}

/// Casts `name` from player 0's hand with X = `x`, then passes until the stack is empty.
fn cast_x(g: &mut Game, name: &str, x: u8) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastX(c, x));
    resolve_all(g, &[]);
    c
}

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

fn hydra_with(replacements: &[(usize, &str)], x: u8) -> i32 {
    let mut g = table();
    for &(p, name) in replacements {
        ready(&mut g, p, name);
    }
    let hydra = cast_x(&mut g, "Primordial Hydra", x);
    assert_eq!(g.obj(hydra).zone, Zone::Battlefield);
    g.obj(hydra).counters
}

fn ghave_with(replacements: &[(usize, &str)]) -> i32 {
    let mut g = table();
    for &(p, name) in replacements {
        ready(&mut g, p, name);
    }
    let ghave = cast(&mut g, "Ghave, Guru of Spores");
    g.obj(ghave).counters
}

// ---- No replacement: unchanged ----

#[test]
fn without_a_replacement_the_counts_are_unchanged() {
    assert_eq!(hydra_with(&[], 3), 3);
    assert_eq!(ghave_with(&[]), 5);
    let mut g = table();
    ready(&mut g, 0, "Master Biomancer");
    let bears = cast(&mut g, "Grizzly Bears");
    assert_eq!(g.obj(bears).counters, 2, "Master Biomancer's power");
    let mut g = table();
    let ballista = cast_x(&mut g, "Walking Ballista", 2);
    assert_eq!(g.obj(ballista).counters, 2);
}

// ---- X Hydras ----

#[test]
fn hardened_scales_adds_one_to_a_hydra_entering_with_x() {
    assert_eq!(hydra_with(&[(0, "Hardened Scales")], 3), 4);
}

#[test]
fn hardened_scales_adds_one_to_genesis_hydra() {
    let mut g = table();
    ready(&mut g, 0, "Hardened Scales");
    let genesis = hand(&mut g, 0, "Genesis Hydra");
    act(&mut g, Action::CastX(genesis, 3));
    // Its cast trigger: decline whatever it reveals.
    while g.obj(genesis).zone != Zone::Battlefield {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => *g.legal_actions().last().unwrap(),
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(genesis).counters, 4);
}

#[test]
fn doubling_season_doubles_a_hydra_entering_with_x() {
    assert_eq!(hydra_with(&[(0, "Doubling Season")], 3), 6);
}

#[test]
fn hardened_scales_then_doubling_season_on_a_hydra() {
    // Plus one first, then the doubler: (3 + 1) x 2, never 3 x 2 + 1.
    assert_eq!(
        hydra_with(&[(0, "Doubling Season"), (0, "Hardened Scales")], 3),
        8
    );
}

#[test]
fn an_opponents_primal_vigor_doubles_your_hydra() {
    assert_eq!(hydra_with(&[(1, "Primal Vigor")], 3), 6);
}

#[test]
fn walking_ballista_gets_the_replacements() {
    let mut g = table();
    ready(&mut g, 0, "Hardened Scales");
    ready(&mut g, 0, "Corpsejack Menace");
    let ballista = cast_x(&mut g, "Walking Ballista", 2);
    assert_eq!(g.obj(ballista).counters, 6, "(2 + 1) x 2");
}

// ---- Ghave's five ----

#[test]
fn ghave_enters_with_six_under_hardened_scales() {
    assert_eq!(ghave_with(&[(0, "Hardened Scales")]), 6);
}

#[test]
fn ghave_under_hardened_scales_and_doubling_season() {
    assert_eq!(ghave_with(&[(0, "Hardened Scales"), (0, "Doubling Season")]), 12);
}

#[test]
fn an_opponents_hardened_scales_does_nothing_for_ghave() {
    assert_eq!(ghave_with(&[(1, "Hardened Scales")]), 5);
}

#[test]
fn corpsejack_menace_and_primal_vigor_stack() {
    assert_eq!(ghave_with(&[(0, "Corpsejack Menace"), (1, "Primal Vigor")]), 20);
    assert_eq!(
        ghave_with(&[
            (0, "Hardened Scales"),
            (0, "Corpsejack Menace"),
            (0, "Primal Vigor")
        ]),
        24,
        "(5 + 1) x 2 x 2"
    );
}

#[test]
fn ozolith_the_shattered_spire_adds_one_too() {
    assert_eq!(ghave_with(&[(0, "Ozolith, the Shattered Spire")]), 6);
}

#[test]
fn the_ozolith_does_not_change_the_count() {
    assert_eq!(ghave_with(&[(0, "The Ozolith")]), 5);
}

// ---- Vorinclex, in the same order ----

#[test]
fn your_vorinclex_doubles_after_hardened_scales() {
    assert_eq!(
        hydra_with(&[(0, "Vorinclex, Monstrous Raider"), (0, "Hardened Scales")], 3),
        8
    );
    assert_eq!(ghave_with(&[(0, "Vorinclex, Monstrous Raider")]), 10);
}

#[test]
fn an_opponents_vorinclex_halves_last() {
    // (5 + 1) halved, not 5 halved plus one.
    assert_eq!(
        ghave_with(&[(1, "Vorinclex, Monstrous Raider"), (0, "Hardened Scales")]),
        3
    );
    // 5 x 2, then halved.
    assert_eq!(
        ghave_with(&[(1, "Vorinclex, Monstrous Raider"), (0, "Doubling Season")]),
        5
    );
}

// ---- Master Biomancer and Custodi Soulbinders ----

#[test]
fn master_biomancer_bonus_and_hardened_scales() {
    let mut g = table();
    ready(&mut g, 0, "Master Biomancer"); // power 2
    ready(&mut g, 0, "Hardened Scales");
    let bears = cast(&mut g, "Grizzly Bears");
    assert_eq!(g.obj(bears).counters, 3, "2 + 1");
}

#[test]
fn master_biomancer_on_a_hydra_is_one_event_for_hardened_scales() {
    // X and Master Biomancer's two are put on it as it enters, once: one "plus one".
    assert_eq!(
        hydra_with(&[(0, "Master Biomancer"), (0, "Hardened Scales")], 3),
        6
    );
    assert_eq!(
        hydra_with(
            &[
                (0, "Master Biomancer"),
                (0, "Hardened Scales"),
                (0, "Doubling Season")
            ],
            3
        ),
        12,
        "(3 + 2 + 1) x 2"
    );
}

#[test]
fn custodi_soulbinders_under_hardened_scales() {
    let mut g = table();
    ready(&mut g, 0, "Hardened Scales");
    ready(&mut g, 0, "Grizzly Bears");
    ready(&mut g, 1, "Grizzly Bears");
    let custodi = cast(&mut g, "Custodi Soulbinders");
    assert_eq!(g.obj(custodi).counters, 3, "two other creatures, plus one");
}
