//! Cards push 4 core, lane leaves2. Scripts in src/scripts/w4_c_leaves2.rs, engine in
//! bolt-core/src/game/w4c_leaves2.rs (on top of lanes p1 and dietrig).
//! Helpers copied from handoff/push4/test_helpers.rs.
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

// ---- this lane's helpers ----

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// Goes to the declare attackers step and attacks with `who` (seat 1, or the last seat).
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 2)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// Answers `want` in order, one each, and declines (or takes the first legal action) after that.
fn in_order(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match want.next() {
        Some(a) => {
            assert!(g.legal_actions().contains(&a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => no_or_first(g),
    }
}

fn hurt(g: &mut Game, x: ObjId, counters: i32) {
    g.objects[x.0 as usize].counters = counters;
}

/// Passes priority until someone is asked something.
fn until_asked(g: &mut Game) {
    let mut guard = 0;
    while matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 60, "nobody is asked anything");
        act(g, Action::PassPriority);
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    let pick = |a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    };
    g.legal_actions().into_iter().filter_map(pick).collect()
}

// ---- the engine piece ----

/// Two games in lockstep, one with the lane's hooks (and lanes p1's and dietrig's) switched on though no card of
/// theirs is in the game: every hook leaves existing cards exactly as they were.
fn hooks_change_nothing(n: usize, seed: u64) {
    let start = |on: bool| {
        let mut g = game_with(n, 4);
        g.multi_combat = n > 2;
        g.w4p1.on = on;
        g.w4dr.on = on;
        g.w4lv.on = on;
        let there = [
            "Blood Artist",
            "Carrion Feeder",
            "Grizzly Bears",
            "Serra Angel",
            "Viscera Seer",
            "Thrummingbird",
            "Evolving Wilds",
            "Strip Mine",
            "Mind Stone",
        ];
        let held = [
            "Murder",
            "Day of Judgment",
            "Contentious Plan",
            "Contentious Plan",
            "Uro, Titan of Nature's Wrath",
            "Phantasmal Image",
            "Unsummon",
            "Swords to Plowshares",
            "Disenchant",
        ];
        for p in 0..n {
            for c in there {
                put(&mut g, p, c);
            }
            let angel = put(&mut g, p, "Serra Angel");
            hurt(&mut g, angel, 1);
            g.objects[angel.0 as usize].stun = 1;
            put_token(&mut g, p, "Zombie");
            for c in held {
                hand(&mut g, p, c);
            }
        }
        g
    };
    let (mut a, mut b) = (start(false), start(true));
    let mut x = seed;
    let mut died = 0;
    for step in 0..700 {
        assert_eq!(a.pending, b.pending, "step {step}");
        assert_eq!(a.items, b.items, "step {step}");
        assert_eq!(life(&a), life(&b), "step {step}");
        if a.is_over() {
            break;
        }
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "step {step}");
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let pick = l[(x >> 33) as usize % l.len()];
        let before: usize = (0..n).map(|p| grave_len(&a, p)).sum();
        assert_eq!(act(&mut a, pick), act(&mut b, pick), "step {step}: {pick:?}");
        died += usize::from((0..n).map(|p| grave_len(&a, p)).sum::<usize>() > before);
        for (o, q) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (o.zone, o.zcc, o.counters, o.stun, o.tapped, o.controller),
                (q.zone, q.zcc, q.counters, q.stun, q.tapped, q.controller),
                "step {step}"
            );
        }
    }
    assert!(died > 5, "cards went to graveyards in it");
}

#[test]
fn the_hooks_leave_existing_cards_alone_with_two_players() {
    for seed in 21..=26 {
        hooks_change_nothing(2, seed);
    }
}

#[test]
fn the_hooks_leave_existing_cards_alone_with_four_players() {
    for seed in 31..=34 {
        hooks_change_nothing(4, seed);
    }
}

#[test]
fn every_lane_c_leaves2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_LEAVES2_SCRIPTED {
        supported(name);
    }
    // Card: Garruk, Apex Predator [needs:token=beast_3_3_black_deathtouch] the +1's token, on core-w4-tokens
    // Card: Sizzling Soloist [needs:other] "attacks during its controller's next combat phase if able", on
    // core-w4-fight2
}

// ---- the cards, each with two and with four players ----

/// The last seat of an opponent: seat 1 of two, seat 2 of four.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Every die shows `result` first (six sides), through the game's seed.
fn force_d6(g: &mut Game, result: usize) {
    let seed = (0..100_000u64)
        .find(|&s| bolt_core::rng::Rng::new(s).below(6) == result - 1)
        .expect("a seed for this result");
    g.w3cg_seed(seed);
}

#[test]
fn psychomancer_drains_for_your_nontoken_artifacts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let psycho = put(&mut g, 0, "Psychomancer");
        let stone = put(&mut g, 0, "Mind Stone");
        let theirs = put(&mut g, q, "Mind Stone");
        let bounced = put(&mut g, 0, "Ornithopter");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let mut want = vec![40; n];
        cast(&mut g, "Disenchant", vec![aim(stone), seat(q)]);
        (want[0], want[q]) = (41, 39);
        assert_eq!(life(&g), want, "{n} seats");
        cast(&mut g, "Disenchant", vec![aim(theirs), seat(q)]);
        murder(&mut g, bear, vec![seat(q)]);
        assert_eq!(life(&g), want, "an opponent's; no artifact");
        cast(&mut g, "Unsummon", vec![aim(bounced), seat(q)]);
        assert_eq!(life(&g), want, "it went to a hand");
        // Exile counts, and it sees itself go; Swords gives its controller life equal to its power.
        let power = g.power(psycho);
        cast(&mut g, "Swords to Plowshares", vec![aim(psycho), seat(q)]);
        (want[0], want[q]) = (42 + power, 38);
        assert_eq!(life(&g), want);
    }
}

#[test]
fn shard_of_the_void_dragon_makes_each_opponent_sacrifice_and_eats_artifacts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let shard = put(&mut g, 0, "Shard of the Void Dragon");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let bear = put(&mut g, q, "Grizzly Bears");
        let stone = put(&mut g, q, "Mind Stone");
        let only = (n == 4).then(|| put(&mut g, 3, "Mind Stone"));
        let lands = g.permanents(q).filter(|&x| g.types_of(x).land).count();
        let mut asked = Vec::new();
        attack(&mut g, &[shard], |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(stone)) {
                asked.push((g.pending, l));
                return Action::Pick(stone);
            }
            l[0]
        });
        assert_eq!(asked.len(), 1, "seat {q} chooses; seat 3 has one, seat 1 none");
        assert_eq!(asked[0].0, Pending::Decide(q));
        assert_eq!(asked[0].1.len(), 2, "no land, nobody else's: {:?}", asked[0].1);
        assert_eq!(
            (zone(&g, stone), zone(&g, bear)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(zone(&g, mine), Zone::Battlefield);
        assert_eq!(g.permanents(q).filter(|&x| g.types_of(x).land).count(), lands);
        let mut eaten = 1;
        if let Some(c) = only {
            assert_eq!(zone(&g, c), Zone::Graveyard);
            eaten = 2;
        }
        assert_eq!(g.obj(shard).counters, 2 * eaten);
    }
}

