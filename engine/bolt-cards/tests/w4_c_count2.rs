//! Cards push 4, core lane count2 (game/w4c_count2.rs). Scripts in src/scripts/w4_c_count2.rs. Helpers copied
//! from tests/w3_c_a.rs.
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

/// Seat `p` has cast its commander from the command zone `n` times.
fn commander_cast(g: &mut Game, p: usize, n: u8) {
    let c = g.commanders[p].expect("a commander");
    g.objects[c.0 as usize].command_zone_casts = n;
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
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
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

fn graveyard_n(g: &mut Game, p: usize, name: &str, n: usize) {
    for _ in 0..n {
        graveyard(g, p, name);
    }
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Casts `name` from player 0's hand with `f` answering; the card.
fn play(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Every seat's life moved by this much from 40.
fn moved(g: &Game) -> Vec<i32> {
    life(g).into_iter().map(|l| l - 40).collect()
}

const SEAT2: Target = Target::Player(2);

/// Plays on to player 0's next turn, past its upkeep.
fn upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        g.turn == turn && matches!(g.step, Step::Draw | Step::Main1)
    });
    assert_eq!(g.active, 0);
}

/// Plays on to player 0's next turn: whether something is asked during its upkeep. Stops there, or at
/// its first main phase.
fn asked_in_upkeep(g: &mut Game) -> bool {
    let turn = g.turn + g.n_players() as u32;
    let asked = |g: &Game| g.step == Step::Upkeep && matches!(g.pending, Pending::Decide(_));
    advance(g, |g| g.turn == turn && (asked(g) || g.step == Step::Main1));
    asked(g)
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
    settle(g);
}

fn begin_combat(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    while g.step != Step::BeginCombat {
        act(g, Action::PassPriority);
    }
    run(g, f);
}

