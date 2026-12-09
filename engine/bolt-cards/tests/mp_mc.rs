//! Lane MC (multiplayer): CR 800.4j. "If a player leaves the game during their turn, that turn
//! continues to its completion without an active player. If the active player would receive
//! priority, instead the next player in turn order receives priority, or the top object on the
//! stack resolves, or the phase or step ends, whichever is appropriate." CR 800.4k: a player who
//! left begins no turn.
//!
//! Each test runs at 3 and 4 seats on the CMD pool. With no active player there is no turn-based
//! action of theirs: no draw (CR 504.1), no attackers (CR 508.1, so CR 508.8 skips blockers and
//! damage), no discard to hand size (CR 514.1); "at the beginning of the end step" triggers fire,
//! and "until end of turn" effects end and damage wears off in the cleanup step (CR 514.2).
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each, 40 life) at seat 0's first main
/// phase on turn 3. Every seat has 5 of each basic land; nothing is auto-passed.
fn game(n: usize, multi_combat: bool) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; n];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..n).map(|p| if p % 2 == 0 { &a[..] } else { &b[..] }).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = multi_combat;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        drive(&mut g);
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0; // no summoning sickness
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// One step with no choice of ours: pass, attack with nothing, block with nothing, discard the
/// first card, answer a decision with its first option.
fn drive(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        Pending::Discard(_) | Pending::Decide(_) => g.legal_actions()[0],
        ref other => panic!("unexpected {other:?}"),
    };
    act(g, a);
}

/// Drives until turn `turn` begins; returns every (step, pending) seen on the way.
fn run_to_turn(g: &mut Game, turn: u32) -> Vec<(Step, Pending)> {
    let mut seen = Vec::new();
    let mut guard = 0;
    while g.turn < turn {
        seen.push((g.step, g.pending));
        drive(g);
        guard += 1;
        assert!(
            guard < 2000,
            "the turn never ended: {:?}",
            &seen[seen.len() - 10..]
        );
        assert!(!g.is_over(), "the game ended");
    }
    seen
}

fn steps(seen: &[(Step, Pending)]) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    for &(s, _) in seen {
        if out.last() != Some(&s) {
            out.push(s);
        }
    }
    out
}

/// After the turn without an active player: the next players' turns come in turn order and the
/// player who left takes none (CR 800.4k).
fn assert_turn_order_after(g: &mut Game, n: usize, gone: usize) {
    let order: Vec<usize> = (1..n).map(|k| (gone + k) % n).collect();
    let first = g.turn;
    for (k, &p) in order.iter().chain(order.iter().take(1)).enumerate() {
        assert_eq!(g.active, p, "turn {} is seat {p}'s", g.turn);
        assert_eq!(g.turn, first + k as u32);
        run_to_turn(g, g.turn + 1);
    }
}

/// The active player concedes in their first main phase. Another player then casts Giant Growth
/// (until end of turn) and controls Sire of Insanity ("at the beginning of each end step, each
/// player discards their hand"). The turn goes on: combat with no attackers, the second main
/// phase, the end step (Sire fires), cleanup (the pump ends); then the next seat's turn.
fn concede_in_main1(n: usize, multi_combat: bool) {
    let mut g = game(n, multi_combat);
    let mine = put(&mut g, 0, "Grizzly Bears"); // seat 0 could attack: it leaves with them
    let bear = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Sire of Insanity");
    let growth = hand(&mut g, 1, "Giant Growth");
    let witness = hand(&mut g, 2, "Giant Growth");
    g.concede(0);
    assert!(g.has_left(0));
    assert_eq!(g.obj(mine).zone, Zone::Left);
    assert_eq!((g.turn, g.step), (3, Step::Main1), "the turn goes on");
    assert_eq!(
        g.pending,
        Pending::Priority(1),
        "priority to the next player (CR 800.4j)"
    );
    act(&mut g, Action::Cast(growth));
    act(&mut g, Action::Target(Target::Object(bear)));
    while !g.items.is_empty() {
        drive(&mut g);
    }
    assert_eq!(g.power(bear), 5);
    assert_eq!((g.turn, g.step), (3, Step::Main1));

    let seen = run_to_turn(&mut g, 4);
    let s = steps(&seen);
    for want in [
        Step::BeginCombat,
        Step::DeclareAttackers,
        Step::EndCombat,
        Step::Main2,
        Step::End,
    ] {
        assert!(
            s.contains(&want),
            "{want:?} happened in the turn with no active player: {s:?}"
        );
    }
    for never in [Step::DeclareBlockers, Step::CombatDamage] {
        assert!(
            !s.contains(&never),
            "no attackers, so no {never:?} (CR 508.8): {s:?}"
        );
    }
    assert!(
        !seen
            .iter()
            .any(|(_, p)| matches!(p, Pending::DeclareAttackers(_) | Pending::Discard(0))),
        "the player who left declares and discards nothing"
    );
    assert!(
        seen.iter().all(|(_, p)| p.player() != Some(0)),
        "seat 0 is never asked"
    );
    assert_eq!(
        g.obj(witness).zone,
        Zone::Graveyard,
        "Sire of Insanity's end-step trigger fired"
    );
    assert_eq!(g.power(bear), 2, "Giant Growth ended in that turn's cleanup");
    assert_turn_order_after(&mut g, n, 0);
}

