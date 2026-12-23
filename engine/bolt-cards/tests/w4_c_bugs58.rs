//! Push 4 core, lane bugs58: the mana value and the card types of a spell on the stack are those of the half
//! that was cast, and a spell cast from a graveyard keeps the timing the other rules give it. Engine in
//! bolt-core/src/game/w4c_bugs58.rs. Helpers copied from w4_c_bugs48.rs.
//!
//! The rules (Comprehensive Rules effective November 6, 2026):
//!
//! - 202.3d: while a split card is on the stack, the mana value is that of the half chosen to be cast.
//! - 202.3e: X is the number chosen for it while the object is on the stack.
//! - 716.3b, 721.3b: "While on the stack as an Adventure [an Omen], the spell has only its alternative
//!   characteristics."
//! - 719.3b: a prototyped spell has the prototype's mana cost.
//! - 708.4: a face-down spell has no mana cost.
//! - 601.3b: an effect that lets a spell with certain qualities be cast as though it had flash.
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, Zone,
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
    // No opening hands or draw: each test deals its own.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

// Fronts, then what differs from them.
const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // creature {B}; instant {2}{B}
const BEANSTALK: &str = "Beanstalk Giant // Fertile Footsteps"; // creature {6}{G}; sorcery {2}{G}
const REALM: &str = "Realm-Cloaked Giant // Cast Off"; // creature {5}{W}{W}; sorcery {3}{W}{W}
const MANUAL: &str = "Monster Manual // Zoological Study"; // artifact {3}{G}; sorcery {2}{G}
const ARKENSTONE: &str = "The Arkenstone // Seek the Heart"; // artifact {5}; sorcery {2}{W}
const REGENT: &str = "Scavenger Regent"; // creature {3}{B}; an Omen, sorcery {X}{B}{B}
const TWINMAW: &str = "Twinmaw Stormbrood"; // creature {5}{W}; an Omen, sorcery {1}{R}
const BOOM: &str = "Boom // Bust"; // {1}{R}; {5}{R}
const FIRE: &str = "Fire // Ice"; // {1}{R}; {1}{U}
const WEAR: &str = "Wear // Tear"; // {1}{R}; {W}; fuse
const ARCADE: &str = "Secret Arcade // Dusty Parlor"; // Rooms: {4}{W}; {2}{W}
const EGON: &str = "Egon, God of Death // Throne of Death"; // creature {2}{B}; artifact {B}
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // creature {2}{R}; artifact {4}{R}
const TERGRID: &str = "Tergrid, God of Fright // Tergrid's Lantern"; // creature {3}{B}{B}; artifact {3}{B}
const ARCHAIC: &str = "Wandering Archaic // Explore the Vastlands"; // creature {5}; sorcery {3}
const STUDIOUS: &str = "Studious First-Year // Rampant Growth"; // creature {G}; prepares sorcery {1}{G}
const KATILDA: &str = "Katilda, Dawnhart Martyr // Katilda's Rising Dawn"; // disturb: an Aura
const HERMIT: &str = "Malevolent Hermit // Benevolent Geist"; // disturb: a creature
const SOMNOPHAGE: &str = "Cruel Somnophage // Can't Wake Up"; // creature {1}{B}; sorcery {1}{U}
const DECADENT: &str = "Decadent Dragon // Expensive Taste"; // creature {2}{R}{R}; instant {2}{B}
const CLEARCUTTER: &str = "Cradle Clearcutter"; // artifact creature {6}; prototype {2}{G}
const HELLKITE: &str = "Imperial Hellkite"; // creature, Dragon, {5}{R}{R}, flying; morph

const KELLAN: &str = "Kellan, the Fae-Blooded // Birthright Boon"; // creature, Faerie, {2}{R}; sorcery {1}{W}
const COVEN: &str = "Spellscorn Coven // Take It Back"; // creature, Faerie, {3}{B}; instant {2}{U}
const BEARS: &str = "Grizzly Bears"; // creature {1}{G}

/// A way to cast a card.
#[derive(Clone, Copy, Debug)]
enum Way {
    Front,
    Half,
    Back,
    Fused,
    /// Face down, or as a prototype.
    Alternative,
}
use Way::*;

fn by(c: ObjId, way: Way) -> Action {
    match way {
        Front => Action::Cast(c),
        Half => Action::CastOmen(c),
        Back => Action::CastModal(c, 1),
        Fused => Action::CastKicked(c),
        Alternative => Action::CastAlternative(c),
    }
}

/// The seat that brings the rule: the opponent at two seats, seat 2 at four.
fn foe(n: usize) -> usize {
    n / 2
}

