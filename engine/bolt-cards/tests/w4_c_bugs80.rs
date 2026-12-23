//! Push 4 core, lane bugs80: a player leaves the game while targets are being chosen (CR 800.4a,
//! `Game::w4b80_choice_ceases` in game/seats.rs). The live card is Confusion in the Ranks, whose
//! ability another player chooses for.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, StackKind, Step, Target, Zone};
use common::{act, obj};

const CONFUSION: &str = "Confusion in the Ranks";
const BEAR: &str = "Grizzly Bears";

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// `n` seats with five of each basic land, at seat 0's first main phase on turn 3.
fn table(n: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; n];
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<usize> = (0..n).map(|p| cid(names[p % 2])).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(std::slice::from_ref).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    play_until(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Passes, attacks and blocks with nothing, and gives the first legal answer to anything else.
fn play_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..2000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// A Serra Angel enters under seat `q`, who is asked for the target of the Confusions in play.
fn angel_enters(g: &mut Game, q: usize) -> ObjId {
    let angel = g.add_card(q, cid("Serra Angel"), Zone::Hand);
    g.move_card(angel, Zone::Battlefield);
    act(g, Action::PassPriority);
    assert_eq!(g.pending, Pending::ChooseTarget(q));
    angel
}

/// Nothing is left of the choice, somebody still in the game has priority, and the game goes on into
/// the turn after the next.
fn goes_on(g: &mut Game) {
    assert!(g.choosing.is_none() && g.decision.is_none() && g.pending_copies.is_empty());
    assert!(g.items.is_empty() && g.triggered.is_empty(), "{:?}", g.items);
    let Pending::Priority(p) = g.pending else {
        panic!("{:?}", g.pending);
    };
    assert!(!g.has_left(p));
    let turn = g.turn;
    play_until(g, |g| g.turn == turn + 2);
}

fn controller(g: &Game, x: ObjId) -> usize {
    g.obj(x).controller
}

#[test]
fn the_controller_leaves_while_another_player_chooses_the_target() {
    // With three seats two players go on; `c` is the active player or another one.
    for n in [3, 4] {
        for c in [0, 1] {
            let q = n - 1;
            let mut g = table(n);
            let confusion = put(&mut g, c, CONFUSION);
            let bears = put(&mut g, 1 - c, BEAR);
            let angel = angel_enters(&mut g, q);
            assert_eq!(g.choosing.as_ref().map(|k| k.item.controller), Some(c));
            g.concede(c);
            assert!(!g.is_over());
            assert_eq!(g.obj(confusion).zone, Zone::Left);
            goes_on(&mut g);
            // The ability is gone (CR 800.4d): nothing was exchanged.
            assert_eq!(
                (controller(&g, angel), controller(&g, bears)),
                (q, 1 - c),
                "{n} seats"
            );
        }
    }
}

#[test]
fn another_players_ability_still_asks_and_resolves() {
    for n in [3, 4] {
        let q = n - 1;
        let mut g = table(n);
        put(&mut g, 0, CONFUSION);
        put(&mut g, 1, CONFUSION);
        let bears = [put(&mut g, 0, BEAR), put(&mut g, 1, BEAR)];
        let angel = angel_enters(&mut g, q);
        let c = g.choosing.as_ref().map(|k| k.item.controller).expect("choosing");
        let other = 1 - c;
        g.concede(c);
        assert_eq!(g.pending, Pending::ChooseTarget(q));
        assert_eq!(g.choosing.as_ref().map(|k| k.item.controller), Some(other));
        act(&mut g, Action::Target(obj(bears[other])));
        assert_eq!(g.items.len(), 1);
        play_until(&mut g, |g| g.items.is_empty());
        assert_eq!((controller(&g, angel), controller(&g, bears[other])), (other, q));
        goes_on(&mut g);
    }
}

#[test]
fn the_player_choosing_leaves() {
    for n in [3, 4] {
        for c in [0, 1] {
            let q = n - 1;
            let mut g = table(n);
            let confusion = put(&mut g, c, CONFUSION);
            let bears = put(&mut g, 1 - c, BEAR);
            let angel = angel_enters(&mut g, q);
            g.concede(q);
            goes_on(&mut g);
            assert_eq!(g.obj(angel).zone, Zone::Left);
            assert_eq!((controller(&g, confusion), controller(&g, bears)), (c, 1 - c));
        }
    }
}

#[test]
fn somebody_else_leaves_and_the_choice_stays() {
    let mut g = table(4);
    put(&mut g, 0, CONFUSION);
    let bears = put(&mut g, 0, BEAR);
    let angel = angel_enters(&mut g, 3);
    g.concede(2);
    assert_eq!(g.pending, Pending::ChooseTarget(3));
    act(&mut g, Action::Target(obj(bears)));
    play_until(&mut g, |g| g.items.is_empty());
    assert_eq!((controller(&g, angel), controller(&g, bears)), (0, 3));
    goes_on(&mut g);
}

#[test]
fn two_seats_choose_as_before_and_a_concession_ends_the_game() {
    let board = || {
        let mut g = table(2);
        put(&mut g, 0, CONFUSION);
        let bears = put(&mut g, 0, BEAR);
        let angel = angel_enters(&mut g, 1);
        (g, bears, angel)
    };
    // The game goes on: the opponent chooses and the two are exchanged.
    let (mut g, bears, angel) = board();
    act(&mut g, Action::Target(obj(bears)));
    play_until(&mut g, |g| g.items.is_empty());
    assert_eq!((controller(&g, angel), controller(&g, bears)), (0, 1));
    goes_on(&mut g);
    for p in [0, 1] {
        let (mut g, ..) = board();
        g.concede(p);
        assert!(g.is_over());
        assert_eq!(g.pending, Pending::GameOver);
    }
}

#[test]
fn a_spell_whose_caster_leaves_while_choosing_its_target() {
    for n in [3, 4] {
        let mut g = table(n);
        let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
        act(&mut g, Action::Cast(bolt));
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        g.concede(0);
        assert_eq!((g.obj(bolt).zone, g.pending), (Zone::Left, Pending::Priority(1)));
        goes_on(&mut g);
        assert!((1..n).all(|p| g.players[p].life == 40));
    }
}

#[test]
fn copies_waiting_for_their_targets_cease_to_exist_too() {
    for n in [3, 4] {
        let mut g = table(n);
        for _ in 0..2 {
            let stone = g.add_card(0, cid("Mind Stone"), Zone::Hand);
            act(&mut g, Action::Cast(stone));
            play_until(&mut g, |g| g.items.is_empty());
        }
        let shot = g.add_card(0, cid("Grapeshot"), Zone::Hand);
        act(&mut g, Action::Cast(shot));
        act(&mut g, Action::Target(Target::Player(1)));
        // Storm: two copies, the first choosing its target while the second waits.
        let copying = |g: &Game| {
            let first = g.choosing.as_ref();
            first.is_some_and(|c| c.item.kind == StackKind::SpellCopy) && g.pending_copies.len() == 1
        };
        play_until(&mut g, copying);
        g.concede(0);
        goes_on(&mut g);
        assert!((1..n).all(|p| g.players[p].life == 40));
    }
}
