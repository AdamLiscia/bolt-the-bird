//! Push 4 core, lane bugs81: commander damage is the damage dealt, not the life lost, and time counters
//! end when a card changes zones. Two and four seats each.
//!
//! The rules (Comprehensive Rules):
//!
//! - 903.10a: "A player who's been dealt 21 or more combat damage by the same commander over the course
//!   of the game loses the game."
//! - 702.90b: "Damage dealt to a player by a source with infect doesn't cause that player to lose life."
//! - 122.2: "Counters on an object are not retained if that object moves from one zone to another."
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

/// Player `p` gets priority in this step and casts `name` at `target` (if it has one), which resolves.
fn respond(g: &mut Game, p: usize, name: &str, target: ObjId) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::Target(Target::Object(target)));
    }
    settle(g);
}

// ---------------------------------------------------------------- 1. commander damage

/// Seat 0's commander `c` attacks `other(n)` and isn't blocked; `then` is done in the declare blockers
/// step. Ends when the combat is over, or the game.
fn hit(g: &mut Game, c: ObjId, then: impl Fn(&mut Game)) {
    let q = other(g.n_players());
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    let attack = if g.n_players() == 2 {
        Action::Attack(c)
    } else {
        Action::AttackPlayer(c, q)
    };
    act(g, attack);
    act(g, Action::FinishAttacks);
    let mut done = false;
    while g.pending != Pending::GameOver && g.step != Step::Main2 {
        if g.step == Step::DeclareBlockers && !done && matches!(g.pending, Pending::Priority(_)) {
            done = true;
            then(g);
            continue;
        }
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert!(done);
}

/// A game in which seat 0's commander is `name`, on the battlefield.
fn with_commander(n: usize, name: &str) -> (Game, ObjId) {
    let mut g = game_n(n);
    let c = put(&mut g, 0, name);
    g.commanders[0] = Some(c);
    (g, c)
}

/// The commander damage `c` has dealt to `q`.
fn dealt(g: &Game, c: ObjId, q: usize) -> i32 {
    let from = g.commander_damage_from.iter().filter(|e| (e.0, e.1) == (c, q));
    from.map(|e| e.2).sum()
}

/// (Commander damage, life, poison counters) of the seat `name` hits, `then` as in `hit`.
fn after_hit(n: usize, name: &str, then: impl Fn(&mut Game, ObjId)) -> (i32, i32, i32) {
    let q = other(n);
    let (mut g, c) = with_commander(n, name);
    hit(&mut g, c, |g| then(g, c));
    assert_eq!(g.commander_damage[q], dealt(&g, c, q));
    (dealt(&g, c, q), g.players[q].life, g.players[q].poison)
}

#[test]
fn damage_from_a_commander_with_infect_is_commander_damage() {
    for n in [2, 4] {
        assert_eq!(after_hit(n, "Blighted Agent", |_, _| ()), (1, 40, 1), "{n} seats");
        // Infect only for this turn, and +1/+0.
        let strike = |g: &mut Game, c| respond(g, 0, "Tainted Strike", c);
        assert_eq!(after_hit(n, "Grizzly Bears", strike), (3, 40, 3), "{n} seats");
        assert_eq!(after_hit(n, "Grizzly Bears", |_, _| ()), (2, 38, 0), "{n} seats");
    }
}

#[test]
fn commander_damage_is_counted_after_replacement_and_prevention() {
    for n in [2, 4] {
        // "If a source you control would deal damage ..., it deals triple that damage instead."
        let triple = |g: &mut Game, _| {
            put(g, 0, "Fiery Emancipation");
        };
        assert_eq!(after_hit(n, "Blighted Agent", triple), (3, 40, 3), "{n} seats");
        assert_eq!(after_hit(n, "Grizzly Bears", triple), (6, 34, 0), "{n} seats");
        // "Prevent all combat damage that would be dealt this turn."
        let none = |g: &mut Game, c| respond(g, other(n), "Darkness", c);
        assert_eq!(after_hit(n, "Blighted Agent", none), (0, 40, 0), "{n} seats");
        assert_eq!(after_hit(n, "Grizzly Bears", none), (0, 40, 0), "{n} seats");
        // The life lost is doubled, not the damage.
        let twice = |g: &mut Game, _| {
            put(g, 0, "Bloodletter of Aclazotz");
        };
        assert_eq!(after_hit(n, "Grizzly Bears", twice), (2, 36, 0), "{n} seats");
    }
}

#[test]
fn the_21st_damage_from_a_commander_with_infect_loses_the_game() {
    for n in [2, 4] {
        for (before, loses) in [(19, false), (20, true)] {
            let q = other(n);
            let (mut g, c) = with_commander(n, "Blighted Agent");
            g.commander_damage[q] = before;
            g.commander_damage_from.push((c, q, before));
            hit(&mut g, c, |_| ());
            assert_eq!((g.players[q].poison, g.players[q].life), (1, 40));
            assert_eq!(g.players[q].lost, loses, "{n} seats, {before} + 1");
        }
    }
}

// ---------------------------------------------------------------- 2. time counters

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
