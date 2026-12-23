//! Cards push 4, engine lane untilnext: "until the end of your next turn" and echo's "since the
//! beginning of your last upkeep" with any number of players (game/w4c_untilnext.rs), and "when this
//! leaves the battlefield" as its last controller's ability (CR 603.10a).
#![allow(dead_code)]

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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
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

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// On to seat 0's next priority.
fn my_priority(g: &mut Game) {
    advance(g, |g| g.pending == Pending::Priority(0));
}

/// Seat 0 takes an extra turn after this one.
fn take_another_turn(g: &mut Game) {
    let again = hand(g, 0, "Temporal Manipulation");
    act(g, Action::Cast(again));
    settle(g);
}

// ---- 1. "Until the end of your next turn, you may play it" ----

/// One card for each way the effect is made.
const PLAYS: [&str; 9] = [
    "Commune with Lava",
    "Hex Magic",
    "Hurl Through Hell",
    "Riverwheel Sweep",
    "End-Blaze Epiphany",
    "Moonstone, Harsh Mistress",
    "Equilibrium Adept",
    "Light Up the Stage",
    "Crimson Operative",
];

/// Seat 0 plays `name` on turn 3; returns the card it may now play from exile.
fn granted(g: &mut Game, name: &str) -> ObjId {
    let last = g.n_players() - 1;
    let bears = put(g, last, "Grizzly Bears");
    let bolt = match name {
        "Hurl Through Hell" => bears,
        "Hex Magic" | "Moonstone, Harsh Mistress" => hand(g, 0, "Lightning Bolt"),
        _ => top(g, 0, "Lightning Bolt"),
    };
    let cast = match name {
        "Commune with Lava" => Action::CastX(hand(g, 0, name), 1),
        "End-Blaze Epiphany" => Action::CastX(hand(g, 0, name), 2),
        "Moonstone, Harsh Mistress" => {
            put(g, 0, name);
            Action::Cast(hand(g, 0, "Faithless Looting"))
        }
        _ => Action::Cast(hand(g, 0, name)),
    };
    act(g, cast);
    run(g, want(vec![at_object(bears), Action::Pick(bolt), Action::Yes]));
    assert_eq!(g.obj(bolt).zone, Zone::Exile, "{name}");
    bolt
}

#[test]
fn until_the_end_of_your_next_turn_you_may_play_it_at_any_number_of_seats() {
    for name in PLAYS {
        for n in [2, 4] {
            let mut g = multi(n);
            let card = granted(&mut g, name);
            let mine = 3 + n as u32;
            turn_of(&mut g, mine, 0);
            assert!(can(&g, Action::Cast(card)), "{name}, {n} seats: your next turn");
            if name != "Hurl Through Hell" {
                advance(&mut g, |g| {
                    g.step == Step::End && g.pending == Pending::Priority(0)
                });
                assert_eq!(g.turn, mine);
                assert!(can(&g, Action::Cast(card)), "{name}, {n} seats: its end step");
            }
            turn_of(&mut g, mine + 1, 1);
            my_priority(&mut g);
            assert_eq!(g.turn, mine + 1);
            assert!(!can(&g, Action::Cast(card)), "{name}, {n} seats: after it");
            turn_of(&mut g, mine + n as u32, 0);
            assert!(
                !can(&g, Action::Cast(card)),
                "{name}, {n} seats: the turn after next"
            );
        }
    }
}

#[test]
fn it_can_be_played_on_the_other_seats_turns_before_yours() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bolt = granted(&mut g, "Commune with Lava");
        for q in 1..n {
            turn_of(&mut g, 3 + q as u32, q);
            my_priority(&mut g);
            assert_eq!(g.turn, 3 + q as u32);
            assert!(can(&g, Action::Cast(bolt)), "{n} seats, seat {q}'s turn");
        }
    }
}

#[test]
fn granted_on_another_seats_turn_it_lasts_to_the_end_of_yours() {
    for n in [2, 4] {
        let mut g = multi(n);
        turn_of(&mut g, 4, 1);
        my_priority(&mut g);
        let bolt = granted(&mut g, "Commune with Lava");
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(can(&g, Action::Cast(bolt)), "{n} seats");
        turn_of(&mut g, 4 + n as u32, 1);
        my_priority(&mut g);
        assert!(!can(&g, Action::Cast(bolt)), "{n} seats: over");
    }
}

