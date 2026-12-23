//! Cards push 4 core, lane picks (bolt-core game/w4c_picks.rs). Scripts in src/scripts/w4_c_picks.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w4c_picks::W4cPicksAsk;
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

/// Puts `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Seat 0 attacks seat `q` with `attackers` (no blocks), to the second main phase.
fn swing(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let attack = if g.n_players() == 2 {
            Action::Attack(a)
        } else {
            Action::AttackPlayer(a, q)
        };
        act(g, attack);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Activates ability `n` of `id`, answering with `f`.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn attach(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

fn exhaust_lands(g: &mut Game, p: usize) {
    let mine: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = true;
    }
}

/// Every action offered is one the bots' encoder knows, and there is at least one.
fn asked(g: &Game) -> W4cPicksAsk {
    let Some(Decision::LaneW4cPicks(ask)) = g.decision else {
        panic!("not this lane's question: {:?}", g.decision);
    };
    let l = g.legal_actions();
    assert!(!l.is_empty());
    for a in &l {
        match a {
            Action::Pick(_) | Action::No => assert!(!matches!(ask, W4cPicksAsk::WhichMadnessCost(_))),
            Action::Mode(_) => assert!(matches!(ask, W4cPicksAsk::WhichMadnessCost(_))),
            other => panic!("not an answer the bots know: {other:?}"),
        }
    }
    ask
}

/// The cards or permanents this lane's question offers.
fn offered(g: &Game) -> Vec<ObjId> {
    asked(g);
    let picks = g.legal_actions().into_iter().filter_map(|a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    });
    picks.collect()
}

/// Passes priority (no attacks or blocks) until this lane asks something.
fn until_asked(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::LaneW4cPicks(_))) {
        guard += 1;
        assert!(guard < 2000, "never asked; {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => first(g),
        };
        act(g, a);
    }
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// Seat 0 discards `card` to a Bitter Triumph aimed at `bait`; everything resolves up to the
/// madness cast window or this lane's question, if there is one.
fn discard(g: &mut Game, card: ObjId, bait: ObjId) {
    let bt = hand(g, 0, "Bitter Triumph");
    act(g, Action::CastWith(bt, card));
    act(g, Action::Target(at(bait)));
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() {
        guard += 1;
        assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
        if !matches!(g.pending, Pending::Priority(_)) {
            break;
        }
        act(g, Action::PassPriority);
    }
}

fn window(g: &Game) -> bool {
    matches!(g.pending, Pending::FreeCast(0))
}

#[test]
fn every_lane_w4_c_picks_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_PICKS_SCRIPTED {
        supported(name);
    }
}

// ---- different powers ----

#[test]
fn celestial_judgment_keeps_one_creature_of_each_power() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let elves = put(&mut g, 2, "Llanowar Elves");
    let memnite = put(&mut g, 2, "Memnite");
    let hawk = put(&mut g, 3, "Vampire Nighthawk");
    let c = hand(&mut g, 0, "Celestial Judgment");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(asked(&g), W4cPicksAsk::KeepPower(1));
    assert_eq!(offered(&g), vec![elves, memnite]);
    assert!(!can(&g, Action::No), "one is chosen for each power");
    act(&mut g, Action::Pick(memnite));
    assert_eq!(asked(&g), W4cPicksAsk::KeepPower(2));
    assert_eq!(offered(&g), vec![bears, hawk]);
    act(&mut g, Action::Pick(hawk)); // the only one with power 6 is kept without a question
    assert!(g.decision.is_none());
    for (id, z) in [
        (bears, Zone::Graveyard),
        (elves, Zone::Graveyard),
        (memnite, Zone::Battlefield),
        (hawk, Zone::Battlefield),
        (dreadmaw, Zone::Battlefield),
    ] {
        assert_eq!(zone(&g, id), z, "{}", g.def_of(id).name);
    }
}

