//! Lane PC: Adam's Chaos deck (NL 44, Yidris), the cards lane PB parked (scripts/pg_p3_chaos2.rs;
//! engine pieces in game/lp_pc.rs).
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::Chosen;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each) at seat 0's first main phase on
/// turn 3, 5 of each basic land per seat; nothing is auto-passed. Libraries are Plains.
fn table_seeded(n: usize, multi_combat: bool, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; n];
    let cmds = [
        cid("Bello, Bard of the Brambles"),
        cid("Ms. Bumbleflower"),
        cid("Glarb, Calamity's Augur"),
        cid("Kaalia of the Vast"),
    ];
    let cm: Vec<&[usize]> = cmds[..n].iter().map(std::slice::from_ref).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, seed, 0);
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
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn table_n(n: usize, multi_combat: bool) -> Game {
    table_seeded(n, multi_combat, 7)
}

fn table() -> Game {
    table_n(2, false)
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0; // no summoning sickness
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Plays on until the stack is empty and nothing is being asked, answering with `f`.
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

/// Casts `c` (with `a`), then settles answering with `f`.
fn cast_with(g: &mut Game, a: Action, f: &mut dyn FnMut(&Game) -> Action) {
    act(g, a);
    settle(g, f);
}

/// Passes (no attacks or blocks, first answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..3000 {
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
    panic!("never got there: {:?} {:?}", g.pending, g.decision);
}

fn tap_all_creatures(g: &mut Game) {
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
}

/// To seat 0's declare-attackers (combat-lite at more seats: attacking `target`).
fn to_attacks(g: &mut Game, target: usize) {
    for _ in 0..50 {
        match (&g.pending, &g.decision) {
            (Pending::DeclareAttackers(_), _) => return,
            (Pending::Decide(_), Some(Decision::ChooseOpponent { .. })) => {
                act(g, Action::ChoosePlayer(target));
            }
            (Pending::Priority(_), _) => {
                act(g, Action::PassPriority);
            }
            _ => panic!("before attacks: {:?} {:?}", g.pending, g.decision),
        }
    }
    panic!("no attack step");
}

fn can_attack(g: &Game, c: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == c))
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == name)
        .collect()
}

/// Taps every land `p` controls except the first `keep` of each named basic.
fn leave_untapped(g: &mut Game, p: usize, keep: &[(&str, usize)]) {
    let mut left: Vec<(String, usize)> = keep.iter().map(|&(n, k)| (n.to_string(), k)).collect();
    for c in g.battlefield.clone() {
        if g.obj(c).controller != p || !g.types_of(c).land {
            continue;
        }
        let name = g.def_of(c).name.clone();
        let tap = match left.iter_mut().find(|e| e.0 == name && e.1 > 0) {
            Some(e) => {
                e.1 -= 1;
                false
            }
            None => true,
        };
        g.objects[c.0 as usize].tapped = tap;
    }
}

/// `p`'s turn `turn`, at its first main phase (answering anything with the first option).
fn turn_of(g: &mut Game, turn: u32, p: usize) {
    g.start_turn(turn, p);
    advance(g, |g| {
        g.step == Step::Main1 && g.active == p && g.items.is_empty()
    });
}

#[test]
fn every_pg_p3_chaos2_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_CHAOS2_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- random ----

/// Player 0 Bolts player 1 with Grip of Chaos out, in a game seeded `k`: the Bolt's
/// target once Grip's trigger has resolved.
fn grip_bolt(k: usize) -> Chosen {
    let mut g = table_seeded(2, false, k as u64);
    put(&mut g, 0, "Grip of Chaos");
    put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    // The Bolt, with Grip's trigger waiting to go on the stack above it.
    advance(&mut g, |g| g.items.len() == 2);
    assert_eq!(
        g.items[1].source,
        g.battlefield
            .iter()
            .copied()
            .find(|&x| g.def_of(x).name == "Grip of Chaos")
            .unwrap()
    );
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(
        g.items.len(),
        1,
        "the trigger resolved; its own entry has no target, so no loop"
    );
    g.items[0].targets[0]
}

#[test]
fn grip_of_chaos_reselects_a_single_target_at_random() {
    let picks: Vec<Chosen> = (0..24).map(grip_bolt).collect();
    for want in [Chosen::Player(0), Chosen::Player(1)] {
        assert!(picks.contains(&want), "{want:?} never came up: {picks:?}");
    }
    assert!(
        picks.iter().any(|c| matches!(c, Chosen::Object(..))),
        "the Bears too"
    );
    // A spell with no target doesn't trigger it.
    let mut g = table();
    put(&mut g, 0, "Grip of Chaos");
    let c = hand(&mut g, 0, "Night's Whisper");
    act(&mut g, Action::Cast(c));
    assert!(g.triggered.is_empty());
}

/// Risky Move under player 0's control as player 1's turn begins.
fn risky(k: usize) -> (Game, ObjId, ObjId) {
    let mut g = table_seeded(2, false, k as u64);
    let rm = put(&mut g, 0, "Risky Move");
    let bear = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    (g, rm, bear)
}

#[test]
fn risky_move_changes_hands_each_upkeep_and_flips_for_a_creature() {
    let mut kept = 0;
    let mut lost = 0;
    for k in 0..16 {
        let (g, rm, bear) = risky(k);
        assert_eq!(g.obj(rm).controller, 1, "the upkeep player gains control");
        match g.obj(bear).controller {
            1 => kept += 1,
            0 => lost += 1,
            q => panic!("{q}"),
        }
    }
    assert!(kept > 0 && lost > 0, "a coin: {kept} kept, {lost} lost");
}

#[test]
fn risky_move_asks_its_new_controller_to_choose_one_of_their_creatures() {
    let mut g = table();
    let rm = put(&mut g, 0, "Risky Move");
    let bear = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.decision, Some(Decision::PickOneOf { .. })));
    assert_eq!(g.pending, Pending::Decide(1));
    assert_eq!(g.legal_actions(), vec![Action::Pick(bear)]);
    assert_eq!(g.obj(rm).controller, 1);
}

#[test]
fn wild_evocation_plays_a_random_card_from_the_upkeep_players_hand() {
    // A land goes onto the battlefield.
    let mut g = table();
    put(&mut g, 0, "Wild Evocation");
    g.players[1].hand.clear();
    let forest = hand(&mut g, 1, "Forest");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    // A spell must be cast (no pass) and costs nothing.
    let mut g = table();
    put(&mut g, 0, "Wild Evocation");
    g.players[1].hand.clear();
    let bears = hand(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(g.pending, Pending::FreeCast(1));
    assert_eq!(g.legal_actions(), vec![Action::Cast(bears)]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    // Its own controller's upkeep too.
    let mut g = table();
    put(&mut g, 0, "Wild Evocation");
    g.players[0].hand.clear();
    let mine = hand(&mut g, 0, "Mountain");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}
