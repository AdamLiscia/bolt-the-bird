//! Push 4 core, lane bugs75: a permanent that lost its abilities has no trigger as it leaves (CR
//! 603.10a). Engine in bolt-core/src/game/w4c_bugs75.rs. Helpers copied from tests/w4_c_bugs66.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// The seat that acts in response, by the number of seats: not seat 0's neighbour with four.
fn other_seat(seats: usize) -> usize {
    if seats == 2 {
        1
    } else {
        2
    }
}

const KENRITH: &str = "Kenrith's Transformation";
const DRESS: &str = "Dress Down";

/// `aura` on the battlefield under `p`'s control, attached to `on`; its own trigger has resolved.
fn enchant(g: &mut Game, p: usize, aura: &str, on: ObjId) -> ObjId {
    supported(aura);
    let a = hand(g, p, aura);
    let z = g.obj(on).zcc;
    assert!(g.put_aura_attached(a, on, z, p), "{aura} attaches");
    settle(g);
    a
}

/// `x` loses its abilities by `how`, if anything: an Aura on it, or Dress Down beside it.
fn lose(g: &mut Game, x: ObjId, how: Option<&str>) {
    match how {
        Some(DRESS) => {
            put(g, 1, DRESS);
        }
        Some(aura) => {
            enchant(g, 0, aura, x);
        }
        None => {}
    }
}

/// Seat `p` casts `spell` on `x` with its lands untapped; stops once it has resolved, with what triggered on the stack.
fn hit(g: &mut Game, p: usize, spell: &str, x: ObjId) {
    supported(spell);
    let lands: Vec<ObjId> = g.permanents(p).filter(|&l| g.def_of(l).types.land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
    let s = hand(g, p, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(x)));
    while g.items.iter().any(|i| i.source == s) {
        act(g, Action::PassPriority);
    }
}

/// How many abilities of `x` are on the stack.
fn waiting(g: &Game, x: ObjId) -> usize {
    g.items.iter().filter(|i| i.source == x).count()
}

#[test]
fn what_lost_its_abilities_leaves_without_a_trigger() {
    let cases = [
        ("Solemn Simulacrum", "Murder", Zone::Graveyard),
        ("Thragtusk", "Murder", Zone::Graveyard),
        ("Thragtusk", "Swords to Plowshares", Zone::Exile),
        ("Thragtusk", "Unsummon", Zone::Hand),
        ("Zulaport Cutthroat", "Murder", Zone::Graveyard),
        (
            "Polukranos Reborn // Polukranos, Engine of Ruin",
            "Murder",
            Zone::Graveyard,
        ),
    ];
    for seats in [2, 4] {
        for (name, spell, to) in cases {
            supported(name);
            for how in [None, Some(KENRITH), Some(DRESS)] {
                let mut g = multi(seats);
                let x = put(&mut g, 0, name);
                if name.starts_with("Polukranos") {
                    g.objects[x.0 as usize].transformed = true;
                }
                lose(&mut g, x, how);
                hit(&mut g, 0, spell, x);
                assert_eq!(g.obj(x).zone, to);
                let want = usize::from(how.is_none());
                assert_eq!(waiting(&g, x), want, "{seats} seats: {name}, {spell}, {how:?}");
            }
        }
    }
}

#[test]
fn a_simulacrum_draws_only_with_its_ability() {
    for seats in [2, 4] {
        let who = other_seat(seats);
        for how in [None, Some(KENRITH)] {
            let mut g = multi(seats);
            let x = put(&mut g, who, "Solemn Simulacrum");
            lose(&mut g, x, how);
            let before = g.players[who].hand.len();
            hit(&mut g, 0, "Murder", x);
            run(&mut g, yes_or_first);
            let drew = g.players[who].hand.len() - before;
            assert_eq!(drew, usize::from(how.is_none()), "{seats} seats, {how:?}");
        }
    }
}

#[test]
fn the_ability_is_back_with_the_aura_gone_or_as_a_new_object() {
    for seats in [2, 4] {
        // The Aura is destroyed first.
        let mut g = multi(seats);
        let x = put(&mut g, 0, "Solemn Simulacrum");
        let aura = enchant(&mut g, 0, KENRITH, x);
        hit(&mut g, 0, "Disenchant", aura);
        hit(&mut g, 0, "Murder", x);
        assert_eq!(waiting(&g, x), 1, "{seats} seats");
        // It died without its ability, came back, and dies again.
        let mut g = multi(seats);
        let x = put(&mut g, 0, "Solemn Simulacrum");
        enchant(&mut g, 0, KENRITH, x);
        hit(&mut g, 0, "Murder", x);
        assert_eq!(waiting(&g, x), 0, "{seats} seats");
        hit(&mut g, 0, "Reanimate", x);
        settle(&mut g);
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        hit(&mut g, 0, "Murder", x);
        assert_eq!(waiting(&g, x), 1, "{seats} seats: a new object");
    }
}