const SEAT1: Target = Target::Player(1);

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Answers `Action::Pick`/`Discard` of `want` when it's offered, targets of `targets` in that order of
/// preference, else the first legal action.
fn choose(targets: Vec<Target>, want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.is_empty(), "{:?}", g.decision);
        let picks = want.iter().flat_map(|&c| [Action::Pick(c), Action::Discard(c)]);
        targets
            .iter()
            .map(|&t| Action::Target(t))
            .chain(picks)
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn every_lane_w4_c_count2_card_is_supported() {
    let missing: Vec<&&str> = bolt_cards::scripts::W4_C_COUNT2_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

// ---- Counts ----

#[test]
fn reapers_scythe_counts_players_who_lost_life() {
    let mut g = game_with(4, 10);
    let scythe = put(&mut g, 0, "Reaper's Scythe");
    let bear = put(&mut g, 0, "Grizzly Bears");
    for q in [1, 2] {
        play(&mut g, "Sign in Blood", pick(vec![Target::Player(q)]));
    }
    activate(&mut g, scythe, 0, pick(vec![Target::Object(bear)]));
    assert_eq!(pt(&g, bear), (2, 2));
    end_step(&mut g);
    assert_eq!(g.objects[scythe.0 as usize].soul, 2);
    assert_eq!(pt(&g, bear), (4, 4));
}

#[test]
fn reapers_scythe_counts_nobody_and_makes_a_hero() {
    let mut g = game2();
    let scythe = play(&mut g, "Reaper's Scythe", first);
    let heroes = tokens(&g, 0, "Hero");
    assert_eq!(heroes.len(), 1);
    assert_eq!(
        g.objects[scythe.0 as usize].attached_to.map(|a| a.0),
        Some(heroes[0])
    );
    end_step(&mut g);
    assert_eq!(
        (g.objects[scythe.0 as usize].soul, pt(&g, heroes[0])),
        (0, (1, 1))
    );
}

#[test]
fn tangleweave_armor_reads_only_your_commander() {
    let mut g = game2(); // Bello has mana value 3, the opponent's Ms. Bumbleflower 4
    play(&mut g, "Tangleweave Armor", first);
    let germs: Vec<ObjId> = g.creatures(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(germs.len(), 1);
    assert_eq!(pt(&g, germs[0]), (3, 3));
}

#[test]
fn jyoti_makes_dryads_and_pumps_in_every_combat() {
    let mut g = multi(4);
    commander_cast(&mut g, 0, 2);
    commander_cast(&mut g, 1, 5);
    let jyoti = play(&mut g, "Jyoti, Moag Ancient", first);
    let dryads = tokens(&g, 0, "Forest Dryad");
    assert_eq!(dryads.len(), 2);
    let theirs = put(&mut g, 1, "Dryad Arbor");
    begin_combat(&mut g, first);
    assert_eq!((pt(&g, dryads[0]), pt(&g, dryads[1])), ((3, 3), (3, 3)));
    assert_eq!((pt(&g, jyoti), pt(&g, theirs)), ((2, 4), (1, 1)));
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(pt(&g, dryads[0]), (1, 1), "until end of turn");
    advance(&mut g, |g| {
        g.turn == 4 && g.step == Step::BeginCombat && g.items.is_empty()
    });
    settle(&mut g);
    assert_eq!(pt(&g, dryads[0]), (3, 3), "an opponent's combat too");
}

#[test]
fn wreck_hunter_counts_what_left_the_battlefield_this_turn() {
    let mut g = game_with(4, 10);
    graveyard_n(&mut g, 2, "Grizzly Bears", 3);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let land = put(&mut g, 2, "Dryad Arbor");
    for x in [bear, other, land] {
        play(&mut g, "Murder", pick(vec![Target::Object(x)]));
    }
    play(&mut g, "Wreck Hunter", pick(vec![SEAT2]));
    let stones = tokens(&g, 0, "Powerstone");
    assert_eq!(stones.len(), 1, "not the land, the old cards or seat 1's");
    assert!(g.objects[stones[0].0 as usize].tapped);
}

#[test]
fn tales_of_the_ancestors_brings_every_hand_to_the_largest() {
    let mut g = game_n(4);
    for (q, n) in [(1, 4), (2, 1), (3, 0)] {
        for _ in 0..n {
            hand(&mut g, q, "Murder");
        }
    }
    let most = (0..4).map(|q| hn(&g, q)).max().unwrap();
    assert!(hn(&g, 0) < most, "{most}");
    play(&mut g, "Tales of the Ancestors", first);
    assert_eq!((0..4).map(|q| hn(&g, q)).collect::<Vec<_>>(), vec![most; 4]);
}

#[test]
fn thought_sponge_takes_one_opponents_draws() {
    let mut g = game_n(4);
    g.draws_this_turn = [9, 2, 4, 3, 0, 0];
    let sponge = play(&mut g, "Thought Sponge", first);
    assert_eq!((counters(&g, sponge), pt(&g, sponge)), (4, (5, 5)));
    let n = library(&g, 0);
    play(&mut g, "Murder", pick(vec![Target::Object(sponge)]));
    assert_eq!(n - library(&g, 0), 5, "its power as it last was");
}

#[test]
fn fresh_meat_counts_what_you_owned_tokens_too() {
    let mut g = game_with(4, 10);
    put(&mut g, 0, "Grizzly Bears");
    let stolen = put(&mut g, 0, "Grizzly Bears");
    g.objects[stolen.0 as usize].controller = 1;
    put(&mut g, 1, "Grizzly Bears");
    let meat = [hand(&mut g, 0, "Fresh Meat"), hand(&mut g, 0, "Fresh Meat")];
    play(&mut g, "Day of Judgment", first);
    cast_with(&mut g, meat[0], first);
    let beasts = tokens(&g, 0, "Beast");
    assert_eq!(beasts.len(), 2);
    assert_eq!(pt(&g, beasts[0]), (3, 3));
    play(&mut g, "Murder", pick(vec![Target::Object(beasts[0])]));
    cast_with(&mut g, meat[1], first);
    assert_eq!(tokens(&g, 0, "Beast").len(), 1 + 3);
}

#[test]
fn prismatic_geoscope_adds_domain_mana() {
    let mut g = game2();
    let cast = play(&mut g, "Prismatic Geoscope", first);
    assert!(g.objects[cast.0 as usize].tapped);
    let ready = put(&mut g, 0, "Prismatic Geoscope");
    act(&mut g, Action::Activate(ready, 0));
    assert!(g.items.is_empty(), "a mana ability");
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 5);
    assert!(pool.iter().all(|m| m.colors == [true; 5] && !m.colorless));
}

#[test]
fn augury_adept_takes_the_top_card() {
    let mut g = game2();
    let adept = put(&mut g, 0, "Augury Adept");
    let top = g.add_card(0, cid("Serra Angel"), Zone::Library);
    attack(&mut g, &[adept], 1, first);
    to_main2(&mut g);
    assert_eq!((zone(&g, top), life(&g)), (Zone::Hand, vec![45, 38]));
}

#[test]
fn necroplasm_destroys_its_number() {
    let mut g = game_n(4);
    let ooze = put(&mut g, 0, "Necroplasm");
    g.objects[ooze.0 as usize].counters = 2;
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 3, "Grizzly Bears"));
    let free = put(&mut g, 1, "Memnite");
    let ring = put(&mut g, 1, "Sol Ring");
    end_step(&mut g);
    let zones = [mine, theirs, free, ring, ooze].map(|x| zone(&g, x));
    let (dead, alive) = (Zone::Graveyard, Zone::Battlefield);
    assert_eq!(zones, [dead, dead, alive, alive, alive]);
    upkeep(&mut g);
    assert_eq!(counters(&g, ooze), 3);
}

