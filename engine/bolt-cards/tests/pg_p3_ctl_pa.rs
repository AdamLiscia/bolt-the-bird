//! Lane PA on lane PC's turn control (CR 722): Mindslaver and Emrakul, the Promised End
//! (scripts/pg_p3_ctl_pa.rs; engine pieces in game/pa_ctl.rs and game/lp_pc_l.rs).
#![allow(dead_code, unused_imports)]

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

/// Passes through the rest of the turn under way, checking who answers at every choice (CR 722.2).
fn turn_checking(g: &mut Game, controller: Option<usize>) -> usize {
    let t = g.turn;
    let active = g.active;
    for _ in 0..3000 {
        if g.turn != t {
            return active;
        }
        let p = g.pending.player().unwrap();
        let want = if p == active { controller.unwrap_or(p) } else { p };
        assert_eq!(
            g.chooser(),
            Some(want),
            "turn {} {:?} step {:?}",
            g.turn,
            g.pending,
            g.step
        );
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("turn didn't end");
}

fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let t = Action::Target(Target::Player(q));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    }
}

#[test]
fn mindslaver_controls_the_target_players_next_turn() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = table_n(n, n > 2);
        let ms = put(&mut g, 0, "Mindslaver");
        act(&mut g, Action::Activate(ms, 0));
        act(&mut g, Action::Target(Target::Player(q)));
        settle(&mut g, &mut first);
        assert_eq!(g.obj(ms).zone, Zone::Graveyard, "sacrificed");
        assert_eq!(turn_checking(&mut g, None), 0);
        for t in 1..n {
            let controller = (t == q).then_some(0);
            assert_eq!(turn_checking(&mut g, controller), t, "{n} seats");
        }
        for t in 0..n {
            assert_eq!(turn_checking(&mut g, None), t, "used up");
        }
    }
}

#[test]
fn mindslaver_needs_four_mana_and_untaps_nothing_on_yourself() {
    let mut g = table();
    let ms = put(&mut g, 0, "Mindslaver");
    act(&mut g, Action::Activate(ms, 0));
    act(&mut g, Action::Target(Target::Player(0)));
    settle(&mut g, &mut first);
    assert_eq!(turn_checking(&mut g, None), 0);
    assert_eq!(turn_checking(&mut g, None), 1);
    assert_eq!(
        turn_checking(&mut g, None),
        0,
        "controlling yourself changes nothing"
    );
}

/// Taps all but `k` of seat 0's lands.
fn leave_untapped(g: &mut Game, k: usize) {
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for (i, x) in lands.into_iter().enumerate() {
        g.objects[x.0 as usize].tapped = i >= k;
    }
}

#[test]
fn emrakul_costs_one_less_per_card_type_in_your_graveyard() {
    let mut g = table();
    let e = hand(&mut g, 0, "Emrakul, the Promised End");
    leave_untapped(&mut g, 9);
    assert!(!g.legal_actions().contains(&Action::Cast(e)));
    for c in ["Forest", "Grizzly Bears", "Lightning Bolt", "Sol Ring"] {
        grave(&mut g, 0, c);
    }
    assert!(g.legal_actions().contains(&Action::Cast(e)), "13 - 4 = 9");
    grave(&mut g, 1, "Wrath of God"); // theirs doesn't count
    leave_untapped(&mut g, 8);
    assert!(!g.legal_actions().contains(&Action::Cast(e)));
}

#[test]
fn emrakul_controls_an_opponents_next_turn_then_they_take_an_extra_turn() {
    for (n, q) in [(2, 1), (4, 3)] {
        let mut g = table_n(n, n > 2);
        let e = hand(&mut g, 0, "Emrakul, the Promised End");
        act(&mut g, Action::Cast(e));
        assert!(
            !g.legal_actions().contains(&Action::Target(Target::Player(0))),
            "target opponent"
        );
        settle(&mut g, &mut target_player(q));
        assert_eq!(g.obj(e).zone, Zone::Battlefield);
        assert_eq!(turn_checking(&mut g, None), 0);
        for t in 1..q {
            assert_eq!(turn_checking(&mut g, None), t);
        }
        assert_eq!(turn_checking(&mut g, Some(0)), q, "{n} seats: controlled");
        assert_eq!(
            turn_checking(&mut g, None),
            q,
            "{n} seats: the extra turn, their own"
        );
        for t in (q + 1)..n {
            assert_eq!(turn_checking(&mut g, None), t);
        }
        assert_eq!(turn_checking(&mut g, None), 0);
    }
}

#[test]
fn emrakul_has_protection_from_instants() {
    let mut g = table();
    let e = put(&mut g, 0, "Emrakul, the Promised End");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 1, "Lightning Bolt");
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    act(&mut g, Action::Cast(b));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Object(bears))));
    assert!(!l.contains(&Action::Target(Target::Object(e))));
}

#[test]
fn every_control_card_is_supported() {
    for name in ["Mindslaver", "Emrakul, the Promised End"] {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}
