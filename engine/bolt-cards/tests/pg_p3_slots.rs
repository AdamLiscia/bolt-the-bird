//! Lane PD: per-player target slots (`Filter::lp_pd_slot`, game/lp_pd.rs) on the cards that use
//! them. Each card has a two-seat test whose full trace (every decision, its legal actions, the
//! choice and the events, then the board) must equal the trace recorded with the card's earlier
//! one-target script (`GOLDEN_*`, recorded at feab1d3a before the card opted in), and a four-seat
//! test of the per-player slots.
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

// ---- two-seat scenarios (traces compared with the GOLDEN_* recordings) ----

fn s_diluvian(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        g.add_card(q, cid("Lightning Bolt"), Zone::Graveyard);
        g.add_card(q, cid("Ponder"), Zone::Graveyard);
    }
    let c = hand(&mut g, 0, "Diluvian Primordial");
    (g, vec![Action::Cast(c)])
}

fn s_windgrace(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Sol Ring");
    }
    let c = hand(&mut g, 0, "Windgrace's Judgment");
    (g, vec![Action::Cast(c)])
}

fn s_abzan(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Llanowar Tribe");
    }
    g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let c = hand(&mut g, 0, "Will of the Abzan");
    (g, vec![Action::CastModal(c, 0)])
}

fn s_desecrate(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Sol Ring");
    }
    let c = hand(&mut g, 0, "Desecrate Reality");
    (g, vec![Action::Cast(c)])
}

fn s_sepulchral(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        g.add_card(q, cid("Grizzly Bears"), Zone::Graveyard);
        g.add_card(q, cid("Llanowar Tribe"), Zone::Graveyard);
    }
    let c = hand(&mut g, 0, "Sepulchral Primordial");
    (g, vec![Action::Cast(c)])
}

fn s_thievery(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        put(&mut g, q, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Blatant Thievery");
    (g, vec![Action::Cast(c)])
}

fn s_havoc(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        put(&mut g, q, "Llanowar Tribe");
    }
    let c = hand(&mut g, 0, "Havoc Eater");
    (g, vec![Action::Cast(c)])
}

fn s_wave(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    for q in 1..seats {
        put(&mut g, q, "Sol Ring");
        put(&mut g, q, "Exploration");
    }
    let c = hand(&mut g, 0, "Dismantling Wave");
    (g, vec![Action::Cast(c)])
}

fn s_brewing(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    let c = hand(&mut g, 0, "Communal Brewing");
    (g, vec![Action::Cast(c)])
}

fn s_vaevictis(seats: usize) -> (Game, Vec<Action>) {
    let mut g = table(seats);
    let v = put(&mut g, 0, "Vaevictis Asmadi, the Dire");
    for q in 1..seats {
        put(&mut g, q, "Sol Ring");
    }
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let attack = if g.multi_combat {
        Action::AttackPlayer(v, 1)
    } else {
        Action::Attack(v)
    };
    (g, vec![attack, Action::FinishAttacks])
}

type Scenario = fn(usize) -> (Game, Vec<Action>);

const SCENARIOS: [(&str, Scenario); 10] = [
    ("Diluvian Primordial", s_diluvian),
    ("Windgrace's Judgment", s_windgrace),
    ("Will of the Abzan", s_abzan),
    ("Desecrate Reality", s_desecrate),
    ("Sepulchral Primordial", s_sepulchral),
    ("Blatant Thievery", s_thievery),
    ("Havoc Eater", s_havoc),
    ("Dismantling Wave", s_wave),
    ("Communal Brewing", s_brewing),
    ("Vaevictis Asmadi, the Dire", s_vaevictis),
];

fn two_seat_trace(name: &str, pick: &mut dyn FnMut(&Game) -> Option<Action>) -> String {
    let s = SCENARIOS.iter().find(|s| s.0 == name).unwrap().1;
    let (mut g, first) = s(2);
    drive(&mut g, &first, pick)
}

/// Every two-seat trace: the first-choice policy and the stop-at-once policy, per card.
fn all_two_seat_traces() -> String {
    let mut out = String::new();
    for (name, _) in SCENARIOS {
        out += &format!("=== {name} first\n{}\n", two_seat_trace(name, &mut none));
        let mut stop = |g: &Game| g.legal_actions().contains(&Action::No).then_some(Action::No);
        out += &format!("=== {name} stop\n{}\n", two_seat_trace(name, &mut stop));
    }
    out
}

/// Writes the two-seat traces to golden/pg_p3_slots_2seat.txt (run once on the build before the
/// cards opted in: `cargo test -p bolt-cards --test pg_p3_slots -- --ignored record`).
#[test]
#[ignore]
fn record() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/pg_p3_slots_2seat.txt");
    std::fs::write(path, all_two_seat_traces()).unwrap();
}

/// At two seats every card plays exactly as before it opted in: the same decisions, legal
/// actions, choices, events and board.
#[test]
fn two_seat_traces_match_the_one_target_scripts() {
    let golden = include_str!("golden/pg_p3_slots_2seat.txt");
    let now = all_two_seat_traces();
    for (a, b) in golden.split("=== ").zip(now.split("=== ")) {
        assert_eq!(a, b, "two-seat trace changed");
    }
    assert_eq!(golden, now);
}

// ---- four seats: one target per opponent (or player), the player choosing each ----

