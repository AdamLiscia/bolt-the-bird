//! "Each opponent loses N life. You gain life equal to the life lost this way.": you gain what they
//! really lost, at two and four seats. Nothing for an opponent whose life can't change (Teferi's
//! Protection), twice as much with Bloodletter of Aclazotz.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

const BLOODLETTER: &str = "Bloodletter of Aclazotz";
const DUKAT: &str = "Gul Dukat, Colonial Prefect";
const STENSIAN: &str = "Stensian Sanguinist // Exsanguinate";

/// Each card, the life each opponent loses, and that number (before it's doubled) if you control
/// Bloodletter of Aclazotz, a Vampire with {B}{B}{B} in its cost. Crypt Ghast isn't here: its extort
/// gets `ExtortDrain` in lane extort (tests/w4_c_extort.rs).
const DRAINS: [(&str, i32, i32); 8] = [
    ("Exsanguinate", 3, 3),
    (STENSIAN, 3, 3),
    ("Gray Merchant of Asphodel", 2, 5),
    ("Malakir Bloodwitch", 1, 2),
    ("Kokusho, the Evening Star", 5, 5),
    ("Blind Obedience", 1, 1),
    ("Tithe Drinker", 1, 1),
    ("Syndicate Heavy", 1, 1),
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

/// Resolves everything: X is 3, every target is `target`, every "you may" is taken.
fn settle(g: &mut Game, target: Option<Target>) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = match (&g.pending, &g.decision) {
            (Pending::Priority(_), _) => Action::PassPriority,
            (Pending::ChooseTarget(_), _) => Action::Target(target.expect("a target")),
            (_, Some(Decision::ChooseCastX { .. })) => Action::Amount(3),
            _ if l.contains(&Action::Yes) => Action::Yes,
            _ => l[0],
        };
        act(g, a);
    }
}

fn cast(g: &mut Game, p: usize, name: &str, target: Option<Target>) {
    let card = g.add_card(p, cid(name), Zone::Hand);
    act(g, Action::Cast(card));
    settle(g, target);
}

/// Player `q`'s life total can't change until their next turn.
fn lock_life(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    cast(g, q, "Teferi's Protection", None);
    assert_eq!((g.step, g.pending), (Step::Main1, Pending::Priority(0)));
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

/// How each player's life changes when player 0 uses the drain of `name` once.
fn drained(g: &mut Game, name: &str) -> Vec<i32> {
    let before = life(g);
    match name {
        "Exsanguinate" => {
            let card = g.add_card(0, cid(name), Zone::Hand);
            act(g, Action::CastX(card, 3));
            settle(g, None);
        }
        STENSIAN => {
            let creature = put(g, 0, name);
            g.become_prepared(creature);
            act(g, Action::CastOmen(creature));
            settle(g, None);
        }
        "Gray Merchant of Asphodel" | "Malakir Bloodwitch" => cast(g, 0, name, None),
        "Kokusho, the Evening Star" => {
            let dragon = put(g, 0, name);
            cast(g, 0, "Hero's Downfall", Some(Target::Object(dragon)));
        }
        DUKAT => {
            while g.step != Step::End {
                let a = match g.pending {
                    Pending::DeclareAttackers(_) => Action::FinishAttacks,
                    Pending::DeclareBlockers(_) => Action::FinishBlocks,
                    _ => Action::PassPriority,
                };
                act(g, a);
            }
            settle(g, None);
        }
        _ => {
            put(g, 0, name); // extort
            cast(g, 0, "Sol Ring", None);
        }
    }
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Every opponent loses `n`, except `locked`; player 0 gains the total.
fn expected(seats: usize, n: i32, locked: Option<usize>) -> Vec<i32> {
    let mut v: Vec<i32> = (0..seats)
        .map(|q| if Some(q) == locked { 0 } else { -n })
        .collect();
    v[0] = -v[1..].iter().sum::<i32>();
    v
}

#[test]
fn you_gain_the_life_every_opponent_lost() {
    for seats in [2, 4] {
        for (name, n, _) in DRAINS {
            let got = drained(&mut game(seats), name);
            assert_eq!(got, expected(seats, n, None), "{name}, {seats} seats");
        }
    }
}

#[test]
fn you_gain_nothing_for_an_opponent_whose_life_cant_change() {
    for (seats, locked) in [(2, 1), (4, 2)] {
        for (name, n, _) in DRAINS {
            let mut g = game(seats);
            lock_life(&mut g, locked);
            let got = drained(&mut g, name);
            assert_eq!(got, expected(seats, n, Some(locked)), "{name}, {seats} seats");
        }
    }
}

#[test]
fn you_gain_the_doubled_loss_with_bloodletter() {
    for seats in [2, 4] {
        for (name, _, n) in DRAINS {
            let mut g = game(seats);
            put(&mut g, 0, BLOODLETTER);
            let got = drained(&mut g, name);
            assert_eq!(got, expected(seats, 2 * n, None), "{name}, {seats} seats");
        }
    }
}

/// Gul Dukat out and each opponent bolted this turn.
fn bolted(seats: usize) -> Game {
    let mut g = game(seats);
    put(&mut g, 0, DUKAT);
    for q in 1..seats {
        cast(&mut g, 0, "Lightning Bolt", Some(Target::Player(q)));
    }
    g
}

#[test]
fn gul_dukat_gains_what_his_ability_took() {
    for (seats, locked) in [(2, 1), (4, 2)] {
        let got = drained(&mut bolted(seats), DUKAT);
        assert_eq!(got, expected(seats, 3, None), "{seats} seats");
        // They lost life before it was locked, and lose no more.
        let mut g = bolted(seats);
        lock_life(&mut g, locked);
        let got = drained(&mut g, DUKAT);
        assert_eq!(
            got,
            expected(seats, 3, Some(locked)),
            "{seats} seats, life locked"
        );
        // Bloodletter doubles only what is lost from now on.
        let mut g = bolted(seats);
        put(&mut g, 0, BLOODLETTER);
        let got = drained(&mut g, DUKAT);
        assert_eq!(got, expected(seats, 6, None), "{seats} seats, Bloodletter");
    }
}