#[test]
fn sigardas_vanguard_gives_double_strike_to_creatures_with_different_powers() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hawk = put(&mut g, 2, "Vampire Nighthawk");
    let elves = put(&mut g, 3, "Llanowar Elves");
    let v = hand(&mut g, 0, "Sigarda's Vanguard");
    act(&mut g, Action::Cast(v));
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cPicksAsk::DifferentPower);
    assert_eq!(offered(&g), vec![bears, hawk, elves, v]);
    act(&mut g, Action::Pick(hawk));
    assert_eq!(offered(&g), vec![elves, v], "power 2 is taken");
    act(&mut g, Action::Pick(v));
    assert_eq!(offered(&g), vec![elves]);
    act(&mut g, Action::No);
    let double = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::DOUBLE_STRIKE);
    assert!(double(&g, hawk) && double(&g, v) && !double(&g, bears) && !double(&g, elves));
    turn_of(&mut g, 7, 0);
    assert!(!double(&g, hawk) && !double(&g, v), "until end of turn");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(v, 2));
    act(&mut g, Action::FinishAttacks);
    until_asked(&mut g);
    act(&mut g, Action::Pick(v));
    act(&mut g, Action::No);
    assert!(double(&g, v));
    let before = g.players[2].life;
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[2].life, before - 6);
}

#[test]
fn sigardian_zealot_pumps_by_its_own_power() {
    let mut g = multi(4);
    let z = put(&mut g, 0, "Sigardian Zealot");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 2, "Llanowar Elves");
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cPicksAsk::DifferentPower);
    act(&mut g, Action::Pick(z));
    act(&mut g, Action::Pick(elves));
    assert_eq!(offered(&g), vec![bears]);
    act(&mut g, Action::No);
    let pt = |g: &Game, x: ObjId| (g.power(x), g.toughness(x));
    assert_eq!(pt(&g, z), (6, 6));
    assert_eq!(pt(&g, elves), (4, 4), "X is the Zealot's power as this resolves");
    assert_eq!(pt(&g, bears), (2, 2));
    assert!(g.keywords(elves).has(Keywords::VIGILANCE) && !g.keywords(bears).has(Keywords::VIGILANCE));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(pt(&g, elves), (1, 1));
}

// ---- the same name ----

#[test]
fn sever_the_bloodline_exiles_every_creature_with_the_name() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = [0, 1, 2].map(|p| put(&mut g, p, "Grizzly Bears")).to_vec();
    let elves: Vec<ObjId> = [0, 3].map(|p| put(&mut g, p, "Llanowar Elves")).to_vec();
    let s = hand(&mut g, 0, "Sever the Bloodline");
    cast_with(&mut g, s, pick(vec![at(bears[2])]));
    assert!(bears.iter().all(|&b| zone(&g, b) == Zone::Exile));
    assert!(elves.iter().all(|&e| zone(&g, e) == Zone::Battlefield));
    assert_eq!(zone(&g, s), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(s));
    run(&mut g, pick(vec![at(elves[1])]));
    assert!(elves.iter().all(|&e| zone(&g, e) == Zone::Exile));
    assert_eq!(zone(&g, s), Zone::Exile, "flashback");
}

#[test]
fn declaration_in_stone_exiles_one_players_and_that_player_investigates() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, "Grizzly Bears")).collect();
    g.objects[theirs[1].0 as usize].copy_token = true;
    let other = put(&mut g, 3, "Grizzly Bears");
    let s = hand(&mut g, 0, "Declaration in Stone");
    cast_with(&mut g, s, pick(vec![at(theirs[0])]));
    assert!(theirs.iter().all(|&b| zone(&g, b) != Zone::Battlefield));
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert_eq!(zone(&g, other), Zone::Battlefield);
    let clues: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Clue").len()).collect();
    assert_eq!(clues, vec![0, 0, 2, 0], "one for each nontoken creature");
}

#[test]
fn bile_blight_shrinks_every_creature_with_the_name() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    let hawk = put(&mut g, 3, "Vampire Nighthawk");
    let s = hand(&mut g, 0, "Bile Blight");
    cast_with(&mut g, s, pick(vec![at(b)]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!((g.power(hawk), g.toughness(hawk)), (2, 3));
}

// ---- choices as something resolves ----

#[test]
fn first_responder_returns_a_creature_for_counters() {
    let mut g = game_n(4);
    let r = put(&mut g, 0, "First Responder");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cPicksAsk::ReturnToHand);
    assert_eq!(
        offered(&g),
        vec![dreadmaw],
        "another creature you control, not {theirs:?}"
    );
    act(&mut g, Action::Pick(dreadmaw));
    assert_eq!(zone(&g, dreadmaw), Zone::Hand);
    assert_eq!((g.power(r), g.toughness(r)), (9, 9));
    // Next turn there is no other creature: nobody is asked. With one, it may stay.
    let elves = put(&mut g, 0, "Llanowar Elves");
    until_asked(&mut g);
    assert_eq!(g.active, 0);
    act(&mut g, Action::No);
    assert_eq!(zone(&g, elves), Zone::Battlefield);
    assert_eq!(g.power(r), 9);
}

