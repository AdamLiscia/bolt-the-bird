//! Cards push 4 core, lane dietrig. Scripts in src/scripts/w4_c_dietrig.rs, engine in
//! bolt-core/src/game/w4c_dietrig.rs (on top of lane p1's w4c_p1.rs).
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

#[test]
fn every_lane_c_dietrig_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_DIETRIG_SCRIPTED {
        supported(name);
    }
    // Card: Rampart Architect [needs:token=wall_1_3_white_defender] the token, on core-w4-tokens
    // Card: Prowling Geistcatcher [needs:other] many effects that sacrifice (evoke, decayed, "at the
    // beginning of the end step, sacrifice it", ...) never call `Game::sacrificed`, so she'd miss them
    // Card: Sorin, Lord of Innistrad [needs:token=1/1 black Vampire with lifelink] the +1's token
    // Card: Oni-Cult Anvil [needs:token=1/1 colorless Construct artifact] the trigger's token
}

// ---- the engine piece ----

/// Two games in lockstep, one with the lane's hooks (and lane p1's) switched on though no card of
/// either is in the game: every hook leaves existing cards exactly as they were.
fn hooks_change_nothing(n: usize, seed: u64) {
    let start = |on: bool| {
        let mut g = game_with(n, 4);
        g.multi_combat = n > 2;
        g.w4p1.on = on;
        g.w4dr.on = on;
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
fn named_counters_are_counters_of_their_own_kind() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        g.objects[bear.0 as usize].w4cdr_counters = [1, 2];
        assert!(g.has_counter(bear));
        assert_eq!(g.counter_kinds_on(bear), vec![15, 16]);
        assert_eq!(g.w3ch_counters(bear), vec![(15, 1), (16, 2)]);
        cast(&mut g, "Contentious Plan", vec![Action::Pick(bear)]);
        assert_eq!(g.obj(bear).w4cdr_counters, [2, 3]);
        cast(&mut g, "Unsummon", vec![aim(bear)]);
        assert_eq!(g.obj(bear).w4cdr_counters, [0, 0], "CR 122.2");
    }
}

// ---- the cards ----

#[test]
fn aetherworks_marvel_counts_your_losses_and_casts_a_spell() {
    let mut g = multi(4);
    let marvel = put(&mut g, 0, "Aetherworks Marvel");
    let stone = put(&mut g, 0, "Mind Stone");
    let token = put_token(&mut g, 0, "Zombie");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let bounced = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Disenchant", vec![aim(stone)]);
    assert_eq!(g.players[0].energy, 1);
    murder(&mut g, token, vec![]);
    assert_eq!(g.players[0].energy, 2);
    murder(&mut g, theirs, vec![]);
    cast(&mut g, "Unsummon", vec![aim(bounced)]);
    assert_eq!(g.players[0].energy, 2, "not yours; not to a graveyard");
    g.players[0].energy = 5;
    assert!(!g.legal_actions().contains(&Action::Activate(marvel, 0)));
    g.players[0].energy = 7;
    let deep = library(&mut g, 0, "Serra Angel");
    let names = [
        "Forest",
        "Lightning Bolt",
        "Serra Angel",
        "Forest",
        "Forest",
        "Forest",
    ];
    let six: Vec<ObjId> = names.map(|n| library(&mut g, 0, n)).to_vec();
    act(&mut g, Action::Activate(marvel, 0));
    assert_eq!((g.players[0].energy, g.obj(marvel).tapped), (1, true));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(six[1])) && l.contains(&Action::Cast(six[2])));
    assert!(!l.contains(&Action::Cast(deep)) && !l.contains(&Action::Cast(six[0])));
    let open = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let before = open(&g);
    act(&mut g, Action::Cast(six[1]));
    run(&mut g, prefer(vec![seat(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(open(&g), before, "without paying");
    assert_eq!(g.players[0].library.last(), Some(&deep));
    let bottom = &g.players[0].library[..5];
    assert!(six.iter().all(|c| *c == six[1] || bottom.contains(c)));
}

#[test]
fn resourceful_defense_hands_the_counters_on() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Resourceful Defense");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let plain = put(&mut g, 0, "Grizzly Bears");
        hurt(&mut g, bear, 2);
        g.objects[bear.0 as usize].stun = 1;
        g.objects[bear.0 as usize].w4cdr_counters = [1, 0];
        hurt(&mut g, theirs, 3);
        murder(&mut g, theirs, vec![aim(angel)]);
        murder(&mut g, plain, vec![aim(angel)]);
        assert_eq!(g.obj(angel).counters, 0, "not yours; no counters");
        cast(&mut g, "Unsummon", vec![aim(bear), aim(angel)]);
        let o = g.obj(angel);
        assert_eq!((o.counters, o.stun, o.w4cdr_counters), (2, 1, [1, 0]));
    }
}

#[test]
fn resourceful_defense_moves_any_number_of_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let defense = put(&mut g, 0, "Resourceful Defense");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        hurt(&mut g, bear, 3);
        g.objects[bear.0 as usize].stun = 2;
        act(&mut g, Action::Activate(defense, 0));
        act(&mut g, aim(bear));
        assert!(!object_targets(&g).contains(&bear), "a second target");
        let moves = [Action::Mode(0), Action::Mode(2), Action::Mode(0), Action::No];
        let mut f = in_order(moves.to_vec());
        act(&mut g, aim(angel));
        run(&mut g, &mut f);
        assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (1, 1));
        assert_eq!((g.obj(angel).counters, g.obj(angel).stun), (2, 1));
    }
}

