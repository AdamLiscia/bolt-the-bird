//! Cards push 4, engine lane landtypes: what sets a land's subtype to a basic land type takes its
//! other land types away, Desert, Gate, Cave and Locus too (CR 305.7). Helpers copied from
//! tests/w4_c_rest2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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
    // Its printed loyalty (`add_card` puts no counters on it).
    g.objects[id.0 as usize].loyalty = match name {
        "Liliana, Death's Majesty" => 5,
        "Oko, Thief of Crowns" => 4,
        _ => 0,
    };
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

const TREASURE: &str = "Treasure";

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// Puts `name` into `p`'s hand, casts it at `target` and resolves everything.
fn zap(g: &mut Game, p: usize, name: &str, target: Target) {
    let c = hand(g, p, name);
    cast_with(g, c, pick(vec![target]));
}

/// Activates and resolves everything, with the first target offered of `want`.
fn activate(g: &mut Game, x: ObjId, n: usize, want: Vec<Target>) {
    act(g, Action::Activate(x, n));
    run(g, pick(want));
}

/// Plays a land from `p`'s hand and resolves what it triggers with `f`.
fn land_drop(g: &mut Game, p: usize, f: impl FnMut(&Game) -> Action) {
    let l = hand(g, p, "Forest");
    act(g, Action::PlayLand(l));
    run(g, f);
}

/// The colors land `x` of `p` can be tapped for (untapped first: it may have paid for a spell).
fn taps_for(g: &mut Game, p: usize, x: ObjId) -> [bool; 5] {
    g.objects[x.0 as usize].tapped = false;
    let sources = g.mana_sources(p);
    let mut own = sources.iter().filter(|s| s.0 == x);
    let m = own.next().expect("it taps for mana").1;
    assert!(own.next().is_none());
    m.colors
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

/// Taken off the battlefield, with nothing triggered.
fn gone(g: &mut Game, x: ObjId) {
    let spell = hand(g, 0, "Disenchant");
    cast_with(g, spell, pick(vec![obj(x)]));
    assert_ne!(zone(g, x), Zone::Battlefield);
}

/// A land of each kind, and its land types.
const LANDS: [(&str, &[&str]); 7] = [
    ("Scavenger Grounds", &["Desert"]),
    ("Basilisk Gate", &["Gate"]),
    ("Pit of Offerings", &["Cave"]),
    ("Cloudpost", &["Locus"]),
    ("Darigaaz's Caldera", &["Lair"]),
    ("Urza's Tower", &["Urza's", "Tower"]),
    ("Capital City", &["Town"]),
];

const BASIC: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
const NONBASIC: [&str; 11] = [
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

/// `x`'s land types now.
fn land_types(g: &Game, x: ObjId) -> Vec<&'static str> {
    BASIC
        .into_iter()
        .chain(NONBASIC)
        .filter(|s| g.has_subtype(x, s))
        .collect()
}

#[test]
fn blood_moon_leaves_only_mountain() {
    for n in [2, 4] {
        for p in [0, n - 1] {
            for (name, types) in LANDS {
                let mut g = multi(n);
                let land = put(&mut g, p, name);
                let elsewhere = [hand(&mut g, p, name), graveyard(&mut g, p, name)];
                for s in types {
                    assert!(g.has_subtype(land, s), "{name}");
                }
                let printed = land_types(&g, land);
                assert_eq!(printed.len(), types.len(), "{name}");
                let moon = put(&mut g, 0, "Blood Moon");
                assert_eq!(land_types(&g, land), ["Mountain"], "{name}, {n} seats");
                // Only on the battlefield.
                for x in elsewhere {
                    assert_eq!(land_types(&g, x), printed, "{name}");
                }
                gone(&mut g, moon);
                assert_eq!(land_types(&g, land), printed, "{name}: back");
            }
        }
    }
}

#[test]
fn song_of_the_dryads_leaves_only_forest() {
    for n in [2, 4] {
        for (name, _) in LANDS.into_iter().chain([("Planar Nexus", &["Desert"][..])]) {
            let mut g = multi(n);
            let land = put(&mut g, n - 1, name);
            let other = put(&mut g, n - 1, name);
            let printed = land_types(&g, land);
            zap(&mut g, 0, "Song of the Dryads", obj(land));
            assert_eq!(land_types(&g, land), ["Forest"], "{name}, {n} seats");
            assert_eq!(land_types(&g, other), printed, "{name}: not enchanted");
        }
    }
}

#[test]
fn planar_nexus_under_blood_moon() {
    for n in [2, 4] {
        let mut g = multi(n);
        let nexus = put(&mut g, 0, "Planar Nexus");
        assert_eq!(land_types(&g, nexus), NONBASIC);
        put(&mut g, n - 1, "Blood Moon");
        assert_eq!(land_types(&g, nexus), ["Mountain"]);
    }
}

/// CR 305.7: "If a land gains one or more land types in addition to its own, it keeps its land types."
#[test]
fn in_addition_to_its_other_types_keeps_them() {
    for n in [2, 4] {
        let mut g = multi(n);
        let desert = put(&mut g, 0, "Scavenger Grounds");
        put(&mut g, n - 1, "Urborg, Tomb of Yawgmoth");
        assert_eq!(land_types(&g, desert), ["Swamp", "Desert"]);
        put(&mut g, 0, "Dryad of the Ilysian Grove");
        let mut all = BASIC.to_vec();
        all.push("Desert");
        assert_eq!(land_types(&g, desert), all);
    }
}

/// A land that's a creature too keeps its creature types: only its land types are set.
#[test]
fn a_creature_land_keeps_its_creature_types() {
    for n in [2, 4] {
        let mut g = multi(n);
        let arbor = put(&mut g, 0, "Dryad Arbor");
        put(&mut g, n - 1, "Blood Moon");
        assert_eq!(land_types(&g, arbor), ["Mountain"]);
        assert!(g.has_subtype(arbor, "Dryad"));
    }
}

/// Counted by a static ability.
#[test]
fn gatebreaker_ram_counts_no_gates_under_blood_moon() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ram = put(&mut g, 0, "Gatebreaker Ram"); // 2/2
        let gates = [put(&mut g, 0, "Basilisk Gate"), put(&mut g, 0, "Heap Gate")];
        put(&mut g, n - 1, "Basilisk Gate");
        assert_eq!(pt(&g, ram), (4, 4));
        assert!(g.keywords(ram).has(Keywords::TRAMPLE));
        let moon = put(&mut g, n - 1, "Blood Moon");
        assert_eq!(pt(&g, ram), (2, 2), "{n} seats");
        assert!(!g.keywords(ram).has(Keywords::TRAMPLE));
        gone(&mut g, moon);
        assert_eq!(pt(&g, ram), (4, 4));
        zap(&mut g, 0, "Song of the Dryads", obj(gates[0]));
        assert_eq!(pt(&g, ram), (3, 3), "one of them is a Forest");
        assert!(!g.keywords(ram).has(Keywords::TRAMPLE));
    }
}

