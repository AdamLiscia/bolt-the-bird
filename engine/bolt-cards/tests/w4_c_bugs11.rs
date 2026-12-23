//! Lane bugs11: rules that were right for two players only. Engine in
//! bolt-core/src/game/w4c_bugs11.rs. Table helpers copied from w4_c_bugs8.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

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
    // No opening hands or draw: each test deals its own.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn named(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
}

/// Answers everything until the stack is empty: the first of `prefer` that's legal, else the first
/// legal action (nothing at priority). Returns who decided what, in order.
fn settle(g: &mut Game, prefer: &[Action]) -> Vec<(usize, Decision)> {
    let mut asked = Vec::new();
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = one_answer(g, prefer, &mut asked);
        act(g, a);
    }
    asked
}

fn one_answer(g: &Game, prefer: &[Action], asked: &mut Vec<(usize, Decision)>) -> Action {
    let l = g.legal_actions();
    if let (Pending::Decide(p), Some(d)) = (&g.pending, &g.decision) {
        asked.push((*p, d.clone()));
    }
    match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => prefer.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0]),
    }
}

// ---- Item 9: "each player" chains with a player gone from their start ----

/// A choice each player makes in turn for one "each player" effect.
fn seat_choice(d: &Decision) -> bool {
    matches!(
        d,
        Decision::SacrificeNontokenCreatureEach { .. }
            | Decision::EachSacrificesCreatureOrPlaneswalker { .. }
            | Decision::KeepNonlandOfType { .. }
            | Decision::KeepOne { .. }
            | Decision::VowCreature { .. }
            | Decision::SacrificeCreatureOrPlaneswalkerEach { .. }
            | Decision::BraidsOpponent { .. }
            | Decision::PayAnyAmountForTokens { .. }
    )
}

/// `settle` for one such effect: who chose, in order. Fails as soon as a player is asked a second
/// time: before the fix the chain went round the table until nobody had anything left to choose,
/// and then for ever inside one `apply` (no step limit of ours could stop that).
fn seats_asked(g: &mut Game, prefer: &[Action]) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::new();
    let mut asked = Vec::new();
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.pending, g.decision);
        if let (Pending::Decide(p), Some(d)) = (&g.pending, &g.decision) {
            if seat_choice(d) {
                assert!(!order.contains(p), "player {p} is asked twice: {order:?}");
                order.push(*p);
            }
        }
        let a = one_answer(g, prefer, &mut asked);
        act(g, a);
    }
    order
}

/// CR 800.4j, 101.4: the active player left during their turn. "Each player" goes from the next
/// player in turn order through the last one, once.
#[test]
fn each_player_goes_round_once_when_the_active_player_has_left() {
    for n in [3, 4] {
        for (card, k) in [
            ("Accursed Marauder", 0),
            ("Demon's Disciple", 0),
            ("Gaius van Baelsar", 1),
            ("Cataclysmic Gearhulk", 0),
        ] {
            let mut g = game_n(n);
            for p in 0..n {
                for _ in 0..3 {
                    put(&mut g, p, "Grizzly Bears");
                }
            }
            let it = put(&mut g, 1, card);
            let blink = hand(&mut g, 1, "Ephemerate");
            g.concede(0);
            assert_eq!(g.pending, Pending::Priority(1));
            act(&mut g, Action::Cast(blink));
            act(&mut g, Action::Target(obj(it)));
            let bear = g
                .creatures(1)
                .find(|&x| g.def_of(x).name == "Grizzly Bears")
                .unwrap();
            let order = seats_asked(&mut g, &[Action::Mode(k), Action::Pick(bear)]);
            assert_eq!(order, (1..n).collect::<Vec<_>>(), "{n} seats, {card}");
            let left = if card == "Cataclysmic Gearhulk" { 1 } else { 2 };
            for p in 1..n {
                assert_eq!(
                    named(&g, p, "Grizzly Bears"),
                    left,
                    "{n} seats, {card}, player {p}"
                );
            }
            assert!(!g.is_over());
        }
    }
}

