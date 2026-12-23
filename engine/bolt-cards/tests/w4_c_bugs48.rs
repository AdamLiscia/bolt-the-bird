//! Push 4 core, lane bugs48: what's said about "noncreature spells", "red spells" and the like once they're
//! cast, which spells may be cast as though they had flash, and what a face-down spell costs: the half or
//! face being cast counts, not the card's front. Engine in bolt-core/src/game/w4c_bugs48.rs. Helpers copied
//! from w4_c_bugs36.rs.
//!
//! The rules (Comprehensive Rules effective November 6, 2026):
//!
//! - 709.3b: while on the stack, only the characteristics of the split card's half being cast exist.
//! - 712.8b, 712.8c: a double-faced spell has the characteristics of the face that's up.
//! - 716.3b, 721.3b: an Adventure or Omen spell has only its alternative characteristics.
//! - 719.3b: a prototyped spell has the prototype's mana cost, power, toughness and color.
//! - 708.4: a card cast face down is a 2/2 creature spell with no name, mana cost, subtypes or color.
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
const SOMNOPHAGE: &str = "Cruel Somnophage // Can't Wake Up"; // creature {1}{B}; sorcery {1}{U}
const DECADENT: &str = "Decadent Dragon // Expensive Taste"; // creature {2}{R}{R}; instant {2}{B}
const CLEARCUTTER: &str = "Cradle Clearcutter"; // artifact creature {6}; prototype {2}{G}
const HELLKITE: &str = "Imperial Hellkite"; // creature, Dragon, {5}{R}{R}, flying; morph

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

// ----- 1. "Whenever a player casts a noncreature spell" and its like -----

#[test]
fn ruric_thar_and_magebane_lizard_see_the_half_or_face_that_was_cast() {
    for n in [2, 4] {
        for (watcher, hurts) in [("Ruric Thar, the Unbowed", 6), ("Magebane Lizard", 1)] {
            let mut g = multi(n);
            put(&mut g, foe(n), watcher);
            for (name, way, noncreature) in [
                (BEANSTALK, Front, false),
                (BEANSTALK, Half, true),
                (EGON, Front, false),
                (EGON, Back, true),
                ("Grizzly Bears", Front, false),
                ("Sol Ring", Front, true),
            ] {
                assert_eq!(
                    life_change(&g, name, way),
                    mine(n, if noncreature { -hurts } else { 0 }),
                    "{n} seats, {watcher}, {name} {way:?}"
                );
            }
        }
    }
}

/// "Whenever the first noncreature spell of a turn is cast, counter that spell."
#[test]
fn nullstone_gargoyle_counters_an_adventure() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, foe(n), "Nullstone Gargoyle");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let giant = hand(&mut g, 0, BEANSTALK);
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_as(&mut g, bears, Front);
        assert_eq!(zone(&g, bears), Zone::Battlefield, "{n} seats");
        cast_as(&mut g, giant, Half);
        assert_eq!(zone(&g, giant), Zone::Graveyard, "{n} seats: countered");
        cast_as(&mut g, ring, Front);
        assert_eq!(zone(&g, ring), Zone::Battlefield, "{n} seats: the second one");
    }
}

/// Helga: "Whenever you cast a creature spell with mana value 4 or greater"; the Adventure isn't one.
#[test]
fn helga_sees_only_creature_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Helga, Skittish Seer");
        assert_eq!(life_change(&g, BEANSTALK, Front), mine(n, 1), "{n} seats");
        assert_eq!(life_change(&g, BEANSTALK, Half), mine(n, 0), "{n} seats");
        assert_eq!(life_change(&g, TERGRID, Front), mine(n, 1), "{n} seats");
        assert_eq!(life_change(&g, TERGRID, Back), mine(n, 0), "{n} seats");
    }
}

/// Dragonlord Kolaghan: "a creature or planeswalker spell with the same name as a card in their
/// graveyard". Bloodbond March: "a creature spell ... all cards with the same name".
#[test]
fn an_adventure_isnt_the_creature_spell_kolaghan_and_bloodbond_march_look_for() {
    for n in [2, 4] {
        let mut g = multi(n);
        let other = graveyard(&mut g, 0, BEANSTALK);
        let mut kolaghan = g.clone();
        put(&mut kolaghan, foe(n), "Dragonlord Kolaghan");
        assert_eq!(life_change(&kolaghan, BEANSTALK, Front), mine(n, -10));
        assert_eq!(life_change(&kolaghan, BEANSTALK, Half), mine(n, 0));

        put(&mut g, foe(n), "Bloodbond March");
        for (way, back) in [(Front, true), (Half, false)] {
            let mut g = g.clone();
            let c = hand(&mut g, 0, BEANSTALK);
            cast_as(&mut g, c, way);
            assert_eq!(zone(&g, other) == Zone::Battlefield, back, "{n} seats, {way:?}");
        }
    }
}