/// How many of seat 0's lands are tapped to cast `c` (the first answer to anything asked on the way).
fn lands_to_cast(g: &Game, c: ObjId, way: Way) -> usize {
    let mut g = g.clone();
    act(&mut g, by(c, way));
    while matches!(
        g.pending,
        Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
    ) {
        let a = first(&g);
        act(&mut g, a);
    }
    assert!(g.items.iter().any(|i| i.source == c), "{:?}", g.pending);
    g.permanents(0)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// With `permanents` on seat 0's side, each card costs so much, and without them so much.
fn price(n: usize, permanents: &[&str], cases: &[(&str, Way, usize, usize)]) {
    let mut g = multi(n);
    put(&mut g, foe(n), "Grizzly Bears"); // a target
    for &(name, way, without, with) in cases {
        let mut g = g.clone();
        let c = hand(&mut g, 0, name);
        assert_eq!(
            lands_to_cast(&g, c, way),
            without,
            "{n} seats, {name} {way:?}: before"
        );
        for x in permanents {
            put(&mut g, 0, x);
        }
        assert_eq!(
            lands_to_cast(&g, c, way),
            with,
            "{n} seats, {name} {way:?}: {permanents:?}"
        );
    }
}

/// Casts `c` this way (the first answer to anything asked) and resolves everything.
fn cast_as(g: &mut Game, c: ObjId, way: Way) {
    act(g, by(c, way));
    settle(g);
}

/// The change of each player's life by casting `name` this way from seat 0's hand.
fn life_change(g: &Game, name: &str, way: Way) -> Vec<i32> {
    let mut g = g.clone();
    let c = hand(&mut g, 0, name);
    let before = life(&g);
    cast_as(&mut g, c, way);
    life(&g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// `amount` for seat 0, nothing for the others.
fn mine(n: usize, amount: i32) -> Vec<i32> {
    let mut v = vec![0; n];
    v[0] = amount;
    v
}

/// Targets for the spells here: the opponent (seat 2 of four), then these permanents of theirs.
fn targets(g: &mut Game, q: usize) -> Vec<Target> {
    let mut v = vec![Target::Player(q)];
    for name in ["Grizzly Bears", "Sol Ring", "Glorious Anthem"] {
        v.push(obj(put(g, q, name)));
    }
    v
}

/// What `count` says after seat 0 casts `name` this way with `watcher` on their side.
fn seen_by(n: usize, watcher: &str, name: &str, way: Way, count: impl Fn(&Game, ObjId) -> i32) -> i32 {
    let mut g = multi(n);
    let want = targets(&mut g, foe(n));
    let w = put(&mut g, 0, watcher);
    let c = hand(&mut g, 0, name);
    let before = count(&g, w);
    act(&mut g, by(c, way));
    run(&mut g, pick(want));
    count(&g, w) - before
}

/// Seat 0 casts `name` this way; `q` has priority with it on the stack.
fn on_the_stack(g: &mut Game, name: &str, way: Way, q: usize) -> ObjId {
    let mut answer = pick(targets(g, q));
    let c = hand(g, 0, name);
    act(g, by(c, way));
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = answer(g);
        act(g, a);
    }
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    assert_eq!(zone(g, c), Zone::Stack, "{name} {way:?}");
    c
}

// ----- 1. The mana value of a spell on the stack -----

/// The opponent (seat 2 of four) can cast `counter` at these spells of seat 0's, and not at those.
fn countered_by(counter: &str, cases: &[(&str, Way, bool)]) {
    for n in [2, 4] {
        let q = foe(n);
        for &(name, way, legal) in cases {
            let mut g = multi(n);
            let counter_card = hand(&mut g, q, counter);
            let c = on_the_stack(&mut g, name, way, q);
            assert_eq!(
                can(&g, Action::Cast(counter_card)),
                legal,
                "{n} seats, {counter}, {name} {way:?}"
            );
            if legal {
                act(&mut g, Action::Cast(counter_card));
                run(&mut g, pick(vec![obj(c)]));
                assert_ne!(
                    zone(&g, c),
                    Zone::Battlefield,
                    "{n} seats, {counter}, {name} {way:?}"
                );
            }
        }
    }
}

#[test]
fn counterspells_for_a_mana_value_look_at_the_half_that_was_cast() {
    // "Mana value 4 or greater".
    countered_by(
        "Disdainful Stroke",
        &[
            (BEANSTALK, Front, true),
            (BEANSTALK, Half, false),
            (TWINMAW, Front, true),
            (TWINMAW, Half, false),
            (REALM, Half, true),
            (ARKENSTONE, Half, false),
            (BOOM, Front, false),
            (BOOM, Half, true),
            (CLEARCUTTER, Front, true),
            (CLEARCUTTER, Alternative, false),
            (HELLKITE, Alternative, false),
            (EGON, Back, false),
            (BEARS, Front, false),
        ],
    );
    // "Mana value 1".
    countered_by(
        "Mental Misstep",
        &[
            (KNIGHT, Front, true),
            (KNIGHT, Half, false),
            (EGON, Back, true),
            (WEAR, Half, true),
            (WEAR, Fused, false),
            (BEARS, Front, false),
        ],
    );
    // "Mana value 2".
    countered_by(
        "Spell Snare",
        &[
            (TWINMAW, Front, false),
            (TWINMAW, Half, true),
            (SOMNOPHAGE, Front, true),
            (WEAR, Front, true),
            (WEAR, Half, false),
            (BEARS, Front, true),
        ],
    );
}

/// CR 202.3e: X is the number chosen. Walking Ballista costs {X}{X}.
#[test]
fn counterspells_for_a_mana_value_count_x() {
    for n in [2, 4] {
        let q = foe(n);
        for (x, stroke, snare) in [(1, false, true), (2, true, false)] {
            let mut g = multi(n);
            let stroke_card = hand(&mut g, q, "Disdainful Stroke");
            let snare_card = hand(&mut g, q, "Spell Snare");
            let ballista = hand(&mut g, 0, "Walking Ballista");
            act(&mut g, Action::CastX(ballista, x));
            while g.pending != Pending::Priority(q) {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(can(&g, Action::Cast(stroke_card)), stroke, "{n} seats, X {x}");
            assert_eq!(can(&g, Action::Cast(snare_card)), snare, "{n} seats, X {x}");
        }
    }
}

/// Kaervek the Merciless: "damage equal to that spell's mana value".
#[test]
fn kaervek_deals_the_mana_value_of_the_half_that_was_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, foe(n), "Kaervek the Merciless");
        for (name, way, mv) in [
            (BEANSTALK, Front, 7),
            (BEANSTALK, Half, 3),
            (MANUAL, Half, 3),
            (REALM, Half, 5),
            (BOOM, Half, 6),
            (BIRGI, Back, 5),
            (CLEARCUTTER, Front, 6),
            (CLEARCUTTER, Alternative, 3),
            (BEARS, Front, 2),
        ] {
            assert_eq!(
                life_change(&g, name, way),
                mine(n, -mv),
                "{n} seats, {name} {way:?}"
            );
        }
    }
}