#[test]
fn the_reaper_takes_one_a_turn() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Serra Angel");
    let clean = put(&mut g, 3, "Grizzly Bears");
    cast(&mut g, "The Reaper, King No More", vec![aim(angel), aim(bear)]);
    assert_eq!((g.obj(angel).counters, g.obj(bear).counters), (-1, -1));
    hurt(&mut g, mine, -1);
    murder(&mut g, mine, vec![Action::Yes]);
    murder(&mut g, clean, vec![Action::Yes]);
    assert_eq!(
        (zone(&g, mine), zone(&g, clean)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    murder(&mut g, angel, vec![Action::Yes]);
    let o = g.obj(angel);
    assert_eq!((o.zone, o.controller, o.counters), (Zone::Battlefield, 0, 0));
    murder(&mut g, bear, vec![Action::Yes]);
    assert_eq!(zone(&g, bear), Zone::Graveyard, "only once each turn");
}

#[test]
fn declining_the_reaper_doesnt_use_it_up() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "The Reaper, King No More");
        let (a, b) = (
            put(&mut g, n - 1, "Serra Angel"),
            put(&mut g, n - 1, "Serra Angel"),
        );
        hurt(&mut g, a, -1);
        hurt(&mut g, b, -1);
        murder(&mut g, a, vec![Action::No]);
        assert_eq!(zone(&g, a), Zone::Graveyard);
        murder(&mut g, b, vec![Action::Yes]);
        assert_eq!((zone(&g, b), g.obj(b).controller), (Zone::Battlefield, 0));
    }
}