#[test]
fn an_extra_turn_taken_later_is_the_next_turn() {
    for name in PLAYS {
        for n in [2, 4] {
            let mut g = multi(n);
            let card = granted(&mut g, name);
            take_another_turn(&mut g);
            turn_of(&mut g, 4, 0);
            assert!(can(&g, Action::Cast(card)), "{name}, {n} seats: the extra turn");
            turn_of(&mut g, 5, 1);
            my_priority(&mut g);
            assert_eq!(g.turn, 5);
            assert!(
                !can(&g, Action::Cast(card)),
                "{name}, {n} seats: it was your next turn"
            );
            turn_of(&mut g, 4 + n as u32, 0);
            assert!(!can(&g, Action::Cast(card)), "{name}, {n} seats: long over");
        }
    }
}

#[test]
fn an_extra_turn_before_yours_puts_the_end_off() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bolt = granted(&mut g, "Commune with Lava");
        turn_of(&mut g, 4, 1);
        let again = hand(&mut g, 1, "Temporal Manipulation");
        act(&mut g, Action::Cast(again));
        settle(&mut g);
        turn_of(&mut g, 5, 1); // seat 1's extra turn
        turn_of(&mut g, 4 + n as u32, 0);
        assert!(can(&g, Action::Cast(bolt)), "{n} seats: your next turn");
        turn_of(&mut g, 5 + n as u32, 1);
        my_priority(&mut g);
        assert!(!can(&g, Action::Cast(bolt)), "{n} seats: over");
    }
}

#[test]
fn a_turn_order_reversed_later_brings_the_next_turn_forward() {
    let mut g = multi(4);
    let bolt = granted(&mut g, "Commune with Lava");
    turn_of(&mut g, 4, 1);
    g.lppc.reversed = true; // Aeon Engine
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Cast(bolt)), "your next turn");
    turn_of(&mut g, 6, 3);
    my_priority(&mut g);
    assert!(!can(&g, Action::Cast(bolt)), "over");
}

#[test]
fn a_player_leaving_brings_the_next_turn_forward() {
    let mut g = multi(4);
    let bolt = granted(&mut g, "Commune with Lava");
    g.concede(2);
    turn_of(&mut g, 6, 0);
    assert!(can(&g, Action::Cast(bolt)), "your next turn");
    turn_of(&mut g, 7, 1);
    my_priority(&mut g);
    assert!(!can(&g, Action::Cast(bolt)), "over");
}

// ---- 2. Single Combat: no creature or planeswalker spells until the end of your next turn ----

/// Seat 0 casts Single Combat on turn 3; each seat holds a Serra Angel.
fn single_combat(n: usize) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let angels = (0..n).map(|q| hand(&mut g, q, "Serra Angel")).collect();
    let card = hand(&mut g, 0, "Single Combat");
    act(&mut g, Action::Cast(card));
    settle(&mut g);
    (g, angels)
}

#[test]
fn single_combat_lasts_to_the_end_of_your_next_turn() {
    for n in [2, 4] {
        let (mut g, angels) = single_combat(n);
        for k in 1..=n {
            let q = k % n;
            turn_of(&mut g, 3 + k as u32, q);
            assert!(!can(&g, Action::Cast(angels[q])), "{n} seats, seat {q}'s turn");
        }
        turn_of(&mut g, 4 + n as u32, 1);
        assert!(can(&g, Action::Cast(angels[1])), "{n} seats: over");
    }
}

#[test]
fn single_combat_ends_with_its_casters_extra_turn() {
    for n in [2, 4] {
        let (mut g, angels) = single_combat(n);
        take_another_turn(&mut g);
        turn_of(&mut g, 4, 0);
        assert!(!can(&g, Action::Cast(angels[0])), "{n} seats: the extra turn");
        turn_of(&mut g, 5, 1);
        assert!(
            can(&g, Action::Cast(angels[1])),
            "{n} seats: it was the next turn"
        );
    }
}

#[test]
fn single_combat_of_a_player_who_left_ends_when_their_turn_would_have_begun() {
    // CR 800.4m.
    let (mut g, angels) = single_combat(4);
    g.concede(0);
    for q in 1..4 {
        turn_of(&mut g, 3 + q as u32, q);
        assert!(!can(&g, Action::Cast(angels[q])), "seat {q}'s turn");
    }
    turn_of(&mut g, 7, 1);
    assert!(can(&g, Action::Cast(angels[1])), "past the seat that left");
}