/// The spell is countered in response to Kaervek's trigger: the mana value it had (CR 608.2h).
#[test]
fn a_spell_that_was_countered_keeps_the_mana_value_it_had() {
    for n in [2, 4] {
        let q = foe(n);
        for (name, way, mv) in [(BEANSTALK, Front, 7), (BEANSTALK, Half, 3), (BOOM, Half, 6)] {
            let mut g = multi(n);
            put(&mut g, q, "Kaervek the Merciless");
            let counter = hand(&mut g, q, "Counterspell");
            // The trigger's target is seat `q`, the first of `targets`.
            let c = on_the_stack(&mut g, name, way, q);
            assert_eq!(g.players[q].life, 40, "{n} seats: the trigger waits");
            act(&mut g, Action::Cast(counter));
            run(&mut g, pick(vec![obj(c)]));
            assert_eq!(zone(&g, c), Zone::Graveyard, "{n} seats, {name} {way:?}");
            assert_eq!(g.players[q].life, 40 - mv, "{n} seats, {name} {way:?}");
        }
    }
}

/// What the caster's own permanents do for a mana value.
#[test]
fn triggers_for_a_mana_value_look_at_the_half_that_was_cast() {
    for n in [2, 4] {
        // "Whenever you cast a spell with mana value 5 or greater, draw a card."
        for (name, way, draws) in [
            (BEANSTALK, Front, 1),
            (BEANSTALK, Half, 0),
            (REALM, Half, 1),
            (TWINMAW, Half, 0),
            (CLEARCUTTER, Front, 1),
            (CLEARCUTTER, Alternative, 0),
        ] {
            let count = |g: &Game, _| hand_len(g, 0) as i32;
            let change = seen_by(n, "Up the Beanstalk", name, way, count);
            assert_eq!(change, draws - 1, "{n} seats, Beanstalk, {name} {way:?}");
        }
        // "A noncreature spell with mana value 3 or greater": 2 damage to each opponent, you gain 2 life.
        for (name, way, gained) in [
            (BEANSTALK, Front, 0),
            (BEANSTALK, Half, 2),
            (TWINMAW, Half, 0),
            (EGON, Back, 0),
            (BIRGI, Back, 2),
        ] {
            let count = |g: &Game, _| g.players[0].life;
            let change = seen_by(n, "Y'shtola, Night's Blessed", name, way, count);
            assert_eq!(change, gained, "{n} seats, Y'shtola, {name} {way:?}");
        }
        // "If that spell's mana value is 5 or greater, create a 4/4 ... Elemental".
        for (name, way, made) in [(BEANSTALK, Half, 0), (BOOM, Front, 0), (BOOM, Half, 1)] {
            let count = |g: &Game, _| tokens(g, 0, "Elemental").len() as i32;
            let change = seen_by(n, "Zaffai, Thunder Conductor", name, way, count);
            assert_eq!(change, made, "{n} seats, Zaffai, {name} {way:?}");
        }
    }
}

