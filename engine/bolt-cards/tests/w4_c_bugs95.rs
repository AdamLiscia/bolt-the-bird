//! Push 4 core, lane bugs95: what counts every player counts seats 2 and up too.
//! Helpers from tests/w4_c_defender.rs.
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Cards in the graveyards of seats 1, 2 and 3.
fn yards(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].graveyard.len()).collect()
}

/// Cards in the hands of seats 1, 2 and 3.
fn hands(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].hand.len()).collect()
}

/// Seat 0 attacks: each creature the player given. The attack triggers are on the stack after.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes (no blocks) until something is on the stack: a combat damage trigger, say.
fn until_stack(g: &mut Game) {
    advance(g, |g| {
        !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Seat 0 casts the instant `name` at `to` and only it resolves: what was on the stack stays.
fn respond(g: &mut Game, name: &str, to: ObjId) {
    assert_eq!(g.pending, Pending::Priority(0));
    let below = g.items.len();
    assert!(below > 0, "nothing to respond to");
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(at(to)));
    while g.items.len() > below {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "{name} resolved alone");
}

/// To seat 0's second main phase without blocks, the first legal answer to anything asked.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn to_attacks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.active == p && matches!(g.pending, Pending::DeclareAttackers(_))
    });
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// A nonland card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `run`, choosing player `q` wherever one can be chosen.
fn choosing(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = Action::ChoosePlayer(q);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

fn block(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    act(g, Action::Block { blocker, attacker });
}

fn to_blocks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(g, Action::PassPriority);
    }
}

/// The definition number of the token called `name`.
fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

fn keyword(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

/// Seat 0's untapped lands again, so that each cost is counted from nothing.
fn untap_all(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat `q` casts Shock at seat `at` (holding priority in seat 0's main phase), and it resolves.
fn shock_from(g: &mut Game, q: usize, at: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step, "seat {q} never got priority");
    }
    let shock = hand(g, q, "Shock");
    cast_with(g, shock, pick(vec![Target::Player(at)]));
    assert_eq!(g.pending, Pending::Priority(0));
}

// ---- storm: "for each other spell that was cast before it this turn" (CR 702.40a) ----

/// Seat 0 casts Empty the Warrens: how many times its two Goblins were made.
fn warrens(g: &mut Game) -> usize {
    let before = tokens(g, 0, "Goblin").len();
    let card = hand(g, 0, "Empty the Warrens");
    cast_with(g, card, first);
    let made = tokens(g, 0, "Goblin").len() - before;
    assert_eq!(made % 2, 0);
    made / 2
}

#[test]
fn storm_counts_the_spells_of_every_seat() {
    supported("Empty the Warrens");
    let two: &[&[usize]] = &[&[], &[0], &[1], &[0, 1, 1]];
    let four: &[&[usize]] = &[&[], &[0], &[1], &[2], &[3], &[2, 3], &[0, 1, 2, 3], &[2, 2, 3]];
    for (n, tables) in [(2, two), (4, four)] {
        for casters in tables {
            let mut g = multi(n);
            for &q in *casters {
                shock_from(&mut g, q, 1);
            }
            assert_eq!(
                warrens(&mut g),
                1 + casters.len(),
                "{n} seats, {casters:?} cast before"
            );
        }
    }
}

#[test]
fn storm_does_not_count_copies() {
    supported("Reverberate");
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        shock_from(&mut g, q, 1);
        assert_eq!(warrens(&mut g), 2);
        // The Shock and the first Warrens were cast; the copy of the Warrens wasn't.
        assert_eq!(warrens(&mut g), 3, "{n} seats");

        // Reverberate's copy of seat q's Shock isn't cast either.
        let mut g = multi(n);
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        let shock = hand(&mut g, q, "Shock");
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Player(1)));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let copy = hand(&mut g, 0, "Reverberate");
        cast_with(&mut g, copy, pick(vec![at(shock), Target::Player(1)]));
        assert_eq!(g.players[1].life, 36, "the Shock and its copy");
        assert_eq!(warrens(&mut g), 3, "{n} seats: Shock and Reverberate");
    }
}

#[test]
fn storm_counts_the_spells_of_a_player_who_left() {
    for gone in 1..4 {
        let mut g = multi(4);
        shock_from(&mut g, gone, 0);
        shock_from(&mut g, 0, 0);
        g.concede(gone);
        assert!(g.has_left(gone));
        assert_eq!(warrens(&mut g), 3, "seat {gone} cast a spell and left");
    }
}

#[test]
fn storm_counts_only_this_turn() {
    let mut g = multi(4);
    shock_from(&mut g, 2, 1);
    turn_of(&mut g, 7, 0);
    assert_eq!(warrens(&mut g), 1);
}

#[test]
fn storm_from_prismari_counts_every_seat_and_players_who_left() {
    supported("Prismari, the Inspiration");
    for (n, casters, gone) in [
        (2, vec![1], None),
        (4, vec![2, 3], None),
        (4, vec![2, 3], Some(3)),
        (4, vec![2, 3], Some(2)),
    ] {
        let mut g = multi(n);
        put(&mut g, 0, "Prismari, the Inspiration");
        for &q in &casters {
            shock_from(&mut g, q, 0);
        }
        if let Some(q) = gone {
            g.concede(q);
        }
        shock_from(&mut g, 0, 1);
        let shocks = 1 + casters.len() as i32;
        assert_eq!(g.players[1].life, 40 - 2 * shocks, "{n} seats, {gone:?} left");
    }
}

// ---- "for each creature on the battlefield" ----

#[test]
fn blasphemous_act_and_vanquish_the_horde_count_every_seats_creatures() {
    for (name, full) in [("Blasphemous Act", 9), ("Vanquish the Horde", 8)] {
        supported(name);
        for (n, owners, gone) in [
            (2, vec![], None),
            (2, vec![0, 1], None),
            (4, vec![2], None),
            (4, vec![3, 3], None),
            (4, vec![0, 1, 2, 3], None),
            (4, vec![0, 1, 2, 3], Some(3)),
        ] {
            let mut g = multi(n);
            for &q in &owners {
                put(&mut g, q, "Grizzly Bears");
            }
            if let Some(q) = gone {
                g.concede(q);
            }
            let there = owners.iter().filter(|&&q| Some(q) != gone).count();
            let card = hand(&mut g, 0, name);
            act(&mut g, Action::Cast(card));
            assert_eq!(
                tapped_lands(&g, 0),
                full - there,
                "{name}: {n} seats, {owners:?}, {gone:?} left"
            );
        }
    }
}

// ---- "if a player lost 4 or more life this turn" ----

#[test]
fn yshtola_sees_the_life_any_seat_lost() {
    supported("Y'shtola, Night's Blessed");
    for (n, shocks, gone, draws) in [
        (2, vec![1, 1], None, 1),
        (2, vec![0, 1], None, 0),
        (4, vec![2, 2], None, 1),
        (4, vec![3, 3], None, 1),
        (4, vec![2, 3], None, 0), // no one player lost 4
        (4, vec![3, 3], Some(3), 1),
    ] {
        let mut g = multi(n);
        put(&mut g, 0, "Y'shtola, Night's Blessed");
        for &q in &shocks {
            shock_from(&mut g, 0, q);
        }
        if let Some(q) = gone {
            g.concede(q);
        }
        let library = g.players[0].library.len();
        turn_of(&mut g, 4, 1);
        assert_eq!(
            library - g.players[0].library.len(),
            draws,
            "{n} seats, {shocks:?} shocked, {gone:?} left"
        );
    }
}
