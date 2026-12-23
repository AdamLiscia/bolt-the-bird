//! Push 4 core, lane bugs105: a concession while someone is asked, with more than two players. Jinnie Fay's
//! question (game/lp_jn.rs) leaves nothing behind when the asked player has left; and what the engine did
//! before is right: a resolving spell or ability whose controller leaves is finished (CR 608.2m) without the
//! leaver's own part, and priority goes to the right player. Helpers copied from mp_md.rs.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, PlayerId, Step, Target, Zone};
use common::act;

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
    while g.step != Step::Main1 || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(&mut g, a);
    }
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

/// Passes, targeting `at`, until a player is asked something.
fn to_question(g: &mut Game, at: Option<ObjId>) {
    for _ in 0..100 {
        let a = match (g.pending, at) {
            (Pending::Decide(_), _) => return,
            (Pending::ChooseTarget(_), Some(x)) => Action::Target(Target::Object(x)),
            (Pending::Priority(_), _) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
    panic!("nobody is asked: {:?}", g.pending);
}

/// The first answer to everything asked, until someone has priority: who was asked, in order.
fn answers(g: &mut Game) -> Vec<PlayerId> {
    let mut who = Vec::new();
    for _ in 0..100 {
        let Pending::Decide(p) = g.pending else {
            assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
            assert!(g.resolving.is_none(), "it finished");
            return who;
        };
        who.push(p);
        let a = g.legal_actions()[0];
        act(g, a);
    }
    panic!("asked for ever");
}

/// Nothing to do but pass, up to seat 0's second main phase.
fn to_main2(g: &mut Game) {
    for _ in 0..200 {
        if g.step == Step::Main2 && g.pending == Pending::Priority(0) && g.items.is_empty() {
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
    panic!("stuck at {:?}", g.pending);
}

fn creatures(g: &Game, p: PlayerId) -> usize {
    g.creatures(p).count()
}

fn two_bears(g: &mut Game, seats: std::ops::Range<usize>) {
    for p in seats {
        put(g, p, "Grizzly Bears");
        put(g, p, "Grizzly Bears");
    }
}

// ---- the controller leaves while another player is asked: right already ----

/// CR 608.2m: "If an instant spell, sorcery spell, or ability that can legally resolve leaves the stack once
/// it starts to resolve, it will continue to resolve fully." The active player's ability: the others each
/// still sacrifice, and the next player in turn order has priority (CR 800.4j).
#[test]
fn an_ability_goes_on_when_its_controller_leaves() {
    for n in [3, 4] {
        let mut g = table(n);
        two_bears(&mut g, 1..n);
        let c = hand(&mut g, 0, "Fleshbag Marauder"); // seat 0's only creature
        act(&mut g, Action::Cast(c));
        to_question(&mut g, None);
        assert_eq!(g.pending, Pending::Decide(1), "{n} seats");
        g.concede(0);
        assert_eq!(answers(&mut g), (1..n).collect::<Vec<_>>(), "{n} seats");
        for p in 1..n {
            assert_eq!(creatures(&g, p), 1, "{n} seats, seat {p}");
        }
        assert_eq!(g.pending, Pending::Priority(1), "{n} seats");
        assert!(!g.is_over());
    }
}

/// Another player's ability in seat 0's turn: its controller, who would be asked next, isn't, and the active
/// player has priority.
#[test]
fn the_controller_who_left_is_not_asked() {
    for n in [3, 4] {
        let mut g = table(n);
        let fleshbag = put(&mut g, 1, "Fleshbag Marauder");
        two_bears(&mut g, 0..n);
        let e = hand(&mut g, 1, "Ephemerate");
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(e));
        to_question(&mut g, Some(fleshbag));
        assert_eq!(
            g.pending,
            Pending::Decide(0),
            "{n} seats: the active player first"
        );
        g.concede(1);
        let asked: Vec<PlayerId> = (0..n).filter(|&p| p != 1).collect();
        assert_eq!(answers(&mut g), asked, "{n} seats");
        for p in asked {
            assert_eq!(creatures(&g, p), 1, "{n} seats, seat {p}");
        }
        assert_eq!(creatures(&g, 1), 0);
        assert_eq!(g.pending, Pending::Priority(0), "{n} seats");
    }
}

/// A spell, whose card leaves with its owner: "Each other player discards a card. You draw a card for each
/// card discarded this way." They discard, and nobody draws.
#[test]
fn a_spell_goes_on_when_its_controller_leaves() {
    for n in [3, 4] {
        let mut g = table(n);
        for p in 1..n {
            hand(&mut g, p, "Grizzly Bears");
            hand(&mut g, p, "Plains");
        }
        let held: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
        let c = hand(&mut g, 0, "Syphon Mind");
        act(&mut g, Action::Cast(c));
        to_question(&mut g, None);
        assert_eq!(g.pending, Pending::Decide(1), "{n} seats");
        g.concede(0);
        assert_eq!(answers(&mut g), (1..n).collect::<Vec<_>>(), "{n} seats");
        for p in 1..n {
            assert_eq!(g.players[p].hand.len(), held[p] - 1, "{n} seats, seat {p}");
        }
        assert_eq!(g.obj(c).zone, Zone::Left);
        assert!(g.players[0].hand.is_empty(), "{n} seats: no card for who left");
        assert_eq!(g.pending, Pending::Priority(1), "{n} seats");
    }
}

// ---- Jinnie Fay's question ----

const JINNIE: &str = "Jinnie Fay, Jetmir's Second";

fn token_def(g: &Game, name: &str) -> usize {
    let mut all = g.defs.iter();
    all.position(|d| d.token && d.name == name).expect(name)
}

fn tokens(g: &Game, p: PlayerId, name: &str) -> usize {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == name)
        .count()
}

fn asks_jinnie(g: &Game, p: PlayerId) -> bool {
    g.pending == Pending::Decide(p) && matches!(g.decision, Some(Decision::LpJnTokensInstead { .. }))
}

/// Seat `p` has Jinnie Fay, and a Treasure made outside a resolution waits for her question.
fn treasure_waits(g: &mut Game, p: PlayerId) {
    put(g, p, JINNIE);
    let defs = (token_def(g, "Cat"), token_def(g, "Dog"));
    let t = g.add_card(p, token_def(g, "Treasure"), Zone::Battlefield);
    g.lpjn.held.retain(|h| h.0 != t);
    g.lpjn.held.push((t, Zone::Gone, p, defs));
}

/// Seat 0 casts Big Score with Jinnie Fay: the question comes in the middle, and the spell finishes.
fn big_score_finishes(g: &mut Game) {
    put(g, 0, JINNIE);
    let (spell, cost) = (hand(g, 0, "Big Score"), hand(g, 0, "Plains"));
    act(g, Action::CastWith(spell, cost));
    to_question(g, None);
    assert!(asks_jinnie(g, 0));
    act(g, Action::Mode(1));
    assert!(g.resolving.is_none(), "the spell finished");
    assert_eq!(g.obj(spell).zone, Zone::Graveyard);
    assert_eq!(tokens(g, 0, "Cat"), 2);
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Outside a resolution, the asked player concedes: priority goes where it was going, and nothing is left
/// behind that a later question would act on.
#[test]
fn a_concession_leaves_no_priority_behind() {
    for n in [3, 4] {
        let mut g = table(n);
        treasure_waits(&mut g, 2);
        act(&mut g, Action::PassPriority);
        assert!(asks_jinnie(&g, 2), "{n} seats: {:?}", g.pending);
        g.concede(2);
        assert_eq!(g.pending, Pending::Priority(1), "{n} seats: seat 0 had passed");
        assert!(g.lpjn.then.is_none() && g.lpjn.held.is_empty(), "{n} seats");
        to_main2(&mut g);
        big_score_finishes(&mut g);
    }
}

/// Two players' tokens wait: the second is asked when the first has left, and priority goes to the next
/// player after the one who was to have it, who has left too.
#[test]
fn the_next_players_tokens_are_still_asked_about() {
    for n in [3, 4] {
        let mut g = table(n);
        treasure_waits(&mut g, 1);
        treasure_waits(&mut g, 2);
        act(&mut g, Action::PassPriority);
        assert!(asks_jinnie(&g, 1), "{n} seats: {:?}", g.pending);
        g.concede(1);
        assert!(asks_jinnie(&g, 2), "{n} seats: {:?}", g.pending);
        act(&mut g, Action::Mode(1));
        assert_eq!((tokens(&g, 2, "Cat"), tokens(&g, 2, "Treasure")), (1, 0));
        assert_eq!(g.pending, Pending::Priority(2), "{n} seats");
        assert!(g.lpjn.then.is_none(), "{n} seats");
        to_main2(&mut g);
        big_score_finishes(&mut g);
    }
}

/// In the middle of a resolution: Beast Within gives seat 2 the token. Its effect goes on without them.
#[test]
fn the_asked_player_leaves_during_a_resolution() {
    for n in [3, 4] {
        for waiting in [None, Some(0), Some(2)] {
            let mut g = table(n);
            put(&mut g, 2, JINNIE);
            let ring = put(&mut g, 2, "Sol Ring");
            let c = hand(&mut g, 0, "Beast Within");
            act(&mut g, Action::Cast(c));
            to_question(&mut g, Some(ring));
            assert!(asks_jinnie(&g, 2), "{n} seats");
            if let Some(p) = waiting {
                g.lpjn.stashed.push((p, Decision::May)); // a question that waits for this one
            }
            g.concede(2);
            let asked = if waiting == Some(0) { vec![0] } else { vec![] };
            assert_eq!(answers(&mut g), asked, "{n} seats, {waiting:?}: not of who left");
            assert_eq!(g.pending, Pending::Priority(0), "{n} seats");
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
            assert!(g.lpjn.held.is_empty() && g.lpjn.stashed.is_empty());
        }
    }
}

/// The player whose question waited leaves while Jinnie Fay's is open: it's dropped, and the rest goes on.
#[test]
fn a_waiting_question_of_who_left_is_dropped() {
    for n in [3, 4] {
        let mut g = table(n);
        put(&mut g, 2, JINNIE);
        let ring = put(&mut g, 2, "Sol Ring");
        let c = hand(&mut g, 0, "Beast Within");
        act(&mut g, Action::Cast(c));
        to_question(&mut g, Some(ring));
        g.lpjn.stashed.push((1, Decision::May));
        g.concede(1);
        assert!(asks_jinnie(&g, 2), "{n} seats");
        act(&mut g, Action::Mode(2));
        assert!(g.resolving.is_none(), "{n} seats");
        assert_eq!(g.pending, Pending::Priority(0), "{n} seats");
        assert_eq!(tokens(&g, 2, "Dog"), 1, "{n} seats");
        assert!(g.lpjn.stashed.is_empty());
    }
}