/// Tokens as large, or as many, as the spell's mana value.
#[test]
fn tokens_for_a_mana_value_look_at_the_half_that_was_cast() {
    for n in [2, 4] {
        for (watcher, token, name, way, size) in [
            ("Metallurgic Summonings", "Construct", BEANSTALK, Front, 0),
            ("Metallurgic Summonings", "Construct", BEANSTALK, Half, 3),
            ("Metallurgic Summonings", "Construct", BOOM, Half, 6),
            ("Metallurgic Summonings", "Construct", "Divination", Front, 3),
            ("Shark Typhoon", "Shark", BEANSTALK, Front, 0),
            ("Shark Typhoon", "Shark", BEANSTALK, Half, 3),
            ("Shark Typhoon", "Shark", EGON, Back, 1),
        ] {
            let count = |g: &Game, _| tokens(g, 0, token).iter().map(|&t| g.power(t)).sum::<i32>();
            let change = seen_by(n, watcher, name, way, count);
            assert_eq!(change, size, "{n} seats, {watcher}, {name} {way:?}");
        }
        for (name, way, made) in [
            (BEANSTALK, Half, 0),
            (CLEARCUTTER, Front, 6),
            (CLEARCUTTER, Alternative, 3),
            (BEARS, Front, 2),
        ] {
            let count = |g: &Game, _| tokens(g, 0, "Thrull").len() as i32;
            let change = seen_by(n, "Endrek Sahr, Master Breeder", name, way, count);
            assert_eq!(change, made, "{n} seats, Endrek Sahr, {name} {way:?}");
        }
    }
}

/// Talion: "a spell with mana value, power, or toughness equal to the chosen number".
#[test]
fn talion_looks_at_the_mana_value_of_the_half_that_was_cast() {
    for n in [2, 4] {
        for (number, name, way, hit) in [
            (7, BEANSTALK, Front, true),
            (7, BEANSTALK, Half, false),
            (3, BEANSTALK, Front, false),
            (3, BEANSTALK, Half, true),
            (3, CLEARCUTTER, Alternative, true),
        ] {
            let mut g = multi(n);
            let talion = put(&mut g, foe(n), "Talion, the Kindly Lord");
            g.objects[talion.0 as usize].chosen_number = Some(number);
            assert_eq!(
                life_change(&g, name, way),
                mine(n, if hit { -2 } else { 0 }),
                "{n} seats, {number}, {name} {way:?}"
            );
        }
    }
}

/// "Counter target spell" with a number after it.
#[test]
fn what_a_counterspell_gives_is_the_mana_value_of_the_half() {
    for n in [2, 4] {
        let q = foe(n);
        for (name, way, mv) in [(BEANSTALK, Front, 7), (BEANSTALK, Half, 3), (BOOM, Half, 6)] {
            // Access Denied: that many Thopters.
            let mut g = multi(n);
            let denied = hand(&mut g, q, "Access Denied");
            let c = on_the_stack(&mut g, name, way, q);
            let mut h = g.clone();
            act(&mut g, Action::Cast(denied));
            run(&mut g, pick(vec![obj(c)]));
            assert_eq!(tokens(&g, q, "Thopter").len(), mv, "{n} seats, {name} {way:?}");
            // Mana Drain: that much {C} at the beginning of the next main phase.
            let drain = hand(&mut h, q, "Mana Drain");
            act(&mut h, Action::Cast(drain));
            run(&mut h, pick(vec![obj(c)]));
            let mana: Vec<(usize, u32)> = h.next_main_colorless.iter().map(|e| (e.0, e.1)).collect();
            assert_eq!(mana, vec![(q, mv as u32)], "{n} seats, {name} {way:?}");
        }
    }
}

/// Counterbalance: "counter that spell if it has the same mana value as the revealed card".
#[test]
fn counterbalance_compares_the_half_that_was_cast() {
    for n in [2, 4] {
        for (way, countered) in [(Front, false), (Half, true)] {
            let mut g = multi(n);
            put(&mut g, foe(n), "Counterbalance");
            library(&mut g, foe(n), "Divination"); // mana value 3
            let c = hand(&mut g, 0, BEANSTALK);
            act(&mut g, by(c, way));
            run(&mut g, yes_or_first);
            assert_eq!(zone(&g, c) == Zone::Graveyard, countered, "{n} seats, {way:?}");
        }
    }
}

/// Imp's Mischief: "You lose life equal to that spell's mana value."
#[test]
fn imps_mischief_costs_the_mana_value_of_the_half() {
    for n in [2, 4] {
        let q = foe(n);
        let mut g = multi(n);
        put(&mut g, q, "Swab Goblin");
        let mischief = hand(&mut g, q, "Imp's Mischief");
        let c = on_the_stack(&mut g, TWINMAW, Half, q); // {1}{R}, one target
        act(&mut g, Action::Cast(mischief));
        run(&mut g, pick(vec![obj(c)]));
        assert_eq!(g.players[q].life, 38, "{n} seats");
    }
}