/// Seat 0 of four attacks with a Shard of the Void Dragon; each of `who` has a bear and a Mind Stone,
/// and `more` sets up the rest. Stops at the first question. Returns the Shard and those permanents.
fn shard_attacks<const K: usize>(
    who: [usize; K],
    more: impl FnOnce(&mut Game),
) -> (Game, ObjId, [(ObjId, ObjId); K]) {
    let mut g = multi(4);
    let shard = put(&mut g, 0, "Shard of the Void Dragon");
    let theirs = who.map(|p| (put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Mind Stone")));
    more(&mut g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(shard, 2));
    act(&mut g, Action::FinishAttacks);
    until_asked(&mut g);
    (g, shard, theirs)
}

#[test]
fn shard_of_the_void_dragon_takes_all_they_chose_at_once() {
    let (mut g, shard, theirs) = shard_attacks([1, 2, 3], |_| {});
    for (k, &(bear, stone)) in theirs.iter().enumerate() {
        assert_eq!(g.pending, Pending::Decide(k + 1), "in turn order");
        assert_eq!(picks(&g).len(), 2);
        for &(b, s) in &theirs {
            let here = (zone(&g, b), zone(&g, s));
            assert_eq!(
                here,
                (Zone::Battlefield, Zone::Battlefield),
                "nothing goes before all chose"
            );
        }
        assert!(picks(&g).contains(&bear));
        act(&mut g, Action::Pick(stone));
    }
    for (bear, stone) in theirs {
        assert_eq!(
            (zone(&g, bear), zone(&g, stone)),
            (Zone::Battlefield, Zone::Graveyard)
        );
    }
    settle(&mut g);
    assert_eq!(g.obj(shard).counters, 6);
}

// (With two players a concession ends the game, so these have four.)
#[test]
fn shard_of_the_void_dragon_goes_on_when_the_player_asked_concedes() {
    for gone in 1..4 {
        let (mut g, shard, theirs) = shard_attacks([1, 2, 3], |_| {});
        for (k, &(_, stone)) in theirs.iter().enumerate() {
            assert_eq!(g.pending, Pending::Decide(k + 1), "seat {gone} concedes");
            if k + 1 == gone {
                g.concede(gone);
            } else {
                act(&mut g, Action::Pick(stone));
            }
        }
        for (k, (bear, stone)) in theirs.into_iter().enumerate() {
            let want = if k + 1 == gone {
                (Zone::Left, Zone::Left)
            } else {
                (Zone::Battlefield, Zone::Graveyard)
            };
            assert_eq!((zone(&g, bear), zone(&g, stone)), want, "seat {gone} concedes");
        }
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        settle(&mut g);
        assert_eq!(g.obj(shard).counters, 4);
    }
}

#[test]
fn shard_of_the_void_dragon_leaves_what_left_the_game_alone() {
    // Seat 1 has chosen and concedes while seat 2 is asked.
    let (mut g, shard, theirs) = shard_attacks([1, 2, 3], |_| {});
    act(&mut g, Action::Pick(theirs[0].1));
    g.concede(1);
    for &(_, stone) in &theirs[1..] {
        assert_eq!(picks(&g).len(), 2);
        act(&mut g, Action::Pick(stone));
    }
    settle(&mut g);
    assert_eq!((zone(&g, theirs[0].1), grave_len(&g, 1)), (Zone::Left, 0));
    assert_eq!(g.obj(shard).counters, 4);

    // Seat 1 has chosen a Mind Stone of seat 3's, who concedes while seat 2 is asked.
    let mut borrowed = None;
    let (mut g, shard, theirs) = shard_attacks([1, 2], |g| {
        let x = put(g, 3, "Mind Stone");
        g.objects[x.0 as usize].controller = 1;
        borrowed = Some(x);
    });
    let x = borrowed.expect("set up");
    act(&mut g, Action::Pick(x));
    g.concede(3);
    assert_eq!(g.pending, Pending::Decide(2));
    act(&mut g, Action::Pick(theirs[1].1));
    settle(&mut g);
    assert_eq!((zone(&g, x), grave_len(&g, 3)), (Zone::Left, 0));
    assert_eq!(
        zone(&g, theirs[0].1),
        Zone::Battlefield,
        "seat 1 has made their choice"
    );
    assert_eq!(g.obj(shard).counters, 2);
}

#[test]
fn shard_of_the_void_dragon_no_longer_offers_what_left_the_game() {
    // Seat 2 may choose a permanent of seat 3's, who concedes: it isn't offered any more.
    let lend = |g: &mut Game| {
        let x = put(g, 3, "Mind Stone");
        g.objects[x.0 as usize].controller = 2;
    };
    let (mut g, shard, theirs) = shard_attacks([1, 2], lend);
    act(&mut g, Action::Pick(theirs[0].1));
    assert_eq!(picks(&g).len(), 3);
    g.concede(3);
    assert_eq!(g.pending, Pending::Decide(2));
    assert_eq!(picks(&g), [theirs[1].0, theirs[1].1]);
    act(&mut g, Action::Pick(theirs[1].1));
    settle(&mut g);
    assert_eq!(g.obj(shard).counters, 4);

    // Both of seat 2's are: nothing is left to choose, and the game goes on by itself.
    let (mut g, shard, theirs) = shard_attacks([1], |g| {
        lend(g);
        lend(g);
    });
    act(&mut g, Action::Pick(theirs[0].1));
    assert_eq!((g.pending, picks(&g).len()), (Pending::Decide(2), 2));
    g.concede(3);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
    assert_eq!((zone(&g, theirs[0].1), grave_len(&g, 3)), (Zone::Graveyard, 0));
    settle(&mut g);
    assert_eq!(g.obj(shard).counters, 2);
}

#[test]
fn shard_of_the_void_dragon_counts_exiled_artifacts() {
    let mut g = game2();
    let shard = put(&mut g, 0, "Shard of the Void Dragon");
    let theirs = put(&mut g, 1, "Mind Stone");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Merciless Eviction");
    act(&mut g, Action::CastModal(e, 0)); // artifacts
    settle(&mut g);
    assert_eq!(
        (zone(&g, theirs), zone(&g, shard)),
        (Zone::Exile, Zone::Battlefield)
    );
    assert_eq!(g.obj(shard).counters, 2);
    murder(&mut g, bear, vec![]);
    assert_eq!(g.obj(shard).counters, 2, "no artifact");
    let stone = put(&mut g, 1, "Mind Stone");
    cast(&mut g, "Disenchant", vec![aim(stone)]);
    assert_eq!(g.obj(shard).counters, 4);
}

#[test]
fn soulherder_grows_for_each_exiled_creature_and_blinks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let herder = put(&mut g, 0, "Soulherder");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let dies = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, "Swords to Plowshares", vec![aim(theirs)]);
        assert_eq!(g.obj(herder).counters, 1);
        murder(&mut g, dies, vec![]);
        assert_eq!(g.obj(herder).counters, 1);
        let zcc = g.obj(mine).zcc;
        end_step(&mut g);
        run(&mut g, |g| {
            assert!(!g.legal_actions().contains(&aim(herder)), "another creature");
            yes_or_first(g)
        });
        assert_eq!(zone(&g, mine), Zone::Battlefield);
        assert!(g.obj(mine).zcc > zcc, "it left and came back");
        assert_eq!(g.obj(herder).counters, 2);
        // Not at an opponent's end step.
        let zcc = g.obj(mine).zcc;
        advance(&mut g, |g| g.active == 1 && g.step == Step::End);
        settle(&mut g);
        assert_eq!(g.obj(mine).zcc, zcc);
    }
}