/// Counted by a resolving spell.
#[test]
fn hour_of_promise_finds_no_deserts_under_blood_moon() {
    for n in [2, 4] {
        for moon in [false, true] {
            let mut g = multi(n);
            for _ in 0..3 {
                put(&mut g, 0, "Scavenger Grounds");
            }
            if moon {
                put(&mut g, n - 1, "Blood Moon");
            }
            let c = hand(&mut g, 0, "Hour of Promise");
            cast_with(&mut g, c, first);
            let want = if moon { 0 } else { 2 };
            assert_eq!(tokens(&g, 0, "Zombie").len(), want, "{n} seats, {moon}");
        }
    }
}

/// CR 305.7: what another effect gave the land isn't lost with its own abilities.
#[test]
fn song_of_the_dryads_leaves_a_given_mana_ability() {
    let green = [false, false, false, false, true];
    for n in [2, 4] {
        for name in ["Scavenger Grounds", "Grizzly Bears", "Plains"] {
            for (giver, colors) in [
                (None, green),
                (Some("Chromatic Lantern"), [true; 5]),
                (Some("Joiner Adept"), [true; 5]),
            ] {
                let mut g = multi(n);
                let x = put(&mut g, 0, name);
                let theirs = put(&mut g, n - 1, name);
                if let Some(giver) = giver {
                    put(&mut g, 0, giver);
                }
                for y in [x, theirs] {
                    zap(&mut g, 0, "Song of the Dryads", obj(y));
                }
                assert_eq!(taps_for(&mut g, 0, x), colors, "{name}, {giver:?}");
                assert_eq!(taps_for(&mut g, n - 1, theirs), green, "{name}: not yours");
            }
        }
    }
}