// ----- 2. The card types and subtypes of a spell on the stack -----

#[test]
fn counterspells_for_a_type_look_at_the_half_or_face_that_was_cast() {
    countered_by(
        "Negate",
        &[
            (BEANSTALK, Front, false),
            (BEANSTALK, Half, true),
            (TWINMAW, Front, false),
            (TWINMAW, Half, true),
            (KNIGHT, Half, true),
            (ARKENSTONE, Half, true),
            (ARCHAIC, Front, false),
            (ARCHAIC, Back, true),
            (BIRGI, Back, true),
            (BOOM, Half, true),
            (ARCADE, Half, true),
            (HELLKITE, Alternative, false),
            (BEARS, Front, false),
        ],
    );
    countered_by(
        "Essence Scatter",
        &[
            (BEANSTALK, Front, true),
            (BEANSTALK, Half, false),
            (TWINMAW, Half, false),
            (KNIGHT, Half, false),
            (BIRGI, Back, false),
            (HELLKITE, Alternative, true),
            (BEARS, Front, true),
        ],
    );
}

/// Archmage Emeritus: "Whenever you cast or copy an instant or sorcery spell, draw a card."
#[test]
fn magecraft_sees_an_instant_or_sorcery_half() {
    for n in [2, 4] {
        for (name, way, draws) in [
            (BEANSTALK, Front, 0),
            (BEANSTALK, Half, 1),
            (TWINMAW, Half, 1),
            (BOOM, Half, 1),
            (ARCADE, Half, 0),
            ("Lightning Bolt", Front, 1),
        ] {
            let count = |g: &Game, _| hand_len(g, 0) as i32;
            let change = seen_by(n, "Archmage Emeritus", name, way, count);
            assert_eq!(change, draws - 1, "{n} seats, {name} {way:?}");
        }
    }
}

/// Chronicle of Victory: "Whenever you cast a spell of the chosen type, draw a card."
#[test]
fn an_adventure_isnt_a_spell_of_its_creatures_type() {
    for n in [2, 4] {
        for (way, draws) in [(Front, 1), (Half, 0)] {
            let mut g = multi(n);
            let chronicle = put(&mut g, 0, "Chronicle of Victory");
            g.objects[chronicle.0 as usize].chosen_type = Some("Giant".into());
            let c = hand(&mut g, 0, BEANSTALK);
            cast_as(&mut g, c, way);
            assert_eq!(hand_len(&g, 0), draws, "{n} seats, {way:?}");
        }
    }
}

/// Traxos: "Whenever you cast a historic spell, untap Traxos."
#[test]
fn an_adventure_of_a_legendary_artifact_isnt_historic() {
    for n in [2, 4] {
        for (name, way, untaps) in [
            (ARKENSTONE, Front, true),
            (ARKENSTONE, Half, false),
            (BIRGI, Front, true),
            (BIRGI, Back, true),
            (BEANSTALK, Front, false),
            (BEANSTALK, Half, false),
        ] {
            let mut g = multi(n);
            let traxos = put(&mut g, 0, "Traxos, Scourge of Kroog");
            g.objects[traxos.0 as usize].tapped = true;
            let c = hand(&mut g, 0, name);
            cast_as(&mut g, c, way);
            assert_eq!(!g.obj(traxos).tapped, untaps, "{n} seats, {name} {way:?}");
        }
    }
}

/// Samut: "Instant and sorcery spells you control have split second."
#[test]
fn an_adventure_gets_split_second_from_samut() {
    for n in [2, 4] {
        let q = foe(n);
        for (name, way, split_second) in [
            (BEANSTALK, Front, false),
            (BEANSTALK, Half, true),
            (ARCHAIC, Back, true),
            (ARCADE, Half, false),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Samut, Tyrant of Naktamun");
            let counter = hand(&mut g, q, "Counterspell");
            on_the_stack(&mut g, name, way, q);
            assert_eq!(
                can(&g, Action::Cast(counter)),
                !split_second,
                "{n} seats, {name} {way:?}"
            );
        }
    }
}

/// Takes the first card a search offers.
fn find(g: &Game) -> Action {
    let l = g.legal_actions();
    let card = l.iter().copied().find(|a| matches!(a, Action::Pick(_)));
    card.unwrap_or(l[0])
}

