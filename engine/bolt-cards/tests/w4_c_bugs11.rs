//! Lane bugs11: rules that were right for two players only. Engine in
//! bolt-core/src/game/w4c_bugs11.rs. Table helpers copied from w4_c_bugs8.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Event, Game, ObjId, Pending, Step, Target, Zone};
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

// ---- Item 1: "until the end of your next turn" and "until your next turn" ----

/// Player `p`'s main phase on turn `turn`, reached by playing on.
fn main_of(g: &mut Game, turn: u32, p: usize) {
    advance(g, |g| {
        g.turn == turn && g.step == Step::Main1 && g.pending == Pending::Priority(p) && g.items.is_empty()
    });
    assert_eq!(g.active, p, "turn {turn}");
}

/// Exiles `bolt` (on top of player 0's library or in their hand) with `card`.
fn exile_with(g: &mut Game, card: &str, bolt: ObjId) {
    let prefer = [Action::Discard(bolt), Action::Pick(bolt), Action::Yes];
    match card {
        "Moonstone, Harsh Mistress" => {
            put(g, 0, card);
            let loot = hand(g, 0, "Faithless Looting");
            act(g, Action::Cast(loot));
        }
        "End-Blaze Epiphany" => {
            let bears = put(g, 1, "Grizzly Bears");
            let c = hand(g, 0, card);
            act(g, Action::CastX(c, 2));
            act(g, Action::Target(obj(bears)));
        }
        "Riverwheel Sweep" => {
            let bears = put(g, 1, "Grizzly Bears");
            let c = hand(g, 0, card);
            act(g, Action::Cast(c));
            act(g, Action::Target(obj(bears)));
        }
        "Commune with Lava" => {
            let c = hand(g, 0, card);
            act(g, Action::CastX(c, 2));
        }
        _ => {
            let c = hand(g, 0, card);
            act(g, Action::Cast(c));
        }
    }
    settle(g, &prefer);
    assert_eq!(g.obj(bolt).zone, Zone::Exile, "{card}");
}

/// CR 611.2c. On your turn 3 with `n` players, your next turn is turn 3 + `n`. (Two players: turn
/// 5, as before.) Reckless Impulse was already right (`Effect::ExileTopToPlayAll`).
///
/// Not covered, a known gap: the last turn is worked out as the effect begins, so an extra turn
/// added later, or a player who leaves later, moves your next turn but not the end of the effect.
#[test]
fn until_the_end_of_your_next_turn_lasts_through_that_turn() {
    for n in [2, 3, 4] {
        for card in [
            "Reckless Impulse",
            "Commune with Lava",
            "Riverwheel Sweep",
            "Moonstone, Harsh Mistress",
            "End-Blaze Epiphany",
        ] {
            let mut g = game_n(n);
            library(&mut g, 0, "Plains");
            let bolt = library(&mut g, 0, "Lightning Bolt");
            exile_with(&mut g, card, bolt);
            let last = 3 + n as u32;
            assert_eq!(g.obj(bolt).playable, Some((0, last)), "{n} seats, {card}");
            main_of(&mut g, last, 0);
            assert!(
                g.legal_actions().contains(&Action::Cast(bolt)),
                "{n} seats, {card}"
            );
            advance(&mut g, |g| {
                g.turn == last + 1 && g.pending == Pending::Priority(0)
            });
            assert!(
                !g.legal_actions().contains(&Action::Cast(bolt)),
                "{n} seats, {card}"
            );
        }
    }
}

/// The same on another player's turn, and with a player already gone.
#[test]
fn your_next_turn_from_another_players_turn_and_past_a_player_who_left() {
    for (n, gone, last) in [(2, None, 5), (4, None, 7), (4, Some(2), 6), (4, Some(1), 7)] {
        let mut g = game_n(n);
        advance(&mut g, |g| {
            g.turn == 4 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        if let Some(q) = gone {
            g.concede(q);
        }
        if g.pending != Pending::Priority(0) {
            advance(&mut g, |g| g.pending == Pending::Priority(0));
        }
        assert_eq!(g.turn, 4);
        library(&mut g, 0, "Plains");
        let bolt = library(&mut g, 0, "Lightning Bolt");
        exile_with(&mut g, "Commune with Lava", bolt);
        assert_eq!(g.obj(bolt).playable, Some((0, last)), "{n} seats, {gone:?} left");
    }
}

#[test]
fn single_combat_stops_every_player_until_the_end_of_your_next_turn() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears: Vec<ObjId> = (0..n).map(|p| hand(&mut g, p, "Grizzly Bears")).collect();
        let c = hand(&mut g, 0, "Single Combat");
        act(&mut g, Action::Cast(c));
        settle(&mut g, &[]);
        for k in 1..=n {
            let p = k % n;
            main_of(&mut g, 3 + k as u32, p);
            assert!(
                !g.legal_actions().contains(&Action::Cast(bears[p])),
                "{n} seats, player {p}"
            );
        }
        main_of(&mut g, 4 + n as u32, 1);
        assert!(g.legal_actions().contains(&Action::Cast(bears[1])), "{n} seats");
    }
}

#[test]
fn jace_shrinks_a_creature_until_your_next_turn() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = game_n(n);
        let jace = put(&mut g, 0, "Jace, the Perfected Mind");
        let bears = put(&mut g, foe, "Grizzly Bears");
        act(&mut g, Action::Loyalty(jace, 0));
        act(&mut g, Action::Target(obj(bears)));
        settle(&mut g, &[]);
        for k in 0..n as u32 {
            advance(&mut g, |g| g.turn == 3 + k && g.step == Step::Main1);
            assert_eq!(g.power(bears), -1, "{n} seats, turn {}", g.turn);
        }
        advance(&mut g, |g| g.turn == 3 + n as u32);
        assert_eq!(g.power(bears), 2, "{n} seats: your next turn began");
    }
}

// ---- Item 2: echo ----