// ---- X of "when this enters" ----

#[test]
fn zoanthrope_deals_x_and_draws_at_five() {
    for (x, drawn) in [(5, 1), (4, 0), (1, 0)] {
        let mut g = game_n(4);
        let n = library(&g, 0);
        let c = hand(&mut g, 0, "Zoanthrope");
        cast_x(&mut g, c, x, pick(vec![SEAT2]));
        assert_eq!(moved(&g), vec![0, 0, -i32::from(x), 0]);
        assert_eq!(pt(&g, c), (i32::from(x), i32::from(x)));
        assert_eq!(n - library(&g, 0), drawn);
    }
}

#[test]
fn zoanthropes_x_outlives_it() {
    let mut g = game2();
    let n = library(&g, 0);
    let murder = hand(&mut g, 0, "Murder");
    let c = hand(&mut g, 0, "Zoanthrope");
    act(&mut g, Action::CastX(c, 5));
    let mut answer = pick(vec![SEAT1]);
    let mut guard = 0;
    while !(zone(&g, c) == Zone::Battlefield && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => answer(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.items.len(), 2, "both abilities triggered");
    cast_with(&mut g, murder, pick(vec![Target::Object(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!((life(&g)[1], n - library(&g, 0)), (35, 1));
}

#[test]
fn a_blinked_zoanthrope_has_no_x() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Zoanthrope");
    cast_x(&mut g, c, 5, pick(vec![SEAT1]));
    let n = library(&g, 0);
    play(&mut g, "Cloudshift", pick(vec![Target::Object(c), SEAT1]));
    assert_eq!(
        (zone(&g, c), life(&g)[1], n - library(&g, 0)),
        (Zone::Graveyard, 35, 0)
    );
}

#[test]
fn bloodhusk_ritualist_discards_once_per_kick() {
    let mut g = game_n(4);
    let before: Vec<usize> = (0..4).map(|q| hn(&g, q)).collect();
    let c = hand(&mut g, 0, "Bloodhusk Ritualist");
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Player(0))), "target opponent");
        if matches!(g.pending, Pending::Decide(_)) {
            assert_eq!(g.pending, Pending::Decide(2), "that player chooses");
        }
        pick(vec![SEAT2])(g)
    });
    let after: Vec<usize> = (0..4).map(|q| hn(&g, q)).collect();
    assert_eq!(after, vec![before[0], before[1], before[2] - 2, before[3]]);
    let plain = hand(&mut g, 0, "Bloodhusk Ritualist");
    cast_x(&mut g, plain, 0, pick(vec![SEAT2]));
    assert_eq!(hn(&g, 2), before[2] - 2, "not kicked");
}

// ---- Sacrificed or discarded this way ----

#[test]
fn tip_the_scales_uses_the_sacrificed_creatures_toughness() {
    let mut g = game_n(4);
    let (bear, angel) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
    let (maw, small) = (
        put(&mut g, 1, "Colossal Dreadmaw"),
        put(&mut g, 3, "Grizzly Bears"),
    );
    play(&mut g, "Tip the Scales", |g| {
        let l = g.legal_actions();
        assert_eq!(l.len(), 2, "required, and only your creatures: {l:?}");
        assert!(l.contains(&Action::Pick(bear)));
        Action::Pick(angel)
    });
    let zones = [bear, angel, small].map(|x| zone(&g, x));
    assert_eq!(zones, [Zone::Graveyard; 3]);
    assert_eq!(pt(&g, maw), (2, 2));
}