/// Twincast: "Copy target instant or sorcery spell." The copy is an Adventure too (CR 707.10), so it
/// becomes no token (CR 707.10f is about permanent spells), also with the original countered.
#[test]
fn a_copied_adventure_is_no_creature() {
    for n in [2, 4] {
        for counters in [false, true] {
            let mut g = multi(n);
            let twincast = hand(&mut g, 0, "Twincast");
            let counter = hand(&mut g, 0, "Counterspell");
            let c = hand(&mut g, 0, BEANSTALK);
            let lands = g.permanents(0).count();
            act(&mut g, Action::CastOmen(c));
            assert_eq!(g.pending, Pending::Priority(0));
            assert!(can(&g, Action::Cast(twincast)), "{n} seats");
            act(&mut g, Action::Cast(twincast));
            while matches!(g.pending, Pending::ChooseTarget(_))
                || g.items.iter().any(|i| i.source == twincast)
            {
                let a = match g.pending {
                    Pending::ChooseTarget(_) => Action::Target(obj(c)),
                    _ => Action::PassPriority,
                };
                act(&mut g, a);
            }
            assert_eq!(g.items.len(), 2, "{n} seats: the sorcery and its copy");
            if counters {
                assert_eq!(g.pending, Pending::Priority(0));
                act(&mut g, Action::Cast(counter));
                act(&mut g, Action::Target(obj(c)));
                assert_eq!(g.items.len(), 3, "{n} seats");
            }
            run(&mut g, find);
            let fetched = if counters { 1 } else { 2 };
            assert_eq!(g.permanents(0).count(), lands + fetched, "{n} seats: lands only");
            assert!(named(&g, 0, BEANSTALK).is_empty(), "{n} seats");
        }
        // A creature spell isn't one to copy with it.
        let mut g = multi(n);
        let twincast = hand(&mut g, 0, "Twincast");
        let c = hand(&mut g, 0, BEANSTALK);
        act(&mut g, Action::Cast(c));
        assert!(!can(&g, Action::Cast(twincast)), "{n} seats");
    }
}

/// Archmage of Echoes: "Whenever you cast a Faerie or Wizard permanent spell, copy it."
#[test]
fn archmage_of_echoes_doesnt_copy_a_faeries_adventure() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Archmage of Echoes");
        for _ in 0..3 {
            library(&mut g, 0, "Lightning Greaves"); // for "an Aura or Equipment card"
        }
        let mut h = g.clone();
        let coven = hand(&mut h, 0, COVEN);
        cast_as(&mut h, coven, Front);
        assert_eq!(named(&h, 0, COVEN).len(), 2, "{n} seats: the spell and its copy");
        let kellan = hand(&mut g, 0, KELLAN);
        act(&mut g, Action::CastOmen(kellan));
        run(&mut g, find);
        assert_eq!(hand_len(&g, 0), 1, "{n} seats: one search");
        assert_eq!(zone(&g, kellan), Zone::Exile, "{n} seats: on an adventure");
    }
}

/// Leaves seat 0 only these lands untapped.
fn keep_untapped(g: &mut Game, keep: &[&str]) {
    let mut keep = keep.to_vec();
    for x in g.permanents(0).collect::<Vec<_>>() {
        if !g.types_of(x).land {
            continue;
        }
        let at = keep.iter().position(|k| g.def_of(x).name == *k);
        if let Some(i) = at {
            keep.remove(i);
        }
        g.objects[x.0 as usize].tapped = at.is_none();
    }
}

/// Scaled Nurturer: "When you spend this mana to cast a Dragon creature spell, you gain 2 life." The Dragon
/// itself gives 5 as it enters.
#[test]
fn scaled_nurturer_gives_nothing_for_an_omen() {
    for n in [2, 4] {
        for (way, lands, gained) in [(Front, vec!["Plains"; 5], 7), (Half, vec!["Mountain"], 0)] {
            let mut g = multi(n);
            put(&mut g, 0, "Scaled Nurturer");
            put(&mut g, foe(n), BEARS); // a target
            keep_untapped(&mut g, &lands);
            let c = hand(&mut g, 0, TWINMAW);
            assert_eq!(way_life(&mut g, c, way), gained, "{n} seats, {way:?}");
        }
    }
}

fn way_life(g: &mut Game, c: ObjId, way: Way) -> i32 {
    let before = g.players[0].life;
    cast_as(g, c, way);
    g.players[0].life - before
}

// ----- 3. Casting from a graveyard "as though it had flash" -----

