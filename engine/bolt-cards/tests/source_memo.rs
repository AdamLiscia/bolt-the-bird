//! The untapped-sources memo inside `legal_actions` changes nothing: at every position of seeded
//! Commander games from the playable decks (handoff/cmd/playable_decks.txt), and on giant boards (every
//! permanent card of both decks on the battlefield, ~150 permanents), `legal_actions()` is exactly
//! `legal_actions_without_memo()`: the same moves in the same order. `BOLT_MEMO_GAMES` sets how many
//! games (default 24).

use std::panic::{catch_unwind, AssertUnwindSafe};

use bolt_cards::set;
use bolt_core::rng::Rng;
use bolt_core::{baseline, Action, Game, Pending, Step, Zone};

/// The playable decks: (commanders, the other cards).
fn decks() -> Vec<(Vec<usize>, Vec<usize>)> {
    include_str!("../../../handoff/cmd/playable_decks.txt")
        .lines()
        .filter(|l| l.contains(" | "))
        .map(|l| {
            let body = l.split_once('#').map_or(l, |(b, _)| b);
            let (cmd, cards) = body.split_once(" | ").expect("commanders | cards");
            let ids = |s: &str| {
                s.split_whitespace()
                    .map(|x| x.parse().expect("a card number"))
                    .collect()
            };
            (ids(cmd), ids(cards))
        })
        .collect()
}

fn game(decks: &[(Vec<usize>, Vec<usize>)], seed: u64) -> Game {
    let (a, b) = (
        (seed as usize) % decks.len(),
        (seed as usize * 7 + 3) % decks.len(),
    );
    Game::new_commander_with(
        set("CMD").unwrap().defs.clone(),
        [&decks[a].1, &decks[b].1],
        [&decks[a].0, &decks[b].0],
        bolt_core::CommanderOptions::default(),
        seed,
        (seed % 2) as usize,
    )
}

/// Plays `g` for up to `moves` moves (baseline, some random), checking the memo at every position.
/// Returns the positions checked; stops at an engine panic (not this test's business).
fn check_along(mut g: Game, seed: u64, moves: usize, what: &str) -> usize {
    let mut rng = Rng::new(seed);
    let mut checked = 0;
    for n in 0..moves {
        if g.result.is_some() {
            break;
        }
        let Ok(legal) = catch_unwind(AssertUnwindSafe(|| g.legal_actions())) else {
            break;
        };
        let reference = g.legal_actions_without_memo();
        assert_eq!(
            legal, reference,
            "{what}, seed {seed}, move {n}: the memo changed legal_actions"
        );
        checked += 1;
        if legal.is_empty() {
            break;
        }
        let a: Action = if rng.below(4) == 0 {
            legal[rng.below(legal.len())]
        } else {
            baseline::choose(&g, &legal)
        };
        let moved = catch_unwind(AssertUnwindSafe(|| {
            let mut h = g.clone();
            h.apply(a).expect("legal");
            h
        }));
        match moved {
            Ok(h) => g = h,
            Err(_) => break,
        }
    }
    checked
}

#[test]
fn the_memo_never_changes_legal_actions_in_play() {
    let games: u64 = std::env::var("BOLT_MEMO_GAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(24);
    let decks = decks();
    let mut checked = 0;
    for seed in 0..games {
        let mut g = game(&decks, seed);
        g.manual_mana = [seed % 3 == 1; bolt_core::game::MAX_SEATS];
        checked += check_along(g, seed, 300, "a game");
    }
    assert!(checked > games as usize * 50, "only {checked} positions checked");
}

#[test]
fn the_memo_never_changes_legal_actions_on_a_giant_board() {
    let decks = decks();
    let defs = set("CMD").unwrap().defs.clone();
    let mut checked = 0;
    let mut biggest = 0;
    for seed in 0..4u64 {
        let mut g = game(&decks, 100 + seed);
        g.auto_pass = false;
        let (a, b) = (
            ((100 + seed) as usize) % decks.len(),
            ((100 + seed) as usize * 7 + 3) % decks.len(),
        );
        for (p, deck) in [(0, &decks[a].1), (1, &decks[b].1)] {
            for &c in deck {
                let t = &defs[c].types;
                if t.land || t.creature || t.artifact || t.enchantment {
                    g.add_card(p, c, Zone::Battlefield);
                }
            }
        }
        g.start_turn(3, (seed % 2) as usize);
        for _ in 0..20 {
            if g.step == Step::Main1 || g.result.is_some() {
                break;
            }
            let legal = g.legal_actions();
            let Some(&pass) = legal.iter().find(|a| matches!(a, Action::PassPriority)) else {
                break;
            };
            if !matches!(g.pending, Pending::Priority(_)) || g.apply(pass).is_err() {
                break;
            }
        }
        biggest = biggest.max(g.battlefield.len());
        checked += check_along(g, seed, 60, "a giant board");
    }
    assert!(biggest >= 120, "the biggest board had only {biggest} permanents");
    assert!(checked >= 40, "only {checked} positions checked");
}
