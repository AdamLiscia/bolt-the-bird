//! Lane PD: exhaust (`Activated::exhaust`, CR 702.177) on Riverchurn Monument, at two and four
//! seats.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) with `seats` players, at seat 0's first main
/// phase on turn 3; every seat has five of each basic.
fn table(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Glarb, Calamity's Augur",
        "Kaalia of the Vast",
    ];
    let cmds: Vec<usize> = names[..seats].iter().map(|n| cid(n)).collect();
    let mut g = if seats == 2 {
        Game::new_commander(
            set("CMD").unwrap().defs.clone(),
            [&plains, &plains],
            [cmds[0], cmds[1]],
            7,
            0,
        )
    } else {
        let decks: Vec<&[usize]> = vec![&plains; seats];
        let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0)
    };
    g.auto_pass = false;
    for p in 0..seats {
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
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// Passes priority until the stack is empty, answering questions with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

fn cast(g: &mut Game, c: ObjId, targets: &[Target]) {
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn controller(g: &Game, id: ObjId) -> usize {
    g.obj(id).controller
}

fn treasures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == "Treasure")
        .collect()
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// Passes priority until the stack is empty, choosing `targets` (players) at the target decision.
fn resolve(g: &mut Game, targets: &[usize]) {
    for _ in 0..200 {
        match g.pending {
            Pending::ChooseTarget(_) => {
                let next = targets
                    .iter()
                    .map(|&q| Action::Target(Target::Player(q)))
                    .find(|a| g.legal_actions().contains(a));
                act(g, next.unwrap_or(Action::No));
            }
            Pending::Priority(_) if g.items.is_empty() && g.triggered.is_empty() => return,
            _ => {
                act(g, Action::PassPriority);
            }
        }
    }
    panic!("didn't resolve: {:?}", g.pending);
}

fn monument(seats: usize) -> (Game, ObjId) {
    let mut g = table(seats);
    let m = put(&mut g, 0, "Riverchurn Monument");
    (g, m)
}

fn library(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|q| g.players[q].library.len()).collect()
}

#[test]
fn any_number_of_target_players_each_mill_two() {
    let (mut g, m) = monument(2);
    let before = library(&g);
    act(&mut g, Action::Activate(m, 0));
    resolve(&mut g, &[0, 1]);
    assert_eq!(library(&g), [before[0] - 2, before[1] - 2]);

    let (mut g, m) = monument(4);
    let before = library(&g);
    act(&mut g, Action::Activate(m, 0));
    resolve(&mut g, &[1, 3]);
    assert_eq!(library(&g), [before[0], before[1] - 2, before[2], before[3] - 2]);
}

#[test]
fn exhaust_activates_only_once_and_mills_per_graveyard() {
    for seats in [2, 4] {
        let (mut g, m) = monument(seats);
        let before = library(&g);
        act(&mut g, Action::Activate(m, 0));
        resolve(&mut g, &[1]); // player 1 mills two
        g.objects[m.0 as usize].tapped = false;
        assert!(g.legal_actions().contains(&Action::Activate(m, 1)));
        act(&mut g, Action::Activate(m, 1));
        resolve(&mut g, &[1]); // then two more (their graveyard's size)
        assert_eq!(g.players[1].library.len(), before[1] - 4);
        assert_eq!(g.players[1].graveyard.len(), 4);
        for l in g.permanents(0).collect::<Vec<_>>() {
            g.objects[l.0 as usize].tapped = false;
        }
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::Activate(m, 1)), "exhaust: only once");
        assert!(
            legal.contains(&Action::Activate(m, 0)),
            "the other ability is unaffected"
        );
    }
}

/// A different object (CR 400.7): the same card back on the battlefield may exhaust again.
#[test]
fn a_new_object_may_exhaust_again() {
    let (mut g, m) = monument(2);
    act(&mut g, Action::Activate(m, 1));
    resolve(&mut g, &[]);
    g.objects[m.0 as usize].tapped = false;
    assert!(!g.legal_actions().contains(&Action::Activate(m, 1)));
    g.objects[m.0 as usize].zcc += 1; // as if it left and returned
    assert!(g.legal_actions().contains(&Action::Activate(m, 1)));
}