/// With a spell of seat 0's on the stack, `rule` lets seat 0 cast the first card from their graveyard with
/// what `g` permits, and not the second; without `rule`, neither. Then the first is cast and resolves.
fn flash_from_graveyard(g: &Game, rule: &str, seat: usize, yes: &str, no: &str) {
    let n = g.n_players();
    let mut g = g.clone();
    let yes = graveyard(&mut g, 0, yes);
    let no = graveyard(&mut g, 0, no);
    let offers = |g: &Game, x: ObjId| -> Vec<Action> {
        g.legal_actions()
            .into_iter()
            .filter(
                |a| matches!(*a, Action::CastFromGraveyardAs(c, _) | Action::CastFromGraveyard(c) if c == x),
            )
            .collect()
    };
    for c in [yes, no] {
        assert_eq!(offers(&g, c).len(), 1, "{n} seats, {rule}: in the main phase");
    }
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(g.pending, Pending::Priority(0));
    for c in [yes, no] {
        assert!(offers(&g, c).is_empty(), "{n} seats, before {rule}");
    }
    put(&mut g, seat, rule);
    assert!(
        offers(&g, no).is_empty(),
        "{n} seats, {rule}: another kind of spell"
    );
    let way = offers(&g, yes);
    assert_eq!(way.len(), 1, "{n} seats, {rule}");
    act(&mut g, way[0]);
    settle(&mut g);
    assert_ne!(zone(&g, yes), Zone::Stack, "{n} seats, {rule}");
    if g.def_of(yes).types.is_permanent() {
        assert_eq!(zone(&g, yes), Zone::Battlefield, "{n} seats, {rule}");
    }
}

/// `multi` with this permanent on seat 0's side, and three cards more in the graveyard.
fn permitted_by(n: usize, name: &str) -> Game {
    let mut g = multi(n);
    put(&mut g, 0, name);
    for _ in 0..3 {
        graveyard(&mut g, 0, "Plains");
    }
    g
}

#[test]
fn a_spell_cast_from_a_graveyard_keeps_the_flash_other_cards_give_it() {
    for n in [2, 4] {
        let muldrotha = permitted_by(n, "Muldrotha, the Gravetide");
        flash_from_graveyard(&muldrotha, "Yeva, Nature's Herald", 0, BEARS, "Swab Goblin");
        flash_from_graveyard(&muldrotha, "Renari, Merchant of Marvels", 0, "Sol Ring", BEARS);
        let karador = permitted_by(n, "Karador, Ghost Chieftain");
        flash_from_graveyard(&karador, "Yeva, Nature's Herald", 0, BEARS, "Swab Goblin");
        let kess = permitted_by(n, "Kess, Dissident Mage");
        let mut both = kess.clone();
        put(&mut both, 0, "Muldrotha, the Gravetide");
        flash_from_graveyard(&both, "Valley Floodcaller", 0, "Divination", BEARS);
        let breach = permitted_by(n, "Underworld Breach");
        flash_from_graveyard(&breach, "Valley Floodcaller", 0, "Divination", BEARS);
        flash_from_graveyard(&breach, "Vernal Equinox", foe(n), BEARS, "Divination");
        let paragon = permitted_by(n, "Serra Paragon");
        flash_from_graveyard(&paragon, "Yeva, Nature's Herald", 0, BEARS, "Savannah Lions");
    }
}

/// Rivaz of the Claw's Dragons with Renari's "Dragon spells and artifact spells".
#[test]
fn rivaz_casts_a_dragon_with_renaris_flash() {
    for n in [2, 4] {
        let mut g = permitted_by(n, "Rivaz of the Claw");
        let dragon = graveyard(&mut g, 0, "Shivan Dragon");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        let cast = Action::CastFromGraveyardAs(dragon, bolt_core::game::RIVAZ_CAST);
        assert!(!can(&g, cast), "{n} seats");
        put(&mut g, 0, "Yeva, Nature's Herald");
        assert!(!can(&g, cast), "{n} seats: not green");
        put(&mut g, 0, "Renari, Merchant of Marvels");
        assert!(can(&g, cast), "{n} seats");
        act(&mut g, cast);
        settle(&mut g);
        assert_eq!(zone(&g, dragon), Zone::Battlefield, "{n} seats");
    }
}

/// Yawgmoth's Will: "you may play lands and cast spells from your graveyard".
#[test]
fn yawgmoths_will_keeps_the_flash_other_cards_give() {
    for n in [2, 4] {
        let mut g = multi(n);
        let will = hand(&mut g, 0, "Yawgmoth's Will");
        cast_as(&mut g, will, Front);
        flash_from_graveyard(&g, "Valley Floodcaller", 0, "Divination", BEARS);
        flash_from_graveyard(&g, "Yeva, Nature's Herald", 0, BEARS, "Divination");
    }
}

/// Cards that may be cast from the graveyard by themselves: Storied Veteran, and Quilled Greatwurm by
/// removing six counters.
#[test]
fn a_cards_own_graveyard_cast_keeps_the_flash_other_cards_give() {
    for n in [2, 4] {
        for (name, rule, seat) in [
            ("Storied Veteran", "Vernal Equinox", foe(n)),
            ("Quilled Greatwurm", "Yeva, Nature's Herald", 0),
            ("Quilled Greatwurm", "Vedalken Orrery", 0),
        ] {
            let mut g = multi(n);
            let counters = put(&mut g, 0, "Swab Goblin");
            g.objects[counters.0 as usize].counters = 6;
            let c = graveyard(&mut g, 0, name);
            assert!(can(&g, Action::CastFromGraveyard(c)), "{n} seats, {name}");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            act(&mut g, Action::Target(Target::Player(1)));
            assert!(!can(&g, Action::CastFromGraveyard(c)), "{n} seats, {name}");
            put(&mut g, seat, rule);
            assert!(can(&g, Action::CastFromGraveyard(c)), "{n} seats, {name}, {rule}");
        }
    }
}

