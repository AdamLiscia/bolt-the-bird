//! Cards push 4, core lane scales: Vampire Socialite, and the push 3 train's cards that give a
//! permanent counters as it enters or watch counters being put (one event, game/w4c_scales.rs).
//! Helpers copied from tests/w4_c_scales.rs.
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::obj;
use std::sync::{Arc, Mutex};

thread_local! {
    /// The sources of the abilities that triggered in this test, one entry for each time.
    static LOG: std::cell::RefCell<Vec<ObjId>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Applies `a`, noting what triggered.
fn act(g: &mut Game, a: Action) -> Vec<Event> {
    let events = common::act(g, a);
    LOG.with(|l| {
        l.borrow_mut().extend(events.iter().filter_map(|e| match e {
            Event::Triggered { source } => Some(*source),
            _ => None,
        }));
    });
    events
}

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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

// ---- the table: every enters-with path ----

const V: &str = "Vampire Nighthawk";
const SCALES: &str = "Hardened Scales";
const GRUMGULLY: &str = "Grumgully, the Generous";
const MIMIC: &str = "Metallic Mimic";
const VORINCLEX: &str = "Vorinclex, Monstrous Raider";
const LAEZEL: &str = "Lae'zel, Vlaakith's Champion";
const SEASON: &str = "Doubling Season";

/// The opponent the tests point at: seat 2 at four seats, not the next one.
fn far(n: usize) -> usize {
    if n > 2 {
        2
    } else {
        1
    }
}

/// Seat 0's Lightning Bolt to the far opponent: three damage to them this turn.
fn bolt_far(g: &mut Game) {
    let q = far(g.n_players());
    untap_basics(g);
    let bolt = hand(g, 0, "Lightning Bolt");
    cast_with(g, bolt, pick(vec![Target::Player(q)]));
}

/// How many times `source` triggered since the log was last cleared.
fn triggered(source: ObjId) -> usize {
    LOG.with(|l| l.borrow().iter().filter(|&&s| s == source).count())
}

fn clear_log() {
    LOG.with(|l| l.borrow_mut().clear());
}

/// Life the opponents of seat 0 lost.
fn lost(g: &Game) -> i32 {
    (1..g.n_players()).map(|p| 40 - g.players[p].life).sum()
}

const ALL_WILL_BE_ONE: &str = "All Will Be One";
const SOCIALITE: &str = "Vampire Socialite";

/// A game with `others` under seat 0's control.
fn table(n: usize, others: &[&str]) -> Game {
    let mut g = game_with(n, 8);
    for other in others {
        put(&mut g, 0, other);
    }
    g
}

fn counters(g: &Game, id: ObjId) -> i32 {
    o(g, id).counters
}

// ---- Vampire Socialite ----

/// "When this creature enters, if an opponent lost life this turn, put a +1/+1 counter on each
/// other Vampire you control."
#[test]
fn socialite_grows_your_other_vampires_if_an_opponent_lost_life() {
    for n in [2, 4] {
        for lost_life in [false, true] {
            let mut g = table(n, &[]);
            let mine = [put(&mut g, 0, V), put(&mut g, 0, V)];
            let elf = put(&mut g, 0, "Llanowar Elves");
            let theirs = put(&mut g, far(n), V);
            if lost_life {
                bolt_far(&mut g);
            }
            clear_log();
            let s = cast(&mut g, SOCIALITE, first);
            let k = i32::from(lost_life);
            assert_eq!(mine.map(|v| counters(&g, v)), [k, k], "{n} seats");
            assert_eq!(counters(&g, s), 0, "{n} seats: \"other\"");
            assert_eq!((counters(&g, elf), counters(&g, theirs)), (0, 0));
            assert_eq!(
                triggered(s),
                usize::from(lost_life),
                "{n} seats: an intervening if"
            );
        }
    }
}

/// Only an opponent's loss counts, not your own.
#[test]
fn socialite_ignores_your_own_loss_of_life() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let v = put(&mut g, 0, V);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(0)]));
        assert_eq!(g.players[0].life, 37);
        cast(&mut g, SOCIALITE, first);
        assert_eq!(counters(&g, v), 0, "{n} seats");
        let later = cast(&mut g, V, first);
        assert_eq!(counters(&g, later), 0, "{n} seats");
    }
}

/// "As long as an opponent lost life this turn, each other Vampire you control enters with an
/// additional +1/+1 counter on it."
#[test]
fn your_vampires_enter_with_a_counter_this_turn_only() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let s = put(&mut g, 0, SOCIALITE);
        let early = cast(&mut g, V, first);
        assert_eq!(counters(&g, early), 0, "{n} seats: nobody lost life yet");
        bolt_far(&mut g);
        let v = cast(&mut g, V, first);
        let elf = cast(&mut g, "Llanowar Elves", first);
        assert_eq!((counters(&g, v), counters(&g, elf)), (1, 0), "{n} seats");
        assert_eq!((counters(&g, s), counters(&g, early)), (0, 0), "{n} seats");
        // A second one enters with a counter, and its own trigger grows the others.
        let second = cast(&mut g, SOCIALITE, first);
        assert_eq!(
            [second, s, early, v].map(|x| counters(&g, x)),
            [1, 1, 1, 2],
            "{n} seats"
        );
        let both = cast(&mut g, V, first);
        assert_eq!(counters(&g, both), 2, "{n} seats: one from each");
        // Your next turn: nobody has lost life in it.
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        let late = cast(&mut g, V, first);
        assert_eq!(counters(&g, late), 0, "{n} seats: another turn");
    }
}