#[test]
fn tip_the_scales_without_a_creature_does_nothing() {
    let mut g = game2();
    let foe = put(&mut g, 1, "Memnite");
    play(&mut g, "Tip the Scales", first);
    assert_eq!(pt(&g, foe), (1, 1));
}

#[test]
fn grab_the_reins_throws_a_creature() {
    let mut g = game_n(4);
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Grab the Reins");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, choose(vec![SEAT2], vec![maw]));
    assert_eq!(moved(&g), vec![0, 0, -6, 0]);
    assert_eq!(
        (zone(&g, maw), zone(&g, bear)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn grab_the_reins_entwined_throws_what_it_stole() {
    let mut g = game_n(4);
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Grab the Reins");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![SEAT2, Target::Object(maw)]));
    assert_eq!((zone(&g, maw), moved(&g)), (Zone::Graveyard, vec![0, 0, -6, 0]));
    assert!(g.players[1].graveyard.contains(&maw), "its owner's");
}

#[test]
fn grab_the_reins_cant_hurt_what_was_sacrificed() {
    let mut g = game2();
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Grab the Reins");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![Target::Object(maw)]));
    assert_eq!((zone(&g, maw), moved(&g)), (Zone::Graveyard, vec![0, 0]));
    assert_eq!(g.objects[maw.0 as usize].damage, 0);
}

#[test]
fn grab_the_reins_gives_haste_for_the_turn() {
    let mut g = game2();
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Grab the Reins");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(maw)]));
    assert_eq!(g.objects[maw.0 as usize].controller, 0);
    assert!(g.keywords(maw).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.objects[maw.0 as usize].controller, 1);
    assert!(!g.keywords(maw).has(Keywords::HASTE));
}

#[test]
fn xathrid_demon_drains_each_opponent() {
    let mut g = game_n(4);
    let demon = put(&mut g, 0, "Xathrid Demon");
    let bear = put(&mut g, 0, "Grizzly Bears");
    upkeep(&mut g);
    assert_eq!(moved(&g), vec![0, -2, -2, -2]);
    assert_eq!(
        (zone(&g, bear), g.objects[demon.0 as usize].tapped),
        (Zone::Graveyard, false)
    );
}

#[test]
fn xathrid_demon_alone_taps_and_costs_seven() {
    let mut g = game_n(4);
    let demon = put(&mut g, 0, "Xathrid Demon");
    put(&mut g, 1, "Grizzly Bears");
    upkeep(&mut g);
    assert_eq!(moved(&g), vec![-7, 0, 0, 0]);
    assert!(g.objects[demon.0 as usize].tapped);
}

#[test]
fn spellbound_dragon_grows_by_the_discarded_card() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Spellbound Dragon");
    let big = hand(&mut g, 0, "Colossal Dreadmaw");
    let n = hn(&g, 0);
    attack(&mut g, &[dragon], 1, choose(vec![], vec![big]));
    assert_eq!((zone(&g, big), hn(&g, 0)), (Zone::Graveyard, n));
    assert_eq!(pt(&g, dragon), (3 + 6, 5));
}

#[test]
fn spellbound_dragon_counts_a_madness_card() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Spellbound Dragon");
    let temper = hand(&mut g, 0, "Fiery Temper");
    attack(&mut g, &[dragon], 1, |g| {
        let l = g.legal_actions();
        let discard = Action::Discard(temper);
        if l.contains(&discard) {
            discard
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(pt(&g, dragon), (3 + 3, 5));
}

#[test]
fn malfegors_opponents_choose_before_anything_dies() {
    let mut g = game_with(4, 5);
    let cards = hn(&g, 0);
    assert!(cards > 0);
    let one = put_n(&mut g, 1, "Grizzly Bears", cards + 2);
    let two = put(&mut g, 2, "Grizzly Bears");
    let three = put_n(&mut g, 3, "Grizzly Bears", cards + 1);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let (a, b) = (one.clone(), three.clone());
    let mut asked = Vec::new();
    play(&mut g, "Malfegor", |g| {
        if let (Some(Decision::SacrificeCreatures { .. }), Pending::Decide(q)) = (&g.decision, g.pending) {
            asked.push(q);
            let all = a.iter().chain(&b).chain([&two]);
            assert!(all.into_iter().all(|&x| zone(g, x) == Zone::Battlefield));
        }
        first(g)
    });
    let left = |v: &[ObjId]| v.iter().filter(|&&x| zone(&g, x) == Zone::Battlefield).count();
    assert_eq!((hn(&g, 0), left(&one), left(&[two]), left(&three)), (0, 2, 0, 1));
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert_eq!(asked, [vec![1; cards], vec![3; cards]].concat(), "in turn order");
}

/// Passes and answers with the first legal action until `q` is asked to sacrifice.
fn until_sacrifice(g: &mut Game, q: usize) {
    let asked = |g: &Game| {
        let what = &g.decision;
        g.pending == Pending::Decide(q)
            && matches!(
                what,
                Some(Decision::SacrificeCreatures { .. } | Decision::SacrificeAnother { .. })
            )
    };
    let mut guard = 0;
    while !asked(g) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

#[test]
fn malfegor_leaves_alone_what_a_player_who_left_had_chosen() {
    let mut g = game_with(4, 5);
    let cards = hn(&g, 0);
    // The first creature seat 1 chooses is seat 2's.
    let stolen = put(&mut g, 2, "Grizzly Bears");
    g.objects[stolen.0 as usize].controller = 1;
    let one = put_n(&mut g, 1, "Grizzly Bears", cards + 2);
    let three = put_n(&mut g, 3, "Grizzly Bears", cards + 1);
    let malfegor = hand(&mut g, 0, "Malfegor");
    act(&mut g, Action::Cast(malfegor));
    until_sacrifice(&mut g, 1);
    assert!(g.legal_actions().contains(&Action::Pick(stolen)));
    act(&mut g, Action::Pick(stolen));
    until_sacrifice(&mut g, 3);
    g.concede(1);
    settle(&mut g);
    assert!(one.iter().all(|&x| zone(&g, x) == Zone::Left), "CR 800.4a");
    assert!(g.players[1].graveyard.is_empty());
    let o = &g.objects[stolen.0 as usize];
    assert_eq!(
        (o.zone, o.controller),
        (Zone::Battlefield, 2),
        "back with its owner"
    );
    let left = three
        .iter()
        .filter(|&&x| zone(&g, x) == Zone::Battlefield)
        .count();
    assert_eq!(left, 1);
}

/// Conceding at Grab the Reins' required sacrifice doesn't make the next optional one required.
#[test]
fn a_concession_at_a_required_sacrifice_ends_the_requirement() {
    let mut g = game_with(4, 10);
    put_n(&mut g, 1, "Grizzly Bears", 2);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let reins = hand(&mut g, 1, "Grab the Reins");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(SEAT2));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::CastModal(reins, 1));
    act(&mut g, Action::Target(SEAT2));
    until_sacrifice(&mut g, 1);
    assert!(!g.legal_actions().contains(&Action::No), "required");
    g.concede(1);
    settle(&mut g);
    let mut asked = false;
    play(&mut g, "Cavalier of Night", |g| {
        if matches!(g.decision, Some(Decision::SacrificeAnother { .. })) {
            asked = true;
            assert!(g.legal_actions().contains(&Action::No), "you may");
            return Action::No;
        }
        first(g)
    });
    assert!(asked);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

// ---- Counted searches ----

/// The lands seat `p` controls: all of them, and the tapped ones.
fn lands(g: &Game, p: usize) -> (usize, usize) {
    let all: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let tapped = all.iter().filter(|x| g.objects[x.0 as usize].tapped).count();
    (all.len(), tapped)
}

#[test]
fn surveyors_scope_finds_one_land_per_player_far_ahead() {
    let mut g = game_with(4, 1);
    let scope = put(&mut g, 0, "Surveyor's Scope");
    for (q, n) in [(1, 2), (2, 3), (3, 1)] {
        put_n(&mut g, q, "Island", n);
    }
    let n = library(&g, 0);
    activate(&mut g, scope, 0, first);
    assert_eq!((zone(&g, scope), lands(&g, 0)), (Zone::Exile, (7, 0)));
    assert_eq!(n - library(&g, 0), 2);
}

#[test]
fn surveyors_scope_may_find_fewer_or_none() {
    let mut g = game_with(4, 1);
    let scopes = put_n(&mut g, 0, "Surveyor's Scope", 2);
    put_n(&mut g, 1, "Island", 2);
    activate(&mut g, scopes[0], 0, no_or_first);
    assert_eq!(lands(&g, 0).0, 5);
    // Nobody is two ahead: still a search, which finds nothing.
    put(&mut g, 0, "Island");
    let mut asked = 0;
    activate(&mut g, scopes[1], 0, |g| {
        asked += 1;
        assert_eq!(g.legal_actions(), vec![Action::No]);
        Action::No
    });
    assert_eq!((asked, lands(&g, 0).0), (1, 6));
}

#[test]
fn scholarship_sponsor_brings_everyone_up_to_the_most_lands() {
    let mut g = game_with(4, 1);
    for (q, n) in [(1, 3), (2, 1), (3, 2)] {
        put_n(&mut g, q, "Island", n); // 5, 8, 6 and 7 lands
    }
    let mut asked = Vec::new();
    play(&mut g, "Scholarship Sponsor", |g| {
        let Pending::Decide(q) = g.pending else {
            panic!("{:?}", g.pending);
        };
        asked.push(q);
        // Seat 2 stops after one.
        if asked.iter().filter(|&&x| x == 2).count() == 2 {
            no_or_first(g)
        } else {
            first(g)
        }
    });
    assert_eq!(asked, vec![0, 0, 0, 2, 2, 3]);
    assert_eq!(lands(&g, 0), (8, 4 + 3), "four paid for it");
    assert_eq!([1, 2, 3].map(|q| lands(&g, q)), [(8, 0), (7, 1), (8, 1)]);
}

/// Trench Gorger's trigger: "you may" is `yes`, Leonin Arbiter isn't paid, and `n` lands are found.
fn gorge(g: &mut Game, yes: bool, n: usize) -> ObjId {
    let mut found = 0;
    play(g, "Trench Gorger", move |g| match g.decision {
        Some(Decision::MayPay { .. }) => Action::No,
        Some(Decision::Search { .. }) if found < n => {
            found += 1;
            first(g)
        }
        Some(Decision::Search { .. }) => Action::No,
        _ if yes => yes_or_first(g),
        _ => no_or_first(g),
    })
}

#[test]
fn trench_gorger_is_as_big_as_its_meal() {
    let mut g = game_with(2, 10);
    let n = library(&g, 0);
    let gorger = gorge(&mut g, true, 9);
    assert_eq!((pt(&g, gorger), n - library(&g, 0)), ((9, 9), 9));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, gorger), (9, 9), "for good");
}

#[test]
fn trench_gorger_may_find_nothing_or_not_search() {
    let mut g = game_with(2, 10);
    let gorger = gorge(&mut g, false, 0);
    assert_eq!(pt(&g, gorger), (6, 6));
    let hungry = gorge(&mut g, true, 0);
    assert_eq!(zone(&g, hungry), Zone::Graveyard, "0/0");
}

#[test]
fn trench_gorger_kept_from_searching_stays_as_it_is() {
    let mut g = game_with(2, 10);
    put(&mut g, 1, "Leonin Arbiter");
    let gorger = gorge(&mut g, true, 0);
    assert_eq!(pt(&g, gorger), (6, 6));
}

// ---- One card each ----

#[test]
fn surge_of_brilliance_counts_spells_from_elsewhere() {
    let mut g = game_with(2, 10);
    let foretold = hand(&mut g, 0, "Surge of Brilliance");
    activate(&mut g, foretold, 0, first);
    assert_eq!(zone(&g, foretold), Zone::Exile);
    let n = library(&g, 0);
    play(&mut g, "Surge of Brilliance", first);
    assert_eq!(n - library(&g, 0), 0, "from hand, and nothing else was cast");
    let bello = g.commanders[0].expect("a commander");
    cast_with(&mut g, bello, first);
    play(&mut g, "Surge of Brilliance", first);
    assert_eq!(n - library(&g, 0), 1, "the commander");
    turn_of(&mut g, 5, 0);
    let n = library(&g, 0);
    cast_with(&mut g, foretold, first);
    assert_eq!(n - library(&g, 0), 1, "itself, and nothing from an earlier turn");
}

#[test]
fn svogthos_is_as_big_as_its_controllers_graveyard() {
    let mut g = game2();
    let tomb = put(&mut g, 0, "Svogthos, the Restless Tomb");
    let ravine = put(&mut g, 0, "Raging Ravine");
    graveyard_n(&mut g, 0, "Grizzly Bears", 2);
    graveyard(&mut g, 0, "Murder");
    graveyard_n(&mut g, 1, "Grizzly Bears", 4);
    activate(&mut g, tomb, 0, first);
    activate(&mut g, ravine, 0, first);
    assert_eq!((pt(&g, tomb), pt(&g, ravine)), ((2, 2), (3, 3)));
    let types = g.types_of(tomb);
    assert!(types.land && types.creature);
    assert!(g.has_subtype(tomb, "Plant") && g.has_subtype(tomb, "Zombie"));
    assert_eq!(g.colors_of(tomb), [false, false, true, false, true]);
    graveyard(&mut g, 0, "Serra Angel");
    assert_eq!(pt(&g, tomb), (3, 3), "as the graveyard changes");
    g.objects[tomb.0 as usize].controller = 1;
    assert_eq!(pt(&g, tomb), (4, 4), "its controller's");
    g.objects[tomb.0 as usize].controller = 0;
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(tomb).creature);
}

#[test]
fn svogthos_dies_with_an_empty_graveyard() {
    let mut g = game2();
    let tomb = put(&mut g, 0, "Svogthos, the Restless Tomb");
    activate(&mut g, tomb, 0, first);
    assert_eq!(zone(&g, tomb), Zone::Graveyard);
}

/// On to `turn`'s upkeep, its triggers on the stack and nothing resolved yet.
fn upkeep_triggers(g: &mut Game, turn: u32) {
    advance(g, |g| {
        assert!(
            g.turn <= turn && (g.turn, g.step) != (turn, Step::Main1),
            "no trigger"
        );
        (g.turn, g.step) == (turn, Step::Upkeep) && !g.items.is_empty()
    });
}

#[test]
fn vanish_into_memory_returns_it_to_its_owner_and_discards() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    g.objects[angel.0 as usize].controller = 1; // stolen
    let n = library(&g, 0);
    play(&mut g, "Vanish into Memory", pick(vec![Target::Object(angel)]));
    assert_eq!((zone(&g, angel), n - library(&g, 0)), (Zone::Exile, 4));
    upkeep_triggers(&mut g, 7);
    assert_eq!(zone(&g, angel), Zone::Exile);
    let n = hn(&g, 0);
    assert!(n >= 4, "{n}");
    settle(&mut g);
    assert_eq!((zone(&g, angel), hn(&g, 0)), (Zone::Battlefield, n - 4));
    assert_eq!(g.objects[angel.0 as usize].controller, 2);
}

