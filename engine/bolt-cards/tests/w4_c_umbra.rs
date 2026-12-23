//! Cards push 4, engine lane umbra: umbra armor saves a permanent although its Aura is destroyed by
//! the same effect (CR 702.89a, 608.2f). Helpers copied from tests/w4_c_rest2.rs.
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

/// `p`'s Aura `name` on a new `creature` of `p`: (the creature, the Aura), the Aura first on the
/// battlefield's list if `aura_first`.
fn enchanted(g: &mut Game, p: usize, creature: &str, name: &str, aura_first: bool) -> (ObjId, ObjId) {
    let (x, a) = if aura_first {
        let a = put(g, p, name);
        (put(g, p, creature), a)
    } else {
        let x = put(g, p, creature);
        (x, put(g, p, name))
    };
    attach(g, a, x);
    (x, a)
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// How often `x` is in its owner's graveyard.
fn buried(g: &Game, x: ObjId) -> usize {
    let owner = g.obj(x).owner;
    g.players[owner].graveyard.iter().filter(|&&c| c == x).count()
}

/// Seat 0 has it: destroys artifacts, creatures and enchantments, all of them or its opponents'.
fn sweep(g: &mut Game, how: &str) {
    match how {
        "Nevinyrral's Disk" | "Oblivion Stone" => {
            let x = put(g, 0, how);
            activate(g, x, usize::from(how == "Oblivion Stone"), vec![]);
        }
        _ => {
            let c = hand(g, 0, how);
            cast_with(g, c, first);
        }
    }
}

const SWEEPS: [&str; 5] = [
    "Akroma's Vengeance",
    "Death Begets Life",
    "Ruinous Ultimatum",
    "Nevinyrral's Disk",
    "Oblivion Stone",
];

#[test]
fn a_creature_with_umbra_armor_outlives_its_aura() {
    for n in [2, 4] {
        for how in SWEEPS {
            for aura_first in [false, true] {
                let mut g = multi(n);
                let q = n - 1;
                let (bears, aura) = enchanted(&mut g, q, "Grizzly Bears", "Hyena Umbra", aura_first);
                let plain = put(&mut g, q, "Grizzly Bears");
                g.objects[bears.0 as usize].damage = 1;
                sweep(&mut g, how);
                let case = format!("{how}, {n} seats, Aura first: {aura_first}");
                assert_eq!(zone(&g, bears), Zone::Battlefield, "{case}");
                assert_eq!(g.obj(bears).damage, 0, "{case}");
                assert_eq!((zone(&g, aura), buried(&g, aura)), (Zone::Graveyard, 1), "{case}");
                assert_eq!(zone(&g, plain), Zone::Graveyard, "{case}");
            }
        }
    }
}

/// Only one of two Auras is needed, and both are destroyed.
#[test]
fn two_umbras_on_one_creature() {
    for n in [2, 4] {
        for aura_first in [false, true] {
            let mut g = multi(n);
            let (bears, one) = enchanted(&mut g, 0, "Grizzly Bears", "Hyena Umbra", aura_first);
            let two = put(&mut g, 0, "Eel Umbra");
            attach(&mut g, two, bears);
            sweep(&mut g, "Akroma's Vengeance");
            assert_eq!(zone(&g, bears), Zone::Battlefield);
            assert_eq!([one, two].map(|a| buried(&g, a)), [1, 1]);
        }
    }
}

/// "Draw a card for each permanent destroyed this way": the creature isn't, its Aura is, once.
#[test]
fn death_begets_life_counts_the_aura_once() {
    for n in [2, 4] {
        for aura_first in [false, true] {
            let mut g = multi(n);
            enchanted(&mut g, n - 1, "Grizzly Bears", "Hyena Umbra", aura_first);
            put(&mut g, n - 1, "Grizzly Bears");
            let c = hand(&mut g, 0, "Death Begets Life");
            let before = g.players[0].hand.len() - 1;
            cast_with(&mut g, c, first);
            assert_eq!(g.players[0].hand.len(), before + 2, "{n} seats, {aura_first}");
        }
    }
}

/// Umbra Mystic is destroyed with the creature whose Aura it gives umbra armor, regeneration or not.
#[test]
fn umbra_mystic_destroyed_at_the_same_time() {
    for n in [2, 4] {
        for how in ["Damnation", "Day of Judgment", "Akroma's Vengeance"] {
            let mut g = multi(n);
            let mystic = put(&mut g, 0, "Umbra Mystic");
            let (bears, aura) = enchanted(&mut g, 0, "Grizzly Bears", "Stoneskin", true);
            // Somebody else's creature: the Mystic gives its Aura nothing.
            let (theirs, _) = enchanted(&mut g, n - 1, "Grizzly Bears", "Stoneskin", true);
            sweep(&mut g, how);
            assert_eq!(zone(&g, mystic), Zone::Graveyard, "{how}");
            assert_eq!(zone(&g, theirs), Zone::Graveyard, "{how}");
            assert_eq!(zone(&g, bears), Zone::Battlefield, "{how}, {n} seats");
            assert_eq!(buried(&g, aura), 1, "{how}");
        }
    }
}

/// What an earlier effect did to the Aura doesn't save the creature from a later one.
#[test]
fn an_aura_that_went_before_saves_nothing() {
    for n in [2, 4] {
        for aura_first in [false, true] {
            let mut g = multi(n);
            let (bears, aura) = enchanted(&mut g, 0, "Grizzly Bears", "Hyena Umbra", aura_first);
            zap(&mut g, 0, "Disenchant", obj(aura));
            assert_eq!(zone(&g, bears), Zone::Battlefield);
            sweep(&mut g, "Day of Judgment");
            assert_eq!(zone(&g, bears), Zone::Graveyard);
            // Saved once, not twice.
            let (bears, _) = enchanted(&mut g, 0, "Grizzly Bears", "Hyena Umbra", aura_first);
            sweep(&mut g, "Akroma's Vengeance");
            assert_eq!(zone(&g, bears), Zone::Battlefield);
            zap(&mut g, 0, "Lightning Bolt", obj(bears));
            assert_eq!(zone(&g, bears), Zone::Graveyard, "lethal damage, no Aura left");
        }
    }
}

/// Only enchantments: the creature isn't destroyed, and keeps its damage.
#[test]
fn tranquility_takes_only_the_aura() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (bears, aura) = enchanted(&mut g, 0, "Grizzly Bears", "Hyena Umbra", true);
        g.objects[bears.0 as usize].damage = 1;
        sweep(&mut g, "Tranquility");
        assert_eq!((zone(&g, bears), g.obj(bears).damage), (Zone::Battlefield, 1));
        assert_eq!(zone(&g, aura), Zone::Graveyard);
    }
}
