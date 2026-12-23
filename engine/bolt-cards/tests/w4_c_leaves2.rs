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
