//! Push 4 core, lane bugs81: time counters end when a card changes zones. Two and four seats each.
//!
//! CR 122.2: "Counters on an object are not retained if that object moves from one zone to another."
mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    let cmd = set("CMD").unwrap();
    let id = cmd
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"));
    assert!(cmd.supported[id], "{name}");
    id
}

/// An `n`-seat Commander game (99 Plains each), at player 0's first main phase on turn 3, every
/// player with ten of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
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
    g.multi_combat = n > 2;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..10 {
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

/// The other player of the test: the only opponent, or seat 2 of four.
fn other(n: usize) -> usize {
    n / 2
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn asked(g: &Game) -> bool {
    matches!(
        g.pending,
        Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
    )
}

/// A target, a card found or yes: the first of these offered, else the first legal action.
fn answer(g: &Game) -> Action {
    let l = g.legal_actions();
    let wanted = |a: &&Action| matches!(a, Action::Target(_) | Action::Pick(_) | Action::Yes);
    *l.iter().find(wanted).unwrap_or(&l[0])
}

/// Resolves everything on the stack.
fn settle(g: &mut Game) {
    for _ in 0..500 {
        let a = if asked(g) {
            answer(g)
        } else if g.items.is_empty() && g.triggered.is_empty() {
            return;
        } else {
            Action::PassPriority
        };
        act(g, a);
    }
    panic!("stuck at {:?} {:?}", g.pending, g.decision);
}

/// Seat 0 casts `spell` and `other(n)` Delays it: exiled with three time counters. What's asked next
/// (a commander's owner) isn't answered yet.
fn delayed(g: &mut Game, spell: ObjId) {
    let q = other(g.n_players());
    act(g, Action::Cast(spell));
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    let delay = hand(g, q, "Delay");
    act(g, Action::Cast(delay));
    act(g, Action::Target(Target::Object(spell)));
    while g.obj(spell).zone == Zone::Stack {
        act(g, Action::PassPriority);
    }
    assert_eq!((g.obj(spell).zone, g.obj(spell).time_counters), (Zone::Exile, 3));
}

#[test]
fn a_suspended_card_karn_puts_into_the_hand_has_no_time_counters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let karn = put(&mut g, 0, "Karn, the Great Creator");
        g.objects[karn.0 as usize].loyalty = 5;
        let stone = hand(&mut g, 0, "Mind Stone");
        delayed(&mut g, stone);
        settle(&mut g);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Loyalty(karn, 1));
        settle(&mut g);
        assert_eq!((g.obj(stone).zone, g.obj(stone).time_counters), (Zone::Hand, 0));
        act(&mut g, Action::Cast(stone));
        assert_eq!(g.obj(stone).time_counters, 0, "as a spell");
        settle(&mut g);
        assert_eq!(
            (g.obj(stone).zone, g.obj(stone).time_counters),
            (Zone::Battlefield, 0)
        );
        assert_eq!(g.check_invariants(), Ok(()));
    }
}

#[test]
fn a_suspended_commander_put_into_the_command_zone_has_no_time_counters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        g.commander_choice = true;
        let bello = g.commanders[0].unwrap();
        delayed(&mut g, bello);
        // CR 903.9a: its owner may put it into the command zone.
        while g.pending != Pending::Decide(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Yes);
        assert_eq!(
            (g.obj(bello).zone, g.obj(bello).time_counters),
            (Zone::Command, 0)
        );
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(bello));
        settle(&mut g);
        assert_eq!(
            (g.obj(bello).zone, g.obj(bello).time_counters),
            (Zone::Battlefield, 0)
        );
    }
}

#[test]
fn a_card_that_left_exile_and_came_back_isnt_suspended() {
    for n in [2, 4] {
        for zone in [Zone::Hand, Zone::Library, Zone::Graveyard, Zone::Battlefield] {
            let mut g = game_n(n);
            let [gone, kept] = [0, 1].map(|_| g.add_card(0, cid("Grizzly Bears"), Zone::Exile));
            for x in [gone, kept] {
                g.objects[x.0 as usize].time_counters = 1;
            }
            g.move_card(gone, zone);
            assert_eq!((g.obj(gone).zone, g.obj(gone).time_counters), (zone, 0));
            g.move_card(gone, Zone::Exile);
            assert_eq!(g.obj(gone).time_counters, 0, "from {zone:?}");
            // Seat 0's next upkeep: only the one that stayed is cast (CR 702.62a).
            let mut guard = 0;
            while g.pending != Pending::FreeCast(0) {
                guard += 1;
                assert!(guard < 2000, "stuck at {:?}", g.pending);
                let a = match g.pending {
                    Pending::DeclareAttackers(_) => Action::FinishAttacks,
                    Pending::DeclareBlockers(_) => Action::FinishBlocks,
                    Pending::Priority(_) => Action::PassPriority,
                    _ => g.legal_actions()[0],
                };
                act(&mut g, a);
            }
            let l = g.legal_actions();
            assert!(l.contains(&Action::Cast(kept)), "{n} seats, {zone:?}");
            assert!(!l.contains(&Action::Cast(gone)), "{n} seats, {zone:?}");
        }
    }
}