/// Plays on to `p`'s main phase on turn `turn`, paying whatever is asked; whether `p` was asked
/// for echo there.
fn echo_asked(g: &mut Game, turn: u32, p: usize) -> bool {
    let mut asked = false;
    let mut guard = 0;
    while g.turn < turn || g.step != Step::Main1 {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        if matches!(g.decision, Some(Decision::PayUpkeep { .. })) {
            assert_eq!((g.turn, g.pending), (turn, Pending::Decide(p)), "only then");
            asked = true;
        }
        let a = one_answer(g, &[Action::Yes], &mut Vec::new());
        act(g, a);
    }
    asked
}

/// CR 702.30a: at your upkeep, if it came under your control since the beginning of your last
/// upkeep. Once, at your next upkeep, however many players there are.
#[test]
fn echo_is_due_once_at_your_next_upkeep() {
    for n in [2, 3, 4] {
        let k = n as u32;
        let mut g = game_n(n);
        let marshal = hand(&mut g, 0, "Mogg War Marshal");
        act(&mut g, Action::Cast(marshal));
        settle(&mut g, &[]);
        assert!(echo_asked(&mut g, 3 + k, 0), "{n} seats: turn {}", 3 + k);
        assert_eq!(g.obj(marshal).zone, Zone::Battlefield, "paid");
        assert!(!echo_asked(&mut g, 3 + 2 * k, 0), "{n} seats: turn {}", 3 + 2 * k);
        assert_eq!(g.obj(marshal).zone, Zone::Battlefield);
    }
}

/// It came under its new controller's control since their last upkeep, so they pay too. A player
/// who has left takes no turn, and doesn't put it off.
#[test]
fn echo_is_due_again_after_a_change_of_control() {
    for (n, foe, gone) in [(2, 1, None), (4, 2, None), (4, 2, Some(3))] {
        let mut g = game_n(n);
        let marshal = put(&mut g, 0, "Mogg War Marshal");
        let give = hand(&mut g, 0, "Donate");
        if let Some(q) = gone {
            g.concede(q);
        }
        act(&mut g, Action::Cast(give));
        act(&mut g, Action::Target(Target::Player(foe)));
        act(&mut g, Action::Target(obj(marshal)));
        settle(&mut g, &[]);
        assert_eq!(g.obj(marshal).controller, foe);
        let (first, lap) = (3 + foe as u32, g.live_players() as u32);
        assert!(echo_asked(&mut g, first, foe), "{n} seats: turn {first}");
        assert!(
            !echo_asked(&mut g, first + lap, foe),
            "{n} seats: turn {}",
            first + lap
        );
        assert_eq!(g.obj(marshal).zone, Zone::Battlefield);
    }
}

// ---- Item 3: creatures on the battlefield ----

#[test]
fn a_wrath_costs_less_for_each_players_creatures() {
    for (n, gone, cost) in [(2, None, 5), (4, None, 1), (4, Some(3), 3)] {
        for card in ["Blasphemous Act", "Vanquish the Horde"] {
            let mut g = game_n(n);
            for p in 0..n {
                put(&mut g, p, "Grizzly Bears");
                put(&mut g, p, "Grizzly Bears");
            }
            if let Some(q) = gone {
                g.concede(q);
            }
            let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
            let c = hand(&mut g, 0, card);
            let before = untapped(&g);
            act(&mut g, Action::Cast(c));
            // {8}{R}, or {6}{W}{W}, less {1} for each creature (never below the colored part).
            let cost = if card == "Blasphemous Act" {
                cost
            } else {
                (cost - 1).max(2)
            };
            assert_eq!(before - untapped(&g), cost, "{n} seats, {gone:?} left, {card}");
        }
    }
}

// ---- Item 5: the number of opponents ----

#[test]
fn a_number_of_opponents_counts_the_ones_still_in_the_game() {
    for (n, gone, opponents) in [(2, None, 1), (3, None, 2), (4, None, 3), (4, Some(1), 2)] {
        for (card, token) in [("Ethereal Investigator", "Clue"), ("Chittering Witch", "Rat")] {
            let mut g = game_n(n);
            if let Some(q) = gone {
                g.concede(q);
            }
            let c = hand(&mut g, 0, card);
            act(&mut g, Action::Cast(c));
            settle(&mut g, &[]);
            assert_eq!(named(&g, 0, token), opponents, "{n} seats, {gone:?} left, {card}");
        }
    }
}

/// "Whenever you draw your second card each turn, create a 1/1 white Spirit": one, always.
#[test]
fn ethereal_investigator_still_makes_one_spirit() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Ethereal Investigator");
        let c = hand(&mut g, 0, "Faithless Looting");
        act(&mut g, Action::Cast(c));
        settle(&mut g, &[]);
        assert_eq!(named(&g, 0, "Spirit"), 1, "{n} seats");
    }
}

/// Attacks each `(attacker, player)`, unblocked, and plays on to the second main phase.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn tymna_pays_and_draws_for_each_opponent_dealt_combat_damage() {
    // Whom Tymna and two Bears attack; how many players that is.
    let cases: [(usize, &[usize], usize); 5] = [
        (2, &[1, 1, 1], 1),
        (4, &[1, 2, 3], 3),
        (4, &[2, 2, 3], 2),
        (4, &[3, 3, 3], 1),
        (3, &[2, 1], 2),
    ];
    for (n, whom, x) in cases {
        let mut g = multi(n);
        let mut team = vec![put(&mut g, 0, "Tymna the Weaver")];
        team.extend((1..whom.len()).map(|_| put(&mut g, 0, "Grizzly Bears")));
        let attacks: Vec<(ObjId, usize)> = team.into_iter().zip(whom.iter().copied()).collect();
        attack(&mut g, &attacks);
        let (life, cards) = (g.players[0].life, g.players[0].hand.len());
        settle(&mut g, &[Action::Yes]);
        assert_eq!(g.players[0].life, life - x as i32, "{n} seats, {whom:?}");
        assert_eq!(g.players[0].hand.len(), cards + x, "{n} seats, {whom:?}");
    }
}

#[test]
fn tymna_does_nothing_when_no_opponent_was_dealt_combat_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Tymna the Weaver");
        advance(&mut g, |g| g.step == Step::Main2);
        let cards = g.players[0].hand.len();
        assert!(settle(&mut g, &[Action::Yes]).is_empty());
        assert_eq!(
            (g.players[0].life, g.players[0].hand.len()),
            (40, cards),
            "{n} seats"
        );
    }
}

