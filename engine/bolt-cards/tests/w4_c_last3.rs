//! Push 4 core, lane last3. Scripts in src/scripts/w4_c_last3.rs, engine in
//! bolt-core/src/game/w4c_last3.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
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

/// The activated abilities seat `p` can use on `c`, when `p` has priority.
fn usable(g: &Game, c: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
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

/// Makes the next coin flips come up so (`true`: won): a seed that gives them is searched for.
fn force(g: &mut Game, flips: &[bool]) {
    let seed = (0..100_000u64)
        .find(|&s| {
            let mut r = Rng::new(s);
            flips.iter().all(|&won| (r.below(2) == 0) == won)
        })
        .expect("a seed for these flips");
    g.w3cg_seed(seed);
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

#[test]
fn every_lane_w4_c_last3_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_LAST3_SCRIPTED {
        supported(name);
    }
}

// ----- Glory to the Empire! -----

#[test]
fn glory_to_the_empire_makes_a_klingon_for_each_opponent_and_gives_melee() {
    for n in [2, 4] {
        let mut g = multi(n);
        let elemental = put(&mut g, 0, "Fire Elemental");
        let theirs = put(&mut g, 1, "Fire Elemental");
        let glory = hand(&mut g, 0, "Glory to the Empire!");
        cast_with(&mut g, glory, first);
        let klingons = tokens(&g, 0, "Klingon Warrior");
        assert_eq!(klingons.len(), n - 1, "one for each opponent");
        for &k in &klingons {
            assert_eq!(pt(&g, k), (2, 1));
            assert!(g.keywords(k).has(Keywords::HASTE));
        }
        // They attack at once: with four players, seats 1 and 3.
        attack(&mut g, &[(klingons[0], 1), (elemental, n - 1)]);
        let k = if n == 2 { 1 } else { 2 };
        assert_eq!(pt(&g, klingons[0]), (2 + k, 1 + k), "{n} players");
        assert_eq!(pt(&g, elemental), (5 + k, 4 + k), "{n} players");
        turn_of(&mut g, 4, 1);
        assert_eq!(pt(&g, elemental), (5, 4), "until end of turn");
        attack(&mut g, &[(theirs, 0)]);
        assert_eq!(pt(&g, theirs), (5, 4), "only creatures you control");
    }
}

// ----- Frenetic Sliver -----

#[test]
fn frenetic_sliver_won_flip_exiles_until_the_next_end_step() {
    let mut g = multi(4);
    let frenetic = put(&mut g, 0, "Frenetic Sliver");
    let elemental = put(&mut g, 0, "Fire Elemental");
    assert!(usable(&g, elemental).is_empty(), "Slivers only");
    let l = usable(&g, frenetic);
    assert_eq!(l.len(), 1);
    force(&mut g, &[true]);
    activate(&mut g, frenetic, l[0], first);
    assert_eq!(zone(&g, frenetic), Zone::Exile);
    assert_eq!(g.w3cg.last, vec![1]);
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, frenetic), Zone::Battlefield);
    assert_eq!(g.obj(frenetic).controller, 0);
}

#[test]
fn frenetic_sliver_lost_flip_sacrifices_it() {
    let mut g = multi(4);
    let frenetic = put(&mut g, 0, "Frenetic Sliver");
    let l = usable(&g, frenetic);
    force(&mut g, &[false]);
    activate(&mut g, frenetic, l[0], first);
    assert_eq!(zone(&g, frenetic), Zone::Graveyard);
    assert_eq!(g.w3cg.last, vec![0]);
}

#[test]
fn frenetic_sliver_gives_it_to_everyones_slivers() {
    let mut g = multi(4);
    let frenetic = put(&mut g, 0, "Frenetic Sliver");
    let theirs = put(&mut g, 2, "Galerider Sliver");
    assert!(usable(&g, theirs).is_empty(), "not yours to activate");
    priority_to(&mut g, 2);
    assert!(usable(&g, frenetic).is_empty());
    let l = usable(&g, theirs);
    assert_eq!(l.len(), 1);
    force(&mut g, &[false]);
    activate(&mut g, theirs, l[0], first);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, frenetic), Zone::Battlefield);
}

#[test]
fn a_sliver_you_took_comes_back_to_its_owner() {
    let mut g = multi(4);
    put(&mut g, 0, "Frenetic Sliver");
    let taken = put(&mut g, 2, "Galerider Sliver");
    g.objects[taken.0 as usize].controller = 0;
    let l = usable(&g, taken);
    assert_eq!(l.len(), 1);
    force(&mut g, &[true]);
    activate(&mut g, taken, l[0], first);
    assert_eq!(zone(&g, taken), Zone::Exile);
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, taken), Zone::Battlefield);
    assert_eq!(g.obj(taken).controller, 2, "its owner's");
}