// ----- 2. The colors of the spell -----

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

/// Ardbert: "Whenever you cast a white spell", "Whenever you cast a black spell".
#[test]
fn a_white_or_black_spell_is_the_half_that_was_cast() {
    for n in [2, 4] {
        for (name, way, times) in [
            (ARKENSTONE, Front, 0), // colorless
            (ARKENSTONE, Half, 1),
            (DECADENT, Front, 0), // red
            (DECADENT, Half, 1),
            (TWINMAW, Front, 1),
            (TWINMAW, Half, 0), // red
            (WEAR, Front, 0),   // red, though Tear is white
            (WEAR, Half, 1),
            (WEAR, Fused, 1),
            (EGON, Back, 1),
            ("Grizzly Bears", Front, 0),
        ] {
            let grown = seen_by(n, "Ardbert, Warrior of Darkness", name, way, |g, w| {
                g.obj(w).counters
            });
            assert_eq!(grown, times, "{n} seats, {name} {way:?}");
        }
    }
}

/// Hero of Precinct One: "Whenever you cast a multicolored spell".
#[test]
fn one_half_isnt_multicolored() {
    for n in [2, 4] {
        for (name, way, made) in [
            (FIRE, Front, 0),
            (FIRE, Half, 0),
            (WEAR, Front, 0),
            (WEAR, Fused, 1), // CR 702.102b
            (SOMNOPHAGE, Half, 0),
            ("Goblin Electromancer", Front, 1),
        ] {
            let count = |g: &Game, _| tokens(g, 0, "Human").len() as i32;
            let tokens = seen_by(n, "Hero of Precinct One", name, way, count);
            assert_eq!(tokens, made, "{n} seats, {name} {way:?}");
        }
    }
}

/// Forsaken Monument: "Whenever you cast a colorless spell, you gain 2 life."
#[test]
fn a_colorless_spell_is_the_half_that_was_cast() {
    for n in [2, 4] {
        for (name, way, gained) in [
            (ARKENSTONE, Front, 2),
            (ARKENSTONE, Half, 0),
            (CLEARCUTTER, Front, 2),
            (CLEARCUTTER, Alternative, 0), // a green prototype (CR 719.3b)
            (HELLKITE, Alternative, 2),    // face down (CR 708.4)
            (ARCHAIC, Back, 5), // each player gains 3 life
        ] {
            let count = |g: &Game, _| g.players[0].life;
            let life = seen_by(n, "Forsaken Monument", name, way, count);
            assert_eq!(life, gained, "{n} seats, {name} {way:?}");
        }
    }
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

/// Veil of Summer: "Draw a card if an opponent has cast a blue or black spell this turn."
#[test]
fn veil_of_summer_remembers_the_colors_of_the_half_that_was_cast() {
    for n in [2, 4] {
        let q = foe(n);
        for (name, way, draws) in [
            (FIRE, Front, false),
            (FIRE, Half, true),
            (DECADENT, Front, false),
            (DECADENT, Half, true),
            (ARKENSTONE, Half, false),
            (TERGRID, Back, true),
            ("Grizzly Bears", Front, false),
        ] {
            let mut g = multi(n);
            on_the_stack(&mut g, name, way, q);
            let veil = hand(&mut g, q, "Veil of Summer");
            act(&mut g, Action::Cast(veil));
            while zone(&g, veil) == Zone::Stack {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(hand_len(&g, q) == 1, draws, "{n} seats, {name} {way:?}");
        }
    }
}

/// Red Elemental Blast: "Counter target blue spell."
#[test]
fn a_blue_spell_on_the_stack_is_the_half_that_was_cast() {
    for n in [2, 4] {
        let q = foe(n);
        for (name, way, blue) in [
            (SOMNOPHAGE, Front, false),
            (SOMNOPHAGE, Half, true),
            (FIRE, Front, false),
            (FIRE, Half, true),
            (ARKENSTONE, Half, false),
        ] {
            let mut g = multi(n);
            let blast = hand(&mut g, q, "Red Elemental Blast");
            let c = on_the_stack(&mut g, name, way, q);
            assert_eq!(
                can(&g, Action::CastModal(blast, 0)),
                blue,
                "{n} seats, {name} {way:?}"
            );
            if blue {
                act(&mut g, Action::CastModal(blast, 0));
                run(&mut g, pick(vec![obj(c)]));
                assert_eq!(zone(&g, c), Zone::Graveyard, "{n} seats, {name}: countered");
            }
        }
    }
}