/// Seat 0 cast Single Combat and left. It lasts through each of `turns` (from turn 4 on: whose they are)
/// and is over in the turn after them, seat 1's. `during` runs in each turn.
fn lasts_for_the_player_who_left(turns: &[usize], during: impl Fn(&mut Game, u32)) {
    let (mut g, angels) = single_combat(4);
    g.concede(0);
    for (k, &q) in turns.iter().enumerate() {
        let turn = 4 + k as u32;
        turn_of(&mut g, turn, q);
        assert!(!can(&g, Action::Cast(angels[q])), "turn {turn}, seat {q}'s");
        during(&mut g, turn);
    }
    turn_of(&mut g, 4 + turns.len() as u32, 1);
    assert!(can(&g, Action::Cast(angels[1])), "past the seat that left");
}

#[test]
fn another_players_extra_turn_passes_no_seat_that_left() {
    // CR 800.4m, 500.7: after seat 3's extra turn the order goes on from seat 1, to seat 2.
    lasts_for_the_player_who_left(&[1, 3, 2, 3], |g, turn| {
        if turn == 4 {
            g.extra_turns.push(3);
        }
    });
}

#[test]
fn two_extra_turns_in_a_row_pass_no_seat_that_left() {
    lasts_for_the_player_who_left(&[1, 3, 2, 2, 3], |g, turn| {
        if turn == 4 {
            g.extra_turns.extend([2, 3]); // seat 3's first
        }
    });
    // The second one is given during the first.
    lasts_for_the_player_who_left(&[1, 2, 3, 2, 3], |g, turn| match turn {
        4 => g.extra_turns.push(2),
        5 => g.extra_turns.push(3),
        _ => {}
    });
}

#[test]
fn a_skipped_extra_turn_passes_no_seat_that_left() {
    // Seat 3 takes one, and seat 2's is skipped.
    lasts_for_the_player_who_left(&[1, 3, 2, 3], |g, turn| match turn {
        4 => g.extra_turns.push(3),
        5 => {
            put(g, 3, "Gerrard's Hourglass Pendant");
            g.extra_turns.push(2);
        }
        _ => {}
    });
}

#[test]
fn an_extra_turn_after_the_last_seat_ends_it_in_time() {
    // Seat 3's normal turn, then seat 2's extra one: seat 0's turn would have begun after that.
    lasts_for_the_player_who_left(&[1, 2, 3, 2], |g, turn| {
        if turn == 6 {
            g.extra_turns.push(2);
        }
    });
}

// ---- 3. Echo: "since the beginning of your last upkeep" (CR 702.30a) ----

/// Whether seat 0 is asked for a cost in its upkeep.
fn asked(g: &Game) -> bool {
    matches!(g.pending, Pending::Decide(0)) && matches!(g.decision, Some(Decision::PayUpkeep { .. }))
}

/// On to seat 0's turn `turn`: whether echo asks for its cost in the upkeep.
fn echo_asks(g: &mut Game, turn: u32) -> bool {
    advance(g, |g| {
        assert!(g.turn <= turn);
        g.turn == turn && (asked(g) || g.step == Step::Main1)
    });
    assert_eq!(g.active, 0);
    asked(g)
}

#[test]
fn echo_is_paid_once_on_your_next_upkeep() {
    for n in [2, 4] {
        let mut g = multi(n);
        let marshal = hand(&mut g, 0, "Mogg War Marshal");
        act(&mut g, Action::Cast(marshal));
        settle(&mut g);
        assert!(echo_asks(&mut g, 3 + n as u32), "{n} seats");
        act(&mut g, Action::Yes);
        settle(&mut g);
        assert_eq!(g.obj(marshal).zone, Zone::Battlefield, "{n} seats: paid");
        assert!(!echo_asks(&mut g, 3 + 2 * n as u32), "{n} seats: once");
    }
}

#[test]
fn echo_unpaid_sacrifices_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let marshal = hand(&mut g, 0, "Mogg War Marshal");
        act(&mut g, Action::Cast(marshal));
        settle(&mut g);
        assert!(echo_asks(&mut g, 3 + n as u32), "{n} seats");
        run(&mut g, |g| {
            let l = g.legal_actions();
            *l.iter().find(|&&a| a != Action::Yes).unwrap_or(&l[0])
        });
        assert_eq!(g.obj(marshal).zone, Zone::Graveyard, "{n} seats");
    }
}

#[test]
fn echo_counts_what_came_on_another_seats_turn_and_nothing_older() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let turn = 3 + q as u32;
        turn_of(&mut g, turn, q);
        let marshal = put(&mut g, 0, "Mogg War Marshal");
        g.objects[marshal.0 as usize].since_turn = turn;
        assert!(echo_asks(&mut g, 3 + n as u32), "{n} seats, since turn {turn}");

        let mut g = multi(n);
        put(&mut g, 0, "Mogg War Marshal"); // since before turn 3
        assert!(!echo_asks(&mut g, 3 + n as u32), "{n} seats: long there");
    }
}

