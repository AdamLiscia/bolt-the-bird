//! Push 4 core, lane bugs96: a permanent's mana value is read in one place. Engine in
//! bolt-core/src/game/w4c_bugs96.rs. Helpers copied from w4_c_bugs58.rs.
//!
//! The rules (Comprehensive Rules effective November 6, 2026):
//!
//! - 719.3b: "Both a prototyped spell and the permanent it becomes have only its alternative set of power,
//!   toughness, and mana cost characteristics."
//! - 702.129a: an eternalized token has no mana cost; 202.3a: "The mana value of an object with no mana cost is 0".
//! - 202.3b: a copy of the back face of a nonmodal double-faced card has mana value 0.
//! - 608.2h: a permanent that was sacrificed has the mana value it last had.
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

fn cast_as(g: &mut Game, c: ObjId, way: Way) {
    act(g, by(c, way));
    settle(g);
}

/// A prototyped Clearcutter (mana value 3, 1/3, green) for `p`.
fn small(g: &mut Game, p: usize) -> ObjId {
    let id = put(g, p, CLEARCUTTER);
    g.objects[id.0 as usize].prototyped = true;
    id
}

/// Mana in seat 0's pool.
fn pool(g: &Game) -> usize {
    g.players[0].pool.len()
}

#[test]
fn targets_with_a_mana_value_look_at_the_prototype() {
    for card in [
        "Abrupt Decay",
        "Despark",
        "Kin-Tree Severance",
        CLEARCUTTER,
        "Gaze of Granite",
    ] {
        supported(card);
    }
    for n in [2, 4] {
        // 3 or less, 4 or greater, 3 or greater.
        for (spell, at_small, at_whole) in [
            ("Abrupt Decay", true, false),
            ("Despark", false, true),
            ("Kin-Tree Severance", true, true),
        ] {
            let mut g = multi(n);
            let (s, w) = (small(&mut g, foe(n)), put(&mut g, foe(n), CLEARCUTTER));
            let c = hand(&mut g, 0, spell);
            act(&mut g, Action::Cast(c));
            let offered = object_targets(&g);
            assert_eq!(
                (offered.contains(&s), offered.contains(&w)),
                (at_small, at_whole),
                "{spell} at {n} seats"
            );
        }
    }
}

#[test]
fn a_prototype_that_was_cast_is_destroyed_by_abrupt_decay() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, CLEARCUTTER);
        cast_as(&mut g, c, Alternative);
        assert_eq!((g.power(c), g.toughness(c)), (1, 3));
        let decay = hand(&mut g, 0, "Abrupt Decay");
        cast_with(&mut g, decay, pick(vec![obj(c)]));
        assert_eq!(zone(&g, c), Zone::Graveyard, "{n} seats");
        // In the graveyard it's the card again.
        let again = hand(&mut g, 0, "Reanimate");
        let before = g.players[0].life;
        cast_with(&mut g, again, pick(vec![obj(c)]));
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!(before - g.players[0].life, 6, "{n} seats");
        assert_eq!((g.power(c), g.toughness(c)), (3, 6));
    }
}

#[test]
fn sweepers_look_at_the_prototype_and_at_tokens_without_a_mana_cost() {
    for n in [2, 4] {
        for (x, small_dies, token_dies) in [(0, false, true), (3, true, true)] {
            let mut g = multi(n);
            let (s, w) = (small(&mut g, foe(n)), put(&mut g, foe(n), CLEARCUTTER));
            let dragon = graveyard(&mut g, 0, "Timeless Dragon"); // mana value 5
            act(&mut g, Action::Activate(dragon, 1)); // eternalize
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Timeless Dragon").len(), 1);
            let gaze = hand(&mut g, 0, "Gaze of Granite");
            act(&mut g, Action::CastX(gaze, x));
            settle(&mut g);
            let what = format!("X {x} at {n} seats");
            assert_eq!(zone(&g, s) == Zone::Graveyard, small_dies, "{what}");
            assert_eq!(tokens(&g, 0, "Timeless Dragon").is_empty(), token_dies, "{what}");
            assert_eq!(zone(&g, w), Zone::Battlefield, "{what}: mana value 6");
        }
    }
}

#[test]
fn pernicious_deed_for_zero_destroys_an_eternalized_token() {
    for n in [2, 4] {
        let mut g = multi(n);
        let token = put(&mut g, foe(n), "Timeless Dragon");
        g.objects[token.0 as usize].eternalized = true;
        let card = put(&mut g, foe(n), "Timeless Dragon");
        let deed = Action::ActivateX {
            id: put(&mut g, 0, "Pernicious Deed"),
            n: 0,
            victim: None,
            x: 0,
        };
        act(&mut g, deed);
        settle(&mut g);
        assert_ne!(zone(&g, token), Zone::Battlefield, "{n} seats");
        assert_eq!(zone(&g, card), Zone::Battlefield, "{n} seats");
    }
}

