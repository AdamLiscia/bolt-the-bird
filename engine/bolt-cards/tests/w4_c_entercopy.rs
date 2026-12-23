//! Push 4 core lane entercopy: a permanent that is asked what it copies only after it entered triggers
//! as the copy, with everything that watches such triggers (game/w4c_entercopy.rs). Helpers copied from
//! tests/w4_c_monarch.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// A player is asked what a permanent enters as a copy of.
fn enters_as_copy(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::EnterAsCopy { .. }))
}

/// How `clone` gets onto the battlefield.
#[derive(Clone, Copy, Debug)]
enum How {
    Cast,
    Reanimated,
    Played,
}

/// Seat 0's `clone` enters as a copy of `of`. How many of its own triggers were on the stack at once.
fn own_triggers(g: &mut Game, clone: &str, how: How, of: ObjId) -> usize {
    let name = g.def_of(of).name.clone();
    let card = match how {
        How::Cast => {
            let card = hand(g, 0, clone);
            act(g, Action::Cast(card));
            card
        }
        How::Reanimated => {
            let card = graveyard(g, 0, clone);
            let zombify = hand(g, 0, "Zombify");
            act(g, Action::Cast(zombify));
            act(g, Action::Target(obj(card)));
            card
        }
        How::Played => {
            let card = hand(g, 0, clone);
            act(g, Action::PlayLand(card));
            card
        }
    };
    advance(g, enters_as_copy);
    act(g, Action::Pick(of));
    let mut most = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        most = most.max(g.items.iter().filter(|i| i.source == card).count());
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    assert_eq!(g.def_of(card).name, name);
    most
}

/// `own_triggers` at `n` seats, with `others` (seat, card) on the battlefield. The last seat has `of`.
fn with(n: usize, others: &[(usize, &str)], clone: &str, how: How, of: &str) -> usize {
    let mut g = multi(n);
    for &(p, name) in others {
        put(&mut g, p, name);
    }
    let of = put(&mut g, n - 1, of);
    own_triggers(&mut g, clone, how, of)
}

#[test]
fn a_copys_own_enters_trigger_is_doubled_and_stopped() {
    // The first is asked after it entered, the second as it resolves or, reanimated, after it entered.
    for (clone, how) in [
        ("Phantasmal Image", How::Cast),
        ("Synth Infiltrator", How::Reanimated),
        ("Synth Infiltrator", How::Cast),
    ] {
        for n in [2, 4] {
            let last = n - 1;
            let cases: [(&[(usize, &str)], usize); 9] = [
                (&[], 1),
                (&[(0, "Panharmonicon")], 2),
                (&[(0, "Panharmonicon"), (0, "Panharmonicon")], 3),
                (&[(last, "Panharmonicon")], 1),
                (&[(0, "Torpor Orb")], 0),
                (&[(last, "Torpor Orb")], 0),
                (&[(0, "Panharmonicon"), (last, "Torpor Orb")], 0),
                (&[(0, "Elesh Norn, Mother of Machines")], 2),
                (&[(last, "Elesh Norn, Mother of Machines")], 0),
            ];
            for (others, want) in cases {
                let got = with(n, others, clone, how, "Elvish Visionary");
                assert_eq!(got, want, "{clone}, {how:?}, {n} seats, {others:?}");
            }
        }
    }
}

#[test]
fn a_doubled_enters_trigger_of_a_copy_resolves_each_time() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Panharmonicon");
        let visionary = put(&mut g, n - 1, "Elvish Visionary");
        let before: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
        own_triggers(&mut g, "Phantasmal Image", How::Cast, visionary);
        let mut want = before;
        want[0] += 2;
        let after: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
        assert_eq!(after, want, "{n} seats");
    }
}

/// It's what the copy is that counts, not what the card itself is.
#[test]
fn the_types_of_the_copy_decide() {
    for n in [2, 4] {
        // An enchantment that enters as an artifact creature.
        let artifact = |others: &[(usize, &str)]| with(n, others, "Copy Artifact", How::Cast, "Skyscanner");
        assert_eq!(artifact(&[]), 1);
        assert_eq!(artifact(&[(0, "Panharmonicon")]), 2);
        assert_eq!(artifact(&[(0, "Torpor Orb")]), 0);
        assert_eq!(artifact(&[(n - 1, "Dress Down")]), 0, "it has lost its abilities");
        // A creature that enters as an enchantment.
        let omen =
            |others: &[(usize, &str)]| with(n, others, "Clever Impersonator", How::Cast, "Omen of the Sun");
        assert_eq!(omen(&[]), 1);
        assert_eq!(omen(&[(0, "Panharmonicon")]), 1);
        assert_eq!(omen(&[(0, "Torpor Orb")]), 1);
        assert_eq!(omen(&[(0, "Yarok, the Desecrated")]), 2);
        // A land.
        let fountain = |others: &[(usize, &str)]| with(n, others, "Vesuva", How::Played, "Radiant Fountain");
        assert_eq!(fountain(&[]), 1);
        assert_eq!(fountain(&[(0, "Panharmonicon"), (0, "Torpor Orb")]), 1);
        assert_eq!(fountain(&[(0, "Yarok, the Desecrated")]), 2);
    }
}

/// Stalking Leonin's choice has a trigger of its own kind, with more than two players only.
#[test]
fn a_copy_of_stalking_leonin_chooses_an_opponent() {
    for (n, want) in [(2, 0), (4, 1)] {
        let got = with(n, &[], "Phantasmal Image", How::Cast, "Stalking Leonin");
        assert_eq!(got, want, "{n} seats");
    }
}

/// Palace Jailer has two enter triggers: each triggers once, and each is doubled once.
#[test]
fn a_copy_with_two_enters_triggers_has_each_once() {
    assert!(set("CMD").unwrap().supported[cid("Palace Jailer")]);
    for n in [2, 4] {
        for (clone, how) in [
            ("Phantasmal Image", How::Cast),
            ("Synth Infiltrator", How::Reanimated),
            ("Synth Infiltrator", How::Cast),
        ] {
            let jailer = |others: &[(usize, &str)]| with(n, others, clone, how, "Palace Jailer");
            assert_eq!(jailer(&[]), 2, "{clone}, {how:?}, {n} seats");
            assert_eq!(jailer(&[(0, "Panharmonicon")]), 4, "{clone}, {how:?}, {n} seats");
            assert_eq!(jailer(&[(0, "Torpor Orb")]), 0, "{clone}, {how:?}, {n} seats");
        }
    }
}