#[test]
fn athreos_brings_back_the_marked_from_the_graveyard_and_exile() {
    let mut g = multi(4);
    let athreos = put(&mut g, 0, "Athreos, Shroud-Veiled");
    assert!(!g.types_of(athreos).creature);
    let angel = put(&mut g, 2, "Serra Angel");
    let exiled = put(&mut g, 3, "Grizzly Bears");
    let bounced = put(&mut g, 2, "Grizzly Bears");
    let plain = put(&mut g, 2, "Grizzly Bears");
    let token = put_token(&mut g, 2, "Zombie");
    end_step(&mut g);
    run(&mut g, prefer(vec![aim(angel)]));
    assert_eq!(g.obj(angel).w4cdr_counters, [1, 0]);
    for x in [exiled, bounced, token] {
        g.objects[x.0 as usize].w4cdr_counters = [1, 0];
    }
    murder(&mut g, angel, vec![]);
    let o = g.obj(angel);
    assert_eq!(
        (o.zone, o.controller, o.w4cdr_counters),
        (Zone::Battlefield, 0, [0, 0])
    );
    cast(&mut g, "Swords to Plowshares", vec![aim(exiled)]);
    assert_eq!(
        (zone(&g, exiled), g.obj(exiled).controller),
        (Zone::Battlefield, 0)
    );
    cast(&mut g, "Unsummon", vec![aim(bounced)]);
    assert_eq!(zone(&g, bounced), Zone::Hand);
    murder(&mut g, plain, vec![]);
    assert_eq!(zone(&g, plain), Zone::Graveyard);
    murder(&mut g, token, vec![]);
    assert!(tokens(&g, 0, "Zombie").is_empty() && tokens(&g, 2, "Zombie").is_empty());
}

#[test]
fn bounty_board_pays_the_opponents_of_the_deads_controller() {
    let mut g = multi(4);
    let board = put(&mut g, 0, "Bounty Board");
    let angel = put(&mut g, 2, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(board, 0));
    run(&mut g, prefer(vec![aim(angel)]));
    assert_eq!(g.obj(angel).w4cdr_counters, [0, 1]);
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    murder(&mut g, angel, vec![]);
    assert_eq!(life(&g), vec![42, 42, 40, 42]);
    let drew: Vec<usize> = (0..4).map(|p| hand_len(&g, p) - hands[p]).collect();
    assert_eq!(drew, vec![1, 1, 0, 1]);
    g.objects[mine.0 as usize].w4cdr_counters = [0, 1];
    murder(&mut g, mine, vec![]);
    assert_eq!(life(&g), vec![42, 44, 42, 44]);
}

#[test]
fn grismold_plants_for_everyone_and_grows_on_dead_tokens() {
    let mut g = multi(4);
    let grismold = put(&mut g, 0, "Grismold, the Dreadsower");
    let token = put_token(&mut g, 2, "Zombie");
    let bear = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, bear, vec![]);
    assert_eq!(g.obj(grismold).counters, 0);
    murder(&mut g, token, vec![]);
    assert_eq!(g.obj(grismold).counters, 1);
    end_step(&mut g);
    settle(&mut g);
    for p in 0..4 {
        let plants = tokens(&g, p, "Plant");
        assert_eq!(plants.len(), 1, "seat {p}");
        assert_eq!((g.power(plants[0]), g.toughness(plants[0])), (1, 1));
        assert_eq!(g.colors_of(plants[0]), [false, false, false, false, true]);
    }
}

#[test]
fn flesh_carver_leaves_a_horror_of_its_power() {
    for n in [2, 4] {
        let mut g = multi(n);
        let carver = put(&mut g, 0, "Flesh Carver");
        assert!(g.keywords(carver).has(Keywords::INTIMIDATE));
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert!(!g
            .legal_actions()
            .contains(&Action::ActivateWith(carver, 0, carver)));
        act(&mut g, Action::ActivateWith(carver, 0, bear));
        settle(&mut g);
        assert_eq!((zone(&g, bear), g.obj(carver).counters), (Zone::Graveyard, 2));
        murder(&mut g, carver, vec![]);
        let horror = tokens(&g, 0, "Horror");
        assert_eq!(horror.len(), 1);
        assert_eq!((g.power(horror[0]), g.toughness(horror[0])), (4, 4));
        assert_eq!(g.colors_of(horror[0]), [false, false, true, false, false]);
    }
}