#[test]
fn ambrosia_whiteheart_returns_another_permanent_and_has_landfall() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let a = hand(&mut g, 0, "Ambrosia Whiteheart");
    act(&mut g, Action::Cast(a));
    until_asked(&mut g);
    let from = offered(&g);
    assert!(from.contains(&ring) && !from.contains(&a) && !from.contains(&theirs));
    let land = from.into_iter().find(|&x| g.types_of(x).land).expect("a land");
    act(&mut g, Action::Pick(land));
    assert_eq!(zone(&g, land), Zone::Hand);
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!((g.power(a), g.toughness(a)), (3, 2));
}

#[test]
fn urge_to_feed_taps_vampires_for_counters() {
    let mut g = game2();
    let hawks: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Vampire Nighthawk")).collect();
    g.objects[hawks[2].0 as usize].tapped = true;
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Vampire Nighthawk");
    let bait = put(&mut g, 1, "Grizzly Bears");
    let u = hand(&mut g, 0, "Urge to Feed");
    act(&mut g, Action::Cast(u));
    act(&mut g, Action::Target(at(bait)));
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cPicksAsk::TapForCounter);
    assert_eq!(offered(&g), vec![hawks[0], hawks[1]]);
    act(&mut g, Action::Pick(hawks[1]));
    assert_eq!(offered(&g), vec![hawks[0]]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(zone(&g, bait), Zone::Graveyard);
    assert!(g.obj(hawks[1]).tapped && !g.obj(hawks[0]).tapped);
    let counters: Vec<i32> = hawks.iter().map(|&h| g.obj(h).counters).collect();
    assert_eq!(counters, vec![0, 1, 0]);
}

#[test]
fn grime_gorger_exiles_a_card_of_each_type_from_the_defending_player() {
    let mut g = multi(4);
    let gg = put(&mut g, 0, "Grime Gorger");
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    let elves = graveyard(&mut g, 2, "Llanowar Elves");
    let memnite = graveyard(&mut g, 2, "Memnite"); // artifact creature
    let ring = graveyard(&mut g, 2, "Sol Ring");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let swamp = graveyard(&mut g, 2, "Swamp");
    let elsewhere = graveyard(&mut g, 1, "Divination");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(gg, 2));
    act(&mut g, Action::FinishAttacks);
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cPicksAsk::ExileOfType);
    assert_eq!(offered(&g), vec![bears, elves, memnite, ring, bolt, swamp]);
    act(&mut g, Action::Pick(memnite));
    assert_eq!(
        offered(&g),
        vec![bears, elves, ring, bolt, swamp],
        "it can be the artifact or the creature"
    );
    act(&mut g, Action::Pick(bears));
    assert_eq!(offered(&g), vec![bolt, swamp], "so it's the artifact");
    act(&mut g, Action::Pick(bolt));
    assert_eq!(offered(&g), vec![swamp]);
    act(&mut g, Action::No);
    for x in [memnite, bears, bolt] {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    for x in [elves, ring, swamp, elsewhere] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(g.obj(gg).counters, 3);
}