#[test]
fn liege_of_the_hollows_asks_the_players_still_in_the_game() {
    for n in [3, 4] {
        let mut g = game_n(n);
        let liege = put(&mut g, 1, "Liege of the Hollows");
        let kill = hand(&mut g, 1, "Murder");
        g.concede(0);
        act(&mut g, Action::Cast(kill));
        act(&mut g, Action::Target(obj(liege)));
        let order = seats_asked(&mut g, &[Action::Amount(1)]);
        assert_eq!(order, (1..n).collect::<Vec<_>>(), "{n} seats");
        for p in 1..n {
            assert_eq!(named(&g, p, "Squirrel"), 1, "{n} seats, player {p}");
        }
    }
}

/// The caster, with whom these chains start, leaves while the next player is choosing: the players
/// after that one still choose, once each, and the effect ends.
#[test]
fn a_chain_ends_when_its_caster_leaves_during_it() {
    for n in [3, 4] {
        for card in ["Promise of Loyalty", "Single Combat", "Deadly Brew"] {
            let mut g = game_n(n);
            for p in 0..n {
                for _ in 0..3 {
                    put(&mut g, p, "Grizzly Bears");
                }
            }
            let c = hand(&mut g, 0, card);
            act(&mut g, Action::Cast(c));
            let mut guard = 0;
            while g.pending != Pending::Decide(1) {
                guard += 1;
                assert!(guard < 50, "{card}: {:?}", g.pending);
                let a = one_answer(&g, &[], &mut Vec::new());
                act(&mut g, a);
            }
            g.concede(0);
            let order = seats_asked(&mut g, &[]);
            assert_eq!(order, (1..n).collect::<Vec<_>>(), "{n} seats, {card}");
            let left = if card == "Deadly Brew" { 2 } else { 1 };
            for p in 1..n {
                assert_eq!(g.creatures(p).count(), left, "{n} seats, {card}, player {p}");
            }
            assert_eq!(g.permanents(0).count(), 0, "{card}: nothing of theirs comes back");
        }
    }
}

#[test]
fn braids_ends_when_its_controller_leaves_during_it() {
    for n in [3, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Braids, Arisen Nightmare");
        for p in 0..n {
            for _ in 0..3 {
                put(&mut g, p, "Grizzly Bears");
            }
        }
        let bear = g
            .creatures(0)
            .find(|&x| g.def_of(x).name == "Grizzly Bears")
            .unwrap();
        let mut guard = 0;
        while !matches!(g.decision, Some(Decision::BraidsOpponent { .. })) {
            guard += 1;
            assert!(guard < 300, "{:?}", g.pending);
            let a = one_answer(&g, &[Action::Pick(bear)], &mut Vec::new());
            act(&mut g, a);
        }
        assert_eq!(g.pending, Pending::Decide(1));
        g.concede(0);
        assert_eq!(seats_asked(&mut g, &[]), (1..n).collect::<Vec<_>>(), "{n} seats");
        assert!((1..n).all(|p| g.players[p].life == 40 || g.players[p].life == 38));
        assert!(!g.is_over());
    }
}

/// CR 103.5, 800.4k: the starting player concedes before the game begins. The others keep once
/// each, and the next player takes the first turn.
#[test]
fn the_game_begins_when_the_starting_player_has_left() {
    for n in [3, 4] {
        let plains = vec![cid("Plains"); 99];
        let decks: Vec<&[usize]> = vec![&plains; n];
        let cmd = [cid("Ms. Bumbleflower")];
        let cmds: Vec<&[usize]> = vec![&cmd; n];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmds, options, 7, 0);
        g.auto_pass = false;
        g.concede(0);
        let mut kept = Vec::new();
        while let Pending::Mulligan(p) = g.pending {
            assert!(!kept.contains(&p), "player {p} is asked twice");
            kept.push(p);
            act(&mut g, Action::Keep);
        }
        assert_eq!(kept, (1..n).collect::<Vec<_>>());
        assert_eq!((g.turn, g.active), (1, 1), "{n} seats");
    }
}