// ---- Item 4: "if a player lost 4 or more life this turn" ----

#[test]
fn yshtola_looks_at_every_player() {
    for (n, foe, gone) in [
        (2, 1, false),
        (4, 1, false),
        (4, 2, false),
        (4, 3, false),
        (4, 2, true),
    ] {
        for bolts in [1, 2] {
            let mut g = game_n(n);
            put(&mut g, 0, "Y'shtola, Night's Blessed");
            for _ in 0..bolts {
                let c = hand(&mut g, 0, "Lightning Bolt");
                act(&mut g, Action::Cast(c));
                act(&mut g, Action::Target(Target::Player(foe)));
                settle(&mut g, &[]);
            }
            if gone {
                g.concede(foe); // they lost the life this turn all the same
            }
            let cards = g.players[0].hand.len();
            advance(&mut g, |g| g.turn == 4);
            let drawn = usize::from(bolts == 2);
            assert_eq!(
                g.players[0].hand.len(),
                cards + drawn,
                "{n} seats, player {foe}, {bolts} bolts, gone: {gone}"
            );
        }
    }
}

// ---- Item 6: creatures attacking you ----

/// On turn 4 player 1 attacks: two creatures attack player 0, one attacks player 0's planeswalker
/// and, with more players, two attack player 2. Returns them in that order, at player 0's first
/// priority after the attack.
fn attacked(n: usize) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let walker = put(&mut g, 0, "Oko, Thief of Crowns");
    let k = if n > 2 { 5 } else { 3 };
    let team: Vec<ObjId> = (0..k).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    advance(&mut g, |g| {
        g.turn == 4 && g.pending == Pending::DeclareAttackers(1)
    });
    for (i, &c) in team.iter().enumerate() {
        let a = match i {
            2 => Action::AttackPlaneswalker(c, walker),
            0 | 1 if n == 2 => Action::Attack(c),
            0 | 1 => Action::AttackPlayer(c, 0),
            _ => Action::AttackPlayer(c, 2),
        };
        act(&mut g, a);
    }
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::DeclareAttackers);
    (g, team)
}

/// CR 506.2, 508.1b: a creature attacking another player, or a planeswalker, isn't attacking you.
/// (Two players: every attacker counts, as before.)
#[test]
fn x_counts_the_creatures_attacking_you_only() {
    for (n, x) in [(2, 3), (4, 2)] {
        let (mut g, _) = attacked(n);
        let c = hand(&mut g, 0, "Arachnogenesis");
        act(&mut g, Action::Cast(c));
        settle(&mut g, &[]);
        assert_eq!(named(&g, 0, "Spider"), x, "{n} seats");

        let (mut g, _) = attacked(n);
        for _ in 0..6 {
            library(&mut g, 0, "Forest");
        }
        let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let before = lands(&g);
        let c = hand(&mut g, 0, "Jaheira's Respite");
        act(&mut g, Action::Cast(c));
        settle(&mut g, &[]);
        assert_eq!(lands(&g), before + x, "{n} seats");
    }
}

#[test]
fn soul_snare_takes_an_attacker_of_you_or_your_planeswalker() {
    for n in [2, 4] {
        let (mut g, team) = attacked(n);
        let snare = put(&mut g, 0, "Soul Snare");
        act(&mut g, Action::Activate(snare, 0));
        let l = g.legal_actions();
        for (i, &c) in team.iter().enumerate() {
            assert_eq!(
                l.contains(&Action::Target(obj(c))),
                i < 3,
                "{n} seats, attacker {i}"
            );
        }
        act(&mut g, Action::Target(obj(team[2])));
        settle(&mut g, &[]);
        assert_eq!(g.obj(team[2]).zone, Zone::Exile);
    }
}

// ---- Item 7: Zenith Chronicler ----

#[test]
fn zenith_chronicler_lets_everyone_but_the_caster_draw() {
    for (n, caster, gone) in [
        (2, 0, None),
        (2, 1, None),
        (4, 0, None),
        (4, 2, None),
        (4, 2, Some(3)),
        (4, 1, Some(2)),
    ] {
        let mut g = game_n(n);
        put(&mut g, 0, "Zenith Chronicler");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let kill = hand(&mut g, caster, "Terminate");
        if let Some(q) = gone {
            g.concede(q);
        }
        advance(&mut g, |g| g.pending == Pending::Priority(caster));
        assert_eq!(g.turn, 3);
        let before: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
        act(&mut g, Action::Cast(kill));
        act(&mut g, Action::Target(obj(bears)));
        settle(&mut g, &[]);
        for p in (0..n).filter(|&p| Some(p) != gone) {
            assert_eq!(
                before[p] - g.players[p].library.len(),
                usize::from(p != caster),
                "{n} seats, {caster} casts, {gone:?} left, player {p}"
            );
        }
    }
}

// ---- Item 8: Steel Hellkite ----

