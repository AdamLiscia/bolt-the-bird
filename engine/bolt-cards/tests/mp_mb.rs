//! Multiplayer lane MB: cards that played a two-player approximation at 3+ seats (Will of the
//! Abzan, Karmic Justice, The Black Gate, Gleaming Splendor). Each card has a two-seat trace (every
//! decision, its legal actions, the choice and the events, then the board) that must equal the
//! trace recorded on p2-r5 before the fix (golden/mp_mb_2seat.txt), and a four-seat test.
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

/// Plays out from the current state: at a decision the policy `pick` (default: the first legal
/// action), at priority a pass, until the stack is empty and nothing is asked. Returns the trace.
fn drive(g: &mut Game, first: &[Action], pick: &mut dyn FnMut(&Game) -> Option<Action>) -> String {
    let mut out = String::new();
    for &a in first {
        let legal = g.legal_actions();
        let ev = act(g, a);
        out += &format!("{:?} {:?} -> {:?} => {:?}\n", g.pending, legal, a, ev);
    }
    for _ in 0..300 {
        let asking = !matches!(g.pending, Pending::Priority(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            break;
        }
        let legal = g.legal_actions();
        let a = if asking {
            pick(g).unwrap_or(legal[0])
        } else {
            Action::PassPriority
        };
        let before = format!("{:?}", g.pending);
        let ev = act(g, a);
        if asking {
            out += &format!("{before} {legal:?} -> {a:?} => {ev:?}\n");
        }
    }
    out + &board(g)
}

/// Life, hand, library and graveyard sizes, and every permanent (name, controller, tapped,
/// counters, power and toughness).
fn board(g: &Game) -> String {
    let mut s = String::new();
    for (p, pl) in g.players.iter().enumerate().take(g.n_players()) {
        s += &format!(
            "p{p}: life {} hand {} library {} graveyard {}\\n",
            pl.life,
            pl.hand.len(),
            pl.library.len(),
            pl.graveyard.len()
        );
    }
    let mut perms: Vec<String> = g
        .battlefield
        .iter()
        .map(|&x| {
            let o = g.obj(x);
            format!(
                "{} c{} t{} k{} +{} {}/{}",
                g.def_of(x).name,
                o.controller,
                o.tapped,
                o.kind_counters,
                o.counters,
                g.power(x),
                g.toughness(x)
            )
        })
        .collect();
    perms.sort();
    s + &perms.join("\\n")
}

fn none(_: &Game) -> Option<Action> {
    None
}

/// Untaps everything player 0 controls (so a test can pay for one more spell).
fn untap(g: &mut Game) {
    for l in g.permanents(0).collect::<Vec<_>>() {
        g.objects[l.0 as usize].tapped = false;
    }
}

// ---- two-seat scenarios (traces compared with golden/mp_mb_2seat.txt) ----

fn s_abzan(seats: usize, mode: u8) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Llanowar Tribe");
    }
    g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    if mode == 2 {
        let bello = g.commanders[0].expect("a commander");
        act(&mut g, Action::Cast(bello));
        settle(&mut g, &mut first);
        untap(&mut g);
    }
    let c = hand(&mut g, 0, "Will of the Abzan");
    (g, vec![Action::CastModal(c, mode)])
}

fn s_abzan0(seats: usize) -> (Game, Vec<Action>) {
    s_abzan(seats, 0)
}

fn s_abzan1(seats: usize) -> (Game, Vec<Action>) {
    s_abzan(seats, 1)
}

fn s_abzan2(seats: usize) -> (Game, Vec<Action>) {
    s_abzan(seats, 2)
}

/// Seat 0 has Karmic Justice and a Sol Ring and casts Grizzly Bears; seat 1 answers with
/// Naturalize on the Sol Ring. Every opponent has a Sol Ring.
fn s_karmic(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    put(&mut g, 0, "Karmic Justice");
    let ring = put(&mut g, 0, "Sol Ring");
    for q in 1..seats {
        put(&mut g, q, "Sol Ring");
    }
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let nat = hand(&mut g, 1, "Naturalize");
    let first = vec![
        Action::Cast(bears),
        Action::PassPriority,
        Action::Cast(nat),
        Action::Target(Target::Object(ring)),
    ];
    (g, first)
}

