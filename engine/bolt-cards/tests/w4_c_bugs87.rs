//! Push 4, lane bugs87: "the second time this ability has resolved this turn" for a permanent that came
//! back, and "put into a graveyard from anywhere". Engine: bolt-core game/w4c_bugs87.rs, which has more
//! tests. Helpers copied from tests/w4_c_bugs18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Casts seat 0's `spell` and resolves everything; every "target player" is `aim`. Returns how
/// many of those choices each seat made: one for each Blood Artist trigger.
fn wipe(g: &mut Game, spell: &str, aim: usize) -> Vec<usize> {
    supported(spell);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    let mut asked = vec![0; g.n_players()];
    run(g, |g: &Game| match g.pending {
        Pending::ChooseTarget(p) => {
            asked[p] += 1;
            Action::Target(Target::Player(aim))
        }
        _ => first(g),
    });
    asked
}

/// `watcher` for seat `p` and the `others`, the watcher first (`early`) or last on the battlefield.
fn board(g: &mut Game, p: usize, watcher: &str, others: &[(usize, &str)], early: bool) -> ObjId {
    supported(watcher);
    let there = early.then(|| put(g, p, watcher));
    for &(q, name) in others {
        put(g, q, name);
    }
    there.unwrap_or_else(|| put(g, p, watcher))
}

/// The first of `want` that can be picked or aimed at, else yes, else as little as possible.
fn aim(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .flat_map(|&x| [Action::Pick(x), Action::Target(Target::Object(x))])
            .chain([Action::Yes, Action::No])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// `name` for `p`, attached to `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

// ---- "if this is the second time this ability has resolved this turn" ----

/// Hand size and life of seat 0.
fn state(g: &Game) -> (i32, i32) {
    (g.players[0].hand.len() as i32, life(g)[0])
}

#[test]
fn a_blinked_permanents_resolutions_start_over() {
    // South Pole Voyager: "Whenever this creature or another Ally you control enters, you gain 1 life.
    // If this is the second time this ability has resolved this turn, draw a card."
    supported("South Pole Voyager");
    for n in [2, 4] {
        let mut g = multi(n);
        let voyager = hand(&mut g, 0, "South Pole Voyager");
        cast_with(&mut g, voyager, first);
        let c = hand(&mut g, 0, "Cloudshift");
        let (cards, life) = state(&g);
        cast_with(&mut g, c, aim(vec![voyager]));
        // CR 400.7: a new object, whose ability resolved for the first time.
        assert_eq!(state(&g), (cards - 1, life + 1), "{n} seats");
        let ally = hand(&mut g, 0, "Beastcaller Savant");
        let (cards, life) = state(&g);
        cast_with(&mut g, ally, first);
        assert_eq!(state(&g), (cards - 1 + 1, life + 1), "{n} seats: its second");
    }
}

#[test]
fn a_departed_permanents_trigger_counts_for_what_it_was() {
    for n in [2, 4] {
        let mut g = multi(n);
        let voyager = put(&mut g, 0, "South Pole Voyager");
        let ally = hand(&mut g, 0, "Beastcaller Savant");
        cast_with(&mut g, ally, first); // the old Voyager's first
        let ally = hand(&mut g, 0, "Beastcaller Savant");
        let c = hand(&mut g, 0, "Cloudshift");
        act(&mut g, Action::Cast(ally));
        while g.obj(ally).zone != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "the Voyager's trigger waits");
        let (cards, life) = state(&g);
        cast_with(&mut g, c, aim(vec![voyager]));
        // The new one's first, then the old one's second, which draws.
        assert_eq!(state(&g), (cards - 1 + 1, life + 2), "{n} seats");
        let ally = hand(&mut g, 0, "Beastcaller Savant");
        let (cards, life) = state(&g);
        cast_with(&mut g, ally, first);
        assert_eq!(
            state(&g),
            (cards - 1 + 1, life + 1),
            "{n} seats: the new one's second"
        );
    }
}

// ---- "When this is put into a graveyard from anywhere" ----

const KOZILEK: &str = "Kozilek, Butcher of Truth";
const WURM: &str = "Worldspine Wurm";

/// Seat 0's Kozilek has shuffled its owner's graveyard into their library.
fn shuffled(g: &Game, x: ObjId, what: &str) {
    assert_eq!(g.obj(x).zone, Zone::Library, "{what}");
    assert!(g.players[0].graveyard.is_empty(), "{what}");
}

#[test]
fn kozilek_shuffles_though_he_had_lost_his_abilities() {
    supported(KOZILEK);
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        put(&mut g, q, "Dress Down");
        let kozilek = put(&mut g, 0, KOZILEK);
        let c = hand(&mut g, 0, "Murder");
        cast_with(&mut g, c, aim(vec![kozilek]));
        shuffled(&g, kozilek, "Dress Down");

        // An Aura that takes them away, and others dying with him.
        for early in [true, false] {
            let mut g = multi(n);
            let bears = [(0, "Grizzly Bears"), (q, "Grizzly Bears")];
            let kozilek = board(&mut g, 0, KOZILEK, &bears, early);
            put_on(&mut g, q, "Kenrith's Transformation", kozilek);
            let c = hand(&mut g, 0, "Day of Judgment");
            cast_with(&mut g, c, first);
            shuffled(&g, kozilek, "Kenrith's Transformation");
        }
    }
}

#[test]
fn worldspine_wurm_without_abilities_shuffles_but_makes_no_wurms() {
    // "When Worldspine Wurm dies" is a leaves-the-battlefield ability, "from anywhere" isn't.
    supported(WURM);
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, seat(n), "Dress Down");
        let wurm = put(&mut g, 0, WURM);
        let c = hand(&mut g, 0, "Murder");
        let before = g.permanents(0).count();
        cast_with(&mut g, c, aim(vec![wurm]));
        assert_eq!(g.obj(wurm).zone, Zone::Library);
        assert_eq!(g.permanents(0).count(), before - 1, "{n} seats: no Wurm tokens");
    }
}

/// `x` is a copy of `name` until it leaves the battlefield.
fn becomes(g: &mut Game, x: ObjId, name: &str) {
    let o = &mut g.objects[x.0 as usize];
    (o.def, o.printed_def) = (cid(name), Some(o.def));
    assert_eq!(g.def_of(x).name, name);
}

#[test]
fn from_anywhere_is_the_card_in_the_graveyards_own() {
    for n in [2, 4] {
        let mut g = multi(n);
        let kozilek = put(&mut g, 0, KOZILEK);
        becomes(&mut g, kozilek, "Grizzly Bears");
        let c = hand(&mut g, 0, "Murder");
        cast_with(&mut g, c, aim(vec![kozilek]));
        shuffled(&g, kozilek, "a Kozilek that was a copy of a Bear");

        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        becomes(&mut g, bears, KOZILEK);
        let c = hand(&mut g, 0, "Murder");
        cast_with(&mut g, c, aim(vec![bears]));
        assert_eq!(
            g.obj(bears).zone,
            Zone::Graveyard,
            "a Bear that was a copy of Kozilek"
        );
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
}

#[test]
fn an_unchanged_kozilek_still_shuffles_once() {
    for n in [2, 4] {
        for from in [Zone::Battlefield, Zone::Hand, Zone::Library] {
            let mut g = multi(n);
            let kozilek = g.add_card(0, cid(KOZILEK), from);
            g.move_card(kozilek, Zone::Graveyard);
            assert_eq!(g.triggered.len() + g.items.len(), 1, "{n} seats, {from:?}");
            run(&mut g, first);
            shuffled(&g, kozilek, "from there");
        }
    }
}