#[test]
fn battle_for_bretagard_copies_tokens_with_different_names() {
    let mut g = game2();
    let rings: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Sol Ring")).collect();
    for &r in &rings {
        g.objects[r.0 as usize].copy_token = true;
    }
    put(&mut g, 0, "Grizzly Bears"); // not a token
    let b = hand(&mut g, 0, "Battle for Bretagard");
    cast_with(&mut g, b, first);
    assert_eq!(tokens(&g, 0, "Human Warrior").len(), 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 1);
    until_asked(&mut g);
    assert_eq!(g.turn, 7);
    assert_eq!(asked(&g), W4cPicksAsk::CopyToken);
    assert_eq!(offered(&g).len(), 4, "both Sol Rings and both Warriors");
    act(&mut g, Action::Pick(rings[0]));
    let warriors = offered(&g);
    assert_eq!(warriors.len(), 2, "the other Sol Ring's name is taken");
    act(&mut g, Action::Pick(warriors[0]));
    act(&mut g, Action::No);
    let count = |n: &str| tokens(&g, 0, n).len();
    assert_eq!(count("Sol Ring"), 3);
    assert_eq!(count("Human Warrior") + count("Elf Warrior"), 3);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

// ---- madness ----

#[test]
fn shadowgrange_archfiend_makes_each_opponent_sacrifice_its_strongest() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let hawk = put(&mut g, 1, "Vampire Nighthawk");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let angel = put(&mut g, 2, "Serra Angel");
    let small = put(&mut g, 2, "Llanowar Elves");
    let a = hand(&mut g, 0, "Shadowgrange Archfiend");
    act(&mut g, Action::Cast(a));
    until_asked(&mut g);
    assert_eq!(
        g.pending,
        Pending::Decide(1),
        "seat 1 chooses, the others have no choice"
    );
    assert_eq!(asked(&g), W4cPicksAsk::SacrificeGreatestPower);
    assert_eq!(offered(&g), vec![bears, hawk]);
    assert!(!can(&g, Action::No));
    assert_eq!(zone(&g, angel), Zone::Battlefield, "all at once");
    act(&mut g, Action::Pick(hawk));
    settle(&mut g);
    for (x, z) in [
        (mine, Zone::Battlefield),
        (bears, Zone::Battlefield),
        (hawk, Zone::Graveyard),
        (elves, Zone::Battlefield),
        (angel, Zone::Graveyard),
        (small, Zone::Battlefield),
        (a, Zone::Battlefield),
    ] {
        assert_eq!(zone(&g, x), z, "{}", g.def_of(x).name);
    }
    assert_eq!(life(&g), vec![44, 40, 40, 40]);
}

#[test]
fn a_player_who_leaves_while_choosing_is_passed_over() {
    let mut g = game_n(4);
    let hawk = put(&mut g, 1, "Vampire Nighthawk");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 2, "Serra Angel");
    put(&mut g, 2, "Serra Angel");
    let angel = put(&mut g, 3, "Colossal Dreadmaw");
    let a = hand(&mut g, 0, "Shadowgrange Archfiend");
    act(&mut g, Action::Cast(a));
    until_asked(&mut g);
    act(&mut g, Action::Pick(hawk));
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(2);
    settle(&mut g);
    assert_eq!(zone(&g, hawk), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(g.players[0].life, 46);
}

#[test]
fn shadowgrange_archfiends_madness_costs_8_life() {
    for start in [40, 8, 7] {
        let mut g = game2();
        g.players[0].life = start;
        let bait = put(&mut g, 1, "Grizzly Bears");
        let a = hand(&mut g, 0, "Shadowgrange Archfiend");
        discard(&mut g, a, bait);
        if start == 7 {
            assert!(!window(&g), "8 life can't be paid");
            assert_eq!(zone(&g, a), Zone::Graveyard);
            assert_eq!(g.players[0].life, 7);
            continue;
        }
        assert!(window(&g));
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(a));
        assert_eq!(tapped_lands(&g, 0) - lands, 3, "{{2}}{{B}}");
        assert_eq!(g.players[0].life, start - 8);
        if start > 8 {
            settle(&mut g);
            assert_eq!(zone(&g, a), Zone::Battlefield);
        }
    }
}

#[test]
fn avacyns_judgment_divides_two_or_x() {
    let mut g = game_n(4);
    let bait = put(&mut g, 1, "Grizzly Bears");
    let dreadmaw = put(&mut g, 3, "Colossal Dreadmaw");
    // From hand: 2 damage, so no more than two targets.
    let c = hand(&mut g, 0, "Avacyn's Judgment");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    act(&mut g, Action::Target(at(dreadmaw)));
    assert!(object_targets(&g).is_empty(), "each target needs at least 1");
    settle(&mut g);
    assert_eq!(g.players[2].life, 39);
    assert_eq!(g.obj(dreadmaw).damage, 1);
    // Madness {X}{R}, X = 4.
    let c = hand(&mut g, 0, "Avacyn's Judgment");
    discard(&mut g, c, bait);
    assert!(window(&g));
    let lands = tapped_lands(&g, 0);
    act(&mut g, Action::CastAlternative(c));
    assert!(matches!(g.decision, Some(Decision::ChooseCastX { .. })));
    act(&mut g, Action::Amount(4));
    act(&mut g, Action::Target(Target::Player(2)));
    act(&mut g, Action::Target(at(dreadmaw)));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::No);
    assert!(matches!(g.pending, Pending::Divide(0)));
    let l = g.legal_actions();
    assert_eq!(l, vec![Action::Amount(1), Action::Amount(2)]);
    act(&mut g, Action::Amount(1));
    act(&mut g, Action::Amount(2));
    assert_eq!(tapped_lands(&g, 0) - lands, 5);
    settle(&mut g);
    assert_eq!(g.players[2].life, 38);
    assert_eq!(g.players[1].life, 39);
    assert_eq!(g.obj(dreadmaw).damage, 3);
}

