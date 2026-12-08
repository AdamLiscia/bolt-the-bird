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
    play_with(n, k, false)
}

fn play_with(n: usize, k: usize, multi_combat: bool) -> (u32, usize) {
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
    g.multi_combat = multi_combat;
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
        if multi_combat {
            check_multi_combat(&g, &legal, &mut asked);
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

/// multi_combat (phase 1c): each attacker is offered only live opponents and never the combat-lite
/// choice; each defending player blocks only the creatures attacking them (CR 509.1a).
fn check_multi_combat(g: &Game, legal: &[Action], attacks: &mut usize) {
    match g.pending {
        Pending::DeclareAttackers(p) => {
            for a in legal {
                match *a {
                    Action::AttackPlayer(_, q) => {
                        *attacks += 1;
                        assert!(q != p && !g.has_left(q), "attack offered at {q}");
                    }
                    Action::Attack(_) => panic!("Attack offered in multi_combat"),
                    _ => {}
                }
            }
        }
        Pending::DeclareBlockers(p) => {
            assert!(p != g.active && !g.has_left(p));
            for a in legal {
                if let Action::Block { attacker, .. } = *a {
                    assert_eq!(
                        g.defending_player(attacker),
                        p,
                        "blocks an attacker on someone else"
                    );
                }
            }
        }
        Pending::Decide(_) => {
            if let Some(Decision::ChooseOpponent { purpose }) = &g.decision {
                assert!(
                    *purpose != PlayerPurpose::AttackTarget,
                    "combat-lite choice in multi_combat"
                );
            }
        }
        _ => {}
    }
}

#[test]
fn four_seat_games_with_per_attacker_combat() {
    let attacks: usize = (0..6).map(|k| play_with(4, k, true).1).sum();
    assert!(attacks > 0, "attacks are offered per player");
}

#[test]
fn three_seat_games_with_per_attacker_combat() {
    for k in 0..4 {
        play_with(3, k, true);
    }
}

/// A 4-seat multi_combat game at the active player's first main phase on a later turn, with
/// `name` on their battlefield (no summoning sickness) and every other creature tapped.
fn at_main(name: &str) -> (Game, bolt_core::ObjId) {
    let all = decks();
    let ds: Vec<&[usize]> = (0..4).map(|i| all[i].1.as_slice()).collect();
    let cm: Vec<&[usize]> = (0..4).map(|i| all[i].0.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let cs = set("CMD").unwrap();
    let mut g = Game::new_commander_seats(cs.defs.clone(), &ds, &cm, options, 31, 0);
    g.commander_choice = true;
    g.multi_combat = true;
    while !(g.turn >= 5 && g.step == bolt_core::Step::Main1 && g.pending == Pending::Priority(g.active)) {
        let legal = g.legal_actions();
        let a = baseline::choose(&g, &legal);
        g.apply(a).unwrap();
        assert!(!g.is_over());
    }
    let p = g.active;
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true; // keep combat to the creature under test
        }
    }
    let c = g.add_card(p, cs.index_of(name).expect(name), bolt_core::Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0;
    (g, c)
}

/// Passes priority until the active player declares attackers.
fn to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            baseline::choose(g, &g.legal_actions())
        };
        g.apply(a).unwrap();
    }
}

#[test]
fn myriad_copies_attack_each_other_opponent() {
    // CR 702.116a: Scurry of Squirrels (myriad twice) attacking one opponent: each trigger asks,
    // for each other opponent in turn order, whether to create a copy attacking them.
    let (mut g, c) = at_main("Scurry of Squirrels");
    let p = g.active;
    to_attacks(&mut g);
    let opps: Vec<usize> = g.opponents(p).collect();
    for &q in &opps {
        assert!(
            g.legal_actions().contains(&Action::AttackPlayer(c, q)),
            "attack {q}"
        );
    }
    g.apply(Action::AttackPlayer(c, opps[0])).unwrap();
    g.apply(Action::FinishAttacks).unwrap();
    let mut asked_myriad = 0;
    while g.step == bolt_core::Step::DeclareAttackers
        && (!g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)))
    {
        let legal = g.legal_actions();
        let a = match (&g.pending, &g.decision) {
            (Pending::Priority(_), _) => Action::PassPriority,
            // The controller chooses per opponent: copies at the second opponent, none at the third.
            (_, Some(Decision::MyriadCopy { to, .. })) => {
                asked_myriad += 1;
                if *to == opps[1] {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            _ => baseline::choose(&g, &legal),
        };
        g.apply(a).unwrap();
    }
    let combat = g.combat.as_ref().expect("in combat");
    assert_eq!(asked_myriad, 4, "two triggers, each asking about two opponents");
    let on = |q: usize| combat.attacked.iter().filter(|e| e.1 == q && e.0 != c).count();
    assert_eq!(
        on(opps[1]),
        2,
        "two copies attack {}: {:?}",
        opps[1],
        combat.attacked
    );
    assert_eq!(on(opps[2]), 0, "declined: no copies attack {}", opps[2]);
    assert_eq!(g.defending_player(c), opps[0]);
}

#[test]
fn goaded_creature_attacks_someone_else_if_able() {
    // CR 701.15b: goaded by the next player, it may attack only the other two.
    let (mut g, c) = at_main("Scurry of Squirrels");
    let p = g.active;
    let opps: Vec<usize> = g.opponents(p).collect();
    let zcc = g.obj(c).zcc;
    let turn = g.turn;
    g.goaded.push((c, zcc, turn + 4, opps[0]));
    to_attacks(&mut g);
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::AttackPlayer(c, opps[0])));
    assert!(legal.contains(&Action::AttackPlayer(c, opps[1])));
    assert!(!legal.contains(&Action::FinishAttacks), "goaded: it must attack");
}