#[test]
fn frenetic_sliver_activated_twice_flips_only_while_it_is_there() {
    for won in [true, false] {
        let mut g = multi(4);
        let frenetic = put(&mut g, 0, "Frenetic Sliver");
        let l = usable(&g, frenetic);
        act(&mut g, Action::Activate(frenetic, l[0]));
        act(&mut g, Action::Activate(frenetic, l[0]));
        assert_eq!(g.items.len(), 2);
        force(&mut g, &[won]);
        settle(&mut g);
        assert_eq!(g.w3cg.last.len(), 1, "gone: the other one flips nothing");
        let gone = if won { Zone::Exile } else { Zone::Graveyard };
        assert_eq!(zone(&g, frenetic), gone);
    }
}

#[test]
fn a_sliver_that_left_and_came_back_is_a_new_object() {
    let mut g = multi(4);
    let frenetic = put(&mut g, 0, "Frenetic Sliver");
    let shift = hand(&mut g, 0, "Cloudshift");
    let l = usable(&g, frenetic);
    act(&mut g, Action::Activate(frenetic, l[0]));
    force(&mut g, &[false]);
    cast_with(&mut g, shift, pick(vec![at(frenetic)]));
    assert_eq!(zone(&g, frenetic), Zone::Battlefield);
    assert!(g.w3cg.last.is_empty(), "no flip");
}

// ----- Level Up -----

#[test]
fn level_up_doubles_counters_and_draws_at_ten_power() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Level Up");
    cast_with(&mut g, aura, pick(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (3, 3), "one counter");
    let cards = g.players[0].hand.len();
    attack(&mut g, &[(bear, 1)]);
    assert_eq!(pt(&g, bear), (4, 4), "two counters");
    assert_eq!(g.players[0].hand.len(), cards, "power 4: no card");
}

#[test]
fn level_up_on_another_players_creature_is_that_players_ability() {
    // Its counters before it attacks, its power then, and the cards drawn.
    for (counters, power, draws) in [(3, 8, 0), (4, 10, 1)] {
        let mut g = multi(4);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let aura = put(&mut g, 0, "Level Up");
        wear(&mut g, aura, bear);
        g.objects[bear.0 as usize].counters = counters;
        turn_of(&mut g, 4, 1);
        let mine = g.players[0].hand.len();
        let theirs = g.players[1].hand.len();
        attack(&mut g, &[(bear, 2)]);
        assert_eq!(g.power(bear), power);
        assert_eq!(g.players[1].hand.len(), theirs + draws, "power {power}");
        assert_eq!(g.players[0].hand.len(), mine);
    }
}

#[test]
fn level_up_uses_the_last_known_power_of_a_creature_that_left() {
    // Its counters when it dies with the trigger on the stack, and the cards drawn.
    for (counters, draws) in [(7, 0), (8, 1)] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let aura = put(&mut g, 0, "Level Up");
        wear(&mut g, aura, bear);
        g.objects[bear.0 as usize].counters = counters;
        declare(&mut g, &[bear], 1);
        assert_eq!(g.items.len(), 1, "the trigger");
        let cards = g.players[0].hand.len();
        murder(&mut g, bear);
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), cards + draws, "power {}", 2 + counters);
    }
}

#[test]
fn level_up_leaves_a_creature_that_came_back_alone() {
    // CR 400.7: the creature that comes back is a new object. Its counters aren't doubled, and the
    // power asked about is the old one's. The old one's counters, the new one's, and the cards drawn.
    for (counters, new, draws) in [(7, 20, 0), (8, 3, 1)] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let aura = put(&mut g, 0, "Level Up");
        wear(&mut g, aura, bear);
        g.objects[bear.0 as usize].counters = counters;
        declare(&mut g, &[bear], 1);
        let before = o(&g, bear).zcc;
        let shift = hand(&mut g, 0, "Cloudshift");
        act(&mut g, Action::Cast(shift));
        act(&mut g, Action::Target(at(bear)));
        while o(&g, bear).zcc == before || zone(&g, bear) != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "the trigger still waits");
        g.objects[bear.0 as usize].counters = new;
        let cards = g.players[0].hand.len();
        settle(&mut g);
        assert_eq!(o(&g, bear).counters, new, "not doubled");
        assert_eq!(g.players[0].hand.len(), cards + draws, "power {}", 2 + counters);
    }
}

// ----- Depthshaker Titan -----

