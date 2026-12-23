//! Push 4 core, lane turnorder2: what lane turnorder found and left (Explore the Vastlands, Mutalith Vortex
//! Beast, Rise of the Witch-king, Gleaming Splendor), and tests for places it fixed without one. The helpers
//! are copied from tests/w4_c_turnorder.rs: player 0 uses a card on another player's turn (player 1's at two
//! seats, player 2's at four).
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
use bolt_core::{Action, CommanderOptions, Decision, Event, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// An `n`-seat Commander game (99 Plains each), player 0 with ten of each basic land and Vedalken Orrery,
/// on another player's turn, player 0 with priority in its first main phase. Then every player gets two
/// Grizzly Bears and a Command Tower, and a third Grizzly Bears in the graveyard.
fn off_turn(n: usize) -> Game {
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
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..10 {
            put(&mut g, 0, land);
        }
    }
    put(&mut g, 0, "Vedalken Orrery");
    let active = n / 2;
    g.start_turn(3 + active as u32, active);
    while (g.step, g.pending) != (Step::Main1, Pending::Priority(0)) {
        act(&mut g, Action::PassPriority);
    }
    for p in 0..n {
        for name in ["Grizzly Bears", "Grizzly Bears", "Command Tower"] {
            put(&mut g, p, name);
        }
        g.add_card(p, cid("Grizzly Bears"), Zone::Graveyard);
    }
    assert_eq!(g.active, active);
    g
}

/// How player 0 uses the card.
#[derive(Clone, Copy, Debug)]
enum How {
    Cast,
    CastX(u8),
    Kicked,
    Mode(u8),
    /// It's on the battlefield: this ability.
    Activate(usize),
    /// It's on the battlefield and Murder destroys it.
    Dies,
    /// It's on the battlefield and this card is cast.
    With(&'static str),
}
use How::*;

/// What shows the order.
#[derive(Clone, Copy, Debug)]
enum See {
    Draws,
    Loses,
    /// Damage dealt to players.
    Hit,
    Poison,
    /// Whose cards go from here to there.
    Moves(Zone, Zone),
    /// Who gets a token, oldest first.
    Tokens,
    /// Who is asked this (the decision's name; empty: anything).
    Asked(&'static str),
}
use See::*;

/// What happened as the stack resolved: the events, and who was asked what.
#[derive(Default)]
struct Seen {
    events: Vec<Event>,
    asked: Vec<(usize, String)>,
}

/// The usual answer: a target, yes, one, else the first legal action.
fn usual(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .find(|a| matches!(a, Action::Target(_)))
        .or(l.iter().find(|a| **a == Action::Yes))
        .or(l.iter().find(|a| **a == Action::Amount(1)))
        .copied()
        .unwrap_or(l[0])
}

/// Notes who is asked something now, and what.
fn note(g: &Game, seen: &mut Seen) {
    if let (Pending::Decide(p), Some(d)) = (g.pending, &g.decision) {
        let d = format!("{d:?}");
        let name = d.split([' ', '(', '{']).next().unwrap_or_default();
        seen.asked.push((p, name.to_string()));
    }
}

/// Resolves everything on the stack with `f` answering, until `stop`.
fn resolve(g: &mut Game, seen: &mut Seen, f: impl Fn(&Game) -> Action, stop: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !stop(g)
        && (!g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)))
    {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.decision);
        note(g, seen);
        let a = match g.pending {
            Pending::Priority(_) | Pending::FreeCast(_) => Action::PassPriority,
            _ => f(g),
        };
        seen.events.extend(act(g, a));
    }
}

fn play(g: &mut Game, a: Action, f: impl Fn(&Game) -> Action) -> Seen {
    let mut seen = Seen {
        events: act(g, a),
        ..Seen::default()
    };
    resolve(g, &mut seen, f, |_| false);
    seen
}

fn hand(g: &mut Game, name: &str) -> ObjId {
    g.add_card(0, cid(name), Zone::Hand)
}