/// An opponent's Vampire doesn't get the counter, and an opponent's Socialite doesn't help yours.
#[test]
fn socialite_is_for_its_controllers_vampires() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        put(&mut g, far(n), SOCIALITE);
        bolt_far(&mut g);
        let v = cast(&mut g, V, first);
        assert_eq!(counters(&g, v), 0, "{n} seats");
    }
}

/// Bloodlord's three (bloodthirst) and Socialite's one are one event: one plus one from Hardened
/// Scales, one halving by an opponent's Vorinclex, one trigger with the total.
#[test]
fn bloodlord_and_socialite_are_one_event() {
    for n in [2, 4] {
        for (yours, theirs, want) in [
            (vec![], None, 4),
            (vec![SCALES], None, 5),
            (vec![SCALES, SCALES], None, 6),
            (vec![SCALES, SEASON], None, 10),
            (vec![SCALES, GRUMGULLY], None, 6),
            (vec![], Some(VORINCLEX), 2),
            (vec![SCALES], Some(VORINCLEX), 2),
        ] {
            let mut g = table(n, &yours);
            put(&mut g, 0, SOCIALITE);
            if let Some(other) = theirs {
                put(&mut g, far(n), other);
            }
            bolt_far(&mut g);
            let will = put(&mut g, 0, ALL_WILL_BE_ONE);
            let before = lost(&g);
            clear_log();
            let b = cast(&mut g, "Bloodlord of Vaasgoth", |g| {
                pick(vec![Target::Player(far(g.n_players()))])(g)
            });
            assert_eq!(counters(&g, b), want, "{n} seats, {yours:?}, {theirs:?}");
            assert_eq!(triggered(will), 1, "{n} seats, {yours:?}, {theirs:?}");
            assert_eq!(lost(&g) - before, want, "{n} seats, {yours:?}, {theirs:?}");
        }
    }
}

/// Returned with counters of its own, too.
#[test]
fn a_returned_vampire_and_socialite_are_one_event() {
    for n in [2, 4] {
        let mut g = table(n, &[SCALES, SOCIALITE]);
        bolt_far(&mut g);
        let v = graveyard(&mut g, 0, V);
        zap(&mut g, "Evil Reawakened", v, first);
        assert_eq!(counters(&g, v), 2 + 1 + 1, "{n} seats");
    }
}

// ---- the push 3 train's cards ----

/// Grave Endeavor returns a creature "with" counters, so they and Grumgully's are one event.
#[test]
fn grave_endeavors_counters_are_part_of_entering() {
    for n in [2, 4] {
        let mut plain = table(n, &[]);
        let mut g = table(n, &[SCALES, GRUMGULLY]);
        let will = put(&mut g, 0, ALL_WILL_BE_ONE);
        let mut got = Vec::new();
        for g in [&mut plain, &mut g] {
            let v = graveyard(g, 0, V);
            clear_log();
            g.w3cg_seed(1); // the same dice in both games
            cast(g, "Grave Endeavor", first);
            assert_eq!(o(g, v).zone, Zone::Battlefield, "{n} seats");
            got.push(counters(g, v));
        }
        assert_eq!(got[1], got[0] + 1 + 1, "{n} seats");
        assert_eq!(triggered(will), 1, "{n} seats");
    }
}

/// Terrasymbiosis: "whenever you put one or more +1/+1 counters on a creature you control, you may
/// draw that many cards" triggers once for an entry, with the total.
#[test]
fn terrasymbiosis_sees_one_entry_once() {
    for n in [2, 4] {
        let mut g = table(n, &[GRUMGULLY]);
        let t = put(&mut g, 0, "Terrasymbiosis");
        let v = graveyard(&mut g, 0, V);
        let cards = g.players[0].hand.len();
        clear_log();
        zap(&mut g, "Evil Reawakened", v, yes_or_first);
        assert_eq!(counters(&g, v), 3, "{n} seats");
        assert_eq!(triggered(t), 1, "{n} seats");
        assert_eq!(g.players[0].hand.len(), cards + 3, "{n} seats: that many");
    }
}

#[test]
fn every_card_here_is_supported() {
    for name in bolt_cards::scripts::W4_C_SCALES_SCRIPTED {
        supported(name);
    }
    for name in ["Grave Endeavor", "Terrasymbiosis", "Bloodlord of Vaasgoth"] {
        supported(name);
    }
}
