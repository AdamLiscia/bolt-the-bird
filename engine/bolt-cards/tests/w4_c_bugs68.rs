//! Push 4, lane bugs68: three faults found by reading (bestow and flash, Dragonhawk, players who left).
//! Helpers copied from handoff/push4/test_helpers.rs.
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone,
};
use common::act;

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

// ---- this lane's helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 attacks seat `q` with `who`; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The first stop with priority in `step` of turn `turn`, what triggered then still on the stack.
fn at(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(g.active)
    });
}

/// `at`, then everything on the stack resolves.
fn through(g: &mut Game, turn: u32, step: Step) {
    at(g, turn, step);
    settle(g);
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Passes until `done` (no attacks or blocks), answering targets and decisions with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// This turn's second main phase, everything before it resolved.
fn second_main(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let turn = g.turn;
    until(
        g,
        |g| {
            assert_eq!(g.turn, turn);
            g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        },
        f,
    );
}

/// `x` is attached to `to`.
fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    g.objects[x.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 casts an instant at `x`; what it leaves on the stack stays there.
fn at_instant(g: &mut Game, name: &str, x: ObjId) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, at_object(x));
    }
    while zone(g, c) == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// Player `p` holds exactly `k` cards.
fn hold(g: &mut Game, p: usize, k: usize) {
    g.players[p].hand.truncate(k);
    while g.players[p].hand.len() < k {
        hand(g, p, "Forest");
    }
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Seat 1 has priority in seat 0's main phase.
fn seat_1_answers(g: &mut Game) {
    act(g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
}

/// "You may cast green creature spells as though they had flash." "The first creature spell you cast each
/// turn [...] can be cast as though it had flash." Bestowed, a spell is an Aura and no creature (CR
/// 702.103b), and "only its characteristics as modified by the bestow ability are evaluated to determine if it
/// can be cast" (CR 702.103d).
#[test]
fn flash_for_creature_spells_does_not_let_them_be_bestowed() {
    for (lord, card) in [
        ("Yeva, Nature's Herald", "Springheart Nantuko"),
        ("Yeva, Nature's Herald", "Boon Satyr"),
        ("Radagast of Rhosgobel", "Nighthowler"),
    ] {
        supported(lord);
        supported(card);
        let own_flash = card == "Boon Satyr";
        for n in [2, 4] {
            let mut g = game_n(n);
            put(&mut g, 1, "Bear Cub");
            let c = hand(&mut g, 1, card);
            let (creature, bestowed) = (Action::Cast(c), Action::CastAlternative(c));
            let mut without = g.clone();
            seat_1_answers(&mut without);
            assert_eq!(can(&without, creature), own_flash, "{card}");
            assert_eq!(can(&without, bestowed), own_flash, "{card}");

            put(&mut g, 1, lord);
            let mut orrery = g.clone();
            seat_1_answers(&mut g);
            assert!(can(&g, creature), "{lord}: {card}");
            assert_eq!(can(&g, bestowed), own_flash, "{lord}: {card}");
            // In its own main phase, either.
            turn_of(&mut g, 4, 1);
            assert!(can(&g, creature) && can(&g, bestowed), "{card}");

            // "You may cast spells as though they had flash": either.
            put(&mut orrery, 1, "Vedalken Orrery");
            seat_1_answers(&mut orrery);
            assert!(can(&orrery, creature) && can(&orrery, bestowed), "{card}");
        }
    }
}

/// "At the beginning of your next end step, Dragonhawk deals 2 damage to each opponent for each of those cards
/// that are still exiled." The source is the Dragonhawk that exiled them (CR 603.7e): one that died and came
/// back is a new object (CR 400.7).
#[test]
fn dragonhawks_end_step_damage_is_from_the_one_that_exiled_the_cards() {
    supported("Dragonhawk, Fate's Tempest");
    for n in [2, 4] {
        for comes_back in [false, true] {
            let mut g = game_n(n);
            let d = hand(&mut g, 0, "Dragonhawk, Fate's Tempest");
            cast_with(&mut g, d, first);
            let mut sources = vec![g.obj(d).zcc];
            untap(&mut g, 0);
            let murder = hand(&mut g, 0, "Murder");
            cast_with(&mut g, murder, pick(vec![Target::Object(d)]));
            assert_eq!(zone(&g, d), Zone::Graveyard);
            if comes_back {
                untap(&mut g, 0);
                let z = hand(&mut g, 0, "Zombify");
                cast_with(&mut g, z, pick(vec![Target::Object(d)]));
                assert_eq!(zone(&g, d), Zone::Battlefield);
                sources.push(g.obj(d).zcc); // it exiled a card too
            }
            at(&mut g, 3, Step::End);
            let mut found: Vec<u32> = g.items.iter().filter_map(|i| i.source_zcc).collect();
            found.sort_unstable();
            assert_eq!(g.items.len(), sources.len());
            assert_eq!(found, sources, "comes back: {comes_back}");
            settle(&mut g);
            let left = 40 - 2 * sources.len() as i32;
            assert_eq!(g.players[0].life, 40);
            assert!((1..n).all(|q| g.players[q].life == left), "each opponent");
        }
    }
}

// ---- A player leaves the game: what the log goes on hiding ----

/// A four-player game with its whole event log, kept as the Python binding keeps it.
struct Logged {
    g: Game,
    log: Vec<Event>,
}

impl Logged {
    fn new() -> Logged {
        Logged {
            g: game_n(4),
            log: Vec::new(),
        }
    }

    fn act(&mut self, a: Action) {
        self.log.extend(act(&mut self.g, a));
    }

    /// Passes (no attacks or blocks) until `done`, answering with the first of `want` that is legal.
    fn until(&mut self, want: &[Action], done: impl Fn(&Game) -> bool) {
        let mut guard = 0;
        while !done(&self.g) {
            guard += 1;
            assert!(guard < 2000, "stuck at {:?}", self.g.pending);
            let l = self.g.legal_actions();
            let a = match self.g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0]),
            };
            self.act(a);
        }
    }

    /// Does `a`, and everything on the stack resolves.
    fn play(&mut self, a: Action, want: &[Action]) {
        self.act(a);
        self.until(want, |g| {
            g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
        });
    }

    /// Seat 0 kills seat `q`, which leaves the game with all it owns.
    fn seat_leaves(&mut self, q: usize) {
        self.g.players[q].life = 3;
        let b = hand(&mut self.g, 0, "Lightning Bolt");
        self.play(Action::Cast(b), &[at_player(q)]);
        assert!(self.g.has_left(q));
    }

    /// Where `c` moved, and whether the log names it there.
    fn moves(&self, c: ObjId) -> Vec<(Zone, Zone, bool)> {
        let secret = self.g.secret_moves(&self.log);
        let all = self.log.iter().enumerate();
        all.filter_map(|(i, e)| match *e {
            Event::Moved { card, from, to } if card == c => Some((from, to, !secret.contains(&i))),
            _ => None,
        })
        .collect()
    }
}