#[test]
fn urban_utopia_on_a_land_with_song_of_the_dryads() {
    for n in [2, 4] {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Scavenger Grounds");
        for name in ["Urban Utopia", "Song of the Dryads"] {
            zap(&mut g, 0, name, obj(land));
        }
        assert_eq!(taps_for(&mut g, 0, land), [true; 5]);
    }
}

/// Imprisoned in the Moon takes all abilities away, given ones too: "{T}: Add {C}" only.
#[test]
fn imprisoned_in_the_moon_as_before() {
    let mut g = multi(4);
    let land = put(&mut g, 0, "Scavenger Grounds");
    put(&mut g, 0, "Chromatic Lantern");
    zap(&mut g, 0, "Imprisoned in the Moon", obj(land));
    assert_eq!(taps_for(&mut g, 0, land), [false; 5]);
}

/// What such a land could produce (CR 106.7), for Fellwar Stone.
#[test]
fn a_given_mana_ability_with_song_counts_for_other_players() {
    let green = [false, false, false, false, true];
    for n in [2, 4] {
        for (giver, colors) in [(None, green), (Some("Chromatic Lantern"), [true; 5])] {
            // Seat 0 has only its own land and what it needs for the Aura.
            let mut g = game_with(n, 0);
            let stone = put(&mut g, 1, "Fellwar Stone");
            let lands: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Forest")).collect();
            let citadel = put(&mut g, 0, "Darksteel Citadel");
            zap(&mut g, 0, "Song of the Dryads", obj(citadel));
            g.battlefield.retain(|x| !lands.contains(x));
            for x in lands {
                g.objects[x.0 as usize].zone = Zone::Exile;
            }
            if let Some(name) = giver {
                put(&mut g, 0, name);
            }
            assert_eq!(taps_for(&mut g, 1, stone), colors, "{n} seats, {giver:?}");
        }
    }
}

const RED: [bool; 5] = [false, false, false, true, false];
const GREEN: [bool; 5] = [false, false, false, false, true];

/// How many mana one tap of `x` makes.
fn makes(g: &Game, p: usize, x: ObjId) -> usize {
    g.mana_sources(p).iter().filter(|s| s.0 == x).count()
}

/// Taps `x` for {R} by hand: what's in the pool then, and `p`'s loss of life.
fn tap_red(g: &mut Game, p: usize, x: ObjId) -> (usize, i32) {
    g.manual_mana[p] = true;
    let before = g.players[p].life;
    act(g, Action::TapForMana(x, 3));
    assert!(g.objects[x.0 as usize].tapped);
    (g.players[p].pool.len(), before - g.players[p].life)
}

/// CR 305.7: it "loses all abilities generated from its rules text", so how much mana, the damage and
/// the cost go too.
#[test]
fn ancient_tomb_under_blood_moon_only_taps_for_red() {
    for n in [2, 4] {
        for (name, amount) in [
            ("Ancient Tomb", 2),
            ("Mana Confluence", 1),
            ("Shivan Reef", 1),
            ("Haven of the Spirit Dragon", 1),
            ("Unclaimed Territory", 1),
        ] {
            // By hand.
            let mut g = game_with(n, 0);
            let land = put(&mut g, 0, name);
            assert_eq!(makes(&g, 0, land), amount, "{name}: as printed");
            put(&mut g, n - 1, "Blood Moon");
            assert_eq!(taps_for(&mut g, 0, land), RED, "{name}, {n} seats: one mana");
            assert_eq!(tap_red(&mut g, 0, land), (1, 0), "{name}, {n} seats");
            // Paying for a spell.
            let mut g = game_with(n, 0);
            let land = put(&mut g, 0, name);
            put(&mut g, n - 1, "Blood Moon");
            let lives = life(&g);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(n - 1)]));
            assert!(g.objects[land.0 as usize].tapped, "{name} paid");
            for p in 0..n {
                let lost = if p == n - 1 { 3 } else { 0 };
                assert_eq!(life(&g)[p], lives[p] - lost, "{name}, seat {p} of {n}");
            }
        }
        // Without a Blood Moon it hurts.
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Ancient Tomb");
        let ring = hand(&mut g, 0, "Sol Ring");
        let before = life(&g)[0];
        cast_with(&mut g, ring, first);
        assert_eq!(before - life(&g)[0], 2);
    }
}