#[test]
fn flagstones_under_blood_moon_finds_nothing() {
    for seats in [2, 4] {
        for moon in [false, true] {
            let mut g = multi(seats);
            let land = put(&mut g, 0, "Flagstones of Trokair");
            if moon {
                put(&mut g, 1, "Blood Moon");
            }
            hit(&mut g, 0, "Vindicate", land);
            assert_eq!(g.obj(land).zone, Zone::Graveyard);
            assert_eq!(waiting(&g, land), usize::from(!moon), "{seats} seats");
        }
    }
}

#[test]
fn reyhan_moves_no_counters_of_its_own_without_its_ability() {
    for seats in [2, 4] {
        for how in [None, Some(KENRITH)] {
            let mut g = multi(seats);
            let reyhan = put(&mut g, 0, "Reyhan, Last of the Abzan");
            g.objects[reyhan.0 as usize].counters = 3;
            let bears = put(&mut g, 0, "Grizzly Bears");
            lose(&mut g, reyhan, how);
            let murder = hand(&mut g, 0, "Murder");
            let mut killed = false;
            cast_with(&mut g, murder, |g| {
                let l = g.legal_actions();
                if !killed {
                    killed = true;
                    return Action::Target(obj(reyhan));
                }
                [Action::Target(obj(bears)), Action::Yes]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
            assert_eq!(g.obj(reyhan).zone, Zone::Graveyard);
            let want = if how.is_none() { 3 } else { 0 };
            assert_eq!(g.obj(bears).counters, want, "{seats} seats, {how:?}");
        }
    }
}

#[test]
fn breathkeeper_seraph_comes_back_only_with_its_ability() {
    for seats in [2, 4] {
        for how in [None, Some(KENRITH)] {
            let mut g = multi(seats);
            let seraph = put(&mut g, 0, "Breathkeeper Seraph");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let (a, b) = (g.obj(seraph).zcc, g.obj(bears).zcc);
            g.objects[seraph.0 as usize].paired_with = Some((bears, b));
            g.objects[bears.0 as usize].paired_with = Some((seraph, a));
            lose(&mut g, seraph, how);
            hit(&mut g, 0, "Murder", seraph);
            assert_eq!(
                waiting(&g, seraph),
                usize::from(how.is_none()),
                "{seats} seats, {how:?}"
            );
        }
    }
}

#[test]
fn teysa_doubles_her_own_deaths_triggers_only_with_her_ability() {
    for seats in [2, 4] {
        for how in [None, Some(KENRITH)] {
            let mut g = multi(seats);
            let teysa = put(&mut g, 0, "Teysa Karlov");
            let cutthroat = put(&mut g, 0, "Zulaport Cutthroat");
            lose(&mut g, teysa, how);
            hit(&mut g, 0, "Murder", teysa);
            let want = if how.is_none() { 2 } else { 1 };
            assert_eq!(waiting(&g, cutthroat), want, "{seats} seats, {how:?}");
        }
    }
}

#[test]
fn hushbringer_stops_her_own_deaths_triggers_only_with_her_ability() {
    for seats in [2, 4] {
        for how in [None, Some(KENRITH)] {
            let mut g = multi(seats);
            let hush = put(&mut g, 0, "Hushbringer");
            let cutthroat = put(&mut g, 0, "Zulaport Cutthroat");
            lose(&mut g, hush, how);
            hit(&mut g, 0, "Murder", hush);
            let want = usize::from(how.is_some());
            assert_eq!(waiting(&g, cutthroat), want, "{seats} seats, {how:?}");
        }
    }
}

#[test]
fn fiend_hunter_returns_the_exiled_card_only_with_its_ability() {
    for seats in [2, 4] {
        let who = other_seat(seats);
        for how in [None, Some(KENRITH)] {
            let mut g = multi(seats);
            let bears = put(&mut g, who, "Grizzly Bears");
            let hunter = hand(&mut g, 0, "Fiend Hunter");
            cast_with(&mut g, hunter, |g| {
                let l = g.legal_actions();
                [Action::Target(obj(bears)), Action::Yes]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
            assert_eq!(g.obj(bears).zone, Zone::Exile, "{seats} seats");
            lose(&mut g, hunter, how);
            hit(&mut g, 0, "Murder", hunter);
            settle(&mut g);
            let want = if how.is_none() {
                Zone::Battlefield
            } else {
                Zone::Exile
            };
            assert_eq!(g.obj(bears).zone, want, "{seats} seats, {how:?}");
        }
    }
}