/// CR 702.143f: only face-down foretold cards are revealed as their owner leaves.
#[test]
fn a_card_exiled_face_down_stays_secret_as_its_owner_leaves() {
    supported("Praetor's Grasp");
    let mut t = Logged::new();
    let ring = library(&mut t.g, 2, "Sol Ring");
    let grasp = hand(&mut t.g, 0, "Praetor's Grasp");
    t.play(Action::Cast(grasp), &[at_player(2), Action::Pick(ring)]);
    let there = (Zone::Library, Zone::Exile, false);
    assert_eq!(t.moves(ring), [there]);
    t.seat_leaves(2);
    let left = (Zone::Exile, Zone::Left, false);
    assert_eq!(t.moves(ring), [there, left]);
    // And later on.
    t.until(&[], |g| g.turn == 5);
    assert_eq!(t.moves(ring), [there, left]);
}

#[test]
fn a_card_back_in_hand_stays_secret_as_its_owner_leaves() {
    supported("Apple of Eden, Isu Relic");
    let mut t = Logged::new();
    let ring = hand(&mut t.g, 2, "Sol Ring");
    let apple = put(&mut t.g, 0, "Apple of Eden, Isu Relic");
    t.play(Action::Activate(apple, 0), &[at_player(2)]);
    assert_eq!(zone(&t.g, ring), Zone::Exile);
    t.until(&[], |g| zone(g, ring) == Zone::Hand);
    // It's back at the end of a turn: the next main phase of seat 0 without a discard of it.
    t.until(&[], |g| g.pending == Pending::Priority(0));
    assert_eq!(zone(&t.g, ring), Zone::Hand);
    t.seat_leaves(2);
    let moves = t.moves(ring);
    assert_eq!(moves.last(), Some(&(Zone::Hand, Zone::Left, true)));
    assert!(moves[..2].iter().all(|m| !m.2), "{moves:?}");
}

#[test]
fn a_foretold_card_is_revealed_as_its_owner_leaves() {
    supported("Behold the Multiverse");
    let mut t = Logged::new();
    let c = hand(&mut t.g, 1, "Behold the Multiverse");
    t.until(&[], |g| {
        (g.turn, g.step, g.pending) == (4, Step::Main1, Pending::Priority(1))
    });
    t.play(Action::Activate(c, 0), &[]);
    assert_eq!(t.moves(c), [(Zone::Hand, Zone::Exile, false)]);
    t.until(&[], |g| g.pending == Pending::Priority(0));
    t.seat_leaves(1);
    let shown = [(Zone::Hand, Zone::Exile, true), (Zone::Exile, Zone::Left, true)];
    assert_eq!(t.moves(c), shown);
    // Still, once foretold cards that left are forgotten.
    t.until(&[], |g| g.turn == 6);
    assert_eq!(t.moves(c), shown);
}

#[test]
fn a_card_that_was_cast_since_is_public_as_its_owner_leaves() {
    let mut t = Logged::new();
    let c = hand(&mut t.g, 1, "Behold the Multiverse");
    t.until(&[], |g| {
        (g.turn, g.step, g.pending) == (4, Step::Main1, Pending::Priority(1))
    });
    t.play(Action::Activate(c, 0), &[]);
    t.until(&[], |g| {
        (g.turn, g.step, g.pending) == (8, Step::Main1, Pending::Priority(1))
    });
    t.play(Action::Cast(c), &[]);
    assert_eq!(zone(&t.g, c), Zone::Graveyard);
    t.until(&[], |g| g.pending == Pending::Priority(0));
    t.seat_leaves(1);
    assert!(t.moves(c).iter().all(|m| m.2));
}
