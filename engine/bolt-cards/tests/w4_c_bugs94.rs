//! Push 4 core, lane bugs94: an Equipment that becomes a creature, or stops being an Equipment, while it's
//! attached falls off (CR 301.5c, 704.5n, 704.5p); one with reconfigure, and Auras, don't. Engine:
//! bolt-core/src/game/w4c_bugs94.rs. Helpers copied from w4_c_bugs76.rs.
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

fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// `e` attached to `c`, as from an earlier turn.
fn on(g: &mut Game, e: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
}

fn holder(g: &Game, e: ObjId) -> Option<ObjId> {
    g.obj(e).attached_to.map(|a| a.0)
}

/// `e` becomes an artifact creature until end of turn.
fn animate(g: &mut Game, e: ObjId) {
    let turn = g.turn;
    g.objects[e.0 as usize].eot_creature = Some((turn, 1, 1, "Construct", Keywords::NONE));
    assert!(g.types_of(e).creature);
}

/// Seat 0's Grizzly Bears with its Bonesplitter: 4/2.
fn armed_bears(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let axe = put(&mut g, 0, "Bonesplitter");
    on(&mut g, axe, bears);
    assert_eq!(g.power(bears), 4);
    (g, bears, axe)
}

/// `axe` is on the battlefield, attached to nothing, and `bears` are 2/2 again.
fn fell_off(g: &Game, axe: ObjId, bears: ObjId) {
    assert_eq!(g.obj(axe).zone, Zone::Battlefield, "CR 704.5n: it remains");
    assert_eq!(holder(g, axe), None);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.power(bears), 2);
}

#[test]
fn an_equipment_that_becomes_a_creature_falls_off() {
    for n in [2, 4] {
        let (mut g, bears, axe) = armed_bears(n);
        let last = n - 1;
        let theirs = put(&mut g, last, "Grizzly Bears");
        let their_axe = put(&mut g, last, "Bonesplitter");
        on(&mut g, their_axe, theirs);
        let awakener = hand(&mut g, 0, "Cyberdrive Awakener");
        cast_with(&mut g, awakener, first);
        assert!(g.types_of(axe).creature, "{n} seats");
        fell_off(&g, axe, bears);
        assert_eq!(holder(&g, their_axe), Some(theirs), "it isn't yours");
        // It stays off once it's no creature any more, and can be attached again.
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.types_of(axe).creature);
        fell_off(&g, axe, bears);
        act(&mut g, Action::Activate(axe, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(holder(&g, axe), Some(bears));
    }
}

#[test]
fn an_equipment_that_becomes_a_creature_for_good_falls_off() {
    for n in [2, 4] {
        let (mut g, bears, axe) = armed_bears(n);
        let rise = hand(&mut g, 0, "Rise and Shine");
        act(&mut g, Action::Cast(rise));
        run(&mut g, pick(vec![obj(axe)]));
        assert_eq!((g.power(axe), g.obj(axe).counters), (4, 4), "{n} seats");
        fell_off(&g, axe, bears);
    }
}

#[test]
fn an_equipment_that_becomes_another_artifact_falls_off() {
    for n in [2, 4] {
        let (mut g, bears, axe) = armed_bears(n);
        let stone = put(&mut g, 0, "Mind Stone");
        let copy = hand(&mut g, 0, "Masterful Replication");
        act(&mut g, Action::CastModal(copy, 1));
        run(&mut g, pick(vec![obj(stone)]));
        assert_eq!(g.def_of(axe).name, "Mind Stone", "{n} seats");
        fell_off(&g, axe, bears);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.def_of(axe).name, "Bonesplitter");
        fell_off(&g, axe, bears);
    }
}

#[test]
fn a_copy_of_an_equipment_falls_off_when_it_ends() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let axe = put(&mut g, 0, "Bonesplitter");
        let mirror = put(&mut g, 0, "Mirage Mirror");
        act(&mut g, Action::Activate(mirror, 0));
        run(&mut g, pick(vec![obj(axe)]));
        act(&mut g, Action::Activate(mirror, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(
            (holder(&g, mirror), g.power(bears)),
            (Some(bears), 4),
            "{n} seats"
        );
        turn_of(&mut g, 4, 1);
        assert_eq!(g.def_of(mirror).name, "Mirage Mirror");
        fell_off(&g, mirror, bears);
    }
}

#[test]
fn an_equipment_that_becomes_only_a_land_falls_off() {
    for n in [2, 4] {
        let (mut g, bears, axe) = armed_bears(n);
        let song = hand(&mut g, 0, "Song of the Dryads");
        act(&mut g, Action::Cast(song));
        run(&mut g, pick(vec![obj(axe)]));
        assert!(g.types_of(axe).land && !g.types_of(axe).artifact, "{n} seats");
        fell_off(&g, axe, bears);
        assert_eq!(holder(&g, song), Some(axe), "the Aura stays");
    }
}

#[test]
fn falling_off_counts_as_becoming_unattached() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let exo = put(&mut g, 0, "Grafted Exoskeleton");
        act(&mut g, Action::Activate(exo, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(holder(&g, exo), Some(bears));
        let awakener = hand(&mut g, 0, "Cyberdrive Awakener");
        cast_with(&mut g, awakener, first);
        assert_eq!(holder(&g, exo), None, "{n} seats");
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "its trigger sacrifices them");
    }
}

#[test]
fn an_equipment_with_reconfigure_stays_attached() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let armor = put(&mut g, 0, "Komainu Battle Armor");
        assert!(g.types_of(armor).creature);
        act(&mut g, Action::Activate(armor, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!((holder(&g, armor), g.power(bears)), (Some(bears), 4), "{n} seats");
        assert!(!g.types_of(armor).creature, "CR 702.151b");
        // Also when something else makes it a creature (CR 301.5c).
        let awakener = hand(&mut g, 0, "Cyberdrive Awakener");
        cast_with(&mut g, awakener, first);
        assert_eq!((holder(&g, armor), g.power(bears)), (Some(bears), 4));
    }
}

#[test]
fn auras_and_bestowed_creatures_stay_attached() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let rancor = hand(&mut g, 0, "Rancor");
        act(&mut g, Action::Cast(rancor));
        run(&mut g, pick(vec![obj(bears)]));
        let satyr = put(&mut g, 0, "Boon Satyr");
        on(&mut g, satyr, bears);
        g.objects[satyr.0 as usize].bestowed = true;
        let awakener = hand(&mut g, 0, "Cyberdrive Awakener");
        cast_with(&mut g, awakener, first);
        assert_eq!(holder(&g, rancor), Some(bears), "{n} seats");
        assert_eq!(holder(&g, satyr), Some(bears));
        assert!(g.obj(satyr).bestowed && !g.types_of(satyr).creature);
        assert_eq!(g.power(bears), 2 + 2 + 4);
    }
}