#[test]
fn soulherder_may_leave_them_alone() {
    let mut g = game2();
    put(&mut g, 0, "Soulherder");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.obj(mine).zcc;
    end_step(&mut g);
    run(&mut g, no_or_first);
    assert_eq!(g.obj(mine).zcc, zcc);
}

#[test]
fn hero_of_bretagard_counts_what_you_exile() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let hero = put(&mut g, 0, "Hero of Bretagard");
        let theirs = put(&mut g, q, "Grizzly Bears");
        cast(&mut g, "Swords to Plowshares", vec![aim(theirs)]);
        assert_eq!(g.obj(hero).counters, 1);
        // From your hand, as a cost.
        let card = hand(&mut g, 0, "Behold the Multiverse");
        act(&mut g, Action::Activate(card, 0));
        settle(&mut g);
        assert_eq!((zone(&g, card), g.obj(hero).counters), (Zone::Exile, 2));
        // Three artifacts at once, two of them others': one trigger for three.
        let stones = [0, q, q].map(|p| put(&mut g, p, "Mind Stone"));
        let e = hand(&mut g, 0, "Merciless Eviction");
        act(&mut g, Action::CastModal(e, 0));
        let mut most = 0;
        while !g.items.is_empty() || !g.triggered.is_empty() {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
            most = most.max(g.items.iter().filter(|i| i.source == hero).count());
        }
        assert!(stones.iter().all(|&c| zone(&g, c) == Zone::Exile));
        assert_eq!((g.obj(hero).counters, most), (5, 1));
        assert!(g.keywords(hero).has(Keywords::FLYING) && g.has_subtype(hero, "Angel"));
        assert!(!g.keywords(hero).has(Keywords::INDESTRUCTIBLE) && !g.has_subtype(hero, "God"));
    }
}

#[test]
fn hero_of_bretagard_counts_several_cards_from_your_hand_together() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hero = put(&mut g, 0, "Hero of Bretagard");
        let rack = put(&mut g, 0, "Scroll Rack");
        let mut left = vec![hand(&mut g, 0, "Lightning Bolt"), hand(&mut g, 0, "Giant Growth")];
        hand(&mut g, 0, "Murder"); // stays
        act(&mut g, Action::Activate(rack, 0));
        let mut most = 0;
        while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => match left.iter().position(|c| picks(&g).contains(c)) {
                    Some(k) => Action::Pick(left.remove(k)),
                    None => no_or_first(&g),
                },
            };
            act(&mut g, a);
            most = most.max(g.items.iter().filter(|i| i.source == hero).count());
        }
        assert!(left.is_empty());
        assert_eq!((g.obj(hero).counters, most), (2, 1), "one trigger for two cards");
    }
}

/// CR 903.9a: a commander is put into exile, and only then may it go to the command zone.
#[test]
fn hero_of_bretagard_counts_a_commander_exiled_from_your_hand() {
    for (n, ask) in [(2, false), (4, false), (2, true), (4, true)] {
        let mut g = multi(n);
        g.commander_choice = ask; // whether its owner is asked, or it always goes there
        let hero = put(&mut g, 0, "Hero of Bretagard");
        let beacon = put(&mut g, 0, "Command Beacon");
        let commander = g.command.iter().copied().find(|&c| g.obj(c).owner == 0);
        let commander = commander.expect("the commander");
        act(&mut g, Action::Activate(beacon, 0));
        settle(&mut g);
        assert_eq!(zone(&g, commander), Zone::Hand);
        cast(&mut g, "Chrome Mox", vec![Action::Pick(commander), Action::Yes]);
        assert_ne!(zone(&g, commander), Zone::Hand);
        assert_eq!(g.obj(hero).counters, 1, "{n} seats, asked: {ask}");
    }
    // Discarded, it isn't exiled.
    let mut g = game2();
    let hero = put(&mut g, 0, "Hero of Bretagard");
    let beacon = put(&mut g, 0, "Command Beacon");
    let commander = g.command.iter().copied().find(|&c| g.obj(c).owner == 0);
    act(&mut g, Action::Activate(beacon, 0));
    settle(&mut g);
    cast(&mut g, "Windfall", vec![]);
    assert_eq!(zone(&g, commander.expect("the commander")), Zone::Command);
    assert_eq!(g.obj(hero).counters, 0);
}

#[test]
fn hero_of_bretagard_ignores_others_and_counts_every_kind_of_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let hero = put(&mut g, 0, "Hero of Bretagard");
        let mine = put(&mut g, 0, "Grizzly Bears");
        // An opponent's spell exiles yours.
        turn_of(&mut g, if n == 2 { 4 } else { 5 }, q);
        let swords = hand(&mut g, q, "Swords to Plowshares");
        cast_with(&mut g, swords, prefer(vec![aim(mine)]));
        assert_eq!((zone(&g, mine), g.obj(hero).counters), (Zone::Exile, 0));
        // Four +1/+1 counters and a stun counter are five; nine and one are ten.
        hurt(&mut g, hero, 4);
        assert!(!g.has_subtype(hero, "Angel"));
        g.objects[hero.0 as usize].stun = 1;
        assert!(g.keywords(hero).has(Keywords::FLYING) && g.has_subtype(hero, "Angel"));
        assert!(g.has_subtype(hero, "Human"), "in addition to its other types");
        hurt(&mut g, hero, 9);
        assert!(g.keywords(hero).has(Keywords::INDESTRUCTIBLE) && g.has_subtype(hero, "God"));
    }
}

#[test]
fn vanguard_of_the_restless_returns_for_a_spirit_and_counts_commander_casts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let vanguard = graveyard(&mut g, 0, "Vanguard of the Restless");
        let bear = put(&mut g, 0, "Grizzly Bears");
        // Declined; no Spirit; an opponent's Spirit.
        let s = hand(&mut g, 0, "Mausoleum Wanderer");
        cast_with(&mut g, s, no_or_first);
        assert_eq!(zone(&g, vanguard), Zone::Graveyard);
        cast(&mut g, "Llanowar Elves", vec![Action::Yes]);
        assert_eq!(zone(&g, vanguard), Zone::Graveyard);
        // Paid: {2}{W} on top of the spell's {W}{1}.
        let open = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
        let before = open(&g);
        cast(&mut g, "Selfless Spirit", vec![Action::Yes]);
        assert_eq!(zone(&g, vanguard), Zone::Battlefield);
        // Selfless Spirit and Vanguard entered, five lands were tapped.
        assert_eq!(before + 2 - open(&g), 5);
        assert!(!g.obj(vanguard).tapped);
        let (p, t) = (g.power(vanguard), g.toughness(vanguard));
        let c = g.commanders[0].expect("a commander");
        g.objects[c.0 as usize].command_zone_casts = 2;
        assert_eq!(
            (g.power(vanguard), g.toughness(vanguard)),
            (p + 2, t + 2),
            "itself too"
        );
        assert_eq!(g.power(bear), 2);
        let theirs = put(&mut g, q, "Selfless Spirit");
        assert_eq!(g.power(theirs), 2);
    }
}

#[test]
fn vanguard_of_the_restless_ignores_an_opponents_spirit() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let vanguard = graveyard(&mut g, 0, "Vanguard of the Restless");
        turn_of(&mut g, if n == 2 { 4 } else { 5 }, q);
        let s = hand(&mut g, q, "Selfless Spirit");
        cast_with(&mut g, s, yes_or_first);
        assert_eq!(zone(&g, s), Zone::Battlefield);
        assert_eq!(zone(&g, vanguard), Zone::Graveyard);
    }
}