/// The Aura takes the permanent's own amount of mana away too.
#[test]
fn song_of_the_dryads_leaves_one_green_mana() {
    for n in [2, 4] {
        for (name, amount) in [("Sol Ring", 2), ("Gilded Lotus", 3), ("Ancient Tomb", 2)] {
            let mut g = multi(n);
            let x = put(&mut g, 0, name);
            assert_eq!(makes(&g, 0, x), amount, "{name}");
            zap(&mut g, 0, "Song of the Dryads", obj(x));
            assert_eq!(taps_for(&mut g, 0, x), GREEN, "{name}: one mana");
        }
    }
}

/// A permanent that an Aura makes a land is a nonbasic one. Blood Moon depends on the Aura (CR
/// 613.8a), so which is older doesn't matter.
#[test]
fn a_nonland_made_a_land_is_a_mountain_under_blood_moon() {
    for n in [2, 4] {
        for moon_first in [true, false] {
            for name in ["Sol Ring", "Grizzly Bears"] {
                for (aura, colors) in [
                    ("Song of the Dryads", RED),
                    // It loses the Mountain's mana ability too, and has only "{T}: Add {C}".
                    ("Imprisoned in the Moon", [false; 5]),
                ] {
                    if aura == "Imprisoned in the Moon" && name == "Sol Ring" {
                        continue; // not an artifact
                    }
                    let mut g = multi(n);
                    let x = put(&mut g, n - 1, name);
                    if moon_first {
                        put(&mut g, 0, "Blood Moon");
                    }
                    zap(&mut g, 0, aura, obj(x));
                    if !moon_first {
                        assert!(!g.has_subtype(x, "Mountain"), "{aura}");
                        put(&mut g, 0, "Blood Moon");
                    }
                    assert_eq!(land_types(&g, x), ["Mountain"], "{aura}, {name}, {n} seats");
                    assert_eq!(taps_for(&mut g, n - 1, x), colors, "{aura}, {name}");
                }
            }
            // A basic land stays basic.
            let mut g = multi(n);
            let plains = named(&g, n - 1, "Plains")[0];
            if moon_first {
                put(&mut g, 0, "Blood Moon");
            }
            zap(&mut g, 0, "Song of the Dryads", obj(plains));
            if !moon_first {
                put(&mut g, 0, "Blood Moon");
            }
            assert_eq!(land_types(&g, plains), ["Forest"]);
        }
    }
}

/// Both set the types of what was a nonbasic land already: the newer one wins (CR 613.7).
#[test]
fn song_of_the_dryads_and_blood_moon_on_a_nonbasic_land() {
    for n in [2, 4] {
        for moon_first in [true, false] {
            let mut g = multi(n);
            let land = put(&mut g, 0, "Ancient Tomb");
            if moon_first {
                put(&mut g, n - 1, "Blood Moon");
            }
            zap(&mut g, 0, "Song of the Dryads", obj(land));
            if !moon_first {
                put(&mut g, n - 1, "Blood Moon");
            }
            let (land_type, colors) = if moon_first {
                ("Forest", GREEN)
            } else {
                ("Mountain", RED)
            };
            assert_eq!(land_types(&g, land), [land_type], "{n} seats");
            assert_eq!(taps_for(&mut g, 0, land), colors);
        }
    }
}

/// Neither depends on the other (CR 613.8a), so they apply in timestamp order (CR 613.7).
#[test]
fn a_newer_dryad_adds_its_types_to_blood_moons_mountain() {
    for n in [2, 4] {
        for name in ["Dryad of the Ilysian Grove", "Prismatic Omen"] {
            for moon_first in [true, false] {
                let mut g = multi(n);
                let land = put(&mut g, 0, "Ancient Tomb");
                let theirs = put(&mut g, n - 1, "Ancient Tomb");
                if moon_first {
                    put(&mut g, n - 1, "Blood Moon");
                }
                put(&mut g, 0, name);
                if !moon_first {
                    put(&mut g, n - 1, "Blood Moon");
                }
                if moon_first {
                    assert_eq!(land_types(&g, land), BASIC, "{name}, {n} seats");
                    // Still without its own ability: one mana, not two.
                    assert_eq!(taps_for(&mut g, 0, land), [true; 5], "{name}");
                    // A Blood Moon newer than that takes them away again.
                    put(&mut g, 0, "Blood Moon");
                }
                assert_eq!(land_types(&g, land), ["Mountain"], "{name}, {n} seats");
                assert_eq!(taps_for(&mut g, 0, land), RED, "{name}");
                assert_eq!(land_types(&g, theirs), ["Mountain"], "{name}: not yours");
            }
        }
    }
}

