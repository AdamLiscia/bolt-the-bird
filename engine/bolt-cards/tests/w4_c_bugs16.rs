//! Cards push 4, lane bugs16: suspected faults card lanes noted while reading the engine, checked
//! and fixed (bolt-core game/w4c_bugs16.rs). Helpers copied from tests/w3_s18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, PlayerId, SecretChoice, Step,
    Target, Zone,
};
use common::{act, obj, resolve_all};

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

// ---- Truth or Consequences: a secret vote (CR 701.38, game/mp_md.rs) ----

fn revealed(events: &[Event]) -> Vec<(PlayerId, SecretChoice)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::SecretChoiceRevealed { player, choice, .. } => Some((player, choice)),
            _ => None,
        })
        .collect()
}

/// Seat 0 casts Truth or Consequences in an `n`-player game, up to the first vote. Gives its
/// events so far too.
fn truth_or_consequences(n: usize) -> (Game, ObjId, Vec<Event>) {
    let mut g = multi(n);
    let c = hand(&mut g, 0, "Truth or Consequences");
    let mut events = act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::Decide(_)) {
        events.extend(act(&mut g, Action::PassPriority));
    }
    (g, c, events)
}

/// While votes are still being cast, the game says who has voted and who hasn't (the observation's
/// `vote`, by which the service masks each move's log line), and nothing of what was voted: not in
/// an event, and not in the question the next voter is asked. Then all are revealed together,
/// before the results.
#[test]
fn truth_or_consequences_votes_stay_secret_until_the_last() {
    for n in [2, 4] {
        for votes in [[0u8, 1, 0, 1], [1, 0, 1, 1], [0, 0, 0, 0]] {
            let votes = &votes[..n];
            let (mut g, c, mut events) = truth_or_consequences(n);
            let hand_before = g.players[0].hand.len();
            let mut last = Vec::new();
            for (q, &v) in votes.iter().enumerate() {
                assert_eq!(
                    g.pending,
                    Pending::Decide(q),
                    "{n} seats: you first, in turn order"
                );
                let open = g
                    .mpmd
                    .vote
                    .as_ref()
                    .expect("the vote is open, so its moves are masked");
                assert_eq!(open.source, c);
                assert_eq!(open.voted(), (0..q).collect::<Vec<_>>());
                assert_eq!(open.waiting(), (q..n).collect::<Vec<_>>());
                assert!(
                    revealed(&events).is_empty(),
                    "nothing shown before seat {q} votes"
                );
                // The same question whatever was voted before.
                assert_eq!(
                    format!("{:?}", g.decision),
                    "Some(LaneW3cG(TruthOrConsequences))",
                    "seat {q}"
                );
                assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
                last = act(&mut g, Action::Mode(v));
                events.extend(last.clone());
            }
            let want: Vec<(PlayerId, SecretChoice)> = votes
                .iter()
                .enumerate()
                .map(|(q, &v)| (q, SecretChoice::Word(["truth", "consequences"][v as usize])))
                .collect();
            assert_eq!(revealed(&events), want, "{n} seats: every vote, in voting order");
            assert_eq!(revealed(&last), want, "all at once, after the last vote");
            assert!(g.mpmd.vote.is_none(), "the vote is over");
            let reveal = last
                .iter()
                .rposition(|e| matches!(e, Event::SecretChoiceRevealed { .. }))
                .unwrap();
            if let Some(d) = last.iter().position(|e| matches!(e, Event::Damage { .. })) {
                assert!(reveal < d, "revealed, then counted");
            }
            settle(&mut g);
            // Counted as before.
            let truths = votes.iter().filter(|&&v| v == 0).count();
            assert_eq!(g.players[0].hand.len(), hand_before + truths, "a card per truth");
            let lost: i32 = (1..n).map(|q| 40 - life(&g)[q]).sum();
            assert_eq!(lost, 3 * (n - truths) as i32, "3 damage per consequences");
            assert_eq!(life(&g)[0], 40);
        }
    }
}

/// A later move of a player who voted isn't masked: nothing stays open for the next decision.
#[test]
fn a_second_truth_or_consequences_is_its_own_vote() {
    for n in [2, 4] {
        let (mut g, _, _) = truth_or_consequences(n);
        for _ in 0..n {
            act(&mut g, Action::Mode(0));
        }
        settle(&mut g);
        let c = hand(&mut g, 0, "Truth or Consequences");
        act(&mut g, Action::Cast(c));
        assert!(g.mpmd.vote.is_none(), "not before it resolves");
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        let open = g.mpmd.vote.as_ref().expect("open again");
        assert_eq!((open.source, open.voted()), (c, vec![]));
    }
}

/// A player who leaves instead of voting (CR 800.4a) doesn't cost anyone else their vote.
#[test]
fn truth_or_consequences_everyone_left_votes_when_a_player_leaves() {
    for leaver in 1..4 {
        let (mut g, _, _) = truth_or_consequences(4);
        let mut asked = Vec::new();
        for _ in 0..4 {
            let Pending::Decide(q) = g.pending else { break };
            if q == leaver {
                g.concede(q);
                continue;
            }
            asked.push(q);
            act(&mut g, Action::Mode(0));
        }
        let want: Vec<PlayerId> = (0..4).filter(|&q| q != leaver).collect();
        assert_eq!(asked, want, "seat {leaver} left");
        assert!(g.mpmd.vote.is_none());
    }
}
