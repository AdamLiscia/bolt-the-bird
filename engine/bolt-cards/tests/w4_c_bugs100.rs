//! Push 4 core, lane bugs100: Jinnie Fay's question when a player leaves the game (game/w4c_bugs100.rs),
//! at two and four seats. Helpers copied from tests/w4_c_convoke.rs. Rules quoted from the Comprehensive
//! Rules effective November 6, 2026.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CardDef, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};
use std::sync::Arc;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    game_of(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on the cards `defs`, the CMD pool's with some changed.
fn game_of(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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

fn game2() -> Game {
    game_n(2)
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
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

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// Passes until player `q` has priority, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// -`n` for each opponent of seat 0.
fn each_opponent(g: &Game, n: i32) -> Vec<i32> {
    (0..g.n_players()).map(|p| if p == 0 { 0 } else { -n }).collect()
}

/// `n` permanents `name` for seat 0.
fn several(g: &mut Game, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, 0, name)).collect()
}

const FAY: &str = "Jinnie Fay, Jetmir's Second";

/// How many tokens Jinnie Fay's question to seat `p` is about.
fn asks_fay(g: &Game, p: usize) -> usize {
    assert_eq!(g.pending, Pending::Decide(p), "{:?}", g.decision);
    match &g.decision {
        Some(Decision::LpJnTokensInstead { player, tokens, .. }) => {
            assert_eq!(*player, p);
            tokens.len()
        }
        d => panic!("not Jinnie Fay's question: {d:?}"),
    }
}

/// Passes until something is asked, or the stack is empty.
fn until_asked(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::Decide(_)) || (g.items.is_empty() && g.triggered.is_empty())
    });
}

/// Seat 0 casts Big Score ("Draw two cards and create two Treasure tokens."), answers its own Jinnie Fay
/// with Dogs, and the spell finishes resolving.
fn big_score_resolves(g: &mut Game) {
    assert_eq!(g.pending, Pending::Priority(0));
    let (spell, discard) = (hand(g, 0, "Big Score"), hand(g, 0, "Plains"));
    act(g, Action::CastWith(spell, discard));
    until_asked(g);
    assert_eq!(asks_fay(g, 0), 2);
    act(g, Action::Mode(2));
    assert_eq!(g.obj(spell).zone, Zone::Graveyard, "it finished resolving");
    settle(g);
    assert_eq!(tokens(g, 0, "Dog").len(), 2);
}

/// Jinnie Fay asks outside a resolution: Inkshield's tokens come as combat damage is dealt. The player
/// asked leaves the game, which goes on, and the next question, in a resolution, goes back to it.
#[test]
fn the_player_jinnie_fay_asks_before_priority_leaves() {
    for n in [2, 4] {
        for concedes in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, FAY);
            put(&mut g, 1, FAY);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let shield = hand(&mut g, 1, "Inkshield");
            declare(&mut g, 1, &[bears]);
            pass_to(&mut g, 1);
            act(&mut g, Action::Cast(shield));
            advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
            assert_eq!((g.step, asks_fay(&g, 1)), (Step::CombatDamage, 2));
            if concedes {
                g.concede(1);
                if n == 2 {
                    assert_eq!(g.pending, Pending::GameOver);
                    continue;
                }
            } else {
                act(&mut g, Action::Mode(1));
                assert_eq!(tokens(&g, 1, "Cat").len(), 2);
            }
            assert_eq!(g.pending, Pending::Priority(0), "{n} seats: the game goes on");
            big_score_resolves(&mut g);
            advance(&mut g, |g| g.step == Step::Main2);
            assert_eq!(g.turn, 3);
        }
    }
}

