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
