//! Cards push 4, core lane bugs27: evolve triggers only for a bigger creature, who puts the counters a
//! permanent enters with, what "double the number of +1/+1 counters" doubles, and Gallia's counter.
//! Engine: game/w4c_bugs27.rs. Helpers copied from tests/w4_c_scales2.rs.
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

// ---- evolve (CR 702.100) ----

/// Seat 0 casts `name`; stops with `source`'s ability on the stack.
fn cast_until_triggered(g: &mut Game, name: &str, source: ObjId) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    let mut guard = 0;
    while !g.items.iter().any(|i| i.source == source) {
        guard += 1;
        assert!(guard < 100, "{name}: no trigger, at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    c
}

/// "Whenever a creature you control enters, if that creature has greater power or toughness than
/// this creature": with an equal or smaller one it doesn't trigger at all (CR 603.4).
#[test]
fn evolve_triggers_only_for_a_bigger_creature() {
    for n in [2, 4] {
        for (name, power, toughness) in [
            ("Experiment One", 1, 1),
            ("Ray Fillet, Wave Warrior", 0, 2),
            ("Pollywog Prodigy", 1, 3),
            ("Fathom Mage", 1, 1),
            ("Hulkling, Burgeoning Bruiser", 2, 3),
            ("Gyre Sage", 1, 2),
            ("Scurry Oak", 1, 2),
            ("Dinosaur Egg", 0, 3),
        ] {
            for (other, p, t) in [
                ("Llanowar Elves", 1, 1),
                ("Grizzly Bears", 2, 2),
                ("Wall of Omens", 0, 4),
                ("Serra Angel", 4, 4),
            ] {
                let mut g = table(n, &[]);
                let c = put(&mut g, 0, name);
                assert_eq!((g.power(c), g.toughness(c)), (power, toughness), "{name}");
                clear_log();
                cast(&mut g, other, first);
                let bigger = p > power || t > toughness;
                assert_eq!(counters(&g, c), i32::from(bigger), "{name}, {other}, {n} seats");
                // The Mage and the Oak have another ability that sees the counter.
                let own = 1 + usize::from(["Fathom Mage", "Scurry Oak"].contains(&name));
                let want = if bigger { own } else { 0 };
                assert_eq!(triggered(c), want, "{name}, {other}, {n} seats");
            }
        }
    }
}

/// The creature is compared with the counters it entered with, riot's included.
#[test]
fn evolve_sees_the_counters_the_creature_entered_with() {
    for n in [2, 4] {
        for helper in [GRUMGULLY, "Rhythm of the Wild"] {
            let mut g = table(n, &[helper]);
            let sage = put(&mut g, 0, "Gyre Sage"); // 1/2
            let elves = cast(&mut g, "Llanowar Elves", first);
            assert_eq!(counters(&g, elves), 1, "{helper}");
            assert_eq!(counters(&g, sage), 1, "{helper}, {n} seats: a 2/2");
        }
    }
}

/// The comparison is made again as evolve resolves.
#[test]
fn evolve_checks_again_as_it_resolves() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let sage = put(&mut g, 0, "Gyre Sage");
        cast_until_triggered(&mut g, "Grizzly Bears", sage);
        plus(&mut g, sage, 1); // now 2/3
        settle(&mut g);
        assert_eq!(counters(&g, sage), 1, "{n} seats: no longer smaller");
    }
}

/// Evolve doesn't target the creature: if it has left, its last known power and toughness count
/// (CR 608.2h).
#[test]
fn evolve_uses_the_last_known_size_of_a_creature_that_left() {
    for n in [2, 4] {
        for (grown, want) in [(0, 1), (1, 1)] {
            let mut g = table(n, &[]);
            let sage = put(&mut g, 0, "Gyre Sage");
            let bears = cast_until_triggered(&mut g, "Grizzly Bears", sage);
            plus(&mut g, sage, grown);
            zap(&mut g, "Lightning Bolt", bears, first);
            assert_eq!(o(&g, bears).zone, Zone::Graveyard);
            assert_eq!(counters(&g, sage), want, "{n} seats, {grown} on it already");
        }
    }
}

// ---- who puts the counters a permanent enters with (CR 122.6a) ----
// All Will Be One: "Whenever you put one or more counters on a permanent or player, ..."
// Generous Patron: "Whenever you put one or more counters on a creature you don't control, draw a card."
// The Great Goblin: "Whenever you put one or more counters on a Goblin, Orc, or Army you control, ..."
// Planar Incision: "Exile target artifact or creature, then return it to the battlefield under its
// owner's control with a +1/+1 counter on it."