/// CR 800.4a: the rest of the spell happens without the player who was asked.
#[test]
fn the_player_jinnie_fay_asks_in_a_resolution_leaves() {
    for n in [2, 4] {
        for concedes in [false, true] {
            let mut g = multi(n);
            put(&mut g, 1, FAY);
            several(&mut g, "Wastes", 4);
            // "Target player creates X 0/1 ... Eldrazi Spawn", "Target player scries X, then draws a card".
            let command = hand(&mut g, 0, "Kozilek's Command");
            act(&mut g, Action::CastModal(command, 0));
            act(&mut g, Action::Amount(2));
            act(&mut g, Action::Target(Target::Player(1)));
            act(&mut g, Action::Target(Target::Player(0)));
            let before = g.players[0].hand.len();
            until_asked(&mut g);
            assert_eq!(asks_fay(&g, 1), 2);
            if concedes {
                g.concede(1);
                if n == 2 {
                    assert_eq!(g.pending, Pending::GameOver);
                    continue;
                }
            } else {
                act(&mut g, Action::Mode(1));
            }
            assert_eq!(g.pending, Pending::Decide(0));
            assert!(
                matches!(g.decision, Some(Decision::Scry { .. })),
                "{:?}",
                g.decision
            );
            settle(&mut g);
            assert_eq!(g.players[0].hand.len(), before + 1, "{n} seats: seat 0 draws");
            assert_eq!(g.obj(command).zone, Zone::Graveyard);
            assert_eq!(tokens(&g, 1, "Cat").len(), if concedes { 0 } else { 2 });
        }
    }
}

/// Two players have a Jinnie Fay and tokens waiting: whichever of them leaves, the other is still asked,
/// and the game goes on.
#[test]
fn another_player_with_a_jinnie_fay_is_still_asked() {
    for n in [2, 4] {
        for leaves in [None, Some(1), Some(2)] {
            let mut g = multi(n);
            put(&mut g, 1, FAY);
            if n == 4 {
                put(&mut g, 2, FAY);
            }
            // "When this creature dies, each player creates a Lander token."
            let rover = put(&mut g, 0, "Edge Rover");
            let murder = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(murder));
            act(&mut g, Action::Target(obj(rover)));
            until_asked(&mut g);
            assert_eq!(asks_fay(&g, 1), 1);
            if n == 2 {
                act(&mut g, Action::Mode(1));
            } else {
                match leaves {
                    Some(1) => g.concede(1),
                    Some(q) => {
                        g.concede(q);
                        assert_eq!(asks_fay(&g, 1), 1, "still seat 1's question");
                        act(&mut g, Action::Mode(1));
                    }
                    None => act(&mut g, Action::Mode(1)),
                }
                if leaves != Some(2) {
                    assert_eq!(asks_fay(&g, 2), 1);
                    act(&mut g, Action::Mode(2));
                    assert_eq!(tokens(&g, 2, "Dog").len(), 1);
                }
            }
            assert_eq!(g.pending, Pending::Priority(0), "{n} seats, {leaves:?} left");
            assert_eq!(
                tokens(&g, 1, "Cat").len(),
                usize::from(leaves != Some(1) || n == 2)
            );
            put(&mut g, 0, FAY);
            big_score_resolves(&mut g);
        }
    }
}

/// CR 701.63a: "that permanent's controller creates an N/N white Spirit creature token". It is that big as
/// it enters: "Whenever a creature you control with power 4 or greater enters, draw a card."
#[test]
fn endures_spirit_enters_with_its_size() {
    for n in [2, 4] {
        for (x, fay, draws) in [(3, false, 0), (4, false, 1), (4, true, 0)] {
            let mut g = multi(n);
            put(&mut g, 0, "Garruk's Uprising");
            if fay {
                put(&mut g, 0, FAY);
            }
            // "{X}{B}, {T}, Pay X life: This creature endures X."
            let krumar = put(&mut g, 0, "Krumar Initiate");
            let before = g.players[0].hand.len();
            act(
                &mut g,
                Action::ActivateX {
                    id: krumar,
                    n: 0,
                    victim: None,
                    x,
                },
            );
            run(&mut g, |g| match g.decision {
                Some(Decision::LpJnTokensInstead { .. }) => Action::Mode(1),
                _ => no_or_first(g), // a Spirit, no counters
            });
            assert_eq!(g.obj(krumar).counters, 0);
            let made = tokens(&g, 0, if fay { "Cat" } else { "Spirit" });
            assert_eq!(made.len(), 1);
            let size = if fay { 2 } else { i32::from(x) };
            assert_eq!((g.power(made[0]), g.toughness(made[0])), (size, size));
            assert_eq!(
                g.players[0].hand.len(),
                before + draws,
                "{n} seats, X = {x}, Jinnie Fay: {fay}"
            );
        }
    }
}