#[test]
fn avacyns_judgment_may_be_cast_with_x_zero() {
    let mut g = game2();
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Avacyn's Judgment");
    discard(&mut g, c, bait);
    act(&mut g, Action::CastAlternative(c));
    act(&mut g, Action::Amount(0));
    let l = g.legal_actions();
    assert!(
        !l.iter().any(|a| matches!(a, Action::Target(_))),
        "no damage to divide"
    );
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40]);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn from_under_the_floorboards_makes_three_or_x() {
    let mut g = game2();
    let c = hand(&mut g, 0, "From Under the Floorboards");
    cast_with(&mut g, c, first);
    let zombies = tokens(&g, 0, "Zombie");
    assert_eq!(zombies.len(), 3);
    assert!(zombies.iter().all(|&z| g.obj(z).tapped));
    assert_eq!(life(&g), vec![43, 40]);
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "From Under the Floorboards");
    discard(&mut g, c, bait);
    act(&mut g, Action::CastAlternative(c));
    act(&mut g, Action::Amount(4));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 7);
    assert_eq!(life(&g), vec![47, 40]);
}

#[test]
fn grave_scrabbler_returns_a_card_only_for_madness() {
    let mut g = game_n(4);
    let card = graveyard(&mut g, 2, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Grave Scrabbler");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(zone(&g, card), Zone::Graveyard, "its madness cost wasn't paid");
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Grave Scrabbler");
    discard(&mut g, c, bait);
    act(&mut g, Action::CastAlternative(c));
    let mut aim = pick(vec![at(card)]);
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            aim(g)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, card), Zone::Hand);
    assert!(g.players[2].hand.contains(&card), "its owner's hand");
}

#[test]
fn falkenrath_gorger_gives_your_vampire_cards_madness() {
    // No Gorger, an opponent's, yours; and a card that isn't a Vampire.
    for (gorger, name, yes) in [
        (None, "Vampire Nighthawk", false),
        (Some(2), "Vampire Nighthawk", false),
        (Some(0), "Vampire Nighthawk", true),
        (Some(0), "Grizzly Bears", false),
    ] {
        let mut g = game_n(4);
        if let Some(q) = gorger {
            put(&mut g, q, "Falkenrath Gorger");
        }
        let bait = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        discard(&mut g, c, bait);
        assert_eq!(window(&g), yes, "{gorger:?} {name}");
        if !yes {
            assert_eq!(zone(&g, c), Zone::Graveyard);
            continue;
        }
        assert_eq!(zone(&g, c), Zone::Exile);
        let mut pass = g.clone();
        act(&mut pass, Action::PassPriority);
        assert_eq!(zone(&pass, c), Zone::Graveyard, "not cast");
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(c));
        assert_eq!(tapped_lands(&g, 0) - lands, 3, "its mana cost");
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!(g.players[0].life, 40, "and nothing else");
    }
}

#[test]
fn falkenrath_gorger_and_a_vampire_with_madness_of_its_own() {
    // Stromkirk Occultist {2}{R}, madness {1}{R}.
    for (answer, mana) in [(0, 2), (1, 3)] {
        let mut g = game2();
        put(&mut g, 0, "Falkenrath Gorger");
        let bait = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Stromkirk Occultist");
        discard(&mut g, c, bait);
        assert_eq!(asked(&g), W4cPicksAsk::WhichMadnessCost(c));
        act(&mut g, Action::Mode(answer));
        assert!(window(&g));
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(c));
        assert_eq!(tapped_lands(&g, 0) - lands, mana);
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Battlefield);
    }
}