/// The creature enters under its owner's control, so its owner puts the counter, not the player
/// who cast Planar Incision.
#[test]
fn the_owner_puts_the_counter_a_returned_creature_enters_with() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let mine = put(&mut g, 0, ALL_WILL_BE_ONE);
        let theirs = put(&mut g, far(n), ALL_WILL_BE_ONE);
        put(&mut g, 0, "Generous Patron");
        let v = put(&mut g, far(n), V);
        let cards = g.players[0].hand.len();
        clear_log();
        zap(&mut g, "Planar Incision", v, first);
        assert_eq!((o(&g, v).controller, counters(&g, v)), (far(n), 1));
        assert_eq!((triggered(mine), triggered(theirs)), (0, 1), "{n} seats");
        assert_eq!(g.players[0].hand.len(), cards, "{n} seats: Generous Patron");
    }
}

#[test]
fn the_great_goblin_sees_its_controllers_goblin_enter_with_a_counter() {
    for n in [2, 4] {
        let mut g = table(n, &["The Great Goblin"]);
        let theirs = put(&mut g, far(n), "The Great Goblin");
        let goblin = put(&mut g, far(n), "Krenko, Mob Boss");
        clear_log();
        zap(&mut g, "Planar Incision", goblin, first);
        assert_eq!(triggered(theirs), 1, "{n} seats");
    }
}

/// Counters of another kind too: Wishclaw Talisman enters with three wish counters.
#[test]
fn the_owner_puts_the_other_counters_it_enters_with() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let mine = put(&mut g, 0, ALL_WILL_BE_ONE);
        let theirs = put(&mut g, far(n), ALL_WILL_BE_ONE);
        let talisman = put(&mut g, far(n), "Wishclaw Talisman");
        clear_log();
        zap(&mut g, "Planar Incision", talisman, first);
        assert_eq!(o(&g, talisman).kind_counters, 3);
        assert_eq!(triggered(mine), 0, "{n} seats");
        assert!(triggered(theirs) > 0, "{n} seats");
    }
}

/// A counter a spell puts on a permanent already there is put by the spell's controller, as before.
#[test]
fn a_spells_controller_puts_counters_on_what_is_already_there() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let mine = put(&mut g, 0, ALL_WILL_BE_ONE);
        let theirs = put(&mut g, far(n), ALL_WILL_BE_ONE);
        put(&mut g, 0, "Generous Patron");
        let v = put(&mut g, far(n), V);
        let cards = g.players[0].hand.len();
        clear_log();
        zap(&mut g, "Fleeting Flight", v, pick(vec![Target::Player(far(n))]));
        assert_eq!(counters(&g, v), 1);
        assert_eq!((triggered(mine), triggered(theirs)), (1, 0), "{n} seats");
        assert_eq!(g.players[0].hand.len(), cards + 1, "{n} seats: Generous Patron");
    }
}

// ---- "double the number of +1/+1 counters" and "of each kind of counter" ----

/// Solidarity of Heroes, Sazh Katzroy and Bright-Palm double +1/+1 counters only: a stun counter
/// stays one.
#[test]
fn doubling_plus_counters_leaves_stun_counters_alone() {
    for n in [2, 4] {
        for (name, want) in [
            ("Solidarity of Heroes", 4),
            ("Sazh Katzroy", 6), // one more first
            ("Bright-Palm, Soul Awakener", 4),
        ] {
            let mut g = multi(n);
            let v = put(&mut g, 0, V);
            plus(&mut g, v, 2);
            g.objects[v.0 as usize].stun = 1;
            if name == "Solidarity of Heroes" {
                let spell = hand(&mut g, 0, name);
                cast_with(&mut g, spell, pick(vec![obj(v)]));
            } else {
                let c = put(&mut g, 0, name);
                attack(&mut g, &[(c, far(n))], pick(vec![obj(v)]));
            }
            assert_eq!((counters(&g, v), o(&g, v).stun), (want, 1), "{name}, {n} seats");
        }
    }
}

/// Zimone: "Double the number of each kind of counter on up to two target creatures and/or
/// artifacts you control."
#[test]
fn zimone_doubles_each_kind_of_counter() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let zimone = put(&mut g, 0, "Zimone, Paradox Sculptor");
        let v = put(&mut g, 0, V);
        plus(&mut g, v, 2);
        g.objects[v.0 as usize].stun = 1;
        let talisman = put(&mut g, 0, "Wishclaw Talisman");
        g.objects[talisman.0 as usize].kind_counters = 3;
        activate(&mut g, zimone, 0, pick(vec![obj(v), obj(talisman)]));
        assert_eq!((counters(&g, v), o(&g, v).stun), (4, 2), "{n} seats");
        assert_eq!(o(&g, talisman).kind_counters, 6, "{n} seats: wish counters");
    }
}