/// Plays a four-seat scenario taking the first legal choice at every decision (the first target
/// offered, so a target from each opponent in turn). Returns the players whose targets were
/// chosen, in order, and the game after everything resolved.
fn four(name: &str) -> (Vec<usize>, Game) {
    let s = SCENARIOS.iter().find(|s| s.0 == name).unwrap().1;
    let (mut g, first) = s(4);
    let mut whose = Vec::new();
    let mut pick = |g: &Game| {
        let a = g.legal_actions()[0];
        if let Action::Target(t) = a {
            whose.push(match t {
                Target::Player(q) => q,
                Target::Object(x) if g.obj(x).zone == Zone::Battlefield => g.obj(x).controller,
                Target::Object(x) => g.obj(x).owner,
            });
        }
        Some(a)
    };
    drive(&mut g, &first, &mut pick);
    (whose, g)
}

fn on_field(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
}

#[test]
fn diluvian_primordial_one_card_from_each_opponents_graveyard() {
    let (whose, g) = four("Diluvian Primordial");
    assert_eq!(whose, [1, 2, 3]);
    assert!(
        (1..4).all(|q| g.players[q].graveyard.len() == 2),
        "declined casts leave the cards"
    );
}

#[test]
fn windgraces_judgment_destroys_one_per_opponent() {
    let (whose, g) = four("Windgrace's Judgment");
    assert_eq!(whose, [1, 2, 3]);
    assert!((1..4).all(|q| on_field(&g, q, "Grizzly Bears") + on_field(&g, q, "Sol Ring") == 1));
}

#[test]
fn desecrate_reality_exiles_one_per_opponent() {
    let (whose, g) = four("Desecrate Reality");
    assert_eq!(whose, [1, 2, 3]);
    let left = |q| g.permanents(q).count();
    assert!((2..4).all(|q| left(q) == left(1)));
}

#[test]
fn sepulchral_primordial_reanimates_one_from_each_graveyard() {
    let (whose, g) = four("Sepulchral Primordial");
    assert_eq!(whose, [1, 2, 3]);
    assert_eq!(
        on_field(&g, 0, "Grizzly Bears") + on_field(&g, 0, "Llanowar Tribe"),
        3
    );
    assert!((1..4).all(|q| g.players[q].graveyard.len() == 1));
}

#[test]
fn blatant_thievery_steals_one_per_opponent() {
    let (whose, g) = four("Blatant Thievery");
    assert_eq!(whose, [1, 2, 3]);
    assert_eq!(g.permanents(0).filter(|&x| g.obj(x).owner != 0).count(), 3);
}

#[test]
fn havoc_eater_goads_one_per_opponent_and_counts_their_power() {
    let (whose, g) = four("Havoc Eater");
    assert_eq!(whose, [1, 2, 3]);
    let eater = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Havoc Eater")
        .unwrap();
    assert_eq!(g.obj(eater).counters, 9, "three goaded 3/3s");
}

#[test]
fn dismantling_wave_destroys_one_per_opponent() {
    let (whose, g) = four("Dismantling Wave");
    assert_eq!(whose, [1, 2, 3]);
    assert!((1..4).all(|q| on_field(&g, q, "Sol Ring") + on_field(&g, q, "Exploration") == 1));
}

#[test]
fn communal_brewing_any_number_of_opponents_draw() {
    let (whose, g) = four("Communal Brewing");
    assert_eq!(whose, [1, 2, 3]);
    assert!((1..4).all(|q| g.players[q].hand.len() == 8));
    let brew = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Communal Brewing")
        .unwrap();
    assert_eq!(g.obj(brew).kind_counters, 4, "one, then one per card drawn");
}

#[test]
fn vaevictis_one_permanent_of_each_player() {
    let (whose, g) = four("Vaevictis Asmadi, the Dire");
    assert_eq!(whose, [0, 1, 2, 3]);
    // Each sacrificed one, then put the top card (a Plains) onto the battlefield.
    assert!(
        (0..4).all(|q| g.players[q].graveyard.len() == 1),
        "{:?}",
        g.players.iter().map(|p| p.graveyard.len()).collect::<Vec<_>>()
    );
}

/// Choosing stops when the player wants for the up-to forms, never early for "for each opponent,
/// target ...", and no two targets belong to one player (CR 601.2c).
#[test]
fn up_to_forms_may_stop_required_forms_continue() {
    let (mut g, first) = s_windgrace(4);
    act(&mut g, first[0]);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::No));
    let Action::Target(Target::Object(x)) = legal[0] else {
        panic!("{legal:?}")
    };
    act(&mut g, legal[0]);
    let q = g.obj(x).controller;
    assert!(g.legal_actions().contains(&Action::No));
    assert!(g.legal_actions().iter().all(|&a| match a {
        Action::Target(Target::Object(y)) => g.obj(y).controller != q,
        _ => true,
    }));

    let (mut g, first) = s_thievery(4);
    act(&mut g, first[0]);
    for _ in 0..2 {
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::No), "{legal:?}");
        act(&mut g, legal[0]);
    }
    assert!(!g.legal_actions().contains(&Action::No));
}

/// CR 608.2b: a target that another player controls by resolution ("that player controls") is
/// illegal and isn't affected.
#[test]
fn a_target_now_controlled_by_another_player_is_illegal() {
    let (mut g, first) = s_thievery(4);
    act(&mut g, first[0]);
    let mut chosen = Vec::new();
    while let Some(&a @ Action::Target(Target::Object(x))) = g.legal_actions().first() {
        chosen.push(x);
        act(&mut g, a);
    }
    assert_eq!(chosen.len(), 3);
    g.objects[chosen[0].0 as usize].controller = 2; // player 1's Bears moves to player 2
    drive(&mut g, &[], &mut none);
    assert_eq!(
        g.obj(chosen[0]).controller,
        2,
        "illegal: player 2 isn't the player it was chosen for"
    );
    assert_eq!(g.obj(chosen[1]).controller, 0);
    assert_eq!(g.obj(chosen[2]).controller, 0);
}