/// Player 0 uses `card`; the players in the order `see` shows them, neighbours that are the same once.
fn order(
    n: usize,
    card: &str,
    how: How,
    see: See,
    prepare: fn(&mut Game, ObjId),
    f: impl Fn(&Game) -> Action,
) -> Vec<usize> {
    let mut g = off_turn(n);
    let there = matches!(how, Activate(_) | Dies | With(_));
    let c = if there {
        put(&mut g, 0, card)
    } else {
        hand(&mut g, card)
    };
    prepare(&mut g, c);
    let old = g.objects.len();
    let murder = |g: &Game| {
        let t = Action::Target(Target::Object(c));
        if g.legal_actions().contains(&t) {
            t
        } else {
            f(g)
        }
    };
    let seen = match how {
        Cast => play(&mut g, Action::Cast(c), f),
        CastX(x) => play(&mut g, Action::CastX(c, x), f),
        Kicked => play(&mut g, Action::CastKicked(c), f),
        Mode(m) => play(&mut g, Action::CastModal(c, m), f),
        Activate(k) => play(&mut g, Action::Activate(c, k), f),
        Dies => {
            let m = hand(&mut g, "Murder");
            play(&mut g, Action::Cast(m), murder)
        }
        With(other) => {
            let o = hand(&mut g, other);
            play(&mut g, Action::Cast(o), f)
        }
    };
    let owner = |c: ObjId| g.objects[c.0 as usize].owner;
    let mut who: Vec<usize> = match see {
        Asked(what) => seen
            .asked
            .iter()
            .filter(|(_, d)| what.is_empty() || d == what)
            .map(|&(p, _)| p)
            .collect(),
        Tokens => (old..g.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&x| g.battlefield.contains(&x) && g.is_token(x))
            .map(owner)
            .collect(),
        _ => seen
            .events
            .iter()
            .filter_map(|e| match (see, e) {
                (Draws, &Event::Drew { player, .. })
                | (Loses, &Event::LifeLost { player, .. })
                | (Poison, &Event::PoisonGained { player, .. }) => Some(player),
                (
                    Hit,
                    &Event::Damage {
                        target: Target::Player(q),
                        ..
                    },
                ) => Some(q),
                (Moves(a, b), &Event::Moved { card, from, to }) if (from, to) == (a, b) => Some(owner(card)),
                _ => None,
            })
            .collect(),
    };
    who.dedup();
    who
}

fn nothing(_: &mut Game, _: ObjId) {}

/// Every player in turn order from the active player.
fn everyone(n: usize) -> Vec<usize> {
    (0..n).map(|k| (n / 2 + k) % n).collect()
}

fn each_player(card: &str, how: How, see: See) {
    each_player_after(card, how, see, nothing);
}

fn each_player_after(card: &str, how: How, see: See, prepare: fn(&mut Game, ObjId)) {
    for n in [2, 4] {
        let who = order(n, card, how, see, prepare, usual);
        assert_eq!(who, everyone(n), "{card}, {n} seats");
    }
}

fn each_opponent(card: &str, how: How, see: See) {
    each_opponent_after(card, how, see, nothing);
}

/// What player 0 does besides isn't looked at.
fn each_opponent_after(card: &str, how: How, see: See, prepare: fn(&mut Game, ObjId)) {
    for n in [2, 4] {
        let mut who = order(n, card, how, see, prepare, usual);
        who.retain(|&q| q != 0);
        who.dedup();
        let want: Vec<usize> = everyone(n).into_iter().filter(|&q| q != 0).collect();
        assert_eq!(who, want, "{card}, {n} seats");
    }
}

const VASTLANDS: &str = "Wandering Archaic // Explore the Vastlands";

fn opponents(n: usize) -> Vec<usize> {
    everyone(n).into_iter().filter(|&q| q != 0).collect()
}

/// The owners of what went from `a` to `b`, in order.
fn moved(g: &Game, seen: &Seen, a: Zone, b: Zone) -> Vec<usize> {
    seen.events
        .iter()
        .filter_map(|e| match *e {
            Event::Moved { card, from, to } if (from, to) == (a, b) => Some(g.objects[card.0 as usize].owner),
            _ => None,
        })
        .collect()
}

fn asked(seen: &Seen, what: &str) -> Vec<usize> {
    seen.asked.iter().filter(|a| a.1 == what).map(|a| a.0).collect()
}

// ---- Explore the Vastlands ----

