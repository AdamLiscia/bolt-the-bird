//! Extort (CR 702.101a): each opponent loses 1 life and you gain life equal to the total life lost this
//! way. Every live card with extort, at two and four seats.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Zone};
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

#[test]
fn extort_with_two_players_gains_the_life_really_lost() {
    for name in EXTORT {
        // The opponent's life total can't change.
        let mut g = game(2);
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        cast(&mut g, 1, "Teferi's Protection", true);
        assert_eq!((g.step, g.pending), (Step::Main1, Pending::Priority(0)));
        assert_eq!(extorted(&mut g, name, true), [0, 0], "{name}");
    }
}

#[test]
fn extort_gains_twice_as_much_with_bloodletter_of_aclazotz() {
    // "If an opponent would lose life during your turn, they lose twice that much life instead."
    for name in EXTORT {
        for (n, want) in [(2, vec![2, -2]), (4, vec![6, -2, -2, -2])] {
            let mut g = game(n);
            put(&mut g, 0, "Bloodletter of Aclazotz");
            assert_eq!(extorted(&mut g, name, true), want, "{name}, {n} seats");
        }
    }
}

/// Player 0, with `names` out, casts Sol Ring; passes until the first extort asks for its {W/B}.
fn ask_to_pay(g: &mut Game, names: &[&str]) {
    for name in names {
        put(g, 0, name);
    }
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Hand);
    act(g, Action::Cast(ring));
    to_payment(g);
}

/// Goes on to the next extort payment, or until nothing is left on the stack.
fn to_payment(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::MayPay { .. }))
        && (!g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)))
    {
        guard += 1;
        assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0], // the order of the triggers
        };
        act(g, a);
    }
}

fn lives(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

#[test]
fn each_extort_is_paid_for_once_and_a_player_who_left_loses_nothing() {
    // Two extort permanents, one spell; seat 3 is gone.
    for (answers, want) in [
        ([Action::Yes, Action::Yes], [44, 38, 38]),
        ([Action::Yes, Action::No], [42, 39, 39]),
        ([Action::No, Action::Yes], [42, 39, 39]),
        ([Action::No, Action::No], [40, 40, 40]),
    ] {
        let mut g = game(4);
        g.concede(3);
        ask_to_pay(&mut g, &["Crypt Ghast", "Blind Obedience"]);
        for a in answers {
            assert_eq!(g.pending, Pending::Decide(0));
            assert!(matches!(g.decision, Some(Decision::MayPay { .. })));
            act(&mut g, a);
            to_payment(&mut g);
        }
        assert!(g.decision.is_none(), "each asks once");
        assert_eq!(lives(&g)[..3], want, "{answers:?}");
    }
}

/// CR 800.4f: "If an object requires a player who has left the game to pay a cost or choose whether to pay
/// a cost, that cost is not paid."
#[test]
#[ignore = "needs a fix in game/w4c_bugs11b.rs: w4c_bugs11b_declined returns for MayPay without clearing the rest"]
fn a_player_who_leaves_instead_of_paying_for_extort_hasnt_paid() {
    for name in EXTORT {
        let mut g = game(4);
        ask_to_pay(&mut g, &[name]);
        assert_eq!(g.pending, Pending::Decide(0));
        g.concede(0);
        to_payment(&mut g);
        assert_eq!(lives(&g)[1..], [40, 40, 40], "{name}");
    }
}
