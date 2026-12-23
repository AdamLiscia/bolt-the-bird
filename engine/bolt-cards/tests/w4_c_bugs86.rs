//! Push 4, lane bugs86: a fixed number of cards isn't one for each seat.
mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game at player 0's first main phase on turn 3.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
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
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Rakdos, Patron of Chaos: "target opponent may sacrifice two nonland, nontoken permanents of their
/// choice. If they don't, you draw two cards." Two, however many players there are.
#[test]
fn rakdos_patron_of_chaos_draws_two_when_they_decline() {
    let rakdos = "Rakdos, Patron of Chaos";
    assert!(set("CMD").unwrap().supported[cid(rakdos)]);
    for n in [2, 4] {
        for sacrifices in [false, true] {
            let mut g = game_n(n);
            put(&mut g, 0, rakdos);
            let theirs = [put(&mut g, n - 1, "Sol Ring"), put(&mut g, n - 1, "Mind Stone")];
            let before: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            let mut asked = 0;
            let mut guard = 0;
            while asked == 0 || !g.items.is_empty() || g.decision.is_some() {
                guard += 1;
                assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
                let a = match (g.pending, g.decision.as_ref()) {
                    (Pending::ChooseTarget(_), _) => Action::Target(Target::Player(n - 1)),
                    (_, Some(Decision::PatronOfChaosSacrifice { first, .. })) => {
                        assert_eq!(g.pending, Pending::Decide(n - 1));
                        asked += 1;
                        match (sacrifices, first) {
                            (false, _) => Action::No,
                            (true, None) => Action::Pick(theirs[0]),
                            (true, Some(_)) => Action::Pick(theirs[1]),
                        }
                    }
                    (Pending::DeclareAttackers(_), _) => Action::FinishAttacks,
                    (Pending::DeclareBlockers(_), _) => Action::FinishBlocks,
                    _ => Action::PassPriority,
                };
                act(&mut g, a);
            }
            assert_eq!(g.step, Step::End);
            let drawn: Vec<usize> = (0..n).map(|p| g.players[p].hand.len() - before[p]).collect();
            let mut want = vec![0; n];
            want[0] = if sacrifices { 0 } else { 2 };
            assert_eq!(drawn, want, "{n} seats, sacrifices: {sacrifices}");
            let zone = if sacrifices {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert!(theirs.iter().all(|&x| g.obj(x).zone == zone));
        }
    }
}