#[test]
fn felisa_counts_every_counter_of_the_dead() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Felisa, Fang of Silverquill");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let plain = put(&mut g, 0, "Grizzly Bears");
        let token = put_token(&mut g, 0, "Zombie");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        for x in [bear, token, theirs] {
            hurt(&mut g, x, 2);
        }
        g.objects[bear.0 as usize].stun = 1;
        for x in [plain, token, theirs] {
            murder(&mut g, x, vec![]);
        }
        assert!(tokens(&g, 0, "Inkling").is_empty());
        murder(&mut g, bear, vec![]);
        let inklings = tokens(&g, 0, "Inkling");
        assert_eq!(inklings.len(), 3);
        for x in inklings {
            assert!(g.obj(x).tapped && g.keywords(x).has(Keywords::FLYING));
            assert_eq!((g.power(x), g.toughness(x)), (2, 1));
            assert_eq!(g.colors_of(x), [true, false, true, false, false]);
        }
    }
}

#[test]
fn felisa_mentors_a_smaller_attacker() {
    for n in [2, 4] {
        let mut g = multi(n);
        let felisa = put(&mut g, 0, "Felisa, Fang of Silverquill");
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[felisa, bear], prefer(vec![aim(bear)]));
        assert_eq!(g.obj(bear).counters, 1);
    }
}

#[test]
fn one_with_the_kami_counts_the_enchanted_and_the_modified() {
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = put(&mut g, 0, "Serra Angel");
        let (geared, marked) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 0, "Grizzly Bears"));
        let plain = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let sword = put(&mut g, 0, "Bonesplitter");
        attach(&mut g, sword, geared);
        g.objects[marked.0 as usize].quest = 1;
        hurt(&mut g, theirs, 1);
        let kami = cast(&mut g, "One with the Kami", vec![aim(angel)]);
        assert!(g.obj(kami).attached_to.is_some_and(|a| a.0 == angel));
        let spirits = |g: &Game| tokens(g, 0, "Spirit").len();
        murder(&mut g, plain, vec![]);
        murder(&mut g, theirs, vec![]);
        assert_eq!(spirits(&g), 0, "not modified; not yours");
        murder(&mut g, geared, vec![]);
        assert_eq!(spirits(&g), 6, "4 and Bonesplitter's 2");
        murder(&mut g, marked, vec![]);
        assert_eq!(spirits(&g), 8);
        murder(&mut g, angel, vec![]);
        assert_eq!(spirits(&g), 12, "enchanted, and modified by it: once");
        assert_eq!(zone(&g, kami), Zone::Graveyard);
        let one = tokens(&g, 0, "Spirit")[0];
        assert_eq!((g.power(one), g.colors_of(one)), (1, [false; 5]));
    }
}

#[test]
fn curse_of_clinging_webs_wraps_the_enchanted_players_dead() {
    let mut g = multi(4);
    cast(&mut g, "Curse of Clinging Webs", vec![seat(2)]);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let (other, mine) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let token = put_token(&mut g, 2, "Zombie");
    for x in [other, mine, token] {
        murder(&mut g, x, vec![]);
    }
    assert_eq!(
        (zone(&g, other), zone(&g, mine)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert!(tokens(&g, 0, "Spider").is_empty());
    murder(&mut g, bear, vec![]);
    assert_eq!(zone(&g, bear), Zone::Exile);
    let spiders = tokens(&g, 0, "Spider");
    assert_eq!(spiders.len(), 1);
    assert!(g.keywords(spiders[0]).has(Keywords::REACH));
    assert_eq!((g.power(spiders[0]), g.toughness(spiders[0])), (1, 2));
}

#[test]
fn extractor_demon_mills_for_every_other_creature_that_leaves() {
    let mut g = multi(4);
    let demon = put(&mut g, 0, "Extractor Demon");
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 3, "Grizzly Bears"));
    let stone = put(&mut g, 0, "Mind Stone");
    let mill = vec![seat(2), Action::Yes];
    cast(&mut g, "Disenchant", [vec![aim(stone)], mill.clone()].concat());
    assert_eq!(grave_len(&g, 2), 0);
    cast(&mut g, "Unsummon", vec![aim(a), seat(2), Action::No]);
    assert_eq!(grave_len(&g, 2), 0, "you may");
    cast(&mut g, "Unsummon", [vec![aim(b)], mill.clone()].concat());
    assert_eq!(grave_len(&g, 2), 2);
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    wrath(&mut g, mill);
    assert_eq!(grave_len(&g, 2), 6, "two others left together with it");
    act(&mut g, Action::Activate(demon, 0));
    settle(&mut g);
    assert_eq!(zone(&g, demon), Zone::Battlefield);
    assert!(g.keywords(demon).has(Keywords::HASTE));
}