#[test]
fn depthshaker_titan_animates_artifacts_until_the_end_step() {
    let mut g = multi(4);
    let ring = put(&mut g, 0, "Sol Ring");
    let stone = put(&mut g, 0, "Mind Stone");
    let left = put(&mut g, 0, "Mind Stone");
    let elemental = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 1, "Sol Ring");
    let titan = hand(&mut g, 0, "Depthshaker Titan");
    let mut offered = Vec::new();
    let mut choose = only(vec![ring, stone]);
    cast_with(&mut g, titan, |g| {
        if offered.is_empty() {
            offered = object_targets(g);
        }
        choose(g)
    });
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![ring, stone, left], "your noncreature artifacts");
    for x in [ring, stone] {
        assert!(g.types_of(x).creature && g.types_of(x).artifact);
        assert_eq!(pt(&g, x), (3, 3));
    }
    assert!(!g.types_of(left).creature && !g.types_of(theirs).creature);
    for x in [ring, stone, titan] {
        assert!(g.keywords(x).has(Keywords::TRAMPLE) && g.keywords(x).has(Keywords::HASTE));
    }
    assert!(!g.keywords(elemental).has(Keywords::TRAMPLE));
    // Three opponents attacked: +3/+3 for each of them with melee.
    attack(&mut g, &[(ring, 1), (stone, 2), (titan, 3), (elemental, 1)]);
    assert_eq!([ring, stone, titan].map(|x| g.power(x)), [6, 6, 8]);
    assert_eq!(g.power(elemental), 5, "not an artifact");
    to_main2(&mut g);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    turn_of(&mut g, 4, 1);
    assert_eq!([ring, stone].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
    assert_eq!([titan, left, theirs].map(|x| zone(&g, x)), [Zone::Battlefield; 3]);
}

#[test]
fn depthshaker_titan_may_choose_no_artifacts() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let titan = hand(&mut g, 0, "Depthshaker Titan");
    cast_with(&mut g, titan, only(vec![]));
    assert!(!g.types_of(ring).creature);
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(zone(&g, titan), Zone::Battlefield);
}

/// Seat 0's end step of this turn, once its first triggers are on the stack or it has priority.
fn to_end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

#[test]
fn depthshaker_titan_sacrifices_only_what_you_control() {
    let mut g = multi(4);
    let ring = put(&mut g, 0, "Sol Ring");
    let stone = put(&mut g, 0, "Mind Stone");
    let titan = hand(&mut g, 0, "Depthshaker Titan");
    cast_with(&mut g, titan, only(vec![ring, stone]));
    g.objects[ring.0 as usize].controller = 2; // a player can't sacrifice another's (CR 701.21a)
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    // "The next end step" has passed: it stays when you have it back too.
    g.objects[ring.0 as usize].controller = 0;
    turn_of(&mut g, 5, 2);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

#[test]
fn depthshaker_titans_artifacts_are_sacrificed() {
    let mut g = multi(4);
    put(&mut g, 3, "Mayhem Devil"); // "Whenever a player sacrifices a permanent"
    let ring = put(&mut g, 0, "Sol Ring");
    let stone = put(&mut g, 0, "Mind Stone");
    let titan = hand(&mut g, 0, "Depthshaker Titan");
    cast_with(&mut g, titan, only(vec![ring, stone]));
    let before = life(&g);
    to_end_step(&mut g);
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!([ring, stone].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
    assert_eq!(life(&g)[1], before[1] - 2, "one damage for each");
}

#[test]
fn mobilized_warriors_that_cant_be_sacrificed_stay_for_good() {
    // Zurgo: "During your end step, Warrior tokens you control have 'This token can't be
    // sacrificed.'" Mobilize sacrifices only at the next end step, not at a later one.
    let mut g = multi(4);
    let zurgo = put(&mut g, 0, "Zurgo, Thunder's Decree");
    attack(&mut g, &[(zurgo, 1)]);
    assert_eq!(tokens(&g, 0, "Warrior").len(), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Warrior").len(), 2);
    turn_of(&mut g, 5, 2);
    assert_eq!(
        tokens(&g, 0, "Warrior").len(),
        2,
        "seat 1's end step isn't the next one"
    );
}

#[test]
fn a_tokens_own_sacrifice_ability_works_for_whoever_controls_it() {
    // Electroduplicate's token has "At the beginning of the end step, sacrifice this token."
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Electroduplicate");
    cast_with(&mut g, c, pick(vec![at(bear)]));
    let token = named(&g, 0, "Grizzly Bears")
        .into_iter()
        .find(|&x| x != bear)
        .expect("a copy");
    g.objects[token.0 as usize].controller = 2;
    turn_of(&mut g, 4, 1);
    assert_ne!(zone(&g, token), Zone::Battlefield);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}

#[test]
fn cauldron_dance_has_its_creatures_controller_sacrifice_it() {
    // "Its controller sacrifices it", where Sneak Attack has you sacrifice it.
    let mut g = multi(4);
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let ape = hand(&mut g, 0, "Fire Elemental");
    let dance = hand(&mut g, 0, "Cauldron Dance");
    let own = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[own], 1);
    act(&mut g, Action::Cast(dance));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let want = [Action::Target(at(dead)), Action::Pick(ape)];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(zone(&g, ape), Zone::Battlefield);
    g.objects[ape.0 as usize].controller = 2;
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, ape), Zone::Graveyard);
}