// ---- Gallia, Tragic Host ----

/// "Return this card from your graveyard to the battlefield tapped with a +1/+1 counter on her":
/// the counter is part of entering, one event with Grumgully's.
#[test]
fn gallias_counter_is_part_of_entering() {
    for n in [2, 4] {
        for (others, want) in [
            (vec![], 1),
            (vec![SCALES], 2),
            (vec![GRUMGULLY], 2),
            (vec![SCALES, GRUMGULLY], 3),
        ] {
            let mut g = table(n, &others);
            let will = put(&mut g, 0, ALL_WILL_BE_ONE);
            let gallia = graveyard(&mut g, 0, "Gallia, Tragic Host");
            let bears = graveyard(&mut g, 0, "Grizzly Bears");
            clear_log();
            act(&mut g, Action::ActivateWith(gallia, 0, bears));
            settle(&mut g);
            let it = o(&g, gallia);
            assert_eq!((it.zone, it.tapped), (Zone::Battlefield, true), "{n} seats");
            assert_eq!(it.counters, want, "{n} seats, {others:?}");
            assert_eq!(triggered(will), 1, "{n} seats, {others:?}: one event");
        }
    }
}

// ---- Growth Curve ----

/// "Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on
/// that creature." Two events (All Will Be One triggers for each), each with its own replacements;
/// a stun counter stays one.
#[test]
fn growth_curve_adds_one_then_doubles() {
    supported("Growth Curve");
    for n in [2, 4] {
        for (others, before, want) in [
            (vec![], 0, 2),
            (vec![], 2, 6),
            (vec![SCALES], 0, 5),  // 1 + 1, then 2 + 1 more
            (vec![SCALES], 2, 9),  // 2 + 2, then 4 + 1 more
            (vec![SEASON], 0, 6),  // 2, then 4 more
            (vec![SEASON], 2, 12), // 2 + 2, then 8 more
        ] {
            let mut g = table(n, &others);
            let will = put(&mut g, 0, ALL_WILL_BE_ONE);
            let v = put(&mut g, 0, V);
            plus(&mut g, v, before);
            g.objects[v.0 as usize].stun = 1;
            clear_log();
            zap(&mut g, "Growth Curve", v, pick(vec![Target::Player(far(n))]));
            let at = format!("{n} seats, {others:?}, {before} before");
            assert_eq!((counters(&g, v), o(&g, v).stun), (want, 1), "{at}");
            assert_eq!(triggered(will), 2, "{at}");
            assert_eq!(g.players[far(n)].life, 40 - (want - before), "{at}");
        }
    }
}

#[test]
fn growth_curve_targets_only_your_creatures() {
    for n in [2, 4] {
        let mut g = table(n, &[SCALES]);
        let v = put(&mut g, 0, V);
        put(&mut g, far(n), V);
        let spell = hand(&mut g, 0, "Growth Curve");
        act(&mut g, Action::Cast(spell));
        assert_eq!(object_targets(&g), vec![v], "{n} seats");
    }
}

// ---- Semester's End ----

/// "Each of them enters with ... an additional loyalty counter on it if it's a planeswalker": one
/// event with the three Venser enters with anyway, so a replacement applies once to all four and
/// All Will Be One triggers once, for all of them. A creature returned with him has its own event.
#[test]
fn semesters_ends_loyalty_counter_is_part_of_entering() {
    for n in [2, 4] {
        for (others, loyalty, plus) in [
            (vec![], 4, 1),
            (vec![LAEZEL], 5, 2),
            (vec![SEASON], 8, 2),
            (vec![VORINCLEX], 8, 2),
            (vec![LAEZEL, SEASON], 10, 4),
        ] {
            let mut g = table(n, &others);
            let will = put(&mut g, 0, ALL_WILL_BE_ONE);
            let venser = put(&mut g, 0, "Venser, the Sojourner");
            g.objects[venser.0 as usize].loyalty = 1;
            let v = put(&mut g, 0, V);
            untap_basics(&mut g);
            let end = hand(&mut g, 0, "Semester's End");
            act(&mut g, Action::Cast(end));
            act(&mut g, Action::Target(obj(venser)));
            act(&mut g, Action::Target(obj(v)));
            run(&mut g, no_or_first);
            assert_eq!(o(&g, venser).zone, Zone::Exile);
            clear_log();
            drive(&mut g, Step::End, pick(vec![Target::Player(far(n))]));
            let at = format!("{n} seats, {others:?}");
            assert_eq!(o(&g, venser).zone, Zone::Battlefield, "{at}");
            assert_eq!((o(&g, venser).loyalty, counters(&g, v)), (loyalty, plus), "{at}");
            assert_eq!(triggered(will), 2, "{at}: one for Venser, one for the creature");
            assert_eq!(g.players[far(n)].life, 40 - loyalty - plus, "{at}");
        }
    }
}