#[test]
fn vastlands_goes_on_past_an_empty_library() {
    for n in [2, 4] {
        for empty in 0..n {
            let mut g = off_turn(n);
            g.players[empty].library.clear();
            let c = hand(&mut g, VASTLANDS);
            let seen = play(&mut g, Action::CastModal(c, 1), usual);
            let mut who = asked(&seen, "ExploreVastlands");
            who.dedup();
            let mut want = everyone(n);
            want.retain(|&q| q != empty);
            assert_eq!(who, want, "{n} seats, player {empty}'s library is empty");
        }
    }
}

/// While player 2 (the active player) is asked, somebody leaves: everyone else still gets their turn, once.
#[test]
fn vastlands_goes_on_when_a_player_leaves() {
    for (leaves, want) in [(1, vec![2, 3, 0]), (2, vec![2, 3, 0, 1]), (3, vec![2, 0, 1])] {
        let mut g = off_turn(4);
        let c = hand(&mut g, VASTLANDS);
        let mut seen = Seen::default();
        act(&mut g, Action::CastModal(c, 1));
        resolve(&mut g, &mut seen, usual, |g| g.pending == Pending::Decide(2));
        note(&g, &mut seen);
        g.concede(leaves);
        resolve(&mut g, &mut seen, usual, |_| false);
        let mut who = asked(&seen, "ExploreVastlands");
        who.dedup();
        assert_eq!(who, want, "player {leaves} leaves");
    }
}

// ---- Mutalith Vortex Beast ----

/// Makes the game's next coins these (true: won), as tests/w3_c_g.rs's `force`.
fn coins(g: &mut Game, won: &[bool]) {
    let seed = (0..1_000_000u64)
        .find(|&s| {
            let mut r = Rng::new(s);
            won.iter().all(|&w| (r.below(2) == 0) == w)
        })
        .expect("a seed for these coins");
    g.w3cg_seed(seed);
}

/// With Krark's Thumb: won for player 1's coin, a choice for player 2's, lost for player 3's. Whoever leaves
/// at the choice, every coin still counts for the player it was flipped for.
#[test]
fn mutalith_counts_each_coin_for_its_opponent_when_one_leaves() {
    for leaves in [None, Some(1), Some(2), Some(3)] {
        let mut g = off_turn(4);
        g.start_turn(9, 0); // player 0's own turn: the coins are for players 1, 2 and 3
        while (g.step, g.pending) != (Step::Main1, Pending::Priority(0)) {
            act(&mut g, Action::PassPriority);
        }
        put(&mut g, 0, "Krark's Thumb");
        let c = hand(&mut g, "Mutalith Vortex Beast");
        let mut seen = Seen::default();
        act(&mut g, Action::Cast(c));
        let entered = |g: &Game| g.battlefield.contains(&c) && !g.items.is_empty();
        resolve(&mut g, &mut seen, usual, entered);
        let life: Vec<i32> = (0..4).map(|q| g.players[q].life).collect();
        let cards = g.players[0].hand.len();
        coins(&mut g, &[true, true, true, false, false, false]);
        let lose = |_: &Game| Action::No;
        resolve(&mut g, &mut seen, lose, |g| g.pending == Pending::Decide(0));
        assert_eq!(g.pending, Pending::Decide(0), "which coin to keep");
        if let Some(q) = leaves {
            g.concede(q);
        }
        resolve(&mut g, &mut seen, lose, |_| false);
        assert_eq!(g.players[0].hand.len(), cards + 1, "{leaves:?}: one coin won");
        for (q, lost) in [(1, 0), (2, 3), (3, 3)] {
            if leaves != Some(q) {
                assert_eq!(g.players[q].life, life[q] - lost, "{leaves:?}: player {q}");
            }
        }
    }
}

// ---- Rise of the Witch-king ----