/// Seat 0 activates The Black Gate on its Grizzly Bears.
fn s_gate(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    let gate = put(&mut g, 0, "The Black Gate");
    let bears = put(&mut g, 0, "Grizzly Bears");
    (
        g,
        vec![Action::Activate(gate, 0), Action::Target(Target::Object(bears))],
    )
}

/// Seat 0 activates Gleaming Splendor's draw ability.
fn s_splendor(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    let s = put(&mut g, 0, "Gleaming Splendor");
    (g, vec![Action::Activate(s, 0)])
}

type Scenario = (&'static str, fn(usize) -> (Game, Vec<Action>));

const SCENARIOS: [Scenario; 6] = [
    ("Will of the Abzan 0", s_abzan0),
    ("Will of the Abzan 1", s_abzan1),
    ("Will of the Abzan 2", s_abzan2),
    ("Karmic Justice", s_karmic),
    ("The Black Gate", s_gate),
    ("Gleaming Splendor", s_splendor),
];

fn two_seat_trace(name: &str, pick: &mut dyn FnMut(&Game) -> Option<Action>) -> String {
    let s = SCENARIOS.iter().find(|s| s.0 == name).unwrap().1;
    let (mut g, first) = s(2);
    drive(&mut g, &first, pick)
}

/// Every two-seat trace: the first-choice policy and the stop-at-once policy, per scenario.
fn all_two_seat_traces() -> String {
    let mut out = String::new();
    for (name, _) in SCENARIOS {
        out += &format!("=== {name} first\n{}\n", two_seat_trace(name, &mut none));
        let mut stop = |g: &Game| g.legal_actions().contains(&Action::No).then_some(Action::No);
        out += &format!("=== {name} stop\n{}\n", two_seat_trace(name, &mut stop));
    }
    out
}

/// Writes the two-seat traces to golden/mp_mb_2seat.txt (recorded on p2-r5 before the fixes:
/// `cargo test -p bolt-cards --test mp_mb -- --ignored record`).
#[test]
#[ignore]
fn record() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/mp_mb_2seat.txt");
    std::fs::write(path, all_two_seat_traces()).unwrap();
}

/// At two seats every card plays exactly as before: the same decisions, legal actions, choices,
/// events and board.
#[test]
fn two_seat_traces_are_unchanged() {
    let golden = include_str!("golden/mp_mb_2seat.txt");
    let now = all_two_seat_traces();
    for (a, b) in golden.split("=== ").zip(now.split("=== ")) {
        assert_eq!(a, b, "two-seat trace changed");
    }
    assert_eq!(golden, now);
}

// ---- four seats ----

/// Plays a scenario at four seats, answering with `pick` (else the first legal action), and
/// returns the game once everything resolved.
fn four(s: fn(usize) -> (Game, Vec<Action>), pick: &mut dyn FnMut(&Game) -> Option<Action>) -> Game {
    let (mut g, first) = s(4);
    drive(&mut g, &first, pick);
    g
}

fn on_field(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
}

