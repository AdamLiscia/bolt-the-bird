//! Push 4 core, lane dblcount: doubling the counters on something is putting that many more on it
//! (CR 701.10e), so what changes how many are put applies, and what sees counters being put sees it.
//! Helpers from handoff/push4/test_helpers.rs.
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

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && o(g, x).tapped)
        .count()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(vec![at(c)]));
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Seat `p` activates ability `n` of `id` (any answers: the first legal one) and it resolves.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

/// Passes to the declare attackers step and attacks seat `q`; the attack triggers wait on the stack.
fn declare(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes to the declare blockers step and blocks `(blocker, attacker)`.
fn block(g: &mut Game, blocks: &[(ObjId, ObjId)]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 100, "nobody blocks: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &(blocker, attacker) in blocks {
        act(g, Action::Block { blocker, attacker });
    }
    act(g, Action::FinishBlocks);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Passes until seat `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Puts a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Picks the first of `want` that's offered, otherwise `No` (or the first legal answer).
fn take(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

/// `e` is attached to `c`.
fn wear(g: &mut Game, e: ObjId, c: ObjId) {
    let zcc = o(g, c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
}

/// Passes to the declare attackers step and attacks as told, `(attacker, seat)`; the triggers resolve.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(x, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    settle(g);
}

/// Targets these if offered, and otherwise stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(at(x)))
            .find(|a| l.contains(a))
            .or_else(|| l.iter().copied().find(|a| !matches!(a, Action::Target(_))))
            .unwrap_or(l[0])
    }
}

/// Seat 0's `name` with `counters` +1/+1 counters.
fn grown(g: &mut Game, name: &str, counters: i32) -> ObjId {
    let id = put(g, 0, name);
    g.objects[id.0 as usize].counters = counters;
    id
}

/// Seat 0 plays a land.
fn landfall(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let land = hand(g, 0, "Forest");
    act(g, Action::PlayLand(land));
    run(g, f);
}

/// The counters on Mossborn Hydra after it doubles three, with these permanents of these seats.
fn three_doubled(n: usize, with: &[(usize, &str)]) -> i32 {
    let mut g = multi(n);
    let hydra = grown(&mut g, "Mossborn Hydra", 3);
    for &(p, name) in with {
        put(&mut g, p, name);
    }
    landfall(&mut g, first);
    g.obj(hydra).counters
}

// ----- The source's own counters (`Effect::DoubleCountersSelf`) -----

#[test]
fn doubling_puts_that_many_more_through_every_replacement() {
    for n in [2, 4] {
        let q = n - 1; // an opponent, the last seat
        assert_eq!(three_doubled(n, &[]), 6, "{n} players: 3 and 3 more");
        assert_eq!(
            three_doubled(n, &[(0, "Doubling Season")]),
            9,
            "{n} players: 6 more"
        );
        assert_eq!(
            three_doubled(n, &[(q, "Doubling Season")]),
            6,
            "{n} players: not a permanent of theirs"
        );
        assert_eq!(three_doubled(n, &[(0, "Hardened Scales")]), 7, "{n} players");
        assert_eq!(three_doubled(n, &[(q, "Hardened Scales")]), 6, "{n} players");
        assert_eq!(three_doubled(n, &[(0, "Branching Evolution")]), 9, "{n} players");
        assert_eq!(
            three_doubled(n, &[(0, "Vorinclex, Monstrous Raider")]),
            9,
            "{n} players"
        );
        assert_eq!(
            three_doubled(n, &[(q, "Vorinclex, Monstrous Raider")]),
            4,
            "{n} players: half of three, rounded down"
        );
        let both = [(0, "Doubling Season"), (0, "Hardened Scales")];
        assert_eq!(three_doubled(n, &both), 11, "{n} players: (3 + 1) x 2 more");
    }
}

#[test]
fn doubling_is_seen_as_putting_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hydra = grown(&mut g, "Mossborn Hydra", 3);
        put(&mut g, 0, "All Will Be One");
        landfall(&mut g, pick(vec![Target::Player(n - 1)]));
        assert_eq!(g.obj(hydra).counters, 6);
        assert_eq!(life(&g)[n - 1], 37, "{n} players: three were put");
    }
}

#[test]
fn doubling_no_counters_puts_none() {
    let mut g = multi(4);
    for name in ["Doubling Season", "Hardened Scales", "All Will Be One"] {
        put(&mut g, 0, name);
    }
    put(&mut g, 0, "Glorious Anthem"); // a 0/0 lives
    let mouser = put(&mut g, 0, "Big Mother Mouser");
    attack(&mut g, &[(mouser, 1)]);
    assert_eq!(g.obj(mouser).counters, 0, "not one more than none");
}

#[test]
fn doubling_plus_counters_leaves_minus_counters() {
    let mut g = multi(4);
    put(&mut g, 0, "Glorious Anthem");
    put(&mut g, 0, "Glorious Anthem");
    let mouser = grown(&mut g, "Big Mother Mouser", -1);
    attack(&mut g, &[(mouser, 1)]);
    assert_eq!(g.obj(mouser).counters, -1, "it has no +1/+1 counters");
    assert_eq!(zone(&g, mouser), Zone::Battlefield);
}

#[test]
fn big_mother_mouser_and_the_upkeep_doublers_with_doubling_season() {
    for n in [2, 4] {
        for (p, want) in [(0, 9), (n - 1, 6)] {
            let mut g = multi(n);
            put(&mut g, p, "Doubling Season");
            let mouser = grown(&mut g, "Big Mother Mouser", 3);
            attack(&mut g, &[(mouser, 1)]);
            assert_eq!(g.obj(mouser).counters, want, "{n} players, seat {p}'s");

            let mut g = multi(n);
            put(&mut g, p, "Doubling Season");
            let hydra = grown(&mut g, "Primordial Hydra", 3);
            let acolyte = grown(&mut g, "Ascendant Acolyte", 3);
            turn_of(&mut g, 3 + n as u32, 0);
            assert_eq!(g.obj(hydra).counters, want, "{n} players, seat {p}'s");
            assert_eq!(g.obj(acolyte).counters, want, "{n} players, seat {p}'s");
        }
    }
}

#[test]
fn sisterhood_of_karn_with_doubling_season() {
    for (p, want) in [(0, 9), (3, 6)] {
        let mut g = multi(4);
        put(&mut g, p, "Doubling Season");
        let sisters = grown(&mut g, "Sisterhood of Karn", 3);
        let looting = graveyard(&mut g, 0, "Faithless Looting");
        act(&mut g, Action::CastFlashback(looting));
        settle(&mut g);
        assert_eq!(g.obj(sisters).counters, want, "seat {p}'s");
    }
}

#[test]
fn voracious_hydra_with_doubling_season() {
    // X = 2. Its own Doubling Season doubles what it enters with, too.
    for (p, want) in [(0, 12), (3, 4)] {
        let mut g = multi(4);
        put(&mut g, p, "Doubling Season");
        let hydra = hand(&mut g, 0, "Voracious Hydra");
        act(&mut g, Action::CastX(hydra, 2));
        resolve_all(&mut g, &[Action::Mode(0)]);
        assert_eq!(g.obj(hydra).counters, want, "seat {p}'s");
    }
}

// ----- A target's +1/+1 counters (`Effect::DoubleCounters`) -----

#[test]
fn doubling_a_targets_plus_counters_leaves_its_stun_counters() {
    for (p, want) in [(0, 9), (3, 4)] {
        let mut g = multi(4);
        put(&mut g, p, "Doubling Season");
        let sazh = put(&mut g, 0, "Sazh Katzroy");
        let bear = grown(&mut g, "Grizzly Bears", 1);
        g.objects[bear.0 as usize].stun = 1;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlayer(sazh, 1));
        act(&mut g, Action::FinishAttacks);
        run(&mut g, pick(vec![at(bear)]));
        // One more, then doubled: 1 + 1 = 2, and 2 more; or 1 + 2 = 3, and 6 more.
        assert_eq!(g.obj(bear).counters, want, "seat {p}'s");
        assert_eq!(g.obj(bear).stun, 1, "only +1/+1 counters");
    }
}

// ----- Each kind of counter (`Effect::DoubleEachCounter`) -----

#[test]
fn zimone_doubles_each_kind_of_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let zimone = put(&mut g, 0, "Zimone, Paradox Sculptor");
        let bear = grown(&mut g, "Grizzly Bears", 2);
        g.objects[bear.0 as usize].stun = 1;
        let stone = put(&mut g, 0, "Mind Stone");
        g.objects[stone.0 as usize].kind_counters = 2;
        activate(&mut g, zimone, 0, only(vec![bear, stone]));
        assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (4, 2), "{n} players");
        assert_eq!(g.obj(stone).kind_counters, 4, "{n} players");
    }
}
