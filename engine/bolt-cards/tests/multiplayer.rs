//! Multiplayer (mp-1b): rules-vs-rules Commander games at 3 and 4 seats on the playgroup decks, with
//! the invariants the fuzz (examples/mp_fuzz.rs) checks at scale: a player who left never acts,
//! the attack target and every "choose an opponent" offer only live opponents, the game ends with
//! one player left (or a draw, or a loop cap), and placements are complete.

use bolt_cards::set;
use bolt_core::{baseline, Action, CommanderOptions, Decision, Game, Pending, PlayerPurpose};

fn decks() -> Vec<(Vec<usize>, Vec<usize>)> {
    let text = std::fs::read_to_string("../../handoff/cmd/playable_decks.txt").expect("deck file");
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (cmd, cards) = l.split('#').next().unwrap().split_once('|').unwrap();
            (
                cmd.split(',').map(|x| x.trim().parse().unwrap()).collect(),
                cards.split_whitespace().map(|x| x.parse().unwrap()).collect(),
            )
        })
        .collect()
}

fn play(n: usize, k: usize) -> (u32, usize) {
    let all = decks();
    let pick: Vec<usize> = (0..n).map(|i| (k * 7 + i * 13) % all.len()).collect();
    let ds: Vec<&[usize]> = pick.iter().map(|&i| all[i].1.as_slice()).collect();
    let cm: Vec<&[usize]> = pick.iter().map(|&i| all[i].0.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let cs = set("CMD").unwrap();
    let mut g = Game::new_commander_seats(cs.defs.clone(), &ds, &cm, options, 7100 + k as u64, k % n);
    g.commander_choice = true;
    let mut asked = 0;
    for _ in 0..(1500 * n) {
        if g.is_over() || g.turn > 40 * n as u32 {
            break;
        }
        let who = g.pending.player().expect("someone to act");
        assert!(
            !g.has_left(who),
            "seat {who} left but has to act: {:?}",
            g.pending
        );
        let legal = g.legal_actions();
        if let (Pending::Decide(p), Some(Decision::ChooseOpponent { purpose })) = (&g.pending, &g.decision) {
            asked += 1;
            assert!(legal.len() > 1, "a choice of one opponent is never asked");
            for a in &legal {
                let Action::ChoosePlayer(q) = *a else {
                    panic!("{a:?} answering ChooseOpponent")
                };
                assert!(q != *p && !g.has_left(q), "{purpose:?}: offered {q}");
            }
            if *purpose == PlayerPurpose::AttackTarget {
                assert_eq!(*p, g.active);
            }
        }
        let a = baseline::choose(&g, &legal);
        g.apply(a).unwrap();
    }
    if g.is_over() {
        assert!(
            g.live_players() <= 1 || g.result == Some(bolt_core::Outcome::Draw) || g.end_reason.is_some()
        );
        assert!(!g.placements().contains(&0), "placements {:?}", g.placements());
    }
    (g.turn, asked)
}

#[test]
fn four_seat_games_keep_the_multiplayer_invariants() {
    let asked: usize = (0..6).map(|k| play(4, k).1).sum();
    assert!(asked > 0, "the attack target is chosen in 4-seat games");
}

#[test]
fn three_seat_games_keep_the_multiplayer_invariants() {
    for k in 0..6 {
        play(3, k);
    }
}