#[test]
fn a_copy_of_a_nonmodal_back_face_has_mana_value_zero() {
    for n in [2, 4] {
        let mut g = multi(n);
        let lord = put(&mut g, 0, "Bloodline Keeper // Lord of Lineage"); // {2}{B}{B}
        g.objects[lord.0 as usize].transformed = true;
        let bears = put(&mut g, foe(n), BEARS);
        let weave = hand(&mut g, 0, "Mirrorweave");
        cast_with(&mut g, weave, pick(vec![obj(lord)]));
        assert_eq!(g.def_of(bears).name, g.def_of(lord).name);
        let gaze = hand(&mut g, 0, "Gaze of Granite");
        act(&mut g, Action::CastX(gaze, 0));
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "{n} seats: the copy");
        assert_eq!(zone(&g, lord), Zone::Battlefield, "{n} seats: its front's 4");
    }
}

#[test]
fn a_sacrificed_permanent_has_the_mana_value_it_last_had() {
    for n in [2, 4] {
        // A prototype, the whole card, a copy, a face-down card, and an ordinary creature.
        for (which, want) in [
            ("small", 3),
            ("whole", 6),
            ("copy", 6),
            ("face down", 0),
            ("bears", 2),
        ] {
            let mut g = multi(n);
            let dreadmaw = put(&mut g, foe(n), "Colossal Dreadmaw"); // {4}{G}{G}
            let victim = match which {
                "small" => small(&mut g, 0),
                "whole" => put(&mut g, 0, CLEARCUTTER),
                "copy" => {
                    let image = hand(&mut g, 0, "Phantasmal Image");
                    cast_with(&mut g, image, |g| match g.decision {
                        Some(Decision::EnterAsCopy { .. }) => Action::Pick(dreadmaw),
                        _ => first(g),
                    });
                    image
                }
                "face down" => {
                    let c = hand(&mut g, 0, HELLKITE);
                    cast_as(&mut g, c, Alternative);
                    c
                }
                _ => put(&mut g, 0, BEARS),
            };
            assert_eq!(zone(&g, victim), Zone::Battlefield, "{which}");
            let spell = hand(&mut g, 0, "Sacrifice");
            g.players[0].pool.clear();
            act(&mut g, Action::CastWith(spell, victim));
            settle(&mut g);
            assert_eq!(zone(&g, victim), Zone::Graveyard, "{which}");
            assert_eq!(pool(&g), want, "{which} at {n} seats");
            let kept = g.obj(victim).w4b96_left_mv.is_some();
            assert_eq!(
                kept,
                !matches!(which, "whole" | "bears"),
                "{which}: only where it differs"
            );
        }
    }
}

#[test]
fn birthing_pod_searches_one_above_the_prototype() {
    for n in [2, 4] {
        for (prototyped, found) in [(true, [true, false, false]), (false, [false, false, true])] {
            let mut g = multi(n);
            let pod = put(&mut g, 0, "Birthing Pod");
            let victim = put(&mut g, 0, CLEARCUTTER);
            g.objects[victim.0 as usize].prototyped = prototyped;
            // Mana values 4, 6 and 7.
            let four = library(&mut g, 0, "Eidolon of Blossoms");
            let six = library(&mut g, 0, "Inferno Titan");
            let seven = library(&mut g, 0, HELLKITE);
            act(&mut g, Action::ActivateWith(pod, 0, victim));
            let mut offered = Vec::new();
            run(&mut g, |g| {
                let l = g.legal_actions();
                if matches!(g.decision, Some(Decision::Search { .. })) {
                    offered = [four, six, seven].map(|c| l.contains(&Action::Pick(c))).to_vec();
                }
                l[0]
            });
            assert_eq!(offered, found, "prototyped {prototyped} at {n} seats");
        }
    }
}

#[test]
fn a_prototypes_mana_symbols_count_for_devotion() {
    for n in [2, 4] {
        for (way, green) in [(Alternative, 1), (Front, 0)] {
            let mut g = multi(n);
            small(&mut g, foe(n)); // not seat 0's
            let only_green = [false, false, false, false, true];
            let before = g.devotion(0, only_green);
            let c = hand(&mut g, 0, CLEARCUTTER);
            cast_as(&mut g, c, way); // {2}{G}, or {6}
            assert_eq!(g.devotion(0, only_green) - before, green, "{way:?} at {n} seats");
        }
    }
}