#[test]
fn interceptor_returns_attacking_the_player_you_choose() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hound = graveyard(&mut g, 0, "Interceptor, Shadow's Hound");
        let legend = put(&mut g, 0, "Yargle, Glutton of Urborg");
        let last = n - 1;
        attack(
            &mut g,
            &[legend],
            prefer(vec![Action::Yes, Action::ChoosePlayer(last)]),
        );
        assert_eq!(zone(&g, hound), Zone::Battlefield);
        assert!(g.obj(hound).tapped);
        let cb = g.combat.as_ref().expect("combat");
        assert!(cb.attackers.contains(&hound));
        if n == 4 {
            assert!(cb.attacked.contains(&(hound, 3)), "not the player Yargle attacks");
        }
        let (before, power) = (life(&g)[last], g.power(hound));
        assert!(power > 0);
        advance(&mut g, |g| g.step == Step::Main2);
        assert!(life(&g)[last] <= before - power, "{n} seats");
    }
}

#[test]
fn interceptor_may_attack_a_planeswalker_and_needs_a_legendary_attacker() {
    let mut g = game2();
    let hound = graveyard(&mut g, 0, "Interceptor, Shadow's Hound");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bear], yes_or_first);
    assert_eq!(zone(&g, hound), Zone::Graveyard);

    let mut g = game2();
    let hound = graveyard(&mut g, 0, "Interceptor, Shadow's Hound");
    let legend = put(&mut g, 0, "Yargle, Glutton of Urborg");
    let jace = put(&mut g, 1, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 20;
    attack(&mut g, &[legend], prefer(vec![Action::Yes, Action::Pick(jace)]));
    let power = g.power(hound);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(jace).loyalty, 20 - power);
}

/// Windcrag Siege (Mardu) doubles the triggers of permanents; Interceptor is a card in a graveyard.
#[test]
fn interceptor_triggers_once_under_windcrag_siege() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hound = graveyard(&mut g, 0, "Interceptor, Shadow's Hound");
        let legend = put(&mut g, 0, "Yargle, Glutton of Urborg");
        let beasts = put(&mut g, 0, "Dalkovan Packbeasts"); // mobilize 3
        let siege = put(&mut g, 0, "Windcrag Siege");
        g.objects[siege.0 as usize].chosen_mode = Some(0);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        for c in [legend, beasts] {
            let a = if n > 2 {
                Action::AttackPlayer(c, 2)
            } else {
                Action::Attack(c)
            };
            act(&mut g, a);
        }
        act(&mut g, Action::FinishAttacks);
        let of = |x: ObjId| g.items.iter().filter(|i| i.source == x).count();
        assert_eq!((of(hound), of(beasts)), (1, 2), "{n} seats");
        run(&mut g, yes_or_first);
        assert_eq!(zone(&g, hound), Zone::Battlefield);
    }
}

#[test]
fn interceptor_gives_your_assassins_menace() {
    let mut g = game2();
    let hound = put(&mut g, 0, "Interceptor, Shadow's Hound");
    let mine = put(&mut g, 0, "Royal Assassin");
    let theirs = put(&mut g, 1, "Royal Assassin");
    assert!(g.keywords(mine).has(Keywords::MENACE));
    assert!(!g.keywords(theirs).has(Keywords::MENACE));
    assert!(g.keywords(hound).has(Keywords::MENACE), "its own");
}

#[test]
fn the_lost_and_the_damned_spawn_for_what_isnt_from_your_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, 0, "The Lost and the Damned");
        let forest = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(forest));
        settle(&mut g);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, prefer(vec![seat(q)]));
        assert_eq!(tokens(&g, 0, "Spawn").len(), 0, "land and spell from your hand");
        cast(&mut g, "Rampant Growth", vec![]);
        let made = tokens(&g, 0, "Spawn");
        assert_eq!(made.len(), 1, "a land from your library");
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (3, 3));
        let looting = graveyard(&mut g, 0, "Faithless Looting");
        act(&mut g, Action::CastFlashback(looting));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Spawn").len(), 2, "a spell from your graveyard");
        // An opponent's land and spell are theirs.
        turn_of(&mut g, if n == 2 { 4 } else { 5 }, q);
        let growth = hand(&mut g, q, "Rampant Growth");
        cast_with(&mut g, growth, first);
        assert_eq!(tokens(&g, 0, "Spawn").len(), 2);
    }
}

#[test]
fn chainer_casts_from_the_graveyard_once_and_gives_haste() {
    for n in [2, 4] {
        let mut g = multi(n);
        let chainer = put(&mut g, 0, "Chainer, Nightmare Adept");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let card = hand(&mut g, 0, "Forest");
        let spare = hand(&mut g, 0, "Forest");
        assert!(!g.legal_actions().contains(&Action::Cast(bear)));
        act(&mut g, Action::ActivateWith(chainer, 0, card));
        assert_eq!(zone(&g, card), Zone::Graveyard);
        settle(&mut g);
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(bear)) && l.contains(&Action::Cast(angel)));
        assert!(
            !l.contains(&Action::ActivateWith(chainer, 0, spare)),
            "once each turn"
        );
        act(&mut g, Action::Cast(bear));
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Battlefield);
        assert!(g.keywords(bear).has(Keywords::HASTE));
        assert!(!g.legal_actions().contains(&Action::Cast(angel)), "one spell");
        // From your hand: no haste.
        let other = cast(&mut g, "Grizzly Bears", vec![]);
        assert!(!g.keywords(other).has(Keywords::HASTE));
        // Put onto the battlefield, not cast: haste.
        cast(&mut g, "Reanimate", vec![aim(angel)]);
        assert!(g.keywords(angel).has(Keywords::HASTE));
        // A token: none.
        cast(&mut g, "Dragon Fodder", vec![]);
        assert!(tokens(&g, 0, "Goblin")
            .iter()
            .all(|&x| !g.keywords(x).has(Keywords::HASTE)));
        // Until your next turn, through everyone else's.
        advance(&mut g, |g| g.active == n - 1 && g.step == Step::End);
        assert!(g.keywords(bear).has(Keywords::HASTE));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.keywords(bear).has(Keywords::HASTE));
    }
}

#[test]
fn chainer_gives_himself_haste_if_he_wasnt_cast_from_your_hand() {
    let mut g = game2();
    let chainer = graveyard(&mut g, 0, "Chainer, Nightmare Adept");
    cast(&mut g, "Reanimate", vec![aim(chainer)]);
    assert!(g.keywords(chainer).has(Keywords::HASTE));
    let mut g = game2();
    let chainer = cast(&mut g, "Chainer, Nightmare Adept", vec![]);
    assert_eq!(zone(&g, chainer), Zone::Battlefield);
    assert!(!g.keywords(chainer).has(Keywords::HASTE));
}

#[test]
fn dragon_whelp_is_sacrificed_after_four_breaths() {
    for n in [2, 4] {
        for times in [3, 4, 5] {
            let mut g = multi(n);
            let whelp = put(&mut g, 0, "Dragon Whelp");
            let other = put(&mut g, 0, "Dragon Whelp");
            let base = g.power(whelp);
            for _ in 0..times {
                act(&mut g, Action::Activate(whelp, 0));
                settle(&mut g);
            }
            act(&mut g, Action::Activate(other, 0));
            settle(&mut g);
            assert_eq!(g.power(whelp), base + times);
            assert_eq!(zone(&g, whelp), Zone::Battlefield, "not before the end step");
            end_step(&mut g);
            settle(&mut g);
            let gone = zone(&g, whelp) == Zone::Graveyard;
            assert_eq!(gone, times >= 4, "{times} times, {n} seats");
            assert_eq!(zone(&g, other), Zone::Battlefield, "its own ability, once");
        }
    }
}