/// Everyone chooses in turn order, the creatures go together, then you may return another permanent card.
#[test]
fn rise_of_the_witch_king_asks_in_turn_order() {
    for n in [2, 4] {
        for own_turn in [false, true] {
            let mut g = off_turn(n);
            let mut want = everyone(n);
            if own_turn {
                g.start_turn(9, 0);
                while (g.step, g.pending) != (Step::Main1, Pending::Priority(0)) {
                    act(&mut g, Action::PassPriority);
                }
                want = (0..n).collect();
            }
            let c = hand(&mut g, "Rise of the Witch-king");
            let mut seen = Seen {
                events: act(&mut g, Action::Cast(c)),
                ..Seen::default()
            };
            let back = |g: &Game| matches!(g.decision, Some(Decision::ReturnOtherPermanent { .. }));
            resolve(&mut g, &mut seen, usual, back);
            assert!(back(&g) && g.pending == Pending::Decide(0), "{n} seats");
            let who: Vec<usize> = seen.asked.iter().map(|a| a.0).collect();
            assert_eq!(who, want, "{n} seats, own turn: {own_turn}");
            assert_eq!(
                moved(&g, &seen, Zone::Battlefield, Zone::Graveyard),
                want,
                "{n} seats"
            );
            // The one sacrificed isn't offered; the Grizzly Bears that were there before are.
            let mine: Vec<ObjId> = g.players[0].graveyard.clone();
            let bears = |x: &ObjId| g.def_of(*x).name == "Grizzly Bears";
            let offered = mine
                .iter()
                .filter(|&&x| g.legal_actions().contains(&Action::Pick(x)))
                .count();
            assert_eq!((mine.iter().filter(|x| bears(x)).count(), offered), (2, 1));
        }
    }
}

/// With one creature it's sacrificed without a question; with none there's nothing to return.
#[test]
fn rise_of_the_witch_king_returns_only_for_a_sacrifice() {
    for have in [0, 1] {
        let mut g = off_turn(4);
        let mine: Vec<ObjId> = g.creatures(0).collect();
        for &x in &mine[have..] {
            let m = hand(&mut g, "Murder");
            play(&mut g, Action::Cast(m), |g| {
                let t = Action::Target(Target::Object(x));
                if g.legal_actions().contains(&t) {
                    t
                } else {
                    usual(g)
                }
            });
            while g.pending != Pending::Priority(0) {
                act(&mut g, Action::PassPriority);
            }
        }
        let c = hand(&mut g, "Rise of the Witch-king");
        let seen = play(&mut g, Action::Cast(c), usual);
        assert_eq!(
            asked(&seen, "ReturnOtherPermanent"),
            vec![0; have],
            "{have} creatures"
        );
        for q in 1..4 {
            assert_eq!(g.creatures(q).count(), 1, "player {q} sacrificed one");
        }
    }
}

/// The active player leaves while the next one chooses, or while choosing; so does the second player. Everyone
/// else still chooses, once, the creatures go together, and you may return a card.
#[test]
fn rise_of_the_witch_king_goes_on_when_a_player_leaves() {
    for (who, at) in [(2, 3), (2, 2), (3, 3), (3, 2)] {
        let case = format!("player {who} leaves as player {at} is asked");
        let mut g = off_turn(4);
        let c = hand(&mut g, "Rise of the Witch-king");
        let mut seen = Seen {
            events: act(&mut g, Action::Cast(c)),
            ..Seen::default()
        };
        resolve(&mut g, &mut seen, usual, |g| g.pending == Pending::Decide(at));
        g.concede(who);
        let back = |g: &Game| matches!(g.decision, Some(Decision::ReturnOtherPermanent { .. }));
        resolve(&mut g, &mut seen, usual, back);
        assert!(back(&g) && g.pending == Pending::Decide(0), "{case}");
        let want: Vec<usize> = everyone(4)
            .into_iter()
            .filter(|&q| q != who || (who, at) == (2, 3))
            .collect();
        assert_eq!(asked(&seen, "LpPbAsk"), want, "{case}");
        for q in (0..4).filter(|&q| q != who) {
            assert_eq!(g.creatures(q).count(), 1, "{case}: player {q} sacrificed one");
        }
        resolve(&mut g, &mut seen, usual, |_| false);
        assert!(!g.is_over() && g.resolving.is_none(), "{case}");
    }
}