#[test]
fn steel_hellkite_destroys_the_permanents_of_whom_it_hit() {
    for (n, foe) in [(2, 1), (4, 1), (4, 2), (4, 3)] {
        let mut g = multi(n);
        let kite = put(&mut g, 0, "Steel Hellkite");
        let rings: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Sol Ring")).collect();
        attack(&mut g, &[(kite, foe)]);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        act(
            &mut g,
            Action::ActivateX {
                id: kite,
                n: 1,
                victim: None,
                x: 1,
            },
        );
        settle(&mut g, &[]);
        for (p, &r) in rings.iter().enumerate() {
            let zone = if p == foe {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert_eq!(g.obj(r).zone, zone, "{n} seats, {foe} was hit, player {p}'s ring");
        }
    }
}

// ---- Item 10: Veteran Explorer ----

#[test]
fn veteran_explorer_lets_each_player_search_once() {
    for (n, gone) in [(2, None), (4, None), (3, Some(0)), (4, Some(0)), (4, Some(2))] {
        let mut g = game_n(n);
        let vet = put(&mut g, 1, "Veteran Explorer");
        let kill = hand(&mut g, 1, "Murder");
        if let Some(q) = gone {
            g.concede(q);
        }
        advance(&mut g, |g| g.pending == Pending::Priority(1));
        let lands = |g: &Game, p: usize| g.permanents(p).filter(|&x| g.types_of(x).land).count();
        let before: Vec<usize> = (0..n).map(|p| lands(&g, p)).collect();
        act(&mut g, Action::Cast(kill));
        act(&mut g, Action::Target(obj(vet)));
        let asked = settle(&mut g, &[]);
        let mut order: Vec<usize> = asked
            .iter()
            .filter(|(_, d)| matches!(d, Decision::Search { .. }))
            .map(|a| a.0)
            .collect();
        order.dedup();
        let live: Vec<usize> = (0..n).filter(|&p| Some(p) != gone).collect();
        assert_eq!(order, live, "{n} seats, {gone:?} left: once each, in turn order");
        for &p in &live {
            assert_eq!(
                lands(&g, p),
                before[p] + 2,
                "{n} seats, {gone:?} left, player {p}"
            );
        }
    }
}

// ---- Item 11 (two-player games too): "under its owner's control" ----

/// A creature `owner` owns, controlled by player 0.
fn borrowed(g: &mut Game, owner: usize) -> ObjId {
    let c = put(g, owner, "Baleful Strix");
    g.objects[c.0 as usize].controller = 0;
    c
}

#[test]
fn a_blink_under_its_owners_control_gives_the_creature_back() {
    for (n, owner) in [(2, 1), (4, 2)] {
        for (card, back) in [
            ("Ephemerate", true),
            ("Blur", true),
            ("Displace", true),
            ("Displacer Kitten", true),
            ("Teleportation Circle", true),
            ("Cloudshift", false), // "under your control"
        ] {
            let mut g = game_n(n);
            let strix = borrowed(&mut g, owner);
            let cards = g.players[owner].hand.len();
            let prefer = [Action::Target(obj(strix)), Action::PassPriority, Action::Yes];
            match card {
                "Displacer Kitten" => {
                    put(&mut g, 0, card);
                    let ring = hand(&mut g, 0, "Sol Ring");
                    act(&mut g, Action::Cast(ring));
                }
                "Teleportation Circle" => {
                    put(&mut g, 0, card);
                    advance(&mut g, |g| {
                        g.step == Step::End && matches!(g.pending, Pending::ChooseTarget(0))
                    });
                }
                _ => {
                    let c = hand(&mut g, 0, card);
                    act(&mut g, Action::Cast(c));
                    act(&mut g, Action::Target(obj(strix)));
                }
            }
            settle(&mut g, &prefer);
            assert_eq!(g.obj(strix).zone, Zone::Battlefield, "{n} seats, {card}");
            let controller = if back { owner } else { 0 };
            assert_eq!(g.obj(strix).controller, controller, "{n} seats, {card}");
            // Whoever controls it as it enters draws.
            assert_eq!(
                g.players[owner].hand.len(),
                cards + usize::from(back),
                "{n} seats, {card}"
            );
        }
    }
}

/// Displace with one of yours and one you borrowed: each to its owner.
#[test]
fn displace_returns_each_creature_to_its_owner() {
    for (n, owner) in [(2, 1), (4, 2)] {
        let mut g = game_n(n);
        let strix = borrowed(&mut g, owner);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Displace");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(obj(strix)));
        act(&mut g, Action::Target(obj(bears)));
        settle(&mut g, &[Action::PassPriority]);
        assert_eq!(g.obj(strix).controller, owner, "{n} seats");
        assert_eq!(g.obj(bears).controller, 0, "{n} seats");
    }
}

// ---- Lane bugs11b: a player leaves while players choose in turn ----

/// One player's part of an effect in which players choose in turn.
fn round_choice(d: &Decision) -> bool {
    seat_choice(d)
        || matches!(
            d,
            Decision::ExpropriateVote { .. }
                | Decision::WildOrFreeVote { .. }
                | Decision::LpOSilenceOrSnitch { .. }
                | Decision::LpPbAsk { .. }
                | Decision::LaneW3cG(_)
                | Decision::ChooseOpponent { .. }
                | Decision::ChooseNumber { .. }
                | Decision::MayPayLife { .. }
                | Decision::MayDrawGainOne { .. }
                | Decision::BasicsTappedUpTo { .. }
                | Decision::ExhumePick { .. }
        )
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaves {
    Never,
    /// While they are being asked.
    Asked(usize),
    /// While the player before them is being asked.
    Before(usize),
    /// While the player after them is being asked.
    After(usize),
}

/// Settles, `leaves` conceding on the way; who was asked for a choice in turn, and hadn't left by
/// the time they'd have answered. Nobody may be asked again once another player has been.
fn round(g: &mut Game, leaves: Leaves) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::new();
    let mut left = false;
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        if let (Pending::Decide(p), Some(d)) = (&g.pending, &g.decision) {
            let p = *p;
            assert!(!g.has_left(p), "player {p} has left: {d:?}");
            if round_choice(d) {
                let (at, who) = match leaves {
                    Leaves::Asked(q) => (q, q),
                    Leaves::Before(q) => (q - 1, q),
                    Leaves::After(q) => (q + 1, q),
                    Leaves::Never => (usize::MAX, 0),
                };
                if p == at && !left {
                    left = true;
                    g.concede(who);
                    continue;
                }
                if order.last() != Some(&p) {
                    assert!(!order.contains(&p), "player {p} is asked twice: {order:?}");
                    order.push(p);
                }
            }
        }
        // Declining is an answer too, and keeps each round short.
        let a = one_answer(g, &[Action::No, Action::Amount(0)], &mut Vec::new());
        act(g, a);
    }
    assert!(left || leaves == Leaves::Never, "{leaves:?} never happened");
    order
}

/// Four seats, each with three Bears, a Command Tower, and creature cards in hand and graveyard.
fn stocked() -> Game {
    let mut g = game_n(4);
    for p in 0..4 {
        for _ in 0..3 {
            put(&mut g, p, "Grizzly Bears");
        }
        put(&mut g, p, "Command Tower");
        hand(&mut g, p, "Grizzly Bears");
        graveyard(&mut g, p, "Grizzly Bears");
        graveyard(&mut g, p, "Baleful Strix");
    }
    g
}