/// The same with Song of the Dryads. On what wasn't a land it comes first (CR 613.8a).
#[test]
fn dryad_and_song_of_the_dryads() {
    for n in [2, 4] {
        for song_first in [true, false] {
            for (name, was_land) in [("Ancient Tomb", true), ("Sol Ring", false)] {
                let mut g = multi(n);
                let x = put(&mut g, 0, name);
                if !song_first {
                    put(&mut g, 0, "Prismatic Omen");
                }
                zap(&mut g, 0, "Song of the Dryads", obj(x));
                if song_first {
                    put(&mut g, 0, "Prismatic Omen");
                }
                if was_land && !song_first {
                    assert_eq!(land_types(&g, x), ["Forest"], "{name}, {n} seats");
                    assert_eq!(taps_for(&mut g, 0, x), GREEN, "{name}");
                } else {
                    assert_eq!(land_types(&g, x), BASIC, "{name}, {n} seats");
                    assert_eq!(taps_for(&mut g, 0, x), [true; 5], "{name}");
                }
            }
        }
    }
}

/// For Fellwar Stone (CR 106.7), and Kormus Bell's Swamps.
#[test]
fn a_newer_dryad_counts_for_other_cards() {
    for n in [2, 4] {
        for moon_first in [true, false] {
            let mut g = game_with(n, 0);
            let stone = put(&mut g, 1, "Fellwar Stone");
            let tomb = put(&mut g, 0, "Ancient Tomb");
            put(&mut g, 1, "Kormus Bell");
            for name in if moon_first {
                ["Blood Moon", "Prismatic Omen"]
            } else {
                ["Prismatic Omen", "Blood Moon"]
            } {
                put(&mut g, 0, name);
            }
            let colors = if moon_first { [true; 5] } else { RED };
            assert_eq!(taps_for(&mut g, 1, stone), colors, "{n} seats");
            assert_eq!(g.types_of(tomb).creature, moon_first, "a Swamp for Kormus Bell");
        }
    }
}

/// Ashaya makes creatures nonbasic lands; Blood Moon depends on that and comes after, whichever is
/// older. She loses her ability, but it has applied already (CR 613.6).
#[test]
fn ashayas_creatures_are_mountains_under_blood_moon() {
    for n in [2, 4] {
        for moon_first in [true, false] {
            let mut g = multi(n);
            if moon_first {
                put(&mut g, n - 1, "Blood Moon");
            }
            let ashaya = put(&mut g, 0, "Ashaya, Soul of the Wild");
            let elves = put(&mut g, 0, "Llanowar Elves");
            let theirs = put(&mut g, n - 1, "Llanowar Elves");
            if !moon_first {
                assert_eq!(land_types(&g, elves), ["Forest"]);
                assert!(g.power(ashaya) > 0);
                put(&mut g, n - 1, "Blood Moon");
            }
            for x in [ashaya, elves] {
                assert!(g.types_of(x).land && g.types_of(x).creature);
                assert_eq!(land_types(&g, x), ["Mountain"], "{n} seats");
                assert_eq!(taps_for(&mut g, 0, x), RED);
            }
            assert!(g.has_subtype(elves, "Elf"), "only its land types are set");
            assert_eq!((pt(&g, elves), pt(&g, ashaya)), ((1, 1), (0, 0)));
            assert!(!g.types_of(theirs).land, "yours only");
            assert_eq!(taps_for(&mut g, n - 1, theirs), GREEN);
        }
    }
}

/// `name` entering for `p` from the hand, every question answered with its first option; how many were asked.
fn play_land(g: &mut Game, p: usize, name: &str) -> (ObjId, usize) {
    let l = hand(g, p, name);
    let mut asked = 0;
    act(g, Action::PlayLand(l));
    run(g, |g| {
        asked += usize::from(matches!(g.pending, Pending::Decide(_)));
        first(g)
    });
    (l, asked)
}