#[test]
fn lunar_insight_counts_the_two_as_different() {
    for n in [2, 4] {
        let mut g = multi(n);
        small(&mut g, 0);
        put(&mut g, 0, CLEARCUTTER);
        let c = hand(&mut g, 0, "Lunar Insight");
        let before = hand_len(&g, 0) - 1;
        cast_as(&mut g, c, Front);
        assert_eq!(hand_len(&g, 0) - before, 2, "{n} seats: 3 and 6");
    }
}

#[test]
fn artifact_mutation_makes_as_many_saprolings_as_the_prototype_costs() {
    for n in [2, 4] {
        for (prototyped, made) in [(true, 3), (false, 6)] {
            let mut g = multi(n);
            let it = put(&mut g, foe(n), CLEARCUTTER);
            g.objects[it.0 as usize].prototyped = prototyped;
            let c = hand(&mut g, 0, "Artifact Mutation");
            cast_with(&mut g, c, pick(vec![obj(it)]));
            assert_eq!(zone(&g, it), Zone::Graveyard);
            assert_eq!(tokens(&g, 0, "Saproling").len(), made, "{n} seats");
        }
    }
}

/// "Your opponents can't block with creatures with even mana values": 3 can, 6 can't.
#[test]
fn void_winnower_lets_a_prototype_block() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Void Winnower");
        let attacker = put(&mut g, 0, BEARS);
        let q = foe(n);
        let (s, w) = (small(&mut g, q), put(&mut g, q, CLEARCUTTER));
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        let attack = if n > 2 {
            Action::AttackPlayer(attacker, q)
        } else {
            Action::Attack(attacker)
        };
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        let block = |blocker| Action::Block { blocker, attacker };
        assert_eq!((can(&g, block(s)), can(&g, block(w))), (true, false), "{n} seats");
    }
}

/// What looks at it as it enters sees the prototype: a 1/3, not a 3/6 (CR 719.3b).
#[test]
fn a_prototype_enters_as_one() {
    for n in [2, 4] {
        // Power 3 or greater; power 2 or less.
        for (watcher, for_small, for_whole) in [("Elemental Bond", 0, 1), ("Welcoming Vampire", 1, 0)] {
            for (way, drawn) in [(Alternative, for_small), (Front, for_whole)] {
                let mut g = multi(n);
                put(&mut g, 0, watcher);
                put(&mut g, foe(n), watcher); // "you control"
                let c = hand(&mut g, 0, CLEARCUTTER);
                let before: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
                cast_as(&mut g, c, way);
                assert_eq!(zone(&g, c), Zone::Battlefield);
                let what = format!("{watcher}, {way:?} at {n} seats");
                assert_eq!(hand_len(&g, 0) + 1 - before[0], drawn, "{what}");
                for p in 1..n {
                    assert_eq!(hand_len(&g, p), before[p], "{what}: seat {p}");
                }
            }
        }
    }
}

#[test]
fn kodama_looks_at_the_mana_value_of_the_prototype_that_entered() {
    for n in [2, 4] {
        for (way, four_too) in [(Alternative, false), (Front, true)] {
            for gone in [false, true] {
                let mut g = multi(n);
                put(&mut g, 0, "Kodama of the East Tree");
                let c = hand(&mut g, 0, CLEARCUTTER);
                let three = hand(&mut g, 0, "Eternal Witness");
                let four = hand(&mut g, 0, "Eidolon of Blossoms");
                act(&mut g, by(c, way));
                advance(&mut g, |g| zone(g, c) == Zone::Battlefield && !g.items.is_empty());
                if gone {
                    // As it last existed, if it has left before the ability resolves (CR 608.2h).
                    let shock = hand(&mut g, 0, "Terminate");
                    act(&mut g, Action::Cast(shock));
                    act(&mut g, Action::Target(obj(c)));
                }
                advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
                assert_eq!(zone(&g, c) == Zone::Graveyard, gone);
                assert!(can(&g, Action::Pick(three)));
                let what = format!("{way:?} at {n} seats, gone {gone}");
                assert_eq!(can(&g, Action::Pick(four)), four_too, "{what}");
            }
        }
    }
}

/// A prototyped spell that goes somewhere else than the battlefield leaves nothing behind on its card.
#[test]
fn a_countered_prototype_is_its_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, CLEARCUTTER);
        act(&mut g, by(c, Alternative));
        let counter = hand(&mut g, 0, "Counterspell");
        cast_with(&mut g, counter, pick(vec![obj(c)]));
        assert_eq!(zone(&g, c), Zone::Graveyard, "{n} seats");
        assert!(!g.obj(c).prototyped);
    }
}