/// An opponent's Vorinclex halves all of them at once: Ajani's four and one are five, so two (not
/// two and one more).
#[test]
fn an_opponents_vorinclex_halves_semesters_ends_loyalty_once() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        put(&mut g, far(n), VORINCLEX);
        let t = put(&mut g, 0, "Ajani Goldmane");
        zap(&mut g, "Semester's End", t, no_or_first);
        drive(&mut g, Step::End, first);
        assert_eq!(o(&g, t).loyalty, 2, "{n} seats");
        // The next planeswalker to enter gets nothing extra.
        assert!(g.lphs.enter_loyalty.is_none());
    }
}

// ---- Spark Double and other copies of a planeswalker ----

/// Seat 0 casts `clone` and copies `of`. All Will Be One's damage goes to the far opponent.
fn copy_of(g: &mut Game, clone: &str, of: ObjId) -> ObjId {
    let player = Action::Target(Target::Player(far(g.n_players())));
    cast(g, clone, move |g| {
        let l = g.legal_actions();
        [Action::Pick(of), player]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    })
}

/// Spark Double: "it enters with an additional loyalty counter on it if it's a planeswalker". One
/// event with Venser's three (CR 306.5b, 707.5), so a replacement applies once to all four and All
/// Will Be One triggers once. Clever Impersonator adds none, but its three are put the same way.
#[test]
fn a_copied_planeswalker_enters_with_all_its_loyalty_at_once() {
    for n in [2, 4] {
        for (clone, others, loyalty) in [
            ("Spark Double", vec![], 4),
            ("Spark Double", vec![LAEZEL], 5),
            ("Spark Double", vec![SEASON], 8),
            ("Spark Double", vec![VORINCLEX], 8),
            ("Spark Double", vec![LAEZEL, SEASON], 10),
            ("Clever Impersonator", vec![], 3),
            ("Clever Impersonator", vec![SEASON], 6),
        ] {
            let mut g = table(n, &others);
            let will = put(&mut g, 0, ALL_WILL_BE_ONE);
            // Clever Impersonator's copy is legendary: it copies an opponent's.
            let whose = if clone == "Spark Double" { 0 } else { far(n) };
            let venser = put(&mut g, whose, "Venser, the Sojourner");
            g.objects[venser.0 as usize].loyalty = 1;
            clear_log();
            let copy = copy_of(&mut g, clone, venser);
            let at = format!("{clone}, {n} seats, {others:?}");
            assert_eq!(g.def_of(copy).name, "Venser, the Sojourner", "{at}");
            assert_eq!(o(&g, copy).loyalty, loyalty, "{at}");
            assert_eq!(triggered(will), 1, "{at}: one event");
            assert_eq!(g.players[far(n)].life, 40 - loyalty, "{at}");
        }
    }
}

/// An opponent's Vorinclex halves Ajani's four and Spark Double's one at once: two, not three.
#[test]
fn an_opponents_vorinclex_halves_spark_doubles_loyalty_once() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        put(&mut g, far(n), VORINCLEX);
        let ajani = put(&mut g, 0, "Ajani Goldmane");
        g.objects[ajani.0 as usize].loyalty = 1;
        let copy = copy_of(&mut g, "Spark Double", ajani);
        assert_eq!((o(&g, copy).loyalty, o(&g, ajani).loyalty), (2, 1), "{n} seats");
        assert_eq!(
            o(&g, ajani).zone,
            Zone::Battlefield,
            "{n} seats: the copy isn't legendary"
        );
    }
}

/// Spark Double as a creature gets the +1/+1 counter and no loyalty, and leaves nothing for the
/// next planeswalker.
#[test]
fn spark_double_as_a_creature_gets_no_loyalty() {
    for n in [2, 4] {
        let mut g = table(n, &[]);
        let v = put(&mut g, 0, V);
        let copy = copy_of(&mut g, "Spark Double", v);
        assert_eq!((counters(&g, copy), o(&g, copy).loyalty), (1, 0), "{n} seats");
        let ajani = cast(&mut g, "Ajani Goldmane", first);
        assert_eq!(o(&g, ajani).loyalty, 4, "{n} seats");
    }
}