#[test]
fn dragon_whelp_counts_each_turn_and_each_object_by_itself() {
    let mut g = game2();
    let whelp = put(&mut g, 0, "Dragon Whelp");
    for turn in [3, 5] {
        turn_of(&mut g, turn, 0);
        for _ in 0..3 {
            act(&mut g, Action::Activate(whelp, 0));
            settle(&mut g);
        }
        end_step(&mut g);
        settle(&mut g);
        assert_eq!(zone(&g, whelp), Zone::Battlefield);
    }
    // Four times, then it's blinked: a new object, which isn't sacrificed.
    turn_of(&mut g, 7, 0);
    for _ in 0..4 {
        act(&mut g, Action::Activate(whelp, 0));
        settle(&mut g);
    }
    cast(&mut g, "Cloudshift", vec![aim(whelp)]);
    end_step(&mut g);
    settle(&mut g);
    assert_eq!(zone(&g, whelp), Zone::Battlefield, "CR 400.7");
}

#[test]
fn rumor_gatherer_draws_the_second_time_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Rumor Gatherer");
        let mut drawn = Vec::new();
        for _ in 0..3 {
            let c = hand(&mut g, 0, "Grizzly Bears");
            let before = hand_len(&g, 0);
            cast_with(&mut g, c, first);
            drawn.push(hand_len(&g, 0) + 1 - before);
        }
        assert_eq!(drawn, [0, 1, 0], "{n} seats");
        turn_of(&mut g, 3 + n as u32, 0);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            let c = hand(&mut g, 0, "Grizzly Bears");
            let before = hand_len(&g, 0);
            cast_with(&mut g, c, first);
            drawn.push(hand_len(&g, 0) + 1 - before);
        }
        assert_eq!(drawn, [0, 1], "counted again on a new turn");
    }
}

#[test]
fn ebony_fly_becomes_what_it_rolled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let fly = cast(&mut g, "Ebony Fly", vec![]);
        assert!(g.obj(fly).tapped, "it enters tapped");
        g.objects[fly.0 as usize].tapped = false;
        g.objects[fly.0 as usize].since_turn = 0;
        // Declined.
        force_d6(&mut g, 5);
        act(&mut g, Action::Activate(fly, 0));
        run(&mut g, no_or_first);
        assert!(!g.types_of(fly).creature);
        force_d6(&mut g, 5);
        act(&mut g, Action::Activate(fly, 0));
        run(&mut g, yes_or_first);
        assert!(g.types_of(fly).creature && g.types_of(fly).artifact && g.has_subtype(fly, "Insect"));
        assert_eq!((g.power(fly), g.toughness(fly)), (5, 5));
        assert!(g.keywords(fly).has(Keywords::FLYING));
        let bear = put(&mut g, 0, "Grizzly Bears");
        let home = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[fly, bear], |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&aim(fly)) && !l.contains(&aim(home)));
            l[0]
        });
        assert!(g.keywords(bear).has(Keywords::FLYING));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.types_of(fly).creature && !g.keywords(bear).has(Keywords::FLYING));
    }
}

#[test]
fn gideon_champion_of_justice_counts_fights_and_exiles() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let gideon = put(&mut g, 0, "Gideon, Champion of Justice");
        g.objects[gideon.0 as usize].loyalty = 4;
        for _ in 0..3 {
            put(&mut g, q, "Grizzly Bears");
        }
        act(&mut g, Action::Loyalty(gideon, 0));
        run(&mut g, prefer(vec![seat(q)]));
        assert_eq!(g.obj(gideon).loyalty, 4 + 1 + 3);
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Loyalty(gideon, 1));
        settle(&mut g);
        let t = g.types_of(gideon);
        assert!(t.creature && t.planeswalker);
        assert!(g.has_subtype(gideon, "Human") && g.has_subtype(gideon, "Soldier"));
        assert!(g.keywords(gideon).has(Keywords::INDESTRUCTIBLE));
        assert_eq!((g.power(gideon), g.toughness(gideon)), (8, 8));
        // All damage to him is prevented; his size was fixed as the ability resolved.
        cast(&mut g, "Lightning Bolt", vec![aim(gideon)]);
        assert_eq!((g.obj(gideon).loyalty, g.obj(gideon).damage), (8, 0));
        g.objects[gideon.0 as usize].loyalty = 6;
        assert_eq!(g.power(gideon), 8);
        // That turn only.
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        assert!(!g.types_of(gideon).creature);
        cast(&mut g, "Lightning Bolt", vec![aim(gideon)]);
        assert_eq!(g.obj(gideon).loyalty, 3);
        g.objects[gideon.0 as usize].loyalty = 20;
        act(&mut g, Action::Loyalty(gideon, 2));
        settle(&mut g);
        assert_eq!(g.obj(gideon).loyalty, 5);
        assert_eq!(g.permanents(0).collect::<Vec<_>>(), vec![gideon]);
        for p in 1..n {
            assert_eq!(g.permanents(p).count(), 0, "seat {p}");
        }
    }
}

// ---- countering abilities ----

/// Everyone passes until seat `p` has priority.
fn pass_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s first turn after this one (seat 0's turn 3), at its main phase.
fn their_turn(g: &mut Game) -> usize {
    let q = far(g);
    turn_of(g, if q == 1 { 4 } else { 5 }, q);
    q
}

#[test]
fn green_slime_counters_an_artifacts_ability_and_destroys_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = their_turn(&mut g);
        let fly = put(&mut g, q, "Ebony Fly");
        let whelp = put(&mut g, q, "Dragon Whelp");
        act(&mut g, Action::Activate(fly, 0));
        act(&mut g, Action::Activate(whelp, 0));
        pass_to(&mut g, 0);
        let base = g.power(whelp);
        let slime = hand(&mut g, 0, "Green Slime");
        act(&mut g, Action::Cast(slime));
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&aim(whelp)), "a creature source");
            prefer(vec![aim(fly)])(g)
        });
        assert_eq!(zone(&g, slime), Zone::Battlefield);
        assert_eq!(zone(&g, fly), Zone::Graveyard);
        assert!(g.w3cg.last.is_empty(), "no die was rolled");
        assert_eq!(g.power(whelp), base + 1, "that one resolved");
    }
}

#[test]
fn green_slime_counters_the_ability_of_an_artifact_that_was_sacrificed() {
    let mut g = game2();
    let q = their_turn(&mut g);
    let stone = put(&mut g, q, "Mind Stone");
    let held = hand_len(&g, q);
    act(&mut g, Action::Activate(stone, 0));
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    pass_to(&mut g, 0);
    let slime = hand(&mut g, 0, "Green Slime");
    act(&mut g, Action::Cast(slime));
    run(&mut g, prefer(vec![aim(stone)]));
    assert_eq!(hand_len(&g, q), held, "nothing drawn");
    assert_eq!(zone(&g, stone), Zone::Graveyard);
}