#[test]
fn vanish_into_memory_on_a_token_only_draws() {
    let mut g = game2();
    let jyoti = put(&mut g, 0, "Jyoti, Moag Ancient");
    commander_cast(&mut g, 0, 1);
    play(&mut g, "Cloudshift", pick(vec![Target::Object(jyoti)]));
    let dryad = tokens(&g, 0, "Forest Dryad")[0];
    let n = library(&g, 0);
    play(&mut g, "Vanish into Memory", pick(vec![Target::Object(dryad)]));
    assert_eq!(n - library(&g, 0), 1);
    assert!(!asked_in_upkeep(&mut g), "nothing returns, nothing is discarded");
    assert!(tokens(&g, 0, "Forest Dryad").is_empty());
}

#[test]
fn vanish_into_memory_in_your_upkeep_waits_for_the_next_one() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let vanish = hand(&mut g, 0, "Vanish into Memory");
    advance(&mut g, |g| {
        (g.turn, g.step) == (5, Step::Upkeep) && g.pending == Pending::Priority(0)
    });
    cast_with(&mut g, vanish, pick(vec![Target::Object(bear)]));
    turn_of(&mut g, 5, 0);
    assert_eq!(zone(&g, bear), Zone::Exile);
    upkeep_triggers(&mut g, 7);
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}