#[test]
fn will_of_the_abzan_any_number_of_target_opponents_at_four_seats() {
    supported("Will of the Abzan");
    // Every opponent, then stop offered once at least one is chosen.
    let mut offered_stop = Vec::new();
    let g = four(s_abzan0, &mut |g| {
        offered_stop.push(g.legal_actions().contains(&Action::No));
        None
    });
    assert_eq!(
        offered_stop,
        [true, true, true],
        "every opponent optional: zero is a choice (bugs-2p item 14)"
    );
    for q in 1..4 {
        assert_eq!(g.players[q].life, 37);
        assert_eq!(on_field(&g, q, "Llanowar Tribe"), 0, "the greatest power");
        assert_eq!(on_field(&g, q, "Grizzly Bears"), 1);
    }
    // Only seat 2, then stop.
    let g = four(s_abzan0, &mut |g| {
        let legal = g.legal_actions();
        let want = Action::Target(Target::Player(2));
        if legal.contains(&want) {
            Some(want)
        } else {
            legal.contains(&Action::No).then_some(Action::No)
        }
    });
    let lives: Vec<i32> = (0..4).map(|q| g.players[q].life).collect();
    assert_eq!(lives, [40, 40, 37, 40]);
    assert_eq!(on_field(&g, 2, "Llanowar Tribe"), 0);
    assert_eq!(
        on_field(&g, 1, "Llanowar Tribe") + on_field(&g, 3, "Llanowar Tribe"),
        2
    );
}

#[test]
fn will_of_the_abzan_both_modes_at_four_seats() {
    // The card, then the opponents (bugs-2p item 14's order).
    let mut asked = Vec::new();
    let g = four(s_abzan2, &mut |g| {
        asked.push(g.legal_actions());
        None
    });
    assert!(
        matches!(asked[0][0], Action::Target(Target::Object(_))),
        "the card first"
    );
    assert!((1..4).all(|q| g.players[q].life == 37));
    assert_eq!(on_field(&g, 0, "Grizzly Bears"), 1, "reanimated");
}

#[test]
fn karmic_justice_targets_only_the_destroying_opponent() {
    supported("Karmic Justice");
    let mut checked = false;
    let g = four(s_karmic, &mut |g| {
        if g.pending == Pending::ChooseTarget(0) {
            let legal = g.legal_actions();
            assert!(!legal.is_empty());
            for a in legal {
                let Action::Target(Target::Object(x)) = a else {
                    panic!("{a:?}")
                };
                assert_eq!(g.obj(x).controller, 1, "only the opponent who destroyed it");
            }
            checked = true;
        }
        None
    });
    assert!(checked, "Karmic Justice triggered");
    assert_eq!(
        g.permanents(1).count(),
        25 + 1 - 1,
        "one of seat 1's permanents destroyed"
    );
}

/// Four seats, multi_combat: seat 0 activates The Black Gate on its Grizzly Bears with the given
/// lives, answering a player choice with `chosen`. Returns the game, the bears and the players
/// offered (empty when nothing was asked).
fn gate4(lives: [i32; 4], chosen: usize) -> (Game, ObjId, Vec<usize>) {
    let (mut g, first) = s_gate(4);
    g.multi_combat = true;
    for (q, &l) in lives.iter().enumerate() {
        g.players[q].life = l;
    }
    let Action::Target(Target::Object(bears)) = first[1] else {
        unreachable!()
    };
    let mut offered = Vec::new();
    drive(&mut g, &first, &mut |g| {
        if let Some(Decision::ChoosePlayer { .. }) = g.decision {
            offered = g
                .legal_actions()
                .iter()
                .map(|a| match a {
                    Action::ChoosePlayer(q) => *q,
                    _ => panic!("{a:?}"),
                })
                .collect();
            return Some(Action::ChoosePlayer(chosen));
        }
        None
    });
    (g, bears, offered)
}

/// Seat 0's bears attack `q`, who has an untapped Llanowar Elves: whether `q` may block with it.
fn can_block_after_attack(g: &mut Game, bears: ObjId, q: usize) -> bool {
    for c in g.battlefield.clone() {
        if g.types_of(c).creature && c != bears {
            g.objects[c.0 as usize].tapped = true;
        }
    }
    let elves = put(g, q, "Llanowar Elves");
    for _ in 0..50 {
        if matches!(g.pending, Pending::DeclareAttackers(_)) {
            break;
        }
        act(g, Action::PassPriority);
    }
    act(g, Action::AttackPlayer(bears, q));
    act(g, Action::FinishAttacks);
    for _ in 0..50 {
        if g.pending == Pending::DeclareBlockers(q) {
            return g.legal_actions().contains(&Action::Block {
                blocker: elves,
                attacker: bears,
            });
        }
        // With no legal block the engine doesn't ask for blocks at all.
        if g.step != Step::DeclareAttackers && g.step != Step::DeclareBlockers {
            return false;
        }
        act(g, Action::PassPriority);
    }
    panic!("no blocks: {:?}", g.pending);
}