#[test]
fn nimble_obstructionist_counters_an_opponents_ability_as_its_cycled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = their_turn(&mut g);
        let theirs = put(&mut g, q, "Dragon Whelp");
        let mine = put(&mut g, 0, "Dragon Whelp");
        let (base, held) = (g.power(theirs), hand_len(&g, 0));
        act(&mut g, Action::Activate(theirs, 0));
        pass_to(&mut g, 0);
        act(&mut g, Action::Activate(mine, 0));
        pass_to(&mut g, 0);
        let bird = hand(&mut g, 0, "Nimble Obstructionist");
        act(&mut g, Action::Activate(bird, 0));
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(
                !l.contains(&aim(mine)) && !l.contains(&aim(bird)),
                "you control those"
            );
            prefer(vec![aim(theirs)])(g)
        });
        assert_eq!(zone(&g, bird), Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), held + 1, "and the cycling draws");
        assert_eq!((g.power(theirs), g.power(mine)), (base, base + 1));
        assert_eq!(zone(&g, theirs), Zone::Battlefield);
    }
}

#[test]
fn kadenas_silencer_counters_every_opposing_ability() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let snake = hand(&mut g, 0, "Kadena's Silencer");
        act(&mut g, Action::CastAlternative(snake));
        settle(&mut g);
        assert_eq!((g.power(snake), g.toughness(snake)), (2, 2));
        let mine = put(&mut g, 0, "Dragon Whelp");
        let theirs = put(&mut g, q, "Dragon Whelp");
        let base = g.power(mine);
        act(&mut g, Action::Activate(mine, 0));
        pass_to(&mut g, q);
        act(&mut g, Action::Activate(theirs, 0));
        act(&mut g, Action::Activate(theirs, 0));
        pass_to(&mut g, 0);
        act(&mut g, Action::Activate(snake, 0)); // face up for {1}{U}
        assert_eq!(g.obj(snake).counters, 1, "megamorph, as it's turned");
        assert_eq!((g.power(snake), g.toughness(snake)), (3, 2));
        settle(&mut g);
        assert_eq!((g.power(theirs), g.power(mine)), (base, base + 1));
    }
}

#[test]
fn unsettled_mariner_taxes_what_targets_you_and_yours() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mariner = put(&mut g, 0, "Unsettled Mariner");
        assert!(g.has_subtype(mariner, "Goblin"), "changeling");
        let mine = put(&mut g, 0, "Serra Angel");
        let q = their_turn(&mut g);
        // You, not paid.
        let bolt = hand(&mut g, q, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        let mut asked = 0;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::PayOrCountered { .. })) {
                assert_eq!(g.pending, Pending::Decide(q), "its controller pays");
                asked += 1;
                return Action::No;
            }
            prefer(vec![seat(0)])(g)
        });
        assert_eq!((asked, life(&g)[0], zone(&g, bolt)), (1, 40, Zone::Graveyard));
        // Your permanent, paid.
        let murder = hand(&mut g, q, "Murder");
        cast_with(&mut g, murder, prefer(vec![aim(mine), Action::Yes]));
        assert_eq!(zone(&g, mine), Zone::Graveyard);
        // An ability.
        let fanatic = put(&mut g, q, "Mogg Fanatic");
        act(&mut g, Action::Activate(fanatic, 0));
        run(&mut g, prefer(vec![seat(0), Action::No]));
        assert_eq!((zone(&g, fanatic), life(&g)[0]), (Zone::Graveyard, 40));
        // Theirs, or your own spell: nothing.
        let bolt = hand(&mut g, q, "Lightning Bolt");
        cast_with(&mut g, bolt, |g| {
            assert!(!matches!(g.decision, Some(Decision::PayOrCountered { .. })));
            prefer(vec![seat(q)])(g)
        });
        assert_eq!(life(&g)[q], 37);
        turn_of(&mut g, 3 + n as u32, 0);
        cast(&mut g, "Lightning Bolt", vec![seat(0)]);
        assert_eq!(life(&g)[0], 37);
    }
}

#[test]
fn unsettled_mariner_counters_the_right_one_of_two_abilities_of_one_source() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mariner = put(&mut g, 0, "Unsettled Mariner");
        hurt(&mut g, mariner, 3); // it survives the damage
                                  // On their turn their two triggers go on the stack before the Mariner's.
        let q = their_turn(&mut g);
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Blood Artist");
        let sweep = hand(&mut g, q, "Sweltering Suns");
        act(&mut g, Action::Cast(sweep));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            match g.decision {
                Some(Decision::PayOrCountered { .. }) => asked.push("top"),
                Some(Decision::LpPbAsk { .. }) => asked.push("below"),
                _ => return prefer(vec![seat(0)])(g),
            }
            // The top one is paid for, the one below it isn't.
            if asked.len() == 1 {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(asked, ["top", "below"]);
        assert_eq!((life(&g)[0], life(&g)[q]), (39, 41), "one drain of two");
    }
}

/// The active player concedes while the Mariner asks about an entry above theirs.
#[test]
fn unsettled_mariner_finds_the_ability_after_a_player_left() {
    let mut g = multi(4);
    let mariner = put(&mut g, 0, "Unsettled Mariner");
    hurt(&mut g, mariner, 3); // it survives the damage
    turn_of(&mut g, 5, 2);
    // Two triggers for each Blood Artist: seat 2's at the bottom, then seat 3's, then the Mariner's.
    put(&mut g, 2, "Blood Artist");
    put(&mut g, 3, "Blood Artist");
    let sweep = hand(&mut g, 2, "Sweltering Suns");
    act(&mut g, Action::Cast(sweep));
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(2) => seat(1),
            Pending::ChooseTarget(_) => seat(0),
            _ => yes_or_first(&g), // the topmost one is paid for
        };
        act(&mut g, a);
    }
    assert_eq!((g.pending, g.items.len()), (Pending::Decide(3), 4));
    g.concede(2);
    assert_eq!((g.pending, g.items.len()), (Pending::Decide(3), 2));
    act(&mut g, Action::No);
    assert_eq!(g.items.len(), 1, "one of seat 3's is countered");
    settle(&mut g);
    let l = life(&g);
    assert_eq!((l[0], l[1], l[3]), (39, 40, 41), "and the other one drains");
}

// ---- emblems ----