#[test]
fn concede_in_main1_turn_continues_3_seats() {
    concede_in_main1(3, false);
}

#[test]
fn concede_in_main1_turn_continues_4_seats() {
    concede_in_main1(4, false);
}

#[test]
fn concede_in_main1_turn_continues_4_seats_multi_combat() {
    concede_in_main1(4, true);
}

/// Seat 1 loses to Havoc Festival's trigger (another player's) in their own upkeep. The turn goes
/// on with no draw, and Sire of Insanity (seat 2's) still fires at the end step.
fn lose_in_upkeep(n: usize) {
    let mut g = game(n, false);
    put(&mut g, 2, "Havoc Festival");
    let seen = run_to_turn(&mut g, 4);
    assert!(!seen.is_empty());
    while !(g.step == Step::Upkeep && !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))) {
        drive(&mut g);
    }
    assert_eq!((g.turn, g.active), (4, 1));
    g.players[1].life = 1;
    put(&mut g, 2, "Sire of Insanity");
    let witness = hand(&mut g, n - 1, "Giant Growth");
    let hands_before: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
    let libs_before: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
    while !g.items.is_empty() {
        drive(&mut g);
    }
    assert!(g.has_left(1), "seat 1 lost to Havoc Festival and left");
    assert_eq!(g.turn, 4, "the turn goes on");
    let mut seen = Vec::new();
    while g.step != Step::Main1 {
        seen.push((g.step, g.pending));
        drive(&mut g);
    }
    assert!(
        steps(&seen).contains(&Step::Draw),
        "the draw step happens: {:?}",
        steps(&seen)
    );
    for p in (0..n).filter(|&p| p != 1) {
        assert_eq!(
            g.players[p].library.len(),
            libs_before[p],
            "seat {p} draws nothing"
        );
        assert_eq!(g.players[p].hand.len(), hands_before[p]);
    }
    assert_eq!(g.turn, 4);
    let rest = run_to_turn(&mut g, 5);
    let s = steps(&rest);
    for want in [Step::Main1, Step::BeginCombat, Step::Main2, Step::End] {
        assert!(s.contains(&want), "{want:?} in the rest of the turn: {s:?}");
    }
    assert_eq!(
        g.obj(witness).zone,
        Zone::Graveyard,
        "Sire of Insanity's end-step trigger fired"
    );
    assert_turn_order_after(&mut g, n, 1);
}

#[test]
fn lose_in_upkeep_turn_continues_3_seats() {
    lose_in_upkeep(3);
}

#[test]
fn lose_in_upkeep_turn_continues_4_seats() {
    lose_in_upkeep(4);
}

/// The active player concedes while declaring attackers: no attackers, and the turn goes on.
fn concede_declaring_attackers(n: usize, multi_combat: bool) {
    let mut g = game(n, multi_combat);
    put(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let growth = hand(&mut g, 1, "Giant Growth");
    while !matches!(g.pending, Pending::DeclareAttackers(0)) {
        drive(&mut g);
        assert_eq!(g.turn, 3);
    }
    g.concede(0);
    assert_eq!(g.turn, 3);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::Cast(growth));
    act(&mut g, Action::Target(Target::Object(bear)));
    while !g.items.is_empty() {
        drive(&mut g);
    }
    assert_eq!(g.power(bear), 5);
    let s = steps(&run_to_turn(&mut g, 4));
    assert!(s.contains(&Step::Main2) && s.contains(&Step::End), "{s:?}");
    assert!(!s.contains(&Step::CombatDamage), "{s:?}");
    assert_eq!(g.power(bear), 2, "Giant Growth ended in that turn's cleanup");
    assert_turn_order_after(&mut g, n, 0);
}

#[test]
fn concede_declaring_attackers_3_seats() {
    concede_declaring_attackers(3, false);
}