fn cast_untargeted(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    c
}

/// Four seats: whoever of players 1 to 3 concedes, and whenever, each of the others still makes
/// their choice, once, in the same order.
#[test]
fn the_others_still_choose_when_a_player_leaves_during_the_round() {
    for card in [
        "Promise of Loyalty",
        "Single Combat",
        "Deadly Brew",
        "Innocent Blood",
        "Accursed Marauder",
        "Demon's Disciple",
        "Cataclysmic Gearhulk",
        "Expropriate",
        "Selvala's Stampede",
        "Collective Voyage",
        "Prisoner's Dilemma",
        "Travel Through Caradhras",
        "Show and Tell",
        "Patriarch's Bidding",
        "Exhume",
        "Wave of Vitriol",
        "Temporal Extortion",
        "Mob Verdict",
        "Truth or Consequences",
        "Wheel of Misfortune",
        "Tivit, Seller of Secrets",
    ] {
        let mut g = stocked();
        cast_untargeted(&mut g, card);
        let all = round(&mut g, Leaves::Never);
        assert!(all.len() >= 3 && all.ends_with(&[1, 2, 3]), "{card}: {all:?}");
        for q in 1..4 {
            let mut ways = vec![Leaves::Asked(q)];
            if all.contains(&(q - 1)) {
                ways.push(Leaves::Before(q));
            }
            if q < 3 {
                ways.push(Leaves::After(q));
            }
            for leaves in ways {
                let mut g = stocked();
                cast_untargeted(&mut g, card);
                let order = round(&mut g, leaves);
                let mut expected = all.clone();
                if !matches!(leaves, Leaves::After(_)) {
                    expected.retain(|&x| x != q);
                }
                assert_eq!(order, expected, "{card}, {leaves:?}");
                assert!(!g.is_over(), "{card}, {leaves:?}");
                assert!(g.resolving.is_none(), "{card}, {leaves:?}");
                assert_eq!(g.permanents(q).count(), 0, "{card}, {leaves:?}");
                assert_eq!(g.pending, Pending::Priority(0), "{card}, {leaves:?}");
            }
        }
    }
}

/// Kwain's activated ability, and Liege of the Hollows' payments, whose total was counted by the
/// number of players in the game.
#[test]
fn the_others_still_answer_kwain_and_liege_of_the_hollows() {
    for q in 1..4 {
        for leaves in [Leaves::Asked(q), Leaves::Before(q)] {
            let mut g = stocked();
            let kwain = put(&mut g, 0, "Kwain, Itinerant Meddler");
            act(&mut g, Action::Activate(kwain, 0));
            let expected: Vec<usize> = (0..4).filter(|&x| x != q).collect();
            assert_eq!(round(&mut g, leaves), expected, "Kwain, {leaves:?}");
        }
    }
    for (leaves, expected) in [
        (Leaves::Asked(1), vec![0, 2, 3]),
        (Leaves::After(1), vec![0, 1, 2, 3]),
        (Leaves::After(0), vec![0, 1, 2, 3]),
        (Leaves::Before(3), vec![0, 1, 2]),
        (Leaves::Asked(3), vec![0, 1, 2]),
    ] {
        let mut g = stocked();
        let liege = put(&mut g, 0, "Liege of the Hollows");
        let kill = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(kill));
        act(&mut g, Action::Target(obj(liege)));
        assert_eq!(round(&mut g, leaves), expected, "Liege, {leaves:?}");
    }
}

/// The result of the round counts the players still in the game: everyone keeps one creature.
#[test]
fn the_round_ends_with_its_effect_when_a_chooser_left() {
    for card in ["Promise of Loyalty", "Single Combat", "Innocent Blood"] {
        for q in 1..4 {
            for leaves in [Leaves::Asked(q), Leaves::Before(q)] {
                let mut g = stocked();
                cast_untargeted(&mut g, card);
                round(&mut g, leaves);
                let kept = if card == "Innocent Blood" { 2 } else { 1 };
                for p in (0..4).filter(|&p| p != q) {
                    assert_eq!(g.creatures(p).count(), kept, "{card}, {leaves:?}, player {p}");
                }
            }
        }
    }
}

/// A vote not cast isn't a vote: nothing for the player who left.
#[test]
fn a_player_who_left_doesnt_vote() {
    let mut g = stocked();
    cast_untargeted(&mut g, "Expropriate");
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::ExpropriateVote { voter: 3, .. })) {
        guard += 1;
        assert!(guard < 50);
        let a = one_answer(&g, &[Action::Yes], &mut Vec::new());
        act(&mut g, a);
    }
    g.concede(3);
    settle(&mut g, &[]);
    assert_eq!(g.extra_turns, [0, 0, 0], "three votes for time, not four");
}

/// "May", asked of a player who leaves, isn't done: Desecration Demon goes on to the next opponent.
#[test]
fn desecration_demon_asks_the_next_opponent_when_one_leaves() {
    for q in 1..4 {
        let mut g = stocked();
        put(&mut g, 0, "Desecration Demon");
        let mut asked: Vec<usize> = Vec::new();
        let mut guard = 0;
        while g.step != Step::DeclareAttackers && g.step != Step::Main2 {
            guard += 1;
            assert!(guard < 200, "{:?}", g.pending);
            if let (Pending::Decide(p), Some(Decision::May)) = (&g.pending, &g.decision) {
                let p = *p;
                asked.push(p);
                if p == q {
                    g.concede(q);
                    continue;
                }
            }
            let a = one_answer(&g, &[Action::No], &mut Vec::new());
            act(&mut g, a);
        }
        assert_eq!(asked, [1, 2, 3], "player {q} left");
    }
}

/// Jinnie Fay's controller leaves while being asked about their tokens: the game goes on (it went
/// round for ever inside one call).
#[test]
fn the_game_goes_on_when_jinnie_fays_controller_leaves() {
    let mut g = stocked();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    cast_untargeted(&mut g, "Big Score");
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::LpJnTokensInstead { .. })) {
        guard += 1;
        assert!(guard < 50);
        let a = one_answer(&g, &[], &mut Vec::new());
        act(&mut g, a);
    }
    g.concede(0);
    assert!(!g.is_over());
    assert_eq!(g.pending, Pending::Priority(1));
}

