//! Cards push 3, sweep X1: 4-seat tests of the player-dependent cards of desktop lanes D1-D8
//! (scripts in src/scripts/w3_d1.rs to w3_d8.rs). Helpers copied from tests/w3_d8.rs.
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

/// Four seats, each attacker choosing its own defending player.
fn game4() -> Game {
    let mut g = game_n(4);
    g.multi_combat = true;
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

/// The active player attacks with each creature at the seat given; stops once they're declared.
fn declare(g: &mut Game, attackers: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
}

/// No blocks, on to the second main phase, answering every choice with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() || !g.triggered.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

fn attack(g: &mut Game, attackers: &[(ObjId, usize)], f: impl FnMut(&Game) -> Action) {
    declare(g, attackers);
    to_main2(g, f);
}

/// Plays on, turn by turn in seat order, to seat `q`'s next first main phase.
fn play_to(g: &mut Game, q: usize) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn
            && g.active == q
            && g.step == Step::Main1
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Passes until seat `q` has priority.
fn priority(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    let mut l: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect();
    l.sort();
    l
}

/// Yes when it's offered, else the first of `want` offered as a pick or target, else No ("up to"),
/// else the first legal action.
fn choose(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        want.iter()
            .flat_map(|&t| match t {
                Target::Object(x) => vec![Action::Target(t), Action::Pick(x)],
                _ => vec![Action::Target(t)],
            })
            .find(|a| l.contains(a))
            .unwrap_or(if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn seats(f: impl Fn(usize) -> usize) -> [usize; 4] {
    [f(0), f(1), f(2), f(3)]
}

fn hands(g: &Game) -> [usize; 4] {
    seats(|p| g.players[p].hand.len())
}

fn libs(g: &Game) -> [usize; 4] {
    seats(|p| g.players[p].library.len())
}

fn graves(g: &Game) -> [usize; 4] {
    seats(|p| g.players[p].graveyard.len())
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// `name` for each seat, on the battlefield.
fn each(g: &mut Game, name: &str) -> [ObjId; 4] {
    [0, 1, 2, 3].map(|p| put(g, p, name))
}

/// Seat `p`'s hand becomes `n` Plains.
fn set_hand(g: &mut Game, p: usize, n: usize) {
    for c in std::mem::take(&mut g.players[p].hand) {
        g.objects[c.0 as usize].zone = Zone::Exile;
    }
    for _ in 0..n {
        hand(g, p, "Plains");
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn set_counters(g: &mut Game, x: ObjId, n: i32) {
    g.objects[x.0 as usize].counters = n;
}

// ---- D1 ----

#[test]
fn ray_fillet_draws_once_per_countered_creature_at_any_seat() {
    let mut g = game4();
    let ray = put(&mut g, 0, "Ray Fillet, Wave Warrior");
    let marked = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for c in [ray, marked, theirs] {
        set_counters(&mut g, c, 1);
    }
    let h = hands(&g);
    attack(&mut g, &[(ray, 2), (marked, 3), (plain, 1)], first);
    let l = life(&g);
    assert!(l[0] == 40 && l[1] == 38 && l[2] < 40 && l[3] == 37, "{l:?}");
    assert_eq!(
        hands(&g),
        [h[0] + 2, h[1], h[2], h[3]],
        "Ray's and the marked one's"
    );
    // Another player's creature with a counter, at another player: nothing for seat 0.
    play_to(&mut g, 1);
    let h = hands(&g);
    attack(&mut g, &[(theirs, 2)], first);
    assert_eq!(life(&g)[2], l[2] - 3);
    assert_eq!(hands(&g), h);
}

#[test]
fn dragonlord_ojutai_hides_from_every_opponent_and_digs_its_controllers_library() {
    let mut g = game4();
    let o = put(&mut g, 0, "Dragonlord Ojutai");
    let want = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let probe = |g: &mut Game, targetable: bool| {
        for q in 1..4 {
            let bolt = hand(g, q, "Lightning Bolt");
            priority(g, q);
            act(g, Action::Cast(bolt));
            assert_eq!(object_targets(g).contains(&o), targetable, "seat {q}");
            act(g, Action::Target(Target::Player(0)));
            settle(g);
        }
    };
    probe(&mut g, false);
    declare(&mut g, &[(o, 2)]);
    assert!(g.obj(o).tapped);
    probe(&mut g, true);
    let (l, h) = (libs(&g), hands(&g));
    let mut asked = vec![];
    let mut f = choose(vec![obj(want)]);
    to_main2(&mut g, |g| {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
        }
        f(g)
    });
    assert!(!asked.is_empty() && asked.iter().all(|&p| p == 0), "{asked:?}");
    assert_eq!(life(&g), [22, 40, 35, 40]);
    assert_eq!(zone(&g, want), Zone::Hand);
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
    assert_eq!(libs(&g), [l[0] - 1, l[1], l[2], l[3]]);
}

#[test]
fn deepfathom_skulker_draws_for_each_player_hit_by_its_controllers_creatures() {
    let mut g = game4();
    let s = put(&mut g, 0, "Deepfathom Skulker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let h = hands(&g);
    let hit = g.power(s);
    attack(&mut g, &[(s, 2), (bear, 3)], yes_or_first);
    assert_eq!(life(&g), [40, 40, 40 - hit, 38]);
    assert_eq!(hands(&g), [h[0] + 2, h[1], h[2], h[3]]);
    play_to(&mut g, 1);
    let h = hands(&g);
    attack(&mut g, &[(theirs, 2)], yes_or_first);
    assert_eq!(life(&g)[2], 38 - hit);
    assert_eq!(hands(&g), h, "not for another player's creature");
}

#[test]
fn deepfathom_skulker_makes_a_creature_unblockable_only_this_turn() {
    let mut g = game4();
    let s = put(&mut g, 0, "Deepfathom Skulker");
    let bear = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(s).has(Keywords::UNBLOCKABLE));
    play_to(&mut g, 1);
    assert!(!g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn rms_titanic_sinks_into_its_controllers_treasures() {
    let mut g = game4();
    let t = put(&mut g, 0, "RMS Titanic");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(t, 0, angel));
    settle(&mut g);
    let hit = g.power(t);
    attack(&mut g, &[(t, 2)], first);
    assert_eq!(life(&g), [40, 40, 40 - hit, 40]);
    assert_eq!(zone(&g, t), Zone::Graveyard);
    let treasure = seats(|p| tokens(&g, p, "Treasure").len());
    assert_eq!(treasure, [hit as usize, 0, 0, 0]);
}

// ---- D2 ----

/// Without a planar deck neither outcome of the vote does anything.
#[test]
fn path_of_the_ghosthunter_makes_spirits_for_its_caster_only() {
    let mut g = game4();
    let c = hand(&mut g, 0, "Path of the Ghosthunter");
    act(&mut g, Action::CastX(c, 3));
    settle(&mut g);
    assert_eq!(seats(|p| tokens(&g, p, "Spirit").len()), [3, 0, 0, 0]);
    assert_eq!(life(&g), [40; 4]);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn striding_shotcaller_prepares_for_its_controllers_hits_at_any_seat() {
    let mut g = game4();
    let s = put(&mut g, 0, "Striding Shotcaller");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[(a, 2), (b, 3)], first);
    assert_eq!(life(&g), [40, 40, 38, 38]);
    assert!(g.is_prepared(s));
    let h = hands(&g);
    act(&mut g, Action::CastOmen(s));
    let mut left = vec![obj(theirs)];
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Amount(1)) {
            return Action::Amount(1); // X = 1
        }
        match left.pop() {
            Some(t) if l.contains(&Action::Target(t)) => Action::Target(t),
            _ => no_or_first(g),
        }
    });
    assert_eq!((g.power(theirs), g.power(a)), (3, 2));
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
    assert!(!g.is_prepared(s), "prepared once, though two players were hit");
    play_to(&mut g, 1);
    attack(&mut g, &[(theirs, 2)], first);
    assert_eq!(life(&g)[2], 35);
    assert!(!g.is_prepared(s), "not for another player's creature");
}

#[test]
fn numot_destroys_lands_of_any_two_players() {
    let mut g = game4();
    let n = put(&mut g, 0, "Numot, the Devastator");
    let island = [0, 1, 2, 3].map(|p| named(&g, p, "Island")[0]);
    let lands = |g: &Game| seats(|p| g.permanents(p).filter(|&x| g.types_of(x).land).count());
    let before = lands(&g);
    declare(&mut g, &[(n, 2)]);
    let mut f = choose(vec![obj(island[2]), obj(island[3])]);
    let mut offered = vec![];
    to_main2(&mut g, |g| {
        if offered.is_empty() {
            offered = object_targets(g);
        }
        f(g)
    });
    assert!(island.iter().all(|x| offered.contains(x)), "any land");
    assert_eq!(life(&g), [40, 40, 34, 40]);
    assert_eq!(lands(&g), [before[0], before[1], before[2] - 1, before[3] - 1]);
    assert_eq!(
        (zone(&g, island[2]), zone(&g, island[3])),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

// ---- D3 ----

#[test]
fn scuttling_doom_engine_burns_the_opponent_or_planeswalker_chosen() {
    // At an opponent.
    let mut g = game4();
    let e = put(&mut g, 0, "Scuttling Doom Engine");
    let small = put(&mut g, 2, "Grizzly Bears");
    let big = put(&mut g, 2, "Serra Angel");
    declare(&mut g, &[(e, 2)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert_eq!(g.pending, Pending::DeclareBlockers(2));
    assert!(!can(
        &g,
        Action::Block {
            blocker: small,
            attacker: e
        }
    ));
    assert!(can(
        &g,
        Action::Block {
            blocker: big,
            attacker: e
        }
    ));
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 40, 34, 40]);
    let k = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(k));
    act(&mut g, Action::Target(obj(e)));
    let mut offered = vec![];
    run(&mut g, |g| {
        offered.extend(player_targets(g));
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(offered, [1, 2, 3], "opponents only");
    assert_eq!(life(&g), [40, 40, 28, 40]);
    // At a planeswalker of seat 2.
    let mut g = game4();
    let e = put(&mut g, 0, "Scuttling Doom Engine");
    let walkers = each(&mut g, "Vivien Reid");
    for w in walkers {
        g.objects[w.0 as usize].loyalty = 5;
    }
    let k = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(k));
    act(&mut g, Action::Target(obj(e)));
    let mut offered = vec![];
    run(&mut g, |g| {
        if can(g, Action::Mode(1)) {
            return Action::Mode(1);
        }
        offered.extend(object_targets(g));
        pick(vec![obj(walkers[2])])(g)
    });
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, walkers);
    assert_eq!(life(&g), [40; 4]);
    let left = walkers.map(|w| zone(&g, w) == Zone::Battlefield);
    assert_eq!(left, [true, true, false, true]);
}

/// The mode number of five choices (ascending) among the five modes, counted in script order.
fn unite_mode(want: [usize; 5]) -> u8 {
    let mut k = 0;
    for a in 0..5 {
        for b in a..5 {
            for c in b..5 {
                for d in c..5 {
                    for e in d..5 {
                        if [a, b, c, d, e] == want {
                            return k;
                        }
                        k += 1;
                    }
                }
            }
        }
    }
    panic!("{want:?}")
}

#[test]
fn unite_the_coalition_reaches_a_different_player_with_each_mode() {
    let mut g = game4();
    let angels = each(&mut g, "Serra Angel");
    let rocks = each(&mut g, "Manalith");
    let yard = [0, 1, 2, 3].map(|p| graveyard(&mut g, p, "Plains"));
    let u = hand(&mut g, 0, "Unite the Coalition");
    let h = hands(&g);
    act(&mut g, Action::CastModal(u, unite_mode([0, 1, 2, 3, 4])));
    for t in [
        obj(angels[2]),
        Target::Player(3),
        Target::Player(2),
        Target::Player(3),
        obj(rocks[1]),
    ] {
        act(&mut g, Action::Target(t));
    }
    settle(&mut g);
    let out = |g: &Game| [0, 1, 2, 3].map(|p| !g.permanents(p).any(|x| x == angels[p]));
    assert_eq!(out(&g), [false, false, true, false]);
    assert_eq!(hands(&g), [h[0] - 1, h[1], h[2], h[3] + 1]);
    let exiled = yard.map(|c| zone(&g, c) == Zone::Exile);
    assert_eq!(exiled, [false, false, true, false]);
    assert_eq!(life(&g), [40, 40, 40, 38]);
    let broken = rocks.map(|r| zone(&g, r) == Zone::Graveyard);
    assert_eq!(broken, [false, true, false, false]);
    // It phases in at its own controller's untap step, not at the next player's (CR 702.26a).
    play_to(&mut g, 1);
    assert_eq!(out(&g), [false, false, true, false]);
    play_to(&mut g, 2);
    assert_eq!(out(&g), [false; 4]);
}

#[test]
fn unite_the_coalition_phases_your_own_permanent_out_for_a_whole_round() {
    let mut g = game4();
    let angel = put(&mut g, 0, "Serra Angel");
    let u = hand(&mut g, 0, "Unite the Coalition");
    act(&mut g, Action::CastModal(u, unite_mode([0, 3, 3, 3, 3])));
    act(&mut g, Action::Target(obj(angel)));
    for q in [1, 2, 2, 3] {
        act(&mut g, Action::Target(Target::Player(q)));
    }
    settle(&mut g);
    assert_eq!(life(&g), [40, 38, 36, 38]);
    for q in [1, 2, 3, 0] {
        assert!(!g.permanents(0).any(|x| x == angel), "before seat {q}'s turn");
        play_to(&mut g, q);
    }
    assert!(g.permanents(0).any(|x| x == angel));
}

// ---- D4 ----

#[test]
fn merfolk_windrobber_mills_the_player_hit_and_counts_any_opponents_graveyard() {
    let mut g = game4();
    let m = put(&mut g, 0, "Merfolk Windrobber");
    let (l, y) = (libs(&g), graves(&g));
    attack(&mut g, &[(m, 2)], first);
    assert_eq!(life(&g), [40, 40, 39, 40]);
    assert_eq!(libs(&g), [l[0], l[1], l[2] - 1, l[3]]);
    assert_eq!(graves(&g), [y[0], y[1], y[2] + 1, y[3]]);
    // Eight in your own graveyard, or spread over opponents, isn't enough.
    for (p, n) in [(0, 9), (1, 7), (2, 6), (3, 7)] {
        for _ in 0..n {
            graveyard(&mut g, p, "Grizzly Bears");
        }
    }
    assert_eq!(graves(&g), [9, 7, 7, 7]);
    assert!(!can(&g, Action::Activate(m, 0)));
    graveyard(&mut g, 2, "Grizzly Bears");
    assert!(can(&g, Action::Activate(m, 0)), "seat 2 has eight");
    let h = hands(&g);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
    assert_eq!(zone(&g, m), Zone::Graveyard);
}

#[test]
fn tzaangor_shaman_copies_its_controllers_next_spell_only() {
    let mut g = game4();
    let t = put(&mut g, 0, "Tzaangor Shaman");
    let theirs = hand(&mut g, 2, "Shock");
    let mine = hand(&mut g, 0, "Shock");
    let late = hand(&mut g, 0, "Shock");
    attack(&mut g, &[(t, 2)], first);
    assert_eq!(life(&g), [40, 40, 37, 40]);
    // Another player's instant is neither copied nor counted as the next one.
    priority(&mut g, 2);
    cast_with(&mut g, theirs, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), [40, 38, 37, 40]);
    priority(&mut g, 0);
    let mut seats = vec![1, 3]; // the spell at seat 3, the copy at seat 1
    cast_with(&mut g, mine, |g| {
        if can(g, Action::Yes) {
            return Action::Yes;
        }
        let q = seats.pop().expect("two targets");
        assert!(
            can(g, Action::Target(Target::Player(q))),
            "{:?}",
            g.legal_actions()
        );
        Action::Target(Target::Player(q))
    });
    assert_eq!(life(&g), [40, 36, 37, 38]);
    cast_with(&mut g, late, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 36, 37, 36], "only the next one");
}

#[test]
fn tzaangor_shamans_copy_is_lost_when_the_turn_ends() {
    let mut g = game4();
    let t = put(&mut g, 0, "Tzaangor Shaman");
    attack(&mut g, &[(t, 2)], first);
    play_to(&mut g, 1);
    let mine = hand(&mut g, 0, "Shock");
    priority(&mut g, 0);
    cast_with(&mut g, mine, choose(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 40, 37, 38]);
}

#[test]
fn thraximundar_taxes_the_defending_player_and_grows_at_any_sacrifice() {
    let mut g = game4();
    let t = put(&mut g, 0, "Thraximundar");
    let bears = each(&mut g, "Grizzly Bears");
    let second = put(&mut g, 2, "Serra Angel");
    let seer = put(&mut g, 3, "Viscera Seer");
    declare(&mut g, &[(t, 2)]);
    let mut choosers = vec![];
    run(&mut g, |g| {
        if can(g, Action::Yes) {
            return Action::Yes;
        }
        if let Pending::Decide(p) = g.pending {
            choosers.push(p);
        }
        choose(vec![obj(bears[2])])(g)
    });
    assert_eq!(choosers, [2], "the defending player chooses");
    let gone = bears.map(|b| zone(&g, b) == Zone::Graveyard);
    assert_eq!(gone, [false, false, true, false]);
    assert_eq!(
        (zone(&g, second), zone(&g, seer)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(g.power(t), 7);
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 40, 33, 40]);
    // A player who isn't being attacked sacrifices one.
    priority(&mut g, 3);
    act(&mut g, Action::ActivateWith(seer, 0, bears[3]));
    let mut asked = vec![];
    run(&mut g, |g| {
        if can(g, Action::Yes) {
            asked.extend(g.pending.player());
        }
        yes_or_first(g)
    });
    assert!(asked.contains(&0), "{asked:?}");
    assert_eq!(g.power(t), 8);
}

#[test]
fn schema_thief_copies_an_artifact_of_the_player_hit() {
    let mut g = game4();
    let t = put(&mut g, 0, "Schema Thief");
    let rings = each(&mut g, "Sol Ring");
    let mut offered = vec![];
    attack(&mut g, &[(t, 2)], |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert_eq!(offered, [rings[2]]);
    assert_eq!(seats(|p| tokens(&g, p, "Sol Ring").len()), [1, 0, 0, 0]);
    assert!(rings.iter().all(|&r| zone(&g, r) == Zone::Battlefield));
    // That player has no artifact: nobody else's will do.
    let mut g = game4();
    let t = put(&mut g, 0, "Schema Thief");
    for p in [0, 1, 3] {
        put(&mut g, p, "Sol Ring");
    }
    attack(&mut g, &[(t, 2)], |g| panic!("{:?}", g.legal_actions()));
    assert_eq!(life(&g), [40, 40, 37, 40]);
    assert!(tokens(&g, 0, "Sol Ring").is_empty());
}

// ---- D5 ----

#[test]
fn geralfs_mindcrusher_mills_the_player_chosen_each_time() {
    let mut g = game4();
    let m = hand(&mut g, 0, "Geralf's Mindcrusher");
    let l = libs(&g);
    let mut offered = vec![];
    cast_with(&mut g, m, |g| {
        offered.extend(player_targets(g));
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(offered, [0, 1, 2, 3], "any player");
    assert_eq!(libs(&g), [l[0], l[1], l[2] - 5, l[3]]);
    assert_eq!(graves(&g), [0, 0, 5, 0]);
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, pick(vec![obj(m), Target::Player(3)]));
    assert_eq!(
        (zone(&g, m), g.obj(m).counters),
        (Zone::Battlefield, 1),
        "undying"
    );
    assert!(g.permanents(0).any(|x| x == m));
    assert_eq!(graves(&g), [1, 0, 5, 5]);
}

// ---- D6 ----

#[test]
fn starlit_sanctum_drains_the_player_chosen() {
    let mut g = game4();
    let s = put(&mut g, 0, "Starlit Sanctum");
    let cleric = put(&mut g, 0, "Priest of Forgotten Gods");
    set_counters(&mut g, cleric, 2); // 3/4
    act(&mut g, Action::ActivateWith(s, 1, cleric));
    let mut offered = vec![];
    run(&mut g, |g| {
        offered.extend(player_targets(g));
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(offered, [0, 1, 2, 3], "any player");
    assert_eq!(life(&g), [40, 40, 37, 40]);
    let mut g = game4();
    let s = put(&mut g, 0, "Starlit Sanctum");
    let cleric = put(&mut g, 0, "Priest of Forgotten Gods"); // 1/2
    act(&mut g, Action::ActivateWith(s, 0, cleric));
    settle(&mut g);
    assert_eq!(life(&g), [42, 40, 40, 40]);
}

#[test]
fn asylum_visitor_checks_each_players_hand_in_their_own_upkeep() {
    let mut g = game4();
    put(&mut g, 0, "Asylum Visitor");
    let (mut mine, mut lost) = (40, 0);
    // Seat 2 has cards while seats 1 and 3 have none; then a round the other way about.
    for full in [[false, false, true, false], [true, true, false, true]] {
        for q in [1, 2, 3, 0] {
            for (p, &f) in full.iter().enumerate() {
                set_hand(&mut g, p, if f { 3 } else { 0 });
            }
            let turn = g.turn;
            advance(&mut g, |g| g.turn > turn && g.step == Step::Upkeep);
            assert_eq!(g.active, q);
            let h = hands(&g);
            advance(&mut g, |g| g.step != Step::Upkeep);
            if !full[q] {
                mine -= 1;
                lost += 1;
            }
            assert_eq!(life(&g), [mine, 40, 40, 40], "seat {q}'s upkeep");
            // The active player's own draw may be in already.
            let drew = !full[q] as usize;
            assert!(
                hands(&g)[0] - h[0] - drew <= (q == 0) as usize,
                "seat {q}'s upkeep"
            );
            for p in 1..4 {
                assert!(hands(&g)[p] - h[p] <= (p == q) as usize, "only you draw");
            }
        }
    }
    assert_eq!(lost, 4, "seats 1, 3 and 0, then seat 2");
}

#[test]
fn maelstrom_archangel_gives_its_controller_a_free_spell_at_any_target() {
    let mut g = game4();
    let a = put(&mut g, 0, "Maelstrom Archangel");
    let shock = hand(&mut g, 0, "Shock");
    let others = [1, 2, 3].map(|p| hand(&mut g, p, "Shock"));
    let before = untapped_lands(&g, 0);
    declare(&mut g, &[(a, 2)]);
    let mut asked = vec![];
    to_main2(&mut g, |g| {
        asked.extend(g.pending.player());
        assert!(!others
            .iter()
            .any(|&x| can(g, Action::Cast(x)) || can(g, Action::Pick(x))));
        if can(g, Action::Cast(shock)) {
            return Action::Cast(shock);
        }
        choose(vec![obj(shock), Target::Player(3)])(g)
    });
    assert!(!asked.is_empty() && asked.iter().all(|&p| p == 0), "{asked:?}");
    assert_eq!(life(&g), [40, 40, 35, 38]);
    assert_eq!(zone(&g, shock), Zone::Graveyard);
    assert_eq!(untapped_lands(&g, 0), before, "free");
}

// ---- D7 ----

#[test]
fn underworld_coinsmith_drains_every_opponent() {
    let mut g = game4();
    let u = hand(&mut g, 0, "Underworld Coinsmith");
    cast_with(&mut g, u, first);
    assert_eq!(life(&g), [41, 40, 40, 40], "itself");
    act(&mut g, Action::Activate(u, 0));
    settle(&mut g);
    assert_eq!(life(&g), [40, 39, 39, 39]);
    play_to(&mut g, 2);
    let r = hand(&mut g, 2, "Rancor");
    cast_with(&mut g, r, pick(vec![obj(u)]));
    assert_eq!(zone(&g, r), Zone::Battlefield);
    assert_eq!(life(&g), [40, 39, 39, 39], "another player's enchantment");
}

#[test]
fn tri_sentinel_shoots_up_to_one_creature_of_each_opponent() {
    for skip in [false, true] {
        let mut g = game4();
        let bears = each(&mut g, "Grizzly Bears");
        let spare = [1, 2, 3].map(|p| put(&mut g, p, "Grizzly Bears"));
        let t = graveyard(&mut g, 0, "Tri-Sentinel, Act of Vengeance");
        act(&mut g, Action::Activate(t, 0));
        let want = if skip {
            vec![obj(bears[2])]
        } else {
            vec![obj(bears[1]), obj(bears[2]), obj(bears[3])]
        };
        let mut f = choose(want);
        run(&mut g, |g| {
            assert!(!object_targets(g).contains(&bears[0]), "opponents' only");
            f(g)
        });
        assert_eq!(zone(&g, t), Zone::Battlefield);
        let dead = bears.map(|b| zone(&g, b) == Zone::Graveyard);
        assert_eq!(dead, [false, !skip, true, !skip]);
        assert!(
            spare.iter().all(|&b| zone(&g, b) == Zone::Battlefield),
            "one each at most"
        );
        assert_eq!(life(&g), [40; 4]);
        play_to(&mut g, 1);
        assert_eq!(zone(&g, t), Zone::Exile, "unearth: the next end step");
    }
}

#[test]
fn viseling_hurts_each_opponent_by_their_own_hand() {
    let mut g = game4();
    put(&mut g, 0, "Viseling");
    let size = [9, 5, 7, 3];
    let mut want = [40; 4];
    for q in [1, 2, 3, 0] {
        for p in 0..4 {
            set_hand(&mut g, p, size[p]);
        }
        play_to(&mut g, q);
        want[q] -= [0, 1, 3, 0][q];
        assert_eq!(life(&g), want, "seat {q}'s upkeep");
    }
}

#[test]
fn kill_maim_burn_takes_a_different_player_for_each_mode() {
    let mut g = game4();
    let stones = each(&mut g, "Mind Stone");
    let bears = each(&mut g, "Grizzly Bears");
    let c = hand(&mut g, 0, "Kill! Maim! Burn!");
    act(&mut g, Action::CastModal(c, 6)); // all three
    for t in [obj(stones[1]), obj(bears[3]), Target::Player(2)] {
        act(&mut g, Action::Target(t));
    }
    settle(&mut g);
    let gone = |g: &Game, x: [ObjId; 4]| x.map(|c| zone(g, c) == Zone::Graveyard);
    assert_eq!(gone(&g, stones), [false, true, false, false]);
    assert_eq!(gone(&g, bears), [false, false, false, true]);
    assert_eq!(life(&g), [40, 40, 37, 40]);
}

#[test]
fn enigma_thief_prowls_off_any_opponent_and_bounces_up_to_one_from_each() {
    for skip in [false, true] {
        let mut g = game4();
        let rogue = put(&mut g, 0, "Triton Shorestalker");
        let stones = each(&mut g, "Mind Stone");
        let bears = each(&mut g, "Grizzly Bears");
        let t = hand(&mut g, 0, "Enigma Thief");
        assert!(!can(&g, Action::CastAlternative(t)));
        attack(&mut g, &[(rogue, 2)], first);
        act(&mut g, Action::CastAlternative(t));
        let want = if skip {
            vec![obj(stones[2])]
        } else {
            vec![obj(stones[1]), obj(stones[2]), obj(bears[3])]
        };
        let mut f = choose(want);
        run(&mut g, |g| {
            let o = object_targets(g);
            assert!(
                !o.contains(&stones[0]) && !o.contains(&bears[0]),
                "opponents' only"
            );
            f(g)
        });
        let back = |g: &Game, x: [ObjId; 4]| x.map(|c| zone(g, c) == Zone::Hand);
        assert_eq!(back(&g, stones), [false, !skip, true, false]);
        assert_eq!(back(&g, bears), [false, false, false, !skip]);
        assert!(g.players[2].hand.contains(&stones[2]));
    }
}

#[test]
fn nyami_looks_at_its_controllers_library_whoever_is_hit() {
    for (name, to) in [
        ("Grizzly Bears", Zone::Battlefield),
        ("Lightning Bolt", Zone::Hand),
    ] {
        let mut g = game4();
        let v = put(&mut g, 0, "N'Yami-Class Mother Ship");
        let crew = put(&mut g, 0, "Desecration Demon");
        act(&mut g, Action::ActivateWith(v, 0, crew));
        settle(&mut g);
        let c = g.add_card(0, cid(name), Zone::Library);
        let l = libs(&g);
        attack(&mut g, &[(v, 2)], choose(vec![obj(c)]));
        assert_eq!(life(&g), [40, 40, 35, 40]);
        assert_eq!(zone(&g, c), to, "{name}");
        assert_eq!(g.permanents(0).any(|x| x == c), to == Zone::Battlefield);
        assert_eq!(g.players[0].hand.contains(&c), to == Zone::Hand);
        assert_eq!(libs(&g), [l[0] - 1, l[1], l[2], l[3]]);
    }
}

// ---- D8 ----

#[test]
fn hedron_detonator_pings_the_opponent_chosen_and_lends_a_card_for_the_turn() {
    let mut g = game4();
    let h = put(&mut g, 0, "Hedron Detonator");
    let r = hand(&mut g, 0, "Sol Ring");
    let mut offered = vec![];
    cast_with(&mut g, r, |g| {
        offered.extend(player_targets(g));
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(offered, [1, 2, 3], "opponents only");
    assert_eq!(life(&g), [40, 40, 39, 40]);
    put(&mut g, 0, "Manalith");
    let top = g.add_card(0, cid("Shock"), Zone::Library);
    let l = libs(&g);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == h))
        .expect("two artifacts");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, top), Zone::Exile);
    assert_eq!(libs(&g), [l[0] - 1, l[1], l[2], l[3]]);
    assert!(can(&g, Action::Cast(top)));
    play_to(&mut g, 1);
    priority(&mut g, 0);
    assert!(!can(&g, Action::Cast(top)), "that turn only");
    // Another player's artifact doesn't count.
    let r = hand(&mut g, 1, "Sol Ring");
    priority(&mut g, 1);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(1)
    });
    cast_with(&mut g, r, |g| panic!("{:?}", g.legal_actions()));
    assert_eq!(life(&g), [40, 40, 39, 40]);
}

#[test]
fn oonas_grace_draws_for_the_player_chosen_and_again_by_retrace() {
    let mut g = game4();
    let o = hand(&mut g, 0, "Oona's Grace");
    let land = hand(&mut g, 0, "Mountain");
    let h = hands(&g);
    act(&mut g, Action::Cast(o));
    assert_eq!(player_targets(&g), [0, 1, 2, 3], "any player");
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(hands(&g), [h[0] - 1, h[1], h[2] + 1, h[3]]);
    act(&mut g, Action::CastWith(o, land));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(hands(&g), [h[0] - 2, h[1], h[2] + 1, h[3] + 1]);
}

#[test]
fn aberrant_smashes_only_what_the_player_hit_controls() {
    let mut g = game4();
    let a = hand(&mut g, 0, "Aberrant");
    let h = hands(&g);
    act(&mut g, Action::CastX(a, 5));
    settle(&mut g);
    assert_eq!(hands(&g), h, "ravenous: one spent, one drawn");
    g.objects[a.0 as usize].since_turn = 0;
    let rings = each(&mut g, "Sol Ring");
    let mut offered = vec![];
    attack(&mut g, &[(a, 2)], |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert_eq!(offered, [rings[2]]);
    let broken = rings.map(|r| zone(&g, r) == Zone::Graveyard);
    assert_eq!(broken, [false, false, true, false]);
    assert_eq!(life(&g), [40, 40, 35, 40]);
    // Next round seat 2 has nothing left: no target, and nobody else's is hit.
    play_to(&mut g, 0);
    attack(&mut g, &[(a, 2)], |g| panic!("{:?}", g.legal_actions()));
    let broken = rings.map(|r| zone(&g, r) == Zone::Graveyard);
    assert_eq!(broken, [false, false, true, false]);
}

#[test]
fn trenchpost_mills_the_player_chosen_for_your_loci() {
    let mut g = game4();
    let t = put(&mut g, 0, "Trenchpost");
    put(&mut g, 0, "Glimmerpost");
    for p in 1..4 {
        put(&mut g, p, "Glimmerpost");
    }
    let l = libs(&g);
    act(&mut g, Action::Activate(t, 0));
    assert_eq!(player_targets(&g), [0, 1, 2, 3], "any player");
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(libs(&g), [l[0], l[1], l[2] - 2, l[3]]);
    assert_eq!(graves(&g), [0, 0, 2, 0]);
}

// ---- "That player" and "defending player" with several players in the same combat ----

#[test]
fn two_windrobbers_each_mill_the_player_they_hit() {
    let mut g = game4();
    let a = put(&mut g, 0, "Merfolk Windrobber");
    let b = put(&mut g, 0, "Merfolk Windrobber");
    attack(&mut g, &[(a, 2), (b, 3)], first);
    assert_eq!(life(&g), [40, 40, 39, 39]);
    assert_eq!(graves(&g), [0, 0, 1, 1]);
}

#[test]
fn two_schema_thieves_each_copy_from_the_player_they_hit() {
    let mut g = game4();
    let a = put(&mut g, 0, "Schema Thief");
    let b = put(&mut g, 0, "Schema Thief");
    let ring = put(&mut g, 2, "Sol Ring");
    let stone = put(&mut g, 3, "Mind Stone");
    put(&mut g, 1, "Manalith");
    let mut offered = vec![];
    attack(&mut g, &[(a, 2), (b, 3)], |g| {
        let o = object_targets(g);
        if !o.is_empty() {
            offered.push(o);
        }
        first(g)
    });
    offered.sort_by_key(|o| o[0].0);
    assert_eq!(offered, [vec![ring], vec![stone]]);
    let copies = ["Sol Ring", "Mind Stone", "Manalith"].map(|n| tokens(&g, 0, n).len());
    assert_eq!(copies, [1, 1, 0]);
}

#[test]
fn two_aberrants_each_smash_the_player_they_hit() {
    let mut g = game4();
    let pair = [0, 1].map(|_| {
        let a = put(&mut g, 0, "Aberrant");
        set_counters(&mut g, a, 3);
        a
    });
    let rings = each(&mut g, "Sol Ring");
    attack(&mut g, &[(pair[0], 2), (pair[1], 3)], |g| {
        assert_eq!(object_targets(g).len(), 1, "that player's only");
        first(g)
    });
    let broken = rings.map(|r| zone(&g, r) == Zone::Graveyard);
    assert_eq!(broken, [false, false, true, true]);
}

/// Attacking a planeswalker, the defending player is its controller (CR 508.5).
#[test]
fn thraximundar_at_a_planeswalker_taxes_its_controller() {
    let mut g = game4();
    let t = put(&mut g, 0, "Thraximundar");
    let bears = each(&mut g, "Grizzly Bears");
    let walker = put(&mut g, 2, "Vivien Reid");
    g.objects[walker.0 as usize].loyalty = 5;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(t, walker));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, yes_or_first);
    let gone = bears.map(|b| zone(&g, b) == Zone::Graveyard);
    assert_eq!(gone, [false, false, true, false]);
    assert_eq!(g.power(t), 7);
}