/// CR 614.12: whether and how a land enters tapped is checked with the Blood Moon that's already out,
/// so its own "enters tapped" and "as this land enters" are gone (CR 305.7).
#[test]
fn lands_enter_as_mountains_under_blood_moon() {
    for n in [2, 4] {
        for (name, tapped, asks) in [
            ("Arcane Sanctum", true, false),
            ("Castle Ardenvale", true, false),
            ("Canopy Vista", true, false),
            ("Deathcap Glade", true, false),
            ("Turbulent Moor", true, false),
            ("Stomping Ground", false, true),
            ("Thriving Bluff", true, true),
            ("Thran Portal", false, true),
            ("Secluded Courtyard", false, true),
            ("Vesuva", true, true),
        ] {
            let mut g = game_with(n, 0);
            put(&mut g, n - 1, "Forest"); // for Vesuva
            let (land, asked) = play_land(&mut g, 0, name);
            assert_eq!(asked > 0, asks, "{name}, {n} seats: asks as printed");
            if !asks {
                assert_eq!(
                    g.objects[land.0 as usize].tapped, tapped,
                    "{name}, {n} seats: as printed"
                );
            }
            let mut g = game_with(n, 0);
            put(&mut g, n - 1, "Forest"); // for Vesuva
            let moon = put(&mut g, n - 1, "Blood Moon");
            let before = life(&g);
            let (land, asked) = play_land(&mut g, 0, name);
            assert_eq!(
                (asked, g.objects[land.0 as usize].tapped),
                (0, false),
                "{name}, {n} seats"
            );
            assert_eq!((zone(&g, land), life(&g)), (Zone::Battlefield, before));
            assert_eq!(land_types(&g, land), ["Mountain"], "{name}");
            assert_eq!(taps_for(&mut g, 0, land), RED, "{name}");
            // The time to choose is over when the Blood Moon goes.
            gone(&mut g, moon);
            act(&mut g, Action::PassPriority);
            assert!(!matches!(g.pending, Pending::Decide(_)), "{name}, {n} seats");
            assert_eq!(g.def_of(land).name, name);
        }
    }
}

/// The lands to sacrifice and the counters are such replacement effects too (CR 614.1c).
#[test]
fn no_sacrifice_and_no_counters_as_a_land_enters_under_blood_moon() {
    for n in [2, 4] {
        for name in ["Scorched Ruins", "Lake of the Dead", "Blast Zone"] {
            let mut g = game_with(n, 1);
            put(&mut g, n - 1, "Blood Moon");
            let lands = g.battlefield.len();
            let (land, asked) = play_land(&mut g, 0, name);
            assert_eq!(
                (asked, zone(&g, land)),
                (0, Zone::Battlefield),
                "{name}, {n} seats"
            );
            assert_eq!(g.battlefield.len(), lands + 1, "{name}: nothing sacrificed");
            assert_eq!(g.objects[land.0 as usize].kind_counters, 0, "{name}");
        }
        let mut g = game_with(n, 1);
        let (land, _) = play_land(&mut g, 0, "Blast Zone");
        assert_eq!(g.objects[land.0 as usize].kind_counters, 1);
    }
}

/// A basic land and another player's rule still count: only the land's own text is gone.
#[test]
fn fetched_lands_and_archon_of_emeria_under_blood_moon() {
    for n in [2, 4] {
        let mut g = game_with(n, 1);
        put(&mut g, n - 1, "Blood Moon");
        put(&mut g, n - 1, "Archon of Emeria");
        let (land, _) = play_land(&mut g, 0, "Arcane Sanctum");
        assert!(g.objects[land.0 as usize].tapped, "{n} seats: Archon of Emeria");
        // A fetch land is a Mountain: it can't be sacrificed for its search.
        let mut g = game_with(n, 1);
        let delta = put(&mut g, 0, "Polluted Delta");
        let uses = |g: &Game| {
            g.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Activate(x, ..) if *x == delta))
        };
        assert!(uses(&g), "{n} seats: as printed");
        put(&mut g, n - 1, "Blood Moon");
        assert!(!uses(&g), "{n} seats");
        assert_eq!(taps_for(&mut g, 0, delta), RED);
    }
}