/// Item 11: The Mind Stone, harnessed, blinks at your end step under its owner's control.
#[test]
fn the_mind_stone_returns_a_permanent_to_its_owner() {
    for (n, owner) in [(2, 1), (4, 2)] {
        let mut g = game_n(n);
        let stone = put(&mut g, 0, "The Mind Stone");
        let strix = borrowed(&mut g, owner);
        let cards = g.players[owner].hand.len();
        let harness = *g
            .legal_actions()
            .iter()
            .find(|a| matches!(a, Action::Activate(id, _) if *id == stone))
            .expect("harness");
        act(&mut g, harness);
        settle(&mut g, &[]);
        advance(&mut g, |g| {
            g.step == Step::End && matches!(g.pending, Pending::ChooseTarget(0))
        });
        settle(&mut g, &[Action::Target(obj(strix))]);
        assert_eq!(g.obj(strix).zone, Zone::Battlefield, "{n} seats");
        assert_eq!(g.obj(strix).controller, owner, "{n} seats");
        assert_eq!(g.players[owner].hand.len(), cards + 1, "{n} seats");
    }
}

// ---- Lane bugs11c: a cost nobody is left to pay (CR 800.4f), an open secret choice ----

/// Answers with `prefer` until `asked` is the open question; it isn't answered.
fn up_to_question(g: &mut Game, prefer: &[Action], asked: impl Fn(usize, &Decision) -> bool) {
    for _ in 0..100 {
        if let (Pending::Decide(p), Some(d)) = (&g.pending, &g.decision) {
            if asked(*p, d) {
                return;
            }
        }
        let a = one_answer(g, prefer, &mut Vec::new());
        act(g, a);
    }
    panic!("never asked: {:?} {:?}", g.pending, g.decision);
}

/// Rakdos, Patron of Chaos at your end step, aimed at the last opponent but one (seat 2 of four),
/// who has two Sol Rings: up to their question.
fn patron_asks(n: usize) -> (Game, usize) {
    let q = n / 2;
    let mut g = game_n(n);
    put(&mut g, 0, "Rakdos, Patron of Chaos");
    put(&mut g, q, "Sol Ring");
    put(&mut g, q, "Sol Ring");
    advance(&mut g, |g| {
        g.step == Step::End && matches!(g.pending, Pending::ChooseTarget(0))
    });
    up_to_question(&mut g, &[Action::Target(Target::Player(q))], |p, d| {
        p == q && matches!(d, Decision::PatronOfChaosSacrifice { .. })
    });
    (g, q)
}

/// "If they don't, you draw two cards": two, however many players there are.
#[test]
fn rakdos_patron_of_chaos_draws_two_when_they_say_no() {
    for n in [2, 4] {
        let (mut g, q) = patron_asks(n);
        let cards = g.players[0].hand.len();
        act(&mut g, Action::No);
        settle(&mut g, &[]);
        assert_eq!(g.players[0].hand.len(), cards + 2, "{n} seats");
        assert_eq!(named(&g, q, "Sol Ring"), 2, "{n} seats");
    }
}

/// CR 118.12, 800.4f: a player who leaves instead of answering doesn't pay, so you draw the two.
#[test]
fn rakdos_patron_of_chaos_draws_two_when_they_leave() {
    for picked_one in [false, true] {
        let (mut g, q) = patron_asks(4);
        let cards = g.players[0].hand.len();
        if picked_one {
            let a = first(&g);
            assert!(matches!(a, Action::Pick(_)));
            act(&mut g, a);
            assert_eq!(g.pending, Pending::Decide(q), "the second one");
        }
        g.concede(q);
        settle(&mut g, &[]);
        assert_eq!(
            g.players[0].hand.len(),
            cards + 2,
            "one picked before: {picked_one}"
        );
    }
}

/// The same: Charismatic Conqueror's controller gets the Vampire.
#[test]
fn charismatic_conqueror_makes_a_token_when_they_leave() {
    for leaves in [false, true] {
        let mut g = game_n(4);
        put(&mut g, 0, "Charismatic Conqueror");
        let bear = hand(&mut g, 2, "Grizzly Bears");
        g.move_card(bear, Zone::Battlefield);
        up_to_question(&mut g, &[], |p, d| {
            p == 2 && matches!(d, Decision::MayTapElseOpponentToken { .. })
        });
        if leaves {
            g.concede(2);
        } else {
            act(&mut g, Action::No);
        }
        settle(&mut g, &[]);
        let vampires = |p: usize| {
            g.permanents(p)
                .filter(|&x| g.is_token(x) && g.def_of(x).name.contains("Vampire"))
                .count()
        };
        assert_eq!(vampires(0), 1, "left: {leaves}");
        assert_eq!(vampires(1) + vampires(3), 0, "left: {leaves}");
    }
}

/// Malik, Grim Manipulator: either chooser leaves. The secret choice is over (while one is open,
/// every move is shown as secret), nothing of it is revealed, and nobody else is asked.
#[test]
fn maliks_secret_choice_is_over_when_a_chooser_leaves() {
    for leaver in [2, 0] {
        let mut g = stocked();
        cast_untargeted(&mut g, "Malik, Grim Manipulator");
        up_to_question(&mut g, &[Action::Target(Target::Player(2))], |p, d| {
            p == leaver && matches!(d, Decision::SecretlyChooseCreature { .. })
        });
        assert!(g.mpmd.vote.is_some(), "open");
        g.concede(leaver);
        assert!(g.mpmd.vote.is_none(), "player {leaver} left");
        assert!(!matches!(
            g.decision,
            Some(Decision::SecretlyChooseCreature { .. })
        ));
        assert!(!g.is_over());
        // What happened as they left is told with the next action.
        let a = one_answer(&g, &[], &mut Vec::new());
        let revealed = |e: &Event| matches!(e, Event::SecretChoiceRevealed { .. });
        assert!(!act(&mut g, a).iter().any(revealed));
        settle(&mut g, &[]);
        if leaver == 0 {
            assert_eq!(named(&g, 2, "Grizzly Bears"), 3);
        }
    }
}