#[test]
fn the_black_gate_chooses_among_the_players_tied_for_most_life() {
    supported("The Black Gate");
    // Seats 1 and 2 tied for the most: the controller chooses between them only.
    let (mut g, bears, offered) = gate4([40, 45, 45, 30], 2);
    assert_eq!(offered, [1, 2]);
    assert!(
        !can_block_after_attack(&mut g, bears, 2),
        "the chosen player's creatures can't block it"
    );
    let (mut g, bears, _) = gate4([40, 45, 45, 30], 1);
    assert!(
        can_block_after_attack(&mut g, bears, 2),
        "another player's creatures still can"
    );
    // You're tied too: you may choose yourself (then it does nothing).
    let (_, _, offered) = gate4([45, 45, 40, 30], 0);
    assert_eq!(offered, [0, 1]);
    // One player with the most life: no question.
    let (mut g, bears, offered) = gate4([40, 30, 50, 30], 0);
    assert!(offered.is_empty());
    assert!(!can_block_after_attack(&mut g, bears, 2));
}

#[test]
fn illusionists_gambit_is_an_attack_requirement_not_goad() {
    // Seat 1 attacks seat 0 with Grizzly Bears; seat 0 casts the Gambit while blockers are
    // declared. In the additional combat the bears must attack, not seat 0, and attacking seat 2's
    // planeswalker meets that (goad would have required a player).
    let mut g = table(4);
    g.multi_combat = true;
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
    let bears = put(&mut g, 1, "Grizzly Bears");
    let walker = put(&mut g, 2, "Ajani, Sleeper Agent");
    g.objects[walker.0 as usize].loyalty = 4;
    let gambit = hand(&mut g, 0, "Illusionist's Gambit");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::AttackPlayer(bears, 0));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::Cast(gambit));
    settle(&mut g, &mut first);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    assert!(!g.is_goaded(bears), "not goaded");
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::AttackPlayer(bears, 0)), "not the caster");
    assert!(legal.contains(&Action::AttackPlayer(bears, 2)));
    assert!(
        legal.contains(&Action::AttackPlaneswalker(bears, walker)),
        "a planeswalker meets it"
    );
    assert!(!legal.contains(&Action::FinishAttacks), "it attacks if able");
    act(&mut g, Action::AttackPlaneswalker(bears, walker));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn gleaming_splendor_two_target_players_at_four_seats() {
    supported("Gleaming Splendor");
    let hands = |g: &Game| (0..4).map(|q| g.players[q].hand.len()).collect::<Vec<_>>();
    let (mut g, first) = s_splendor(4);
    let before = hands(&g);
    let mut asked = Vec::new();
    drive(&mut g, &first, &mut |g| {
        let legal = g.legal_actions();
        asked.push(legal.clone());
        let pick = [2, 3]
            .map(|q| Action::Target(Target::Player(q)))
            .into_iter()
            .find(|a| legal.contains(a));
        Some(pick.expect("seat 2, then seat 3"))
    });
    assert_eq!(asked.len(), 2, "exactly two targets");
    assert_eq!(asked[0].len(), 4, "any player, you included");
    assert!(
        !asked[1].contains(&Action::Target(Target::Player(2))),
        "two different players"
    );
    assert!(!asked[1].contains(&Action::No), "both targets required");
    let after = hands(&g);
    let drew: Vec<usize> = (0..4).map(|q| after[q] - before[q]).collect();
    assert_eq!(drew, [0, 0, 1, 1]);
}