#[test]
fn concede_declaring_attackers_4_seats_multi_combat() {
    concede_declaring_attackers(4, true);
}

/// The active player concedes after attacking, while the defending player declares blockers: the
/// attackers leave with them (CR 800.4a), nobody takes combat damage, damage marked on a blocker
/// stays until that turn's cleanup, and the turn goes on.
fn concede_after_attacking(n: usize, multi_combat: bool) {
    let mut g = game(n, multi_combat);
    let att = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(0) | Pending::Decide(0)) {
        drive(&mut g);
    }
    if let Pending::Decide(0) = g.pending {
        act(&mut g, Action::ChoosePlayer(1)); // combat-lite at 4 seats: attack seat 1
    }
    if multi_combat {
        act(&mut g, Action::AttackPlayer(att, 1));
    } else {
        act(&mut g, Action::Attack(att));
    }
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        drive(&mut g);
    }
    let life = g.players[1].life;
    g.concede(0);
    assert_eq!(g.turn, 3);
    let s = steps(&run_to_turn(&mut g, 4));
    assert!(s.contains(&Step::End), "{s:?}");
    assert_eq!(g.players[1].life, life);
    assert_eq!(g.obj(blocker).zone, Zone::Battlefield);
    assert_turn_order_after(&mut g, n, 0);
}

#[test]
fn concede_after_attacking_3_seats() {
    concede_after_attacking(3, false);
}

#[test]
fn concede_after_attacking_4_seats_multi_combat() {
    concede_after_attacking(4, true);
}

/// CR 800.4m: an "until your next turn" effect of a player who left lasts until their turn would
/// have begun: seat 2 leaves on seat 0's turn, so the flying seat 2 gave seat 1's bear lasts
/// through seat 1's turn and ends as the next turn (seat 3's) begins. Kept per player in
/// `until_your_next_turn` (For the Common Good, Elspeth, Storm Slayer's 0), set here directly.
fn until_next_turn_of_left_player(n: usize) {
    let mut g = game(n, false);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let zcc = g.obj(bear).zcc;
    g.until_your_next_turn
        .push((bear, zcc, bolt_core::Keywords::FLYING, 2));
    assert!(g.keywords(bear).has(bolt_core::Keywords::FLYING));
    g.concede(2);
    run_to_turn(&mut g, 4);
    assert_eq!(g.active, 1);
    assert!(
        g.keywords(bear).has(bolt_core::Keywords::FLYING),
        "seat 2's turn hasn't come yet"
    );
    run_to_turn(&mut g, 5);
    assert_eq!(g.active, 3 % n);
    assert!(
        !g.keywords(bear).has(bolt_core::Keywords::FLYING),
        "ended where seat 2's turn would have begun"
    );
}

#[test]
fn until_next_turn_of_left_player_3_seats() {
    until_next_turn_of_left_player(3);
}

#[test]
fn until_next_turn_of_left_player_4_seats() {
    until_next_turn_of_left_player(4);
}

/// p2-r7 (bugs-2p x lane MC): with no active player (CR 800.4j), an "each player" sacrifice in
/// APNAP order (`Who::ActivePlayer` then `Who::NonActivePlayers`) asks only the players still in
/// the game, starting with the next one in turn order.
fn fleshbag_with_no_active_player(n: usize) {
    let mut g = game(n, false);
    put(&mut g, 0, "Grizzly Bears");
    let bears: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    // Seat 1 blinks its Fleshbag Marauder at instant speed in the turn with no active player.
    let fleshbag = put(&mut g, 1, "Fleshbag Marauder");
    let eph = hand(&mut g, 1, "Ephemerate");
    g.concede(0);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::Cast(eph));
    act(&mut g, Action::Target(Target::Object(fleshbag)));
    let mut asked = Vec::new();
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        if let Some(p) = g.pending.player() {
            if !matches!(g.pending, Pending::Priority(_)) {
                asked.push(p);
            }
        }
        drive(&mut g);
        guard += 1;
        assert!(guard < 200, "the sacrifice never finished");
    }
    assert!(
        !asked.contains(&0),
        "the player who left is never asked: {asked:?}"
    );
    for (k, &b) in bears.iter().enumerate() {
        if k > 0 {
            assert_eq!(g.obj(b).zone, Zone::Graveyard, "seat {} sacrificed", k + 1);
        }
    }
    assert!(!g.is_over());
}

#[test]
fn fleshbag_with_no_active_player_3_seats() {
    fleshbag_with_no_active_player(3);
}

#[test]
fn fleshbag_with_no_active_player_4_seats() {
    fleshbag_with_no_active_player(4);
}