// ---- Lane bugs11c: another opponent chooses (CR 800.4g) ----
//
// The Comprehensive Rules effective November 6, 2026, word for word:
//
// "800.4f If an object requires a player who has left the game to pay a cost or choose whether to
// pay a cost, that cost is not paid."
//
// "800.4g If an object requires a player who has left the game to make a choice other than whether
// to pay a cost, the controller of the object chooses another player to make that choice. If the
// original choice was to be made by an opponent of the controller of the object, that player
// chooses another opponent if possible."

/// Every live card on which an opponent makes a choice for its controller's effect.
const AN_OPPONENT_CHOOSES: [&str; 10] = [
    "Curator of Destinies",
    "Riddles in the Dark",
    "Steam Augury",
    "Burning-Rune Demon",
    "Gifts Ungiven",
    "Intuition",
    "Realms Uncharted",
    "Ecological Appreciation",
    "Emergent Ultimatum",
    "Dawnbreak Reclaimer",
];

/// Answers that make opponent `q` the one who chooses.
fn aimed_at(g: &Game, q: usize) -> Vec<Action> {
    let mut v = vec![Action::Target(Target::Player(q)), Action::ChoosePlayer(q)];
    v.extend(g.players[q].graveyard.iter().map(|&c| Action::Pick(c)));
    v
}

/// Player 0 of four plays `name`, up to opponent `q`'s choice.
fn an_opponent_chooses(name: &str, q: usize) -> Game {
    let mut g = stocked();
    for card in [
        "Island",
        "Swamp",
        "Forest",
        "Lightning Bolt",
        "Llanowar Elves",
        "Grizzly Bears",
    ] {
        library(&mut g, 0, card);
    }
    if name == "Dawnbreak Reclaimer" {
        put(&mut g, 0, name);
        advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
    } else {
        let c = hand(&mut g, 0, name);
        let cast = if name == "Ecological Appreciation" {
            Action::CastX(c, 3)
        } else {
            Action::Cast(c)
        };
        act(&mut g, cast);
    }
    let prefer = aimed_at(&g, q);
    up_to_question(&mut g, &prefer, |p, _| p != 0);
    assert_eq!(g.pending, Pending::Decide(q), "{name}");
    g
}

fn answers(g: &Game) -> Vec<String> {
    let mut v: Vec<String> = g.legal_actions().iter().map(|a| format!("{a:?}")).collect();
    v.sort();
    v
}

/// Player 0's cards outside the library, by zone.
fn where_yours_are(g: &Game) -> Vec<String> {
    let mut v: Vec<String> = (0..g.objects.len())
        .map(|i| ObjId(i as u32))
        .filter(|&c| g.obj(c).owner == 0 && g.obj(c).zone != Zone::Library)
        .map(|c| format!("{:?} {}", g.obj(c).zone, g.def_of(c).name))
        .collect();
    v.sort();
    v
}

/// Four seats: opponent 2 concedes in the middle of the resolution, instead of choosing or after
/// the first of two cards. You choose another opponent, who gets the whole choice, and it ends as
/// if they had been the one from the start.
#[test]
fn another_opponent_chooses_when_the_first_concedes() {
    for name in AN_OPPONENT_CHOOSES {
        let mut want = an_opponent_chooses(name, 3);
        settle(&mut want, &[]);
        let mut after_one_card = false;
        for picked_one in [false, true] {
            let mut g = an_opponent_chooses(name, 2);
            let all = answers(&g);
            assert!(all.len() > 1, "{name}: a choice");
            if picked_one {
                let a = first(&g);
                act(&mut g, a);
                if g.pending != Pending::Decide(2) {
                    continue; // one answer was all
                }
                after_one_card = true;
            }
            g.concede(2);
            assert_eq!(g.pending, Pending::Decide(0), "{name}: you choose who");
            assert!(
                matches!(g.decision, Some(Decision::ChooseOpponent { .. })),
                "{name}: {:?}",
                g.decision
            );
            assert_eq!(
                g.legal_actions(),
                [Action::ChoosePlayer(1), Action::ChoosePlayer(3)],
                "{name}"
            );
            act(&mut g, Action::ChoosePlayer(3));
            assert_eq!(g.pending, Pending::Decide(3), "{name}: they choose");
            assert_eq!(answers(&g), all, "{name}: from the start");
            settle(&mut g, &[]);
            assert_eq!(where_yours_are(&g), where_yours_are(&want), "{name}");
        }
        let two = ["Gifts Ungiven", "Realms Uncharted", "Ecological Appreciation"];
        assert_eq!(after_one_card, two.contains(&name), "{name}");
    }
}

/// With one opponent left there is nobody else to choose: they're asked at once.
#[test]
fn the_only_opponent_left_chooses_unasked() {
    for name in AN_OPPONENT_CHOOSES {
        let mut g = an_opponent_chooses(name, 2);
        let all = answers(&g);
        g.concede(1);
        assert_eq!(g.pending, Pending::Decide(2), "{name}: still theirs");
        g.concede(2);
        assert_eq!(g.pending, Pending::Decide(3), "{name}");
        assert_eq!(answers(&g), all, "{name}");
        settle(&mut g, &[]);
        assert!(!g.is_over(), "{name}");
    }
}

/// The new one leaves too: you choose again. When you leave, nobody chooses and the game goes on.
#[test]
fn another_chooser_can_leave_and_so_can_you() {
    for name in AN_OPPONENT_CHOOSES {
        let mut g = an_opponent_chooses(name, 2);
        g.concede(2);
        act(&mut g, Action::ChoosePlayer(3));
        g.concede(3);
        assert_eq!(g.pending, Pending::Decide(1), "{name}: the last opponent");

        let mut g = an_opponent_chooses(name, 2);
        g.concede(2);
        g.concede(0);
        assert!(!g.is_over(), "{name}");
        assert!(
            !matches!(g.pending, Pending::Decide(_)),
            "{name}: {:?}",
            g.decision
        );
        settle(&mut g, &[]);
    }
}