/// Taps every land of seat `p`.
fn tap_lands(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

/// The way lane E offers to cast `c` from a graveyard.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

#[test]
fn jaya_ballards_mana_is_for_instants_and_sorceries() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let jaya = put(&mut g, 0, "Jaya Ballard");
        g.objects[jaya.0 as usize].loyalty = 5;
        tap_lands(&mut g, 0);
        let bolts = [0; 4].map(|_| hand(&mut g, 0, "Lightning Bolt"));
        let fanatic = hand(&mut g, 0, "Mogg Fanatic");
        assert!(!g.legal_actions().contains(&Action::Cast(bolts[0])));
        act(&mut g, Action::Loyalty(jaya, 0));
        settle(&mut g);
        assert_eq!(g.obj(jaya).loyalty, 6);
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(bolts[0])) && !l.contains(&Action::Cast(fanatic)));
        for &b in &bolts[..3] {
            cast_with(&mut g, b, prefer(vec![seat(q)]));
        }
        assert_eq!(life(&g)[q], 31);
        assert!(!g.legal_actions().contains(&Action::Cast(bolts[3])), "three mana");
        // The other +1.
        turn_of(&mut g, 3 + n as u32, 0);
        let held = hand_len(&g, 0);
        act(&mut g, Action::Loyalty(jaya, 1));
        run(
            &mut g,
            in_order(vec![Action::Discard(bolts[3]), Action::Discard(fanatic)]),
        );
        assert_eq!(hand_len(&g, 0), held, "two discarded, two drawn");
        assert_eq!(
            (zone(&g, bolts[3]), zone(&g, fanatic)),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

#[test]
fn jaya_ballards_emblem_casts_from_the_graveyard_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let jaya = put(&mut g, 0, "Jaya Ballard");
        g.objects[jaya.0 as usize].loyalty = 8;
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        let fanatic = graveyard(&mut g, 0, "Mogg Fanatic");
        let theirs = graveyard(&mut g, q, "Lightning Bolt");
        assert_eq!(way(&g, bolt), None);
        act(&mut g, Action::Loyalty(jaya, 2));
        settle(&mut g);
        assert_eq!(zone(&g, jaya), Zone::Graveyard);
        assert_eq!((way(&g, fanatic), way(&g, theirs)), (None, None));
        let a = way(&g, bolt).expect("the emblem's way");
        act(&mut g, a);
        run(&mut g, prefer(vec![seat(q)]));
        assert_eq!((life(&g)[q], zone(&g, bolt)), (37, Zone::Exile));
        // Cast from hand, it goes to the graveyard, and then again from there.
        let shock = cast(&mut g, "Lightning Bolt", vec![seat(q)]);
        assert_eq!((life(&g)[q], zone(&g, shock)), (34, Zone::Graveyard));
        assert!(way(&g, shock).is_some());
        // Not the opponents.
        their_turn(&mut g);
        assert_eq!(way(&g, theirs), None);
    }
}

#[test]
fn ajani_steadfast_pumps_and_adds_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ajani = put(&mut g, 0, "Ajani Steadfast");
        let jace = put(&mut g, 0, "Jace Beleren");
        g.objects[ajani.0 as usize].loyalty = 4;
        g.objects[jace.0 as usize].loyalty = 3;
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, far(&g), "Grizzly Bears");
        act(&mut g, Action::Loyalty(ajani, 0));
        run(&mut g, prefer(vec![aim(bear)]));
        assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
        let k = g.keywords(bear);
        assert!(k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::VIGILANCE) && k.has(Keywords::LIFELINK));
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(g.power(bear), 2);
        act(&mut g, Action::Loyalty(ajani, 1));
        settle(&mut g);
        assert_eq!(
            (g.obj(ajani).loyalty, g.obj(jace).loyalty),
            (3, 4),
            "each other planeswalker"
        );
        assert_eq!((g.obj(bear).counters, g.obj(theirs).counters), (1, 0));
    }
}

#[test]
fn ajani_steadfasts_emblem_prevents_all_but_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ajani = put(&mut g, 0, "Ajani Steadfast");
        g.objects[ajani.0 as usize].loyalty = 7;
        let jace = put(&mut g, 0, "Jace Beleren");
        g.objects[jace.0 as usize].loyalty = 5;
        let angel = put(&mut g, 0, "Serra Angel");
        act(&mut g, Action::Loyalty(ajani, 2));
        settle(&mut g);
        assert_eq!(zone(&g, ajani), Zone::Graveyard);
        let q = their_turn(&mut g);
        for target in [seat(0), seat(0), aim(jace), aim(angel), seat(q)] {
            let bolt = hand(&mut g, q, "Lightning Bolt");
            cast_with(&mut g, bolt, prefer(vec![target]));
        }
        assert_eq!(life(&g)[0], 38, "one from each");
        assert_eq!(g.obj(jace).loyalty, 4);
        assert_eq!(g.obj(angel).damage, 3, "a creature isn't covered");
        assert_eq!(life(&g)[q], 37, "nor is an opponent");
        // Losing life isn't damage.
        let whisper = hand(&mut g, 0, "Night's Whisper");
        turn_of(&mut g, 3 + n as u32, 0);
        cast_with(&mut g, whisper, first);
        assert_eq!(life(&g)[0], 36);
    }
}

// ---- dice and coins ----

/// The game's next random draws are these (numbers below `.0`), through its seed.
fn force(g: &mut Game, draws: &[(usize, usize)]) {
    let seed = (0..20_000_000u64)
        .find(|&s| {
            let mut r = bolt_core::rng::Rng::new(s);
            draws.iter().all(|&(n, want)| r.below(n) == want)
        })
        .expect("a seed for these draws");
    g.w3cg_seed(seed);
}

const WIN: (usize, usize) = (2, 0);
const LOSE: (usize, usize) = (2, 1);

#[test]
fn mr_house_rolls_a_die_more_for_each_treasure_mana() {
    for n in [2, 4] {
        let mut g = multi(n);
        let house = put(&mut g, 0, "Mr. House, President and CEO");
        let def = g
            .defs
            .iter()
            .position(|d| d.token && d.name == "Treasure")
            .expect("a Treasure");
        let treasures = [0; 2].map(|_| g.add_card(0, def, Zone::Battlefield));
        // Lands only: one die.
        force(&mut g, &[(6, 2)]);
        tap_lands(&mut g, 0);
        for x in g.permanents(0).collect::<Vec<_>>() {
            if g.def_of(x).name == "Swamp" {
                g.objects[x.0 as usize].tapped = false;
            }
        }
        g.manual_mana[0] = true;
        let swamps: Vec<ObjId> = named(&g, 0, "Swamp");
        for &s in &swamps[..4] {
            act(&mut g, Action::TapForMana(s, 2));
        }
        act(&mut g, Action::Activate(house, 0));
        settle(&mut g);
        assert_eq!(g.w3cg.last, [3]);
        assert_eq!(tokens(&g, 0, "Robot").len(), 0);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
        // Two Treasures: three dice, a 4, a 6 and a 1.
        g.objects[house.0 as usize].tapped = false;
        for t in treasures {
            act(&mut g, Action::TapForMana(t, 3));
        }
        for &s in &swamps[4..6] {
            act(&mut g, Action::TapForMana(s, 2));
        }
        force(&mut g, &[(6, 3), (6, 5), (6, 0)]);
        act(&mut g, Action::Activate(house, 0));
        settle(&mut g);
        assert_eq!(g.w3cg.last, [3, 4, 6, 1]);
        let robots = tokens(&g, 0, "Robot");
        assert_eq!(robots.len(), 2, "for the 4 and the 6");
        assert!(robots.iter().all(|&r| g.power(r) == 3 && g.types_of(r).artifact));
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "for the 6");
    }
}

/// What pays for a Signet's own {1} isn't spent on his ability (CR 605.3a).
#[test]
fn mr_house_doesnt_count_a_treasure_that_paid_for_a_signet() {
    // (Treasures, one of them already in the pool, Swamps, Signets, dice)
    let cases = [
        (4, false, 0, 0, 5),
        (0, false, 3, 1, 1),
        (3, false, 0, 1, 3),
        (3, true, 0, 1, 3),
        // The Swamp pays for the Signet.
        (2, false, 1, 1, 3),
        (2, true, 1, 1, 3),
        // One Treasure pays for a Signet, whose mana pays for the other.
        (2, false, 0, 2, 2),
    ];
    for n in [2, 4] {
        for (treasures, float, swamps, signets, dice) in cases {
            let mut g = multi(n);
            let house = put(&mut g, 0, "Mr. House, President and CEO");
            tap_lands(&mut g, 0);
            for s in named(&g, 0, "Swamp").into_iter().take(swamps) {
                g.objects[s.0 as usize].tapped = false;
            }
            for _ in 0..signets {
                put(&mut g, 0, "Dimir Signet");
            }
            let find = |d: &bolt_core::CardDef| d.token && d.name == "Treasure";
            let def = g.defs.iter().position(find).expect("a Treasure");
            let made: Vec<ObjId> = (0..treasures)
                .map(|_| g.add_card(0, def, Zone::Battlefield))
                .collect();
            if float {
                g.manual_mana[0] = true;
                act(&mut g, Action::TapForMana(made[0], 3));
                g.manual_mana[0] = false;
            }
            act(&mut g, Action::Activate(house, 0));
            settle(&mut g);
            let what = (n, treasures, float, swamps, signets);
            assert_eq!(g.w3cg.last.len(), dice, "{what:?}");
        }
    }
}