/// What you sacrificed to an earlier Innocent Blood isn't "a creature this way".
#[test]
fn rise_of_the_witch_king_forgets_an_earlier_sacrifice() {
    let mut g = off_turn(4);
    let blood = hand(&mut g, "Innocent Blood");
    play(&mut g, Action::Cast(blood), usual);
    assert_eq!(g.creatures(0).count(), 1);
    let last = g.creatures(0).next().expect("a creature");
    g.move_card(last, Zone::Exile);
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
    }
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    let c = hand(&mut g, "Rise of the Witch-king");
    let mut seen = Seen {
        events: act(&mut g, Action::Cast(c)),
        ..Seen::default()
    };
    resolve(&mut g, &mut seen, usual, |g| g.pending == Pending::Decide(2));
    g.concede(2);
    resolve(&mut g, &mut seen, usual, |_| false);
    assert_eq!(asked(&seen, "LpPbAsk"), [3, 1]);
    assert!(
        asked(&seen, "ReturnOtherPermanent").is_empty(),
        "you had no creature"
    );
}

// ---- Gleaming Splendor ----

#[test]
fn gleaming_splendor_draws_in_turn_order_whatever_the_targets_order() {
    for (first, second, want) in [(0, 3, [3, 0]), (3, 0, [3, 0]), (1, 2, [2, 1])] {
        let f = move |g: &Game| {
            let l = g.legal_actions();
            [first, second]
                .map(|q| Action::Target(Target::Player(q)))
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or_else(|| usual(g))
        };
        let who = order(4, "Gleaming Splendor", Activate(0), Draws, nothing, f);
        assert_eq!(who, want, "targets {first}, {second}");
    }
}

// ---- Fixed in lane turnorder without a test ----

fn two_cards_each(g: &mut Game, _: ObjId) {
    for p in 0..g.n_players() {
        for _ in 0..2 {
            g.add_card(p, cid("Plains"), Zone::Hand);
        }
    }
}

/// Each player discards, then each sacrifices a creature, then each a land: every round in turn order.
#[test]
fn death_cloud_discards_and_sacrifices_in_turn_order() {
    for n in [2, 4] {
        let discards = Moves(Zone::Hand, Zone::Graveyard);
        let who = order(n, "Death Cloud", CastX(1), discards, two_cards_each, usual);
        assert_eq!(who, everyone(n), "{n} seats: discards");
        let sacrifices = Moves(Zone::Battlefield, Zone::Graveyard);
        let who = order(n, "Death Cloud", CastX(1), sacrifices, two_cards_each, usual);
        assert_eq!(who, everyone(n).repeat(2), "{n} seats: creatures, then lands");
    }
}

/// The votes start with you, as the card says; the damage goes in turn order.
#[test]
fn mob_verdict_votes_from_you_and_deals_damage_in_turn_order() {
    let vote = |g: &Game| match g.pending {
        Pending::Decide(p) if matches!(g.decision, Some(Decision::ChooseOpponent { .. })) => {
            Action::ChoosePlayer([1, 2, 3, 1][p])
        }
        _ => usual(g),
    };
    let who = order(4, "Mob Verdict", Cast, Asked("ChooseOpponent"), nothing, vote);
    assert_eq!(who, [0, 1, 2, 3]);
    let who = order(4, "Mob Verdict", Cast, Hit, nothing, vote);
    assert_eq!(who, opponents(4));
}

/// Everybody votes for themselves: each player draws one.
#[test]
fn cirdan_draws_in_turn_order() {
    for n in [2, 4] {
        let vote = |g: &Game| match (g.pending, &g.decision) {
            (Pending::Decide(p), Some(Decision::LpPbAsk { .. })) => Action::ChoosePlayer(p),
            _ => usual(g),
        };
        let who = order(n, "Círdan the Shipwright", Cast, Draws, nothing, vote);
        assert_eq!(who, everyone(n), "{n} seats");
    }
}

#[test]
fn damage_to_each_opponent_from_class_unsealing_and_rod() {
    each_opponent_after("Sorcerer Class", With("Divination"), Hit, |g, c| {
        g.objects[c.0 as usize].class_level = 3;
    });
    each_opponent("Sarkhan's Unsealing", With("Pathrazer of Ulamog"), Hit);
    // A second Rod, cast: its Hero has it. The first one is attached to nothing.
    each_opponent_after("Black Mage's Rod", With("Sol Ring"), Hit, |g, _| {
        let rod = hand(g, "Black Mage's Rod");
        play(g, Action::Cast(rod), usual);
        while g.pending != Pending::Priority(0) {
            act(g, Action::PassPriority);
        }
    });
}