#[test]
fn a_vampire_cast_with_falkenrath_gorgers_madness_isnt_warped() {
    // Susurian Voidborn {2}{B}, warp {B}: it stays, for its whole mana cost.
    let mut g = game2();
    put(&mut g, 0, "Falkenrath Gorger");
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Susurian Voidborn");
    discard(&mut g, c, bait);
    let lands = tapped_lands(&g, 0);
    act(&mut g, Action::CastAlternative(c));
    assert_eq!(tapped_lands(&g, 0) - lands, 3);
    settle(&mut g);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(g.players[0].life, 40);
}

#[test]
fn anje_falkenrath_untaps_for_a_card_with_madness() {
    let mut g = game2();
    let anje = put(&mut g, 0, "Anje Falkenrath");
    let plain = hand(&mut g, 0, "Grizzly Bears");
    let mad = hand(&mut g, 0, "Stromkirk Occultist");
    act(&mut g, Action::ActivateWith(anje, 0, mad));
    let mut guard = 0;
    while !window(&g) {
        guard += 1;
        assert!(guard < 50);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g), // the order of the two triggers
        };
        act(&mut g, a);
    }
    act(&mut g, Action::PassPriority); // not cast
    settle(&mut g);
    assert!(!g.obj(anje).tapped, "it has madness");
    act(&mut g, Action::ActivateWith(anje, 0, plain));
    settle(&mut g);
    assert!(g.obj(anje).tapped);
}

#[test]
fn plain_madness_is_as_before() {
    // Without this lane's cards its hooks are off; with one, a card with plain madness is unchanged.
    for with in [false, true] {
        let mut g = game2();
        if with {
            put(&mut g, 0, "Falkenrath Gorger");
        }
        assert_eq!(g.w4cpicks.on, with);
        let bait = put(&mut g, 1, "Grizzly Bears");
        let other = put(&mut g, 1, "Llanowar Elves");
        let c = hand(&mut g, 0, "Dark Withering");
        discard(&mut g, c, bait);
        assert!(window(&g));
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(c));
        act(&mut g, Action::Target(at(other)));
        assert_eq!(tapped_lands(&g, 0) - lands, 1, "madness {{B}}");
        settle(&mut g);
        assert_eq!(zone(&g, other), Zone::Graveyard);
        assert_eq!(life(&g), vec![40, 40]);
    }
}

// ---- a new object, a copy, and players who leave ----