#[test]
fn echo_counts_from_your_extra_turns_upkeep() {
    for n in [2, 4] {
        let mut g = multi(n);
        let marshal = hand(&mut g, 0, "Mogg War Marshal");
        act(&mut g, Action::Cast(marshal));
        settle(&mut g);
        take_another_turn(&mut g);
        assert!(echo_asks(&mut g, 4), "{n} seats: the extra turn's upkeep");
        act(&mut g, Action::Yes);
        settle(&mut g);
        assert!(!echo_asks(&mut g, 4 + n as u32), "{n} seats: paid already");
    }
}

// ---- 4. "When this leaves the battlefield": its last controller's (CR 603.10a) ----

fn beasts(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == "Beast")
        .count()
}

#[test]
fn a_stolen_creatures_leaves_trigger_is_its_last_controllers() {
    for n in [2, 4] {
        for (owner, controller) in [(n - 1, 0), (0, n - 1), (n - 1, n - 1)] {
            let mut g = multi(n);
            let tusk = put(&mut g, owner, "Thragtusk");
            g.objects[tusk.0 as usize].controller = controller;
            let murder = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(murder));
            run(&mut g, want(vec![at_object(tusk)]));
            assert!(g.players[owner].graveyard.contains(&tusk));
            for q in 0..n {
                let made = usize::from(q == controller);
                assert_eq!(
                    beasts(&g, q),
                    made,
                    "{n} seats, {owner}'s under {controller}: seat {q}"
                );
            }
        }
    }
}

#[test]
fn whoever_has_illusions_of_grandeur_last_loses_the_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        let illusions = put(&mut g, 0, "Illusions of Grandeur");
        g.objects[illusions.0 as usize].controller = n - 1;
        let mut lives = life(&g);
        let disenchant = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(disenchant));
        run(&mut g, want(vec![at_object(illusions)]));
        lives[n - 1] -= 20;
        assert_eq!(life(&g), lives, "{n} seats");
    }
}

// ---- 5. "When this is put into a graveyard from the battlefield": the same ----

#[test]
fn a_stolen_artifacts_graveyard_trigger_is_its_last_controllers() {
    for n in [2, 4] {
        for (owner, controller) in [(n - 1, 0), (0, n - 1)] {
            let mut g = multi(n);
            let well = put(&mut g, owner, "Ichor Wellspring");
            g.objects[well.0 as usize].controller = controller;
            let disenchant = hand(&mut g, 0, "Disenchant");
            let hands: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
            act(&mut g, Action::Cast(disenchant));
            run(&mut g, want(vec![at_object(well)]));
            assert!(g.players[owner].graveyard.contains(&well));
            for (q, was) in hands.into_iter().enumerate().take(n) {
                let now = was - usize::from(q == 0) + usize::from(q == controller);
                assert_eq!(g.players[q].hand.len(), now, "{n} seats: seat {q}");
            }
        }
    }
}

#[test]
fn a_stolen_rancor_returns_to_its_owners_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let rancor = put(&mut g, n - 1, "Rancor");
        let zcc = g.obj(bears).zcc;
        g.objects[rancor.0 as usize].controller = 0;
        g.objects[rancor.0 as usize].attached_to = Some((bears, zcc));
        let disenchant = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(disenchant));
        run(&mut g, want(vec![at_object(rancor)]));
        assert!(g.players[n - 1].hand.contains(&rancor), "{n} seats");
    }
}

#[test]
fn a_wicked_role_drains_its_controllers_opponents() {
    // Seat 0's Role; the creature it's on, and then the Role itself, are another player's.
    for n in [2, 4] {
        for role_stolen in [false, true] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let scoundrel = hand(&mut g, 0, "Charming Scoundrel");
            act(&mut g, Action::Cast(scoundrel));
            run(&mut g, want(vec![Action::Mode(2), at_object(bears)]));
            let role = g
                .permanents(0)
                .find(|&c| g.def_of(c).name == "Wicked Role")
                .expect("a Wicked Role");
            g.objects[bears.0 as usize].controller = n - 1;
            if role_stolen {
                g.objects[role.0 as usize].controller = n - 1;
            }
            let murder = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(murder));
            run(&mut g, want(vec![at_object(bears)]));
            let drainer = if role_stolen { n - 1 } else { 0 };
            let lives: Vec<i32> = (0..n).map(|q| if q == drainer { 40 } else { 39 }).collect();
            assert_eq!(life(&g), lives, "{n} seats, the Role stolen: {role_stolen}");
        }
    }
}