#[test]
fn nikara_draws_for_the_marked_that_leave_even_with_her() {
    for n in [2, 4] {
        let mut g = multi(n);
        let nikara = put(&mut g, 0, "Nikara, Lair Scavenger");
        assert!(g.keywords(nikara).has(Keywords::MENACE));
        let bounced = put(&mut g, 0, "Grizzly Bears");
        let marked = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears");
        for x in [nikara, bounced, marked, theirs] {
            hurt(&mut g, x, 1);
        }
        let h = hand_len(&g, 0);
        cast(&mut g, "Unsummon", vec![aim(bounced)]);
        assert_eq!(
            (hand_len(&g, 0), life(&g)[0]),
            (h + 2, 39),
            "the Bears and a card"
        );
        wrath(&mut g, vec![]);
        assert_eq!((hand_len(&g, 0), life(&g)[0]), (h + 3, 38), "only the marked one");
    }
}

#[test]
fn nikara_lets_target_player_find_yannik() {
    let mut g = multi(4);
    let yannik = library(&mut g, 2, "Yannik, Scavenging Sentinel");
    let nikara = hand(&mut g, 0, "Nikara, Lair Scavenger");
    cast_with(&mut g, nikara, |g| {
        let l = g.legal_actions();
        let find = [seat(2), Action::Pick(yannik), Action::Yes];
        find.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(zone(&g, yannik), Zone::Hand);
    assert!(g.players[2].hand.contains(&yannik));
}

#[test]
fn requiem_angel_mourns_your_other_non_spirits() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Requiem Angel");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        murder(&mut g, theirs, vec![]);
        assert!(tokens(&g, 0, "Spirit").is_empty());
        murder(&mut g, bear, vec![]);
        let spirit = tokens(&g, 0, "Spirit");
        assert_eq!(spirit.len(), 1);
        assert!(g.keywords(spirit[0]).has(Keywords::FLYING));
        assert_eq!(g.colors_of(spirit[0]), [true, false, false, false, false]);
        murder(&mut g, spirit[0], vec![]);
        assert!(tokens(&g, 0, "Spirit").is_empty(), "a Spirit");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears");
        wrath(&mut g, vec![]);
        assert_eq!(tokens(&g, 0, "Spirit").len(), 2, "with the Angel, not for her");
    }
}

#[test]
fn skola_grovedancer_gains_for_each_land_card() {
    for n in [2, 4] {
        let mut g = game_with(n, 5);
        let skola = put(&mut g, 0, "Skola Grovedancer");
        act(&mut g, Action::Activate(skola, 0));
        settle(&mut g);
        assert_eq!((grave_len(&g, 0), life(&g)[0]), (1, 41), "the milled Plains");
        let bolt = library(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Activate(skola, 0));
        settle(&mut g);
        assert_eq!((zone(&g, bolt), life(&g)[0]), (Zone::Graveyard, 41));
        let lands = g.permanents(0).filter(|&x| g.def_of(x).types.land).count() as i32;
        assert_eq!(lands, 25);
        cast(&mut g, "Armageddon", vec![]);
        let mut want = vec![40; n];
        want[0] = 41 + lands;
        assert_eq!(life(&g), want, "each of yours, none of theirs");
    }
}