/// Passes priority until nothing is left on the stack or somebody is asked something.
fn pass_until_asked(g: &mut Game) {
    let mut guard = 0;
    while (!g.items.is_empty() || !g.triggered.is_empty()) && matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn from_under_the_floorboards_forgets_its_madness_cost_in_the_graveyard() {
    // Cast for madness with X = 1, then from the graveyard with Snapcaster Mage's flashback: three and 3.
    let mut g = game_with(4, 10);
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "From Under the Floorboards");
    discard(&mut g, c, bait);
    act(&mut g, Action::CastAlternative(c));
    act(&mut g, Action::Amount(1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    assert_eq!(life(&g), vec![41, 40, 40, 40]);
    let snap = hand(&mut g, 0, "Snapcaster Mage");
    cast_with(&mut g, snap, pick(vec![at(c)]));
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 4);
    assert_eq!(life(&g), vec![44, 40, 40, 40]);
}

#[test]
fn grave_scrabbler_forgets_its_madness_cost_once_countered() {
    // Cast for madness, countered, then put onto the battlefield: a new object (CR 400.7).
    let mut g = game_with(4, 10);
    let card = graveyard(&mut g, 2, "Colossal Dreadmaw");
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Grave Scrabbler");
    discard(&mut g, c, bait);
    act(&mut g, Action::CastAlternative(c));
    let counter = hand(&mut g, 0, "Counterspell");
    cast_with(&mut g, counter, pick(vec![at(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    let r = hand(&mut g, 0, "Reanimate");
    let mut aim = pick(vec![at(c), at(card)]);
    cast_with(&mut g, r, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            aim(g)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(zone(&g, card), Zone::Graveyard, "no madness cost was paid");
}

#[test]
fn a_copy_of_avacyns_judgment_divides_x_as_well() {
    // Madness with X = 4, all to seat 2; the copy's 4 among seats 1, 2 and 3 (CR 707.10).
    let mut g = game_with(4, 10);
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Avacyn's Judgment");
    discard(&mut g, c, bait);
    act(&mut g, Action::CastAlternative(c));
    act(&mut g, Action::Amount(4));
    act(&mut g, Action::Target(Target::Player(2)));
    act(&mut g, Action::No);
    while matches!(g.pending, Pending::Divide(_)) {
        let a = *g.legal_actions().last().expect("an amount");
        act(&mut g, a);
    }
    let copy = hand(&mut g, 0, "Reverberate");
    act(&mut g, Action::Cast(copy));
    act(&mut g, Action::Target(at(c)));
    pass_until_asked(&mut g);
    assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{:?}", g.pending);
    for q in [1, 2, 3] {
        assert!(can(&g, Action::Target(Target::Player(q))), "seat {q}");
        act(&mut g, Action::Target(Target::Player(q)));
    }
    run(&mut g, no_or_first);
    let lost: Vec<i32> = life(&g).iter().map(|l| 40 - l).collect();
    assert_eq!(lost.iter().sum::<i32>(), 8, "{lost:?}");
    assert!(
        lost[0] == 0 && lost[1] >= 1 && lost[2] >= 5 && lost[3] >= 1,
        "{lost:?}"
    );
}

/// Grime Gorger attacks seat 2; its trigger is on the stack. Seats 1 and 3 have cards too. Returns it,
/// seat 2's cards and the others'.
fn gorger_attacks(g: &mut Game) -> (ObjId, Vec<ObjId>, Vec<ObjId>) {
    let gg = put(g, 0, "Grime Gorger");
    let theirs = ["Grizzly Bears", "Sol Ring"].map(|n| graveyard(g, 2, n)).to_vec();
    let others = vec![graveyard(g, 1, "Divination"), graveyard(g, 3, "Lightning Bolt")];
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::AttackPlayer(gg, 2));
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    assert!(!g.items.is_empty() || !g.triggered.is_empty(), "it triggered");
    (gg, theirs, others)
}

#[test]
fn grime_gorger_exiles_nothing_once_the_defending_player_has_left() {
    // CR 508.5: "defending player" stays the one it attacked. They leave with the trigger on the stack,
    // or with one card chosen.
    for choosing in [false, true] {
        let mut g = multi(4);
        let (gg, theirs, others) = gorger_attacks(&mut g);
        if choosing {
            until_asked(&mut g);
            assert_eq!(offered(&g), theirs);
            act(&mut g, Action::Pick(theirs[0]));
            assert_eq!(offered(&g), vec![theirs[1]]);
        }
        g.concede(2);
        if choosing {
            assert_eq!(offered(&g), vec![], "nobody else's graveyard");
        }
        settle(&mut g);
        for &x in &others {
            assert_eq!(zone(&g, x), Zone::Graveyard, "{}", g.def_of(x).name);
        }
        assert_eq!(g.obj(gg).counters, 0, "choosing: {choosing}");
    }
}

#[test]
fn shadowgrange_archfiends_sacrifices_go_on_without_its_controller() {
    // CR 608.2m: it has started to resolve, so it resolves fully; only the life has nobody to go to.
    let mut g = game_n(4);
    let hawk = put(&mut g, 1, "Vampire Nighthawk");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let elves = [0, 1].map(|_| put(&mut g, 3, "Llanowar Elves"));
    let a = hand(&mut g, 0, "Shadowgrange Archfiend");
    act(&mut g, Action::Cast(a));
    until_asked(&mut g);
    assert_eq!(g.pending, Pending::Decide(1));
    g.concede(0);
    assert_eq!(g.pending, Pending::Decide(1), "still seat 1's choice");
    act(&mut g, Action::Pick(hawk));
    assert_eq!(g.pending, Pending::Decide(3), "and seat 3 still chooses");
    assert_eq!(offered(&g), elves.to_vec());
    act(&mut g, Action::Pick(elves[1]));
    settle(&mut g);
    for (x, z) in [
        (hawk, Zone::Graveyard),
        (bears, Zone::Battlefield),
        (angel, Zone::Graveyard),
        (elves[0], Zone::Battlefield),
        (elves[1], Zone::Graveyard),
    ] {
        assert_eq!(zone(&g, x), z, "{}", g.def_of(x).name);
    }
    assert_eq!(life(&g)[1..], [40, 40, 40]);
}