#[test]
fn mr_house_sees_other_dice_of_yours_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Mr. House, President and CEO");
        let fly = put(&mut g, 0, "Ebony Fly");
        force(&mut g, &[(6, 4)]);
        act(&mut g, Action::Activate(fly, 0));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Robot").len(), 1, "a 5");
        let q = their_turn(&mut g);
        let theirs = put(&mut g, q, "Ebony Fly");
        force(&mut g, &[(6, 5)]);
        act(&mut g, Action::Activate(theirs, 0));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Robot").len(), 1, "an opponent's 6");
    }
}

#[test]
fn ichor_elixir_makes_two_colorless() {
    for n in [2, 4] {
        let mut g = multi(n);
        tap_lands(&mut g, 0);
        let stone = hand(&mut g, 0, "Mind Stone");
        assert!(!g.legal_actions().contains(&Action::Cast(stone)));
        let elixir = put(&mut g, 0, "Ichor Elixir");
        act(&mut g, Action::Cast(stone));
        settle(&mut g);
        assert_eq!(zone(&g, stone), Zone::Battlefield);
        assert!(g.obj(elixir).tapped);
    }
}

/// Seat 0's upkeep of turn `turn`, its cumulative upkeep resolving and asking.
fn upkeep(g: &mut Game, turn: u32) {
    advance(g, |g| {
        (g.turn, g.step) == (turn, Step::Upkeep) && !g.items.is_empty()
    });
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 20);
        act(g, Action::PassPriority);
    }
}

#[test]
fn karplusan_minotaur_flips_for_its_upkeep() {
    for n in [2, 4] {
        let mut g = multi(n);
        let minotaur = put(&mut g, 0, "Karplusan Minotaur");
        let k = n as u32;
        upkeep(&mut g, 3 + k);
        assert_eq!(g.obj(minotaur).kind_counters, 1);
        force(&mut g, &[WIN]);
        act(&mut g, Action::Yes);
        run(&mut g, |g| {
            assert_eq!(g.pending, Pending::ChooseTarget(0), "you choose");
            seat(n - 1)
        });
        let mut want = vec![40; n];
        want[n - 1] = 39;
        assert_eq!(life(&g), want);
        // Two flips, both lost: an opponent chooses, and with more than one you say who.
        upkeep(&mut g, 3 + 2 * k);
        force(&mut g, &[LOSE, LOSE]);
        act(&mut g, Action::Yes);
        assert_eq!(g.w3cg.last, [1, 0, 0], "all flips before any trigger");
        let mut asked = 0;
        run(&mut g, |g| {
            if g.pending == Pending::Decide(0) {
                asked += 1;
                let l = g.legal_actions();
                assert_eq!(l.len(), n - 1);
                return Action::ChoosePlayer(n - 1);
            }
            assert_eq!(g.pending, Pending::ChooseTarget(n - 1), "the opponent chooses");
            seat(0)
        });
        assert_eq!(asked, if n == 2 { 0 } else { 2 });
        want[0] = 38;
        assert_eq!(life(&g), want);
        assert_eq!(zone(&g, minotaur), Zone::Battlefield);
        // Not paid: sacrificed, with no flip.
        upkeep(&mut g, 3 + 3 * k);
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!(zone(&g, minotaur), Zone::Graveyard);
        assert_eq!(g.w3cg.last.len(), 3);
    }
}

/// CR 800.4g: the opponent who was to choose the target left, so you choose another one.
#[test]
fn karplusan_minotaur_asks_another_opponent_when_one_leaves() {
    // Seat 0's Minotaur lost a flip, and seat 3 is to choose the target.
    let asked = |gone_before: Option<usize>| {
        let mut g = multi(4);
        put(&mut g, 0, "Karplusan Minotaur");
        if let Some(q) = gone_before {
            g.concede(q);
        }
        // Your next turn: the 7th, or the 6th without a player.
        upkeep(&mut g, 7 - u32::from(gone_before.is_some()));
        force(&mut g, &[LOSE]);
        act(&mut g, Action::Yes);
        until_asked(&mut g);
        act(&mut g, Action::ChoosePlayer(3));
        assert_eq!(g.pending, Pending::ChooseTarget(3));
        g
    };
    let mut g = asked(None);
    g.concede(3);
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.legal_actions(), [1, 2].map(Action::ChoosePlayer));
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(g.pending, Pending::ChooseTarget(2));
    act(&mut g, seat(0));
    settle(&mut g);
    assert_eq!(life(&g)[..3], [39, 40, 40]);
    // Only one opponent is left: that one chooses.
    let mut g = asked(Some(1));
    g.concede(3);
    assert_eq!(g.pending, Pending::ChooseTarget(2));
    act(&mut g, seat(0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 39);
    // Its controller leaves: the ability is gone (CR 800.4a).
    let mut g = asked(None);
    g.concede(0);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
    settle(&mut g);
    assert_eq!(life(&g)[1..], [40, 40, 40]);
}

#[test]
fn yusri_draws_burns_and_with_five_wins_casts_free() {
    for n in [2, 4] {
        // Three flips: won, lost, lost.
        let mut g = multi(n);
        let yusri = put(&mut g, 0, "Yusri, Fortune's Flame");
        let angel = hand(&mut g, 0, "Serra Angel");
        let held = hand_len(&g, 0);
        force(&mut g, &[WIN, LOSE, LOSE]);
        let mut offered = Vec::new();
        attack(&mut g, &[yusri], |g| {
            offered = g.legal_actions();
            Action::Amount(3)
        });
        assert_eq!(offered, [1, 2, 3, 4, 5].map(Action::Amount));
        assert_eq!((hand_len(&g, 0), life(&g)[0]), (held + 1, 36));
        tap_lands(&mut g, 0);
        advance(&mut g, |g| g.step == Step::Main2);
        assert!(!g.legal_actions().contains(&Action::Cast(angel)));

        // Five, all won.
        let mut g = multi(n);
        let yusri = put(&mut g, 0, "Yusri, Fortune's Flame");
        let angel = hand(&mut g, 0, "Serra Angel");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let held = hand_len(&g, 0);
        force(&mut g, &[WIN; 5]);
        attack(&mut g, &[yusri], |_| Action::Amount(5));
        assert_eq!((hand_len(&g, 0), life(&g)[0]), (held + 5, 40));
        tap_lands(&mut g, 0);
        advance(&mut g, |g| g.step == Step::Main2);
        act(&mut g, Action::Cast(angel));
        settle(&mut g);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        // That turn only.
        advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
        if zone(&g, bolt) == Zone::Hand {
            tap_lands(&mut g, 0);
            assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
        }
    }
}