/// The card whose trigger waits for the next upkeep keeps its identity in a determinized game, also
/// once it's back in its owner's hand.
#[test]
fn a_waiting_upkeep_trigger_keeps_its_card_when_determinized() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let vanish = play(&mut g, "Vanish into Memory", pick(vec![Target::Object(angel)]));
    // Pact of Negation (the base's list of such triggers), on seat 0's own Bolt.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(SEAT2));
    let pact = play(&mut g, "Pact of Negation", pick(vec![Target::Object(bolt)]));
    let cards = [vanish, pact];
    for x in cards {
        assert_eq!(zone(&g, x), Zone::Graveyard);
        g.move_card(x, Zone::Hand);
    }
    let defs = |g: &Game| cards.map(|x| g.objects[x.0 as usize].def);
    for seed in 0..10 {
        let mut h = g.clone();
        h.determinize(1, seed);
        assert_eq!(defs(&h), defs(&g), "seed {seed}");
    }
}

// ---- Existing cards at this lane's hooks ----

/// Barter in Blood after Malfegor: each creature is sacrificed as it's chosen, as before this lane.
#[test]
fn existing_edicts_still_sacrifice_one_by_one() {
    let mut g = game_with(3, 10);
    let theirs = [1, 2].map(|q| put_n(&mut g, q, "Grizzly Bears", 12));
    let mine = put_n(&mut g, 0, "Grizzly Bears", 3);
    play(&mut g, "Malfegor", first);
    let alive = |g: &Game, v: &[ObjId]| v.iter().filter(|&&x| zone(g, x) == Zone::Battlefield).count();
    let before = [&theirs[0], &theirs[1]].map(|v| alive(&g, v));
    assert!(before.iter().all(|&n| n > 3), "{before:?}");
    let all: Vec<ObjId> = mine.iter().chain(&theirs[0]).chain(&theirs[1]).copied().collect();
    let mut left = Vec::new();
    let start = alive(&g, &all);
    play(&mut g, "Barter in Blood", |g| {
        assert!(matches!(g.decision, Some(Decision::SacrificeCreatures { .. })));
        left.push(start - alive(g, &all));
        let bear = all
            .iter()
            .map(|&x| Action::Pick(x))
            .find(|a| g.legal_actions().contains(a));
        bear.expect("a Grizzly Bears")
    });
    assert_eq!(left, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(alive(&g, &mine), 1);
    assert_eq!(
        [&theirs[0], &theirs[1]].map(|v| alive(&g, v)),
        before.map(|n| n - 2)
    );
}

/// This lane's variant in each shared type is one reference, or a byte: a type with a bigger variant
/// than that didn't grow. `Scale` has no variant of this lane's (its size: tests in w3c_a.rs).
#[test]
fn shared_types_didnt_grow() {
    use std::mem::size_of;
    let reference = size_of::<&bolt_core::game::w4c_count2::W4cCount2Effect>();
    let one_reference = 2 * reference; // with the variant's number
    assert!(size_of::<bolt_core::Effect>() > one_reference);
    assert!(size_of::<bolt_core::game::w3c_a::W3cACount>() > one_reference);
    assert!(size_of::<bolt_core::Condition>() > one_reference);
    assert!(size_of::<bolt_core::effect::Scale>() <= 24);
}

#[test]
fn existing_cards_are_unchanged_beside_this_lanes() {
    let mut g = game_with(2, 10);
    for name in ["Zoanthrope", "Tip the Scales", "Malfegor"] {
        graveyard(&mut g, 1, name); // opens the lane's gates
    }
    // Another ravenous creature, whose X is still its own condition's.
    let n = library(&g, 0);
    let rabbit = hand(&mut g, 0, "Jacked Rabbit");
    cast_x(&mut g, rabbit, 5, first);
    assert_eq!((counters(&g, rabbit), n - library(&g, 0)), (5, 1));
    // Victimize's required sacrifice.
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (a, b) = (
        graveyard(&mut g, 0, "Serra Angel"),
        graveyard(&mut g, 0, "Llanowar Elves"),
    );
    let mut offered = 0;
    let targets = vec![Target::Object(a), Target::Object(b)];
    let mut answer = choose(targets, vec![bear]);
    play(&mut g, "Victimize", |g| {
        if matches!(g.decision, Some(Decision::SacrificeAnother { .. })) {
            offered = g.legal_actions().len();
        }
        answer(g)
    });
    assert_eq!(offered, 2, "the Rabbit or the Bears");
    let zones = [bear, a, b].map(|x| zone(&g, x));
    assert_eq!(zones, [Zone::Graveyard, Zone::Battlefield, Zone::Battlefield]);
}