#[test]
fn skola_grovedancer_doesnt_look_back() {
    // CR 603.10a: not a leaves-the-battlefield trigger, so it must still be there afterwards.
    for n in [2, 4] {
        let mut g = multi(n);
        let (skola, arbor) = (put(&mut g, 0, "Skola Grovedancer"), put(&mut g, 0, "Dryad Arbor"));
        wrath(&mut g, vec![]);
        assert_eq!(
            (zone(&g, skola), zone(&g, arbor)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(life(&g)[0], 40);
        put(&mut g, 0, "Skola Grovedancer");
        let arbor = put(&mut g, 0, "Dryad Arbor");
        murder(&mut g, arbor, vec![]);
        assert_eq!(life(&g)[0], 41);
    }
}

#[test]
fn skola_grovedancer_counts_no_land_milled_before_it_entered() {
    // CR 603.6c: "from anywhere" isn't a leaves-the-battlefield ability, and Skola has to be there as
    // the land is put into the graveyard. One effect mills and then puts a card onto the battlefield.
    for n in [2, 4] {
        let mut g = multi(n);
        let skola = library(&mut g, 0, "Skola Grovedancer");
        let quest = hand(&mut g, 0, "Bramble Familiar // Fetch Quest");
        act(&mut g, Action::CastOmen(quest));
        run(&mut g, prefer(vec![Action::Pick(skola)]));
        assert_eq!((zone(&g, skola), grave_len(&g, 0)), (Zone::Battlefield, 6));
        assert_eq!(life(&g)[0], 40, "milled together with it");
        let quest = hand(&mut g, 0, "Bramble Familiar // Fetch Quest");
        act(&mut g, Action::CastOmen(quest));
        settle(&mut g);
        assert_eq!(grave_len(&g, 0), 12, "seven milled, one put onto the battlefield");
        assert_eq!(life(&g)[0], 47, "it was there for these");

        let mut g = multi(n);
        while let Some(c) = g.players[0].library.pop() {
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
        let skola = library(&mut g, 0, "Skola Grovedancer");
        for _ in 0..3 {
            library(&mut g, 0, "Forest");
        }
        cast(&mut g, "Random Encounter", vec![]);
        assert_eq!(zone(&g, skola), Zone::Battlefield);
        assert_eq!(
            (grave_len(&g, 0), life(&g)[0]),
            (4, 40),
            "three Forests and the spell"
        );
    }
}

#[test]
fn coin_and_bounty_counters_count_wherever_every_kind_does() {
    for n in [2, 4] {
        // Vampire Hexmage: "Remove all counters from target permanent."
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let hexmage = put(&mut g, 0, "Vampire Hexmage");
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        g.objects[bear.0 as usize].w4cdr_counters = [1, 2];
        act(&mut g, Action::Activate(hexmage, 0));
        run(&mut g, prefer(vec![aim(bear)]));
        assert_eq!(g.obj(bear).w4cdr_counters, [0, 0]);
        murder(&mut g, bear, vec![]);
        assert_eq!(life(&g), vec![40; n], "no bounty on it");

        // Vorel: "Double the number of each kind of counter on target artifact, creature, or land."
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let vorel = put(&mut g, 0, "Vorel of the Hull Clade");
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        g.objects[bear.0 as usize].w4cdr_counters = [1, 2];
        act(&mut g, Action::Activate(vorel, 0));
        run(&mut g, prefer(vec![aim(bear)]));
        assert_eq!(g.obj(bear).w4cdr_counters, [2, 4]);

        // Kyler: "Other Humans you control get +1/+1 for each counter on Kyler."
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let kyler = put(&mut g, 0, "Kyler, Sigardian Emissary");
        let human = put(&mut g, 0, "Commissar Severina Raine");
        let (kyler_had, power) = (g.obj(kyler).counters, g.power(human));
        g.objects[kyler.0 as usize].w4cdr_counters = [1, 2];
        assert_eq!(g.obj(kyler).counters, kyler_had);
        assert_eq!(g.power(human), power + 3);

        // Orochi Merge-Keeper: "As long as this creature is modified, it has "{T}: Add {G}{G}."" (CR 700.9).
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let keeper = put(&mut g, 0, "Orochi Merge-Keeper");
        let mana = |g: &Game| g.mana_sources(0).iter().filter(|e| e.0 == keeper).count();
        assert_eq!(mana(&g), 1);
        g.objects[keeper.0 as usize].w4cdr_counters = [1, 0];
        assert_eq!(mana(&g), 2);

        // Twitching Doll: a Spider "for each counter on this creature", as it last was (CR 608.2h).
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let doll = put(&mut g, 0, "Twitching Doll");
        g.objects[doll.0 as usize].w4cdr_counters = [1, 2];
        act(&mut g, Action::Activate(doll, 1));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Spider").len(), 3);
        assert_eq!(g.obj(doll).w4cdr_counters, [0, 0]);
    }
}

#[test]
fn coin_and_bounty_counters_pay_costs_that_remove_counters() {
    for n in [2, 4] {
        // Reaping Willow: "Remove two counters from this creature": two of one kind, or one of each.
        for counters in [[2, 0], [0, 2], [1, 1]] {
            let mut g = multi(n);
            put(&mut g, 0, "Bounty Board");
            let willow = put(&mut g, 0, "Reaping Willow");
            g.objects[willow.0 as usize].counters = 0;
            let elf = graveyard(&mut g, 0, "Llanowar Elves");
            assert!(!g.legal_actions().contains(&Action::Activate(willow, 0)));
            g.objects[willow.0 as usize].w4cdr_counters = counters;
            act(&mut g, Action::Activate(willow, 0));
            run(&mut g, prefer(vec![aim(elf)]));
            assert_eq!(zone(&g, elf), Zone::Battlefield, "{counters:?}");
            assert_eq!(g.obj(willow).w4cdr_counters, [0, 0], "{counters:?}");
        }

        // Quilled Greatwurm: "by removing six counters from among creatures you control".
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let wurm = graveyard(&mut g, 0, "Quilled Greatwurm");
        g.objects[bear.0 as usize].w4cdr_counters = [3, 2];
        let again = Action::CastFromGraveyard(wurm);
        assert!(!g.legal_actions().contains(&again), "five");
        g.objects[bear.0 as usize].w4cdr_counters = [3, 3];
        act(&mut g, again);
        settle(&mut g);
        assert_eq!(zone(&g, wurm), Zone::Battlefield);
        assert_eq!(g.obj(bear).w4cdr_counters, [0, 0]);

        // Tekuthal: three counters from among the others.
        let mut g = multi(n);
        put(&mut g, 0, "Bounty Board");
        let tek = put(&mut g, 0, "Tekuthal, Inquiry Dominus");
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[bear.0 as usize].w4cdr_counters = [0, 3];
        act(&mut g, Action::Activate(tek, 0));
        run(&mut g, prefer(vec![Action::Pick(bear)]));
        assert_eq!(g.obj(bear).w4cdr_counters, [0, 0]);
        assert!(g.keywords(tek).has(Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn skola_grovedancer_is_silent_about_a_creature_that_dies_under_hushbringer() {
    // Hushbringer: "Creatures entering or dying don't cause abilities to trigger."
    for n in [2, 4] {
        let mut g = multi(n);
        let skola = put(&mut g, 0, "Skola Grovedancer");
        let hush = put(&mut g, n - 1, "Hushbringer");
        let arbor = put(&mut g, 0, "Dryad Arbor");
        murder(&mut g, arbor, vec![]);
        assert_eq!((zone(&g, arbor), life(&g)[0]), (Zone::Graveyard, 40));
        act(&mut g, Action::Activate(skola, 0));
        settle(&mut g);
        assert_eq!(life(&g)[0], 41, "a milled land isn't a creature dying");
        murder(&mut g, hush, vec![]);
        let arbor = put(&mut g, 0, "Dryad Arbor");
        murder(&mut g, arbor, vec![]);
        assert_eq!(life(&g)[0], 42);
    }
}
