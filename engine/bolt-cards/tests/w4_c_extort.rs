//! Extort (CR 702.101a): each opponent loses 1 life and you gain life equal to the total life lost this
//! way. Every live card with extort, at two and four seats.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Zone};
use common::act;

const EXTORT: [&str; 4] = [
    "Crypt Ghast",
    "Blind Obedience",
    "Tithe Drinker",
    "Syndicate Heavy",
];

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// An `n`-seat Commander game at player 0's first main phase on turn 3, every player with five of each
/// basic land.
fn game(n: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let leader = [cid("Ms. Bumbleflower")];
    let cmd: Vec<&[usize]> = (0..n).map(|_| leader.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    for p in 0..n {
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

/// The player with priority casts `name`, which resolves with everything it triggers; `yes`: every
/// "you may" is taken.
fn cast(g: &mut Game, p: usize, name: &str, yes: bool) {
    let card = g.add_card(p, cid(name), Zone::Hand);
    act(g, Action::Cast(card));
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ if yes && l.contains(&Action::Yes) => Action::Yes,
            _ if !yes && l.contains(&Action::No) => Action::No,
            _ => l[0],
        };
        act(g, a);
    }
}

/// How each player's life changes as player 0, with `name` out, casts Sol Ring.
fn extorted(g: &mut Game, name: &str, yes: bool) -> Vec<i32> {
    put(g, 0, name);
    let life = |g: &Game| -> Vec<i32> { (0..g.n_players()).map(|p| g.players[p].life).collect() };
    let before = life(g);
    cast(g, 0, "Sol Ring", yes);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

#[test]
fn extort_gains_the_life_every_opponent_lost() {
    for name in EXTORT {
        assert_eq!(extorted(&mut game(4), name, true), [3, -1, -1, -1], "{name}");
        assert_eq!(extorted(&mut game(4), name, false), [0; 4], "{name}: not paid");
    }
}

#[test]
fn extort_with_two_players_drains_one() {
    for name in EXTORT {
        assert_eq!(extorted(&mut game(2), name, true), [1, -1], "{name}");
        assert_eq!(extorted(&mut game(2), name, false), [0; 2], "{name}: not paid");
    }
}

#[test]
fn extort_gains_nothing_for_an_opponent_whose_life_cant_change() {
    for name in EXTORT {
        let mut g = game(4);
        while g.pending != Pending::Priority(2) {
            act(&mut g, Action::PassPriority);
        }
        cast(&mut g, 2, "Teferi's Protection", true);
        assert_eq!((g.step, g.pending), (Step::Main1, Pending::Priority(0)));
        assert_eq!(extorted(&mut g, name, true), [2, -1, 0, -1], "{name}");
    }
}