/// "You may have its controller create a ... token that's tapped and attacking": when they have left the
/// game no token is made, and the tokens made last, whoever's, don't join the attack instead.
#[test]
fn najeela_puts_no_older_tokens_into_the_attack_when_the_warriors_controller_left() {
    for leaves in [false, true] {
        let mut g = multi(4);
        put(&mut g, 0, "Najeela, the Blade-Blossom");
        let warrior = put(&mut g, 1, "Elvish Warrior");
        let fodder = hand(&mut g, 0, "Dragon Fodder");
        act(&mut g, Action::Cast(fodder));
        settle(&mut g, &[]);
        let goblins: Vec<ObjId> = g
            .permanents(0)
            .filter(|&x| g.def_of(x).name == "Goblin")
            .collect();
        assert_eq!((goblins.len(), &g.last_created), (2, &goblins));
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
        act(&mut g, Action::AttackPlayer(warrior, 2));
        act(&mut g, Action::FinishAttacks);
        while g.pending != Pending::Decide(0) {
            act(&mut g, Action::PassPriority);
        }
        if leaves {
            g.concede(1);
            assert_eq!(
                g.pending,
                Pending::Decide(0),
                "Najeela's controller still answers"
            );
        }
        act(&mut g, Action::Yes);
        settle(&mut g, &[]);
        let attackers = g.combat.as_ref().map_or(0, |c| c.attackers.len());
        assert_eq!(attackers, if leaves { 0 } else { 2 });
        assert_eq!(named(&g, 1, "Warrior"), usize::from(!leaves));
        assert!(goblins.iter().all(|&x| !g.obj(x).tapped));
    }
}

/// How the player asked to pay takes the question.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pays {
    Yes,
    No,
    Leaves,
}

/// Every opponent has a creature and a card in hand; `g` stands at player 0's question to pay. What each
/// opponent has afterwards: life, creatures, cards in hand.
fn after_paying(mut g: Game, pays: Pays) -> Vec<(i32, usize, usize)> {
    let yes: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| *a == Action::Yes || matches!(a, Action::Pick(_)))
        .collect();
    match pays {
        Pays::Yes => act(&mut g, yes[0]),
        Pays::No => act(&mut g, Action::No),
        Pays::Leaves => {
            g.concede(0);
            Vec::new()
        }
    };
    settle(&mut g, &[]);
    (1..g.n_players())
        .map(|q| {
            let p = &g.players[q];
            (p.life, g.creatures(q).count(), p.hand.len())
        })
        .collect()
}

fn opponents_with_a_creature_and_a_card(n: usize) -> Game {
    let mut g = game_n(n);
    for q in 1..n {
        put(&mut g, q, "Grizzly Bears");
        hand(&mut g, q, "Forest");
    }
    g
}

/// CR 800.4f: a cost isn't paid by a player who left instead of answering, so what they'd have
/// paid for doesn't happen: mana (extort), life (Savra), a counter on a creature (Dream Seizer).
#[test]
fn nothing_was_paid_when_the_player_asked_to_pay_leaves() {
    for n in [2, 4] {
        for pays in [Pays::Yes, Pays::No, Pays::Leaves] {
            if n == 2 && pays == Pays::Leaves {
                continue; // the game is over
            }
            let each = |x: (i32, usize, usize)| vec![x; n - 1];
            let paid = pays == Pays::Yes;

            let mut g = opponents_with_a_creature_and_a_card(n);
            put(&mut g, 0, "Crypt Ghast");
            let elves = hand(&mut g, 0, "Llanowar Elves");
            act(&mut g, Action::Cast(elves));
            up_to_question(&mut g, &[], |p, d| p == 0 && matches!(d, Decision::MayPay { .. }));
            let life = if paid { 39 } else { 40 };
            assert_eq!(after_paying(g, pays), each((life, 1, 1)), "extort, {n} {pays:?}");

            let mut g = opponents_with_a_creature_and_a_card(n);
            put(&mut g, 0, "Savra, Queen of the Golgari");
            let altar = put(&mut g, 0, "Altar of Dementia");
            let black = put(&mut g, 0, "Vile Entomber");
            act(&mut g, Action::ActivateWith(altar, 0, black));
            up_to_question(&mut g, &[Action::Target(Target::Player(n - 1))], |p, d| {
                p == 0 && matches!(d, Decision::MayPayLife { .. })
            });
            let creatures = usize::from(!paid);
            assert_eq!(
                after_paying(g, pays),
                each((40, creatures, 1)),
                "Savra, {n} {pays:?}"
            );

            let mut g = opponents_with_a_creature_and_a_card(n);
            let seizer = hand(&mut g, 0, "Dream Seizer");
            g.move_card(seizer, Zone::Battlefield);
            up_to_question(&mut g, &[], |p, d| {
                p == 0 && matches!(d, Decision::BlightCreature { .. })
            });
            let cards = usize::from(!paid);
            assert_eq!(
                after_paying(g, pays),
                each((40, 1, cards)),
                "Dream Seizer, {n} {pays:?}"
            );
        }
    }
}

/// CR 800.4b: the token would be created under the control of a player who left while an opponent was
/// asked, so there's none, for anybody.
#[test]
fn charismatic_conquerors_controller_gets_no_token_when_they_left() {
    for leaves in [false, true] {
        let mut g = game_n(4);
        put(&mut g, 0, "Charismatic Conqueror");
        let bear = hand(&mut g, 2, "Grizzly Bears");
        g.move_card(bear, Zone::Battlefield);
        up_to_question(&mut g, &[], |p, d| {
            p == 2 && matches!(d, Decision::MayTapElseOpponentToken { .. })
        });
        if leaves {
            g.concede(0);
            assert_eq!(g.pending, Pending::Decide(2), "still asked");
        }
        act(&mut g, Action::No);
        settle(&mut g, &[]);
        for p in 0..4 {
            let tokens = g.permanents(p).filter(|&x| g.is_token(x)).count();
            assert_eq!(tokens, usize::from(p == 0 && !leaves), "seat {p}, left: {leaves}");
        }
        assert_eq!(g.last_created.len(), usize::from(!leaves));
    }
}