// ----- The spell while its targets are checked, and a prototyped permanent -----

/// Seat 0 casts Twinmaw Stormbrood (a white creature) as its Omen (Charring Bite, a red sorcery: 5 damage)
/// at `q`'s bears. In response `q`'s `protector` gives them protection, `Mode(choice)`. Returns the Omen and
/// the bears once everything has resolved.
fn bitten(n: usize, protector: &str, choice: u8) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let q = foe(n);
    let bears = put(&mut g, q, BEARS);
    let protector = put(&mut g, q, protector);
    let c = hand(&mut g, 0, TWINMAW);
    act(&mut g, by(c, Half));
    act(&mut g, Action::Target(obj(bears)));
    while g.pending != Pending::Priority(q) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Activate(protector, 0));
    act(&mut g, Action::Target(obj(bears)));
    let mut asked = false;
    run(&mut g, |g| match g.decision {
        Some(Decision::ProtectionColor { .. } | Decision::ProtectionCardType { .. }) => {
            asked = true;
            Action::Mode(choice)
        }
        _ => first(g),
    });
    assert!(asked, "{n} seats: what the bears are protected from");
    (g, c, bears)
}

/// CR 608.2b: targets are checked again as the spell resolves; 721.3b: it's still only an Omen then. One with
/// an illegal target goes to the graveyard, any other is shuffled into the library (721.3d).
#[test]
fn a_resolving_half_has_its_own_color_as_its_targets_are_checked() {
    for n in [2, 4] {
        let (g, c, bears) = bitten(n, "Mother of Runes", 0);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "{n} seats: from white");
        assert_eq!(zone(&g, c), Zone::Library, "{n} seats: from white");
        let (g, c, bears) = bitten(n, "Mother of Runes", 3);
        assert_eq!(zone(&g, bears), Zone::Battlefield, "{n} seats: from red");
        assert_eq!(zone(&g, c), Zone::Graveyard, "{n} seats: from red");
    }
}

/// The same for its card types.
#[test]
fn a_resolving_half_has_its_own_types_as_its_targets_are_checked() {
    for n in [2, 4] {
        let (g, c, bears) = bitten(n, "Pippin, Guard of the Citadel", 1);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "{n} seats: from creatures");
        assert_eq!(zone(&g, c), Zone::Library, "{n} seats: from creatures");
        let (g, c, bears) = bitten(n, "Pippin, Guard of the Citadel", 6);
        assert_eq!(zone(&g, bears), Zone::Battlefield, "{n} seats: from sorceries");
        assert_eq!(zone(&g, c), Zone::Graveyard, "{n} seats: from sorceries");
    }
}

/// CR 719.3b: "Both a prototyped spell and the permanent it becomes have only its alternative set of power,
/// toughness, and mana cost characteristics." Entrancing Melody: "target creature with mana value X".
#[test]
fn a_prototyped_permanent_has_its_prototypes_mana_value_as_a_target() {
    for n in [2, 4] {
        let mut g = multi(n);
        let whole = put(&mut g, foe(n), CLEARCUTTER); // {6}
        let small = hand(&mut g, 0, CLEARCUTTER);
        cast_as(&mut g, small, Alternative); // {2}{G}
        assert_eq!(zone(&g, small), Zone::Battlefield);
        for (x, target) in [(3, small), (6, whole)] {
            let mut g = g.clone();
            let melody = hand(&mut g, 0, "Entrancing Melody");
            act(&mut g, Action::CastX(melody, x));
            assert_eq!(object_targets(&g), [target], "{n} seats, X {x}");
        }
    }
}

/// The same for a count: One with the Machine, "the greatest mana value among artifacts you control".
#[test]
fn a_prototyped_permanent_has_its_prototypes_mana_value_in_a_count() {
    for n in [2, 4] {
        for (way, drawn) in [(Alternative, 3), (Front, 6)] {
            let mut g = game_with(n, 4);
            g.multi_combat = n > 2;
            put(&mut g, foe(n), "Steel Hellkite"); // not seat 0's
            let c = hand(&mut g, 0, CLEARCUTTER);
            cast_as(&mut g, c, way);
            let machine = hand(&mut g, 0, "One with the Machine");
            let before = hand_len(&g, 0);
            cast_as(&mut g, machine, Front);
            assert_eq!(hand_len(&g, 0) + 1 - before, drawn, "{n} seats, {way:?}");
        }
    }
}
