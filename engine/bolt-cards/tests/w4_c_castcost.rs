//! Cards push 4, core lane castcost: more extra and other costs of casting a spell. Scripts in
//! src/scripts/w4_c_castcost.rs; the rules are bolt-core game/w4c_castcost.rs. Helpers copied from
//! tests/w4_c_addcost.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, W4cAddcostAsk, Zone,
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as the commander of players 0 and 2.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any way to cast `c` is offered.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(a, Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastFlashback(x)
            | Action::CastAlternative(x) | Action::CastModal(x, _) | Action::CastX(x, _) | Action::CastOmen(x) if *x == c)
    })
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly `n` untapped lands of each basic type.
fn leave_each(g: &mut Game, p: usize, n: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for (i, x) in named(g, p, land).into_iter().enumerate() {
            g.objects[x.0 as usize].tapped = i >= n;
        }
    }
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// What this lane asks now, if it does.
fn asked(g: &Game) -> Option<W4cAddcostAsk> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cAddcostPick(k),
            ..
        }) => Some(*k),
        _ => None,
    }
}

/// Answers `targets` in order as targets are asked for, and `picks` in order for this lane's
/// questions; stops choosing targets when they run out.
fn answers<'a>(targets: &'a [Target], picks: &'a [ObjId]) -> impl FnMut(&Game) -> Action + 'a {
    let (mut targets, mut picks) = (targets.iter().copied(), picks.iter().copied());
    move |g: &Game| {
        if asked(g).is_some() {
            return Action::Pick(picks.next().expect("an object to pick"));
        }
        if let Pending::ChooseTarget(_) = g.pending {
            return targets.next().map_or(Action::No, Action::Target);
        }
        yes_or_first(g)
    }
}

/// Declares `attacks` (attacker, player attacked) and stops with priority once blocks are declared.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let multi = Action::AttackPlayer(a, q);
        let a = if can(g, multi) { multi } else { Action::Attack(a) };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Plays on to the second main phase with no blocks, answering with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes, with no blocks, to `p`'s priority in the declare blockers step.
fn to_blocks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(p) && g.items.is_empty()
    });
}

// Parked:
// Adipose Offspring: [needs:token=2/2 white Alien creature] emerge is here
// Formless Genesis: [needs:token=X/X colorless Shapeshifter creature with changeling and deathtouch] retrace exists
#[test]
fn supported_cards() {
    for name in bolt_cards::scripts::W4_C_CASTCOST_SCRIPTED {
        supported(name);
    }
}

/// Answers this lane's `Pick`s from `picks` and everything else with `f`.
fn picks_then<'a>(
    picks: &'a [ObjId],
    mut f: impl FnMut(&Game) -> Action + 'a,
) -> impl FnMut(&Game) -> Action + 'a {
    let mut picks = picks.iter().copied();
    move |g: &Game| match asked(g) {
        Some(_) => Action::Pick(picks.next().expect("an object to pick")),
        None => f(g),
    }
}

// ---------------------------------------------------------------- objects

#[test]
fn elder_deep_fiend_emerges_for_less_and_taps_four() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Elder Deep-Fiend");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (0..4).map(|_| put(&mut g, 1, "Sol Ring")).collect();
    let land = named(&g, 0, "Forest")[0];
    assert!(can(&g, Action::Cast(card)) && can(&g, Action::CastWith(card, bear)));
    assert!(!can(&g, Action::CastWith(card, land)), "a creature");
    act(&mut g, Action::CastWith(card, bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(tapped_lands(&g, 0), 5, "{{5}}{{U}}{{U}} less the Bears' 2");
    let want: Vec<Target> = theirs.iter().map(|&x| obj(x)).collect();
    run(&mut g, answers(&want, &[]));
    assert!(theirs.iter().all(|&x| g.obj(x).tapped));
    assert_eq!(zone(&g, card), Zone::Battlefield);
}

#[test]
fn elder_deep_fiend_emerge_keeps_its_colored_mana() {
    // CR 702.119a: only the generic part is reduced.
    let mut g = game2();
    let card = hand(&mut g, 0, "Elder Deep-Fiend");
    let big = put(&mut g, 0, "Elder Deep-Fiend");
    leave_each(&mut g, 0, 0);
    let islands = named(&g, 0, "Island");
    g.objects[islands[0].0 as usize].tapped = false;
    assert!(!castable(&g, card));
    g.objects[islands[1].0 as usize].tapped = false;
    act(&mut g, Action::CastWith(card, big));
    settle(&mut g);
    assert_eq!(
        (zone(&g, card), zone(&g, big)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn scourge_of_nel_toth_costs_two_creatures_from_the_graveyard() {
    let mut g = game2();
    let card = graveyard(&mut g, 0, "Scourge of Nel Toth");
    let way = Action::CastFromGraveyardAs(card, bolt_core::W3CE_WAY);
    let a = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, way), "one creature isn't enough");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, way);
    let mut left = vec![a, c];
    let mut guard = 0;
    while zone(&g, card) != Zone::Battlefield {
        guard += 1;
        assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
        let x = if asked(&g) == Some(W4cAddcostAsk::Sacrifice) {
            Action::Pick(left.remove(0))
        } else if can(&g, Action::Cast(card)) {
            Action::Cast(card)
        } else {
            Action::PassPriority
        };
        act(&mut g, x);
    }
    assert_eq!(
        [a, b, c].map(|x| zone(&g, x)),
        [Zone::Graveyard, Zone::Battlefield, Zone::Graveyard]
    );
    assert_eq!(tapped_lands(&g, 0), 2, "{{B}}{{B}}");
}

#[test]
fn hierophant_bio_titan_costs_two_less_for_each_counter() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Hierophant Bio-Titan");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 3;
    g.objects[b.0 as usize].counters = 1;
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(card)) && l.contains(&Action::CastX(card, 4)));
    assert!(!l.contains(&Action::CastX(card, 5)));
    act(&mut g, Action::CastX(card, 3));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::RemoveCounter));
    run(&mut g, picks_then(&[a, b, a], first));
    assert_eq!((counters(&g, a), counters(&g, b)), (1, 0));
    assert_eq!(tapped_lands(&g, 0), 6, "{{10}}{{G}}{{G}} less {{6}}");
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert_eq!(counters(&g, card), 0);
}

#[test]
fn hierophant_bio_titan_isnt_blocked_by_small_creatures() {
    let mut g = game2();
    let titan = put(&mut g, 0, "Hierophant Bio-Titan");
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    assert!(g.keywords(titan).has(Keywords::REACH) && g.keywords(titan).has(Keywords::VIGILANCE));
    attack(&mut g, &[(titan, 1)]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let blocks = format!("{:?}", g.legal_actions());
    assert!(blocks.contains(&format!("{big:?}")), "{blocks}");
    assert!(!blocks.contains(&format!("{small:?}")), "{blocks}");
}

#[test]
fn hierophant_bio_titan_wards_two() {
    let mut g = game2();
    let titan = put(&mut g, 0, "Hierophant Bio-Titan");
    turn_of(&mut g, 4, 1);
    leave_each(&mut g, 1, 0);
    let plains = named(&g, 1, "Plains");
    g.objects[plains[0].0 as usize].tapped = false;
    let swords = hand(&mut g, 1, "Swords to Plowshares");
    act(&mut g, Action::Cast(swords));
    run(&mut g, pick(vec![obj(titan)]));
    assert_eq!(
        (zone(&g, titan), zone(&g, swords)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn tegwylls_scouring_taps_three_fliers_for_flash() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Tegwyll's Scouring");
        assert!(
            can(&g, Action::Cast(card)) && !can(&g, Action::CastKicked(card)),
            "a main phase"
        );
        turn_of(&mut g, 3 + q as u32, q);
        let fliers: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Serra Angel")).collect();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        assert!(!castable(&g, card), "two fliers");
        let more: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Serra Angel")).collect();
        assert!(!can(&g, Action::Cast(card)));
        act(&mut g, Action::CastKicked(card));
        assert_eq!(asked(&g), Some(W4cAddcostAsk::Tap));
        assert!(!can(&g, Action::Pick(bear)));
        for x in [fliers[0], fliers[1], more[1]] {
            act(&mut g, Action::Pick(x));
        }
        assert_eq!(
            [fliers[0], fliers[1], more[0], more[1]].map(|x| g.obj(x).tapped),
            [true, true, false, true]
        );
        assert_eq!(tapped_lands(&g, 0), 6);
        settle(&mut g);
        assert!([fliers[0], more[0], bear, theirs]
            .iter()
            .all(|&x| zone(&g, x) == Zone::Graveyard));
        let made = tokens(&g, 0, "Faerie Rogue");
        assert_eq!(made.len(), 3);
        assert!(g.keywords(made[0]).has(Keywords::FLYING));
    }
}

#[test]
fn exterminate_is_copied_for_each_dalek_tapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Exterminate!");
        let daleks: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Dalek Drone")).collect();
        put(&mut g, 0, "Grizzly Bears");
        let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, q, "Serra Angel")).collect();
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(card)) && l.contains(&Action::CastX(card, 3)));
        assert!(!l.contains(&Action::CastX(card, 4)), "only Daleks");
        act(&mut g, Action::CastX(card, 2));
        for x in [daleks[0], daleks[2]] {
            act(&mut g, Action::Pick(x));
        }
        act(&mut g, Action::Target(obj(theirs[0])));
        assert_eq!([0, 1, 2].map(|i| g.obj(daleks[i]).tapped), [true, false, true]);
        assert_eq!(tapped_lands(&g, 0), 3);
        // Each copy is given another target.
        let mut next = vec![theirs[1], theirs[2]];
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let Some(i) = next.iter().position(|&x| l.contains(&Action::Target(obj(x)))) {
                return Action::Target(obj(next.remove(i)));
            }
            yes_or_first(g)
        });
        assert!(
            theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard),
            "{n} seats"
        );
        assert_eq!(life(&g)[q], 40 - 9);
        assert_eq!(life(&g)[0], 40);
    }
}

#[test]
fn exterminate_without_replicate_makes_no_copy() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Exterminate!");
    let dalek = put(&mut g, 0, "Dalek Drone");
    let a = put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Cast(card));
    act(&mut g, Action::Target(obj(a)));
    assert_eq!(g.items.len(), 1, "no replicate trigger");
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Battlefield));
    assert_eq!((life(&g)[1], g.obj(dalek).tapped), (37, false));
}

#[test]
fn lunar_hatchling_escapes_for_a_land_and_five_cards() {
    let mut g = game2();
    let card = graveyard(&mut g, 0, "Lunar Hatchling");
    let others: Vec<ObjId> = (0..4).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
    assert!(!castable(&g, card), "four other cards");
    let fifth = graveyard(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let land = named(&g, 0, "Plains")[0];
    act(&mut g, Action::CastAlternative(card));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::ExilePermanent));
    assert!(!can(&g, Action::Pick(bear)), "a land");
    run(&mut g, picks_then(&[land], first));
    assert_eq!((zone(&g, card), zone(&g, land)), (Zone::Battlefield, Zone::Exile));
    assert!(others.iter().chain([&fifth]).all(|&x| zone(&g, x) == Zone::Exile));
}

#[test]
fn lunar_hatchling_can_exile_a_land_it_tapped() {
    // CR 601.2g: mana first, then the rest of the cost.
    let mut g = game2();
    let card = graveyard(&mut g, 0, "Lunar Hatchling");
    for _ in 0..5 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    leave_each(&mut g, 0, 1);
    let island = named(&g, 0, "Island")[0];
    let forest = named(&g, 0, "Forest")[1];
    g.objects[forest.0 as usize].tapped = false; // six lands: all of them for {4}{G}{U}
    act(&mut g, Action::CastAlternative(card));
    run(&mut g, picks_then(&[island], first));
    assert_eq!(
        (zone(&g, card), zone(&g, island)),
        (Zone::Battlefield, Zone::Exile)
    );
}

#[test]
fn lunar_hatchling_cycles_for_a_basic_land() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Lunar Hatchling");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(card, 0));
    settle(&mut g);
    assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Graveyard, 2));
    assert_eq!(g.players[0].hand.len(), before, "one card for the other");
}

#[test]
fn ultimate_nullification_exiles_everything_and_goes_under_the_library() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Ultimate Nullification");
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert!(!castable(&g, card), "no legendary creature");
        let legend = put(&mut g, 0, "Captain Sisay");
        let theirs = put(&mut g, q, "Serra Angel");
        let ring = put(&mut g, q, "Sol Ring");
        let mine = graveyard(&mut g, 0, "Sol Ring");
        let dead = graveyard(&mut g, q, "Grizzly Bears");
        assert!(!can(&g, Action::CastWith(card, bear)));
        act(&mut g, Action::CastWith(card, legend));
        assert_eq!(zone(&g, legend), Zone::Graveyard);
        settle(&mut g);
        assert!([bear, legend, theirs, mine, dead]
            .iter()
            .all(|&x| zone(&g, x) == Zone::Exile));
        assert_eq!(
            (zone(&g, ring), zone(&g, card)),
            (Zone::Battlefield, Zone::Library)
        );
        assert_eq!(g.players[0].library.first(), Some(&card), "the bottom");
        assert!((0..n).all(|p| g.players[p].graveyard.is_empty()));
    }
}

// ---------------------------------------------------------------- a card revealed

#[test]
fn disaster_radius_deals_the_revealed_cards_mana_value() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Disaster Radius");
        hand(&mut g, 0, "Sol Ring");
        assert!(!castable(&g, card), "no creature card");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        let angel = hand(&mut g, 0, "Serra Angel");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let small = put(&mut g, q, "Grizzly Bears");
        let big = put(&mut g, q, "Hierophant Bio-Titan");
        let other = put(&mut g, n - 1, "Serra Angel");
        assert!(can(&g, Action::CastWith(card, bear)));
        act(&mut g, Action::CastWith(card, angel));
        settle(&mut g);
        assert_eq!(
            [bear, angel].map(|x| zone(&g, x)),
            [Zone::Hand, Zone::Hand],
            "only shown"
        );
        assert_eq!(
            (zone(&g, mine), zone(&g, small)),
            (Zone::Battlefield, Zone::Graveyard)
        );
        assert_eq!(
            (zone(&g, other), zone(&g, big)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(g.obj(big).damage, 5);
    }
}

#[test]
fn orator_of_ojutai_draws_for_a_dragon_shown_or_controlled() {
    for (shown, controlled, drawn) in [(true, false, 1), (false, true, 1), (false, false, 0)] {
        let mut g = game2();
        let card = hand(&mut g, 0, "Orator of Ojutai");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        let dragon = hand(&mut g, 0, "Shivan Dragon");
        if controlled {
            put(&mut g, 0, "Shivan Dragon");
        }
        assert!(!can(&g, Action::CastWith(card, bear)));
        let before = g.players[0].hand.len();
        act(
            &mut g,
            if shown {
                Action::CastWith(card, dragon)
            } else {
                Action::Cast(card)
            },
        );
        if controlled {
            // CR 608.2: only as it was cast matters.
            let x = named(&g, 0, "Shivan Dragon")[0];
            g.objects[x.0 as usize].damage = 99;
        }
        settle(&mut g);
        assert_eq!(
            (zone(&g, card), zone(&g, dragon)),
            (Zone::Battlefield, Zone::Hand)
        );
        assert_eq!(
            g.players[0].hand.len(),
            before - 1 + drawn,
            "{shown} {controlled}"
        );
    }
}

// ---------------------------------------------------------------- mana

#[test]
fn taj_nar_swordsmith_pays_x_for_an_equipment() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Taj-Nar Swordsmith");
    let axe = g.add_card(0, cid("Bonesplitter"), Zone::Library);
    let hammer = g.add_card(0, cid("Loxodon Warhammer"), Zone::Library);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    act(&mut g, Action::Cast(card));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if asked(g) == Some(W4cAddcostAsk::PayX) {
            assert!(can(g, Action::No) && can(g, Action::Amount(21)) && !can(g, Action::Amount(22)));
            return Action::Amount(2);
        }
        offered = g.legal_actions();
        yes_or_first(g)
    });
    let offered = format!("{offered:?}");
    assert!(
        !offered.contains(&format!("{hammer:?}")) && !offered.contains(&format!("{ring:?}")),
        "{offered}"
    );
    assert_eq!(
        (zone(&g, axe), zone(&g, hammer)),
        (Zone::Battlefield, Zone::Library)
    );
    assert_eq!(tapped_lands(&g, 0), 4 + 2);
}

#[test]
fn taj_nar_swordsmith_may_decline() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Taj-Nar Swordsmith");
    let axe = g.add_card(0, cid("Bonesplitter"), Zone::Library);
    cast_with(&mut g, card, no_or_first);
    assert_eq!(
        (zone(&g, card), zone(&g, axe)),
        (Zone::Battlefield, Zone::Library)
    );
    assert_eq!(tapped_lands(&g, 0), 4);
}

#[test]
fn stormscape_battlemage_with_either_kicker_or_both() {
    for (kicks, lands, gained, dies) in [
        (0, 3, 0, false),
        (1, 4, 3, false),
        (2, 6, 0, true),
        (3, 7, 3, true),
    ] {
        let mut g = game2();
        let card = hand(&mut g, 0, "Stormscape Battlemage");
        let angel = put(&mut g, 1, "Serra Angel");
        let black = put(&mut g, 1, "Dalek Squadron");
        act(&mut g, Action::Cast(card));
        assert_eq!(asked(&g), Some(W4cAddcostAsk::Kickers));
        assert_eq!(g.legal_actions(), (0..4).map(Action::Mode).collect::<Vec<_>>());
        act(&mut g, Action::Mode(kicks));
        assert_eq!(tapped_lands(&g, 0), lands);
        run(&mut g, |g| {
            assert!(!object_targets(g).contains(&black), "nonblack");
            pick(vec![obj(angel)])(g)
        });
        assert_eq!(life(&g)[0], 40 + gained);
        assert_eq!(zone(&g, angel) == Zone::Graveyard, dies, "kickers {kicks}");
        assert_eq!(g.obj(card).kicked, kicks > 0);
    }
}

#[test]
fn stormscape_battlemage_offers_only_the_kickers_it_can_pay() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Stormscape Battlemage");
    leave_each(&mut g, 0, 1);
    // {2}{U} and {W}: four of the five lands. {2}{B} would make six.
    act(&mut g, Action::Cast(card));
    assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
    act(&mut g, Action::Mode(1));
    settle(&mut g);
    assert_eq!((life(&g)[0], zone(&g, card)), (43, Zone::Battlefield));
}

#[test]
fn street_spasm_hits_one_creature_or_all_of_theirs() {
    for n in [2, 4] {
        let setup = || {
            let mut g = multi(n);
            let q = if n == 4 { 2 } else { 1 };
            let card = hand(&mut g, 0, "Street Spasm");
            let mine = put(&mut g, 0, "Grizzly Bears");
            let bear = put(&mut g, q, "Grizzly Bears");
            let angel = put(&mut g, q, "Serra Angel");
            let last = put(&mut g, n - 1, "Grizzly Bears");
            (g, card, mine, bear, angel, last)
        };
        let (mut g, card, _, bear, _, last) = setup();
        act(&mut g, Action::CastX(card, 2));
        let mut offered = object_targets(&g);
        offered.sort();
        let mut want = vec![bear, last];
        want.sort();
        assert_eq!(offered, want, "no flying, not yours");
        act(&mut g, Action::Target(obj(bear)));
        assert_eq!(tapped_lands(&g, 0), 3);
        settle(&mut g);
        assert_eq!(
            (zone(&g, bear), zone(&g, last)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        // Overloaded: {X}{X}{R}{R}.
        let (mut g, card, mine, bear, angel, last) = setup();
        act(&mut g, Action::CastAlternative(card));
        assert!(matches!(g.decision, Some(Decision::ChooseCastX { .. })));
        assert!(
            can(&g, Action::Amount(11)) && !can(&g, Action::Amount(12)),
            "25 lands, two of them for {{R}}{{R}}"
        );
        act(&mut g, Action::Amount(2));
        assert_eq!(tapped_lands(&g, 0), 6);
        settle(&mut g);
        assert_eq!(
            [mine, bear, angel, last].map(|x| zone(&g, x)),
            [
                Zone::Battlefield,
                Zone::Graveyard,
                Zone::Battlefield,
                Zone::Graveyard
            ]
        );
        assert_eq!(g.obj(angel).damage, 0);
    }
}

#[test]
fn cobra_trap_costs_one_after_an_opponent_destroys_a_noncreature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Cobra Trap");
        let ring = put(&mut g, 0, "Sol Ring");
        let other = put(&mut g, 0, "Mind Stone");
        let own = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(own));
        run(&mut g, pick(vec![obj(other)]));
        assert_eq!(zone(&g, other), Zone::Graveyard);
        assert!(
            can(&g, Action::Cast(card)) && !can(&g, Action::CastAlternative(card)),
            "your own spell"
        );
        turn_of(&mut g, 3 + q as u32, q);
        let theirs = hand(&mut g, q, "Disenchant");
        act(&mut g, Action::Cast(theirs));
        run(&mut g, pick(vec![obj(ring)]));
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let before = tapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(card));
        assert_eq!(tapped_lands(&g, 0), before + 1);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Snake").len(), 4);
        // Only that turn.
        let again = hand(&mut g, 0, "Cobra Trap");
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(can(&g, Action::Cast(again)) && !can(&g, Action::CastAlternative(again)));
    }
}

#[test]
fn chorus_of_the_conclave_adds_counters_for_mana() {
    let mut g = game2();
    put(&mut g, 0, "Chorus of the Conclave");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(bear));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::MoreMana));
    assert_eq!(
        g.legal_actions(),
        (0..=23).map(Action::Amount).collect::<Vec<_>>()
    );
    act(&mut g, Action::Amount(3));
    assert_eq!(tapped_lands(&g, 0), 5);
    settle(&mut g);
    assert_eq!((counters(&g, bear), g.power(bear)), (3, 5));
    act(&mut g, Action::Cast(ring));
    assert_eq!(asked(&g), None, "creature spells only");
    settle(&mut g);
    let plain = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(plain));
    act(&mut g, Action::Amount(0));
    settle(&mut g);
    assert_eq!((zone(&g, plain), counters(&g, plain)), (Zone::Battlefield, 0));
}

#[test]
fn chorus_of_the_conclave_is_its_controllers_only() {
    let mut g = game2();
    put(&mut g, 1, "Chorus of the Conclave");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    assert_eq!(asked(&g), None);
}

#[test]
fn strength_of_the_tajuru_kicks_once_for_each_other_target() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Strength of the Tajuru");
    let mine: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    act(&mut g, Action::CastX(card, 2));
    assert_eq!(
        g.legal_actions(),
        (0..=2).map(Action::Amount).collect::<Vec<_>>(),
        "three creatures: two kicks at most"
    );
    act(&mut g, Action::Amount(1));
    act(&mut g, Action::Target(obj(mine[0])));
    assert!(!can(&g, Action::No), "kicked: another target");
    act(&mut g, Action::Target(obj(mine[2])));
    assert_eq!(tapped_lands(&g, 0), 5);
    settle(&mut g);
    assert_eq!([0, 1, 2].map(|i| counters(&g, mine[i])), [2, 0, 2]);
}

// ---------------------------------------------------------------- life

#[test]
fn marshland_bloodcaster_pays_life_for_the_next_spell() {
    let mut g = game2();
    let caster = put(&mut g, 0, "Marshland Bloodcaster");
    let angel = hand(&mut g, 0, "Serra Angel");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(caster, 0));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 2);
    act(&mut g, Action::Cast(angel));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::LifeInstead));
    act(&mut g, Action::Yes);
    assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (35, 2));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    act(&mut g, Action::Cast(bear));
    assert_eq!(asked(&g), None, "only the next spell");
    assert_eq!(tapped_lands(&g, 0), 4);
}

#[test]
fn marshland_bloodcaster_mana_uses_up_the_next_spell_too() {
    let mut g = game2();
    let caster = put(&mut g, 0, "Marshland Bloodcaster");
    let angel = hand(&mut g, 0, "Serra Angel");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(caster, 0));
    settle(&mut g);
    act(&mut g, Action::Cast(bear));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (40, 4));
    act(&mut g, Action::Cast(angel));
    assert_eq!(asked(&g), None);
}

#[test]
fn marshland_bloodcaster_without_mana_or_life() {
    let mut g = game2();
    let caster = put(&mut g, 0, "Marshland Bloodcaster");
    let angel = hand(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(caster, 0));
    settle(&mut g);
    leave_each(&mut g, 0, 0);
    g.players[0].life = 4;
    assert!(!castable(&g, angel), "CR 119.4: five life");
    g.players[0].life = 6;
    act(&mut g, Action::Cast(angel));
    assert_eq!(asked(&g), None, "life is the only way");
    assert_eq!(life(&g)[0], 1);
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
}

// ---------------------------------------------------------------- an ability's cost

#[test]
fn necropolis_fiend_exiles_x_cards() {
    let mut g = game2();
    let fiend = put(&mut g, 0, "Necropolis Fiend");
    let dead: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
    let angel = put(&mut g, 1, "Serra Angel");
    let xs: Vec<u8> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id, x, .. } if id == fiend => Some(x),
            _ => None,
        })
        .collect();
    assert_eq!(xs.iter().max(), Some(&3), "three cards: {xs:?}");
    let two = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateX { id, x: 2, .. } if *id == fiend))
        .unwrap();
    act(&mut g, two);
    assert_eq!(asked(&g), Some(W4cAddcostAsk::ExileFromGraveyard));
    act(&mut g, Action::Pick(dead[0]));
    act(&mut g, Action::Pick(dead[2]));
    act(&mut g, Action::Target(obj(angel)));
    assert_eq!(
        [0, 1, 2].map(|i| zone(&g, dead[i])),
        [Zone::Exile, Zone::Graveyard, Zone::Exile]
    );
    assert!(g.obj(fiend).tapped);
    assert_eq!(tapped_lands(&g, 0), 2);
    settle(&mut g);
    assert_eq!((g.power(angel), g.toughness(angel)), (2, 2));
}

#[test]
fn necropolis_fiend_delves() {
    let mut g = game2();
    let fiend = hand(&mut g, 0, "Necropolis Fiend");
    for _ in 0..7 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    leave_each(&mut g, 0, 0);
    for x in named(&g, 0, "Swamp").into_iter().take(2) {
        g.objects[x.0 as usize].tapped = false;
    }
    cast_with(&mut g, fiend, |g| *g.legal_actions().last().unwrap());
    assert_eq!(
        (zone(&g, fiend), g.players[0].graveyard.len()),
        (Zone::Battlefield, 0)
    );
}

// ---------------------------------------------------------------- web-slinging

#[test]
fn silk_makes_citizens_and_pumps() {
    let mut g = game2();
    let silk = hand(&mut g, 0, "Silk, Web Weaver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::CastWith(silk, bear)), "a tapped creature");
    tap(&mut g, bear);
    act(&mut g, Action::CastWith(silk, bear));
    settle(&mut g);
    assert_eq!((zone(&g, silk), zone(&g, bear)), (Zone::Battlefield, Zone::Hand));
    assert_eq!(tapped_lands(&g, 0), 3);
    assert!(tokens(&g, 0, "Human Citizen").is_empty(), "not for herself");
    act(&mut g, Action::Cast(bear));
    settle(&mut g);
    let citizen = tokens(&g, 0, "Human Citizen");
    assert_eq!(citizen.len(), 1);
    act(&mut g, Action::Activate(silk, 0));
    settle(&mut g);
    assert_eq!((g.power(silk), g.toughness(silk), g.power(citizen[0])), (5, 7, 3));
    assert!([silk, bear, citizen[0]]
        .iter()
        .all(|&x| g.keywords(x).has(Keywords::VIGILANCE)));
}

// ---------------------------------------------------------------- squad and blitz

#[test]
fn ruthless_radrat_squads_for_four_cards_each() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Ruthless Radrat");
    for _ in 0..9 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(card, 0)) && l.contains(&Action::CastX(card, 2)));
    assert!(!l.contains(&Action::CastX(card, 3)), "nine cards");
    act(&mut g, Action::CastX(card, 2));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::ExileFromGraveyard));
    settle(&mut g);
    assert_eq!((g.players[0].graveyard.len(), tapped_lands(&g, 0)), (1, 3));
    assert_eq!(tokens(&g, 0, "Ruthless Radrat").len(), 2);
    assert!(g.keywords(card).has(Keywords::MENACE));
}

#[test]
fn thrill_kill_disciple_squads_for_mana_and_a_card() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Thrill-Kill Disciple");
    let a = hand(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Sol Ring");
    let held = g.players[0].hand.len();
    act(&mut g, Action::CastX(card, 1));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::Discard));
    assert!(can(&g, Action::Pick(a)) && !can(&g, Action::Pick(card)));
    act(&mut g, Action::Pick(b));
    assert_eq!((zone(&g, b), tapped_lands(&g, 0)), (Zone::Graveyard, 4));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), held - 2);
    let copy = tokens(&g, 0, "Thrill-Kill Disciple");
    assert_eq!(copy.len(), 1);
    g.objects[card.0 as usize].damage = 5;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(
        (zone(&g, card), tokens(&g, 0, "Junk").len()),
        (Zone::Graveyard, 1)
    );
}

// Cap: with Underworld Breach on the battlefield, Sabin isn't offered Breach's own escape: his blitz
// from the graveyard uses the engine's one escape slot.
#[test]
fn sabin_blitzes_from_the_hand_and_the_graveyard() {
    for from_hand in [true, false] {
        let mut g = game2();
        let z = if from_hand { Zone::Hand } else { Zone::Graveyard };
        let card = g.add_card(0, cid("Sabin, Master Monk"), z);
        let held = g.players[0].hand.clone();
        for x in held.into_iter().filter(|&x| x != card) {
            g.players[0].hand.retain(|&c| c != x);
            g.objects[x.0 as usize].zone = Zone::Exile;
            g.exile.push(x);
        }
        assert!(!can(&g, Action::CastAlternative(card)), "nothing to discard");
        assert_eq!(can(&g, Action::Cast(card)), from_hand);
        let fodder = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::CastAlternative(card));
        assert_eq!((zone(&g, fodder), tapped_lands(&g, 0)), (Zone::Graveyard, 4));
        settle(&mut g);
        assert!(g.keywords(card).has(Keywords::HASTE) && g.keywords(card).has(Keywords::DOUBLE_STRIKE));
        let before = g.players[0].hand.len();
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(zone(&g, card), Zone::Graveyard, "sacrificed at the end step");
        assert_eq!(g.players[0].hand.len(), before + 1, "and a card drawn");
    }
}

#[test]
fn skaab_ruinator_exiles_three_creature_cards_from_either_zone() {
    for from_hand in [true, false] {
        let mut g = game2();
        let z = if from_hand { Zone::Hand } else { Zone::Graveyard };
        let card = g.add_card(0, cid("Skaab Ruinator"), z);
        let mut dead: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let way = Action::CastFromGraveyardAs(card, bolt_core::W3CE_WAY);
        assert!(!castable(&g, card) && !can(&g, way), "two creature cards");
        dead.extend((0..2).map(|_| graveyard(&mut g, 0, "Grizzly Bears")));
        if !from_hand {
            act(&mut g, way);
        }
        assert!(!can(&g, Action::Cast(card)) && !can(&g, Action::CastWith(card, ring)));
        act(&mut g, Action::CastWith(card, dead[1]));
        assert_eq!(asked(&g), Some(W4cAddcostAsk::ExileFromGraveyard));
        assert!(!can(&g, Action::Pick(ring)));
        run(&mut g, picks_then(&[dead[0], dead[3]], first));
        assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 3));
        let left = [0, 1, 2, 3].map(|i| zone(&g, dead[i]) == Zone::Graveyard);
        assert_eq!(left, [false, false, true, false]);
    }
}

#[test]
fn wastescape_battlemage_triggers_as_its_cast() {
    for n in [2, 4] {
        for kicks in 0..4 {
            let mut g = multi(n);
            let q = if n == 4 { 2 } else { 1 };
            for _ in 0..2 {
                put(&mut g, 0, "Sol Ring"); // {C}
            }
            let card = hand(&mut g, 0, "Wastescape Battlemage");
            let ring = put(&mut g, q, "Sol Ring");
            let bear = put(&mut g, q, "Grizzly Bears");
            act(&mut g, Action::Cast(card));
            act(&mut g, Action::Mode(kicks));
            let mut guard = 0;
            while g.items.iter().any(|i| i.source != card) || g.items.len() > 1 || !g.triggered.is_empty() {
                guard += 1;
                assert!(guard < 100);
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => pick(vec![obj(ring), obj(bear)])(&g),
                };
                act(&mut g, a);
            }
            assert_eq!(zone(&g, ring) == Zone::Exile, kicks & 1 != 0, "kickers {kicks}");
            assert_eq!(zone(&g, bear) == Zone::Hand, kicks & 2 != 0, "kickers {kicks}");
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Battlefield);
        }
    }
}

// ---------------------------------------------------------------- abilities given to spells

#[test]
fn ashad_gives_the_first_artifact_casualty() {
    let mut g = game2();
    let ashad = put(&mut g, 0, "Ashad, the Lone Cyberman");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let small = put(&mut g, 0, "Llanowar Elves");
    let ring = hand(&mut g, 0, "Sol Ring");
    let next = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::Casualty));
    assert!(can(&g, Action::No) && can(&g, Action::Pick(ashad)) && !can(&g, Action::Pick(small)));
    act(&mut g, Action::Pick(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    settle(&mut g);
    assert_eq!(
        (zone(&g, ring), tokens(&g, 0, "Sol Ring").len()),
        (Zone::Battlefield, 1)
    );
    assert_eq!(counters(&g, ashad), 1);
    act(&mut g, Action::Cast(next));
    assert_eq!(asked(&g), None, "only the first");
}

#[test]
fn ashads_casualty_can_be_declined_and_is_used_up() {
    let mut g = game2();
    let ashad = put(&mut g, 0, "Ashad, the Lone Cyberman");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(bear));
    assert_eq!(asked(&g), None, "not an artifact");
    settle(&mut g);
    act(&mut g, Action::Cast(ring));
    act(&mut g, Action::No);
    settle(&mut g);
    assert!(tokens(&g, 0, "Sol Ring").is_empty());
    assert_eq!(
        (zone(&g, ashad), zone(&g, bear)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn ian_chesterton_replicates_a_saga() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        put(&mut g, 0, "Ian Chesterton");
        let saga = hand(&mut g, 0, "Binding the Old Gods");
        let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, q, "Serra Angel")).collect();
        act(&mut g, Action::Cast(saga));
        assert_eq!(asked(&g), Some(W4cAddcostAsk::Replicate));
        // {2}{B}{G} five times: five Swamps and five Forests.
        assert!(can(&g, Action::Amount(4)) && !can(&g, Action::Amount(5)));
        act(&mut g, Action::Amount(2));
        assert_eq!(tapped_lands(&g, 0), 12);
        let mut left = theirs.clone();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let Some(i) = left.iter().position(|&x| l.contains(&Action::Target(obj(x)))) {
                return Action::Target(obj(left.remove(i)));
            }
            yes_or_first(g)
        });
        assert_eq!(tokens(&g, 0, "Binding the Old Gods").len(), 2);
        assert_eq!(zone(&g, saga), Zone::Battlefield);
        assert!(
            theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard),
            "chapter I three times"
        );
    }
}

#[test]
fn peri_brown_convokes_the_first_historic_spell() {
    let mut g = game2();
    put(&mut g, 0, "Peri Brown");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    let next = hand(&mut g, 0, "Sol Ring");
    let plain = hand(&mut g, 0, "Llanowar Elves");
    leave_each(&mut g, 0, 0);
    assert!(
        can(&g, Action::Cast(ring)) && !can(&g, Action::Cast(plain)),
        "historic only"
    );
    act(&mut g, Action::Cast(ring));
    run(&mut g, |g| {
        if can(g, Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            first(g)
        }
    });
    assert_eq!((zone(&g, ring), g.obj(bear).tapped), (Zone::Battlefield, true));
    tap(&mut g, ring);
    assert!(!can(&g, Action::Cast(next)), "only the first");
}

#[test]
fn peri_brown_doesnt_convoke_a_face_down_spell() {
    // CR 708.2: a face-down spell is a 2/2 creature with no name, supertypes or subtypes: not
    // historic, though Akroma is legendary.
    let mut g = game2();
    put(&mut g, 0, "Peri Brown");
    let bears: Vec<ObjId> = (0..8).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let akroma = hand(&mut g, 0, "Akroma, Angel of Fury");
    leave_each(&mut g, 0, 0);
    let mountains = named(&g, 0, "Mountain");
    for &x in &mountains[..2] {
        g.objects[x.0 as usize].tapped = false;
    }
    assert!(
        !can(&g, Action::CastAlternative(akroma)),
        "two lands and no convoke for {{3}}"
    );
    g.objects[mountains[2].0 as usize].tapped = false;
    assert!(
        can(&g, Action::Cast(akroma)),
        "face up: three {{R}} and five creatures"
    );
    act(&mut g, Action::CastAlternative(akroma));
    settle(&mut g);
    assert!(g.obj(akroma).face_down && zone(&g, akroma) == Zone::Battlefield);
    assert!(bears.iter().all(|&x| !g.obj(x).tapped), "the lands paid");
    // It didn't use up the first historic spell.
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(can(&g, Action::Cast(ring)));
}

#[test]
fn rassilon_exiles_a_card_and_conspires_with_it() {
    let mut g = game2();
    put(&mut g, 0, "Rassilon, the War President");
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let a = put(&mut g, 0, "Goblin Motivator");
    let b = put(&mut g, 0, "Goblin Motivator");
    let green = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    // Turn 4's draw is seat 1's; the Bolt is still on top for seat 0's upkeep.
    turn_of(&mut g, 5, 0);
    assert_eq!((zone(&g, bolt), life(&g)[0]), (Zone::Exile, 38));
    let own = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(own));
    assert_eq!(asked(&g), None, "from hand");
    run(&mut g, pick(vec![Target::Player(1)]));
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::Cast(c) | Action::CastFromGraveyard(c) if *c == bolt))
        .expect("the exiled card");
    act(&mut g, cast);
    assert_eq!(asked(&g), Some(W4cAddcostAsk::Conspire));
    assert!(
        can(&g, Action::No) && !can(&g, Action::Pick(green)),
        "a shared color"
    );
    act(&mut g, Action::Pick(a));
    assert_eq!(g.legal_actions(), [Action::Pick(b)]);
    act(&mut g, Action::Pick(b));
    assert!(g.obj(a).tapped && g.obj(b).tapped && !g.obj(green).tapped);
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 40 - 9);
}

#[test]
fn stormscape_battlemage_copied_keeps_its_kickers() {
    // CR 707.10, 707.10f: the token the copy becomes was kicked the same way.
    let mut g = game2();
    let card = hand(&mut g, 0, "Stormscape Battlemage");
    let copier = hand(&mut g, 0, "See Double");
    act(&mut g, Action::Cast(card));
    act(&mut g, Action::Mode(1));
    act(&mut g, Action::CastModal(copier, 0));
    run(&mut g, pick(vec![obj(card)]));
    assert_eq!(tokens(&g, 0, "Stormscape Battlemage").len(), 1);
    assert_eq!(life(&g)[0], 46);
}

// ---------------------------------------------------------------- a choice of costs, {0}, linked exile

#[test]
fn dusk_mangler_costs_a_creature_a_card_or_life() {
    for n in [2, 4] {
        for way in 0..3 {
            let mut g = multi(n);
            let card = hand(&mut g, 0, "Dusk Mangler");
            let bear = put(&mut g, 0, "Grizzly Bears");
            let ring = hand(&mut g, 0, "Sol Ring");
            for q in 1..n {
                put(&mut g, q, "Serra Angel");
                hand(&mut g, q, "Sol Ring");
            }
            let held: Vec<usize> = (0..n).map(|q| g.players[q].hand.len()).collect();
            let l = g.legal_actions();
            let ways = [
                Action::CastWith(card, bear),
                Action::CastWith(card, ring),
                Action::Cast(card),
            ];
            assert!(ways.iter().all(|a| l.contains(a)), "{l:?}");
            act(&mut g, ways[way]);
            assert_eq!(zone(&g, bear) == Zone::Graveyard, way == 0);
            assert_eq!(zone(&g, ring) == Zone::Graveyard, way == 1);
            assert_eq!(life(&g)[0], if way == 2 { 36 } else { 40 });
            settle(&mut g);
            for q in 1..n {
                assert!(named(&g, q, "Serra Angel").is_empty(), "seat {q} of {n}");
                assert_eq!(g.players[q].hand.len(), held[q] - 1);
                assert_eq!(life(&g)[q], 36);
            }
        }
    }
}

#[test]
fn dusk_mangler_needs_four_life_to_pay_it() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Dusk Mangler");
    let ring = hand(&mut g, 0, "Sol Ring");
    g.players[0].life = 3;
    assert!(
        !can(&g, Action::Cast(card)) && can(&g, Action::CastWith(card, ring)),
        "CR 119.4"
    );
}

#[test]
fn redemptor_dreadnought_grows_by_the_exiled_cards_power() {
    for exiled in [true, false] {
        let mut g = game2();
        let card = hand(&mut g, 0, "Redemptor Dreadnought");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        assert!(can(&g, Action::Cast(card)) && !can(&g, Action::CastWith(card, ring)));
        act(
            &mut g,
            if exiled {
                Action::CastWith(card, angel)
            } else {
                Action::Cast(card)
            },
        );
        settle(&mut g);
        assert_eq!(zone(&g, angel) == Zone::Exile, exiled);
        g.objects[card.0 as usize].since_turn = 0;
        attack(&mut g, &[(card, 1)]);
        to_blocks(&mut g, 0);
        let x = if exiled { 4 } else { 0 };
        assert_eq!((g.power(card), g.toughness(card)), (4 + x, 4 + x));
    }
}

#[test]
fn gorex_costs_less_for_each_creature_card_and_gives_them_back() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Gorex, the Tombshell");
    let dead: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
    graveyard(&mut g, 0, "Sol Ring");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(card)) && l.contains(&Action::CastX(card, 3)));
    assert!(!l.contains(&Action::CastX(card, 4)), "creature cards only");
    act(&mut g, Action::CastX(card, 2));
    run(&mut g, picks_then(&[dead[0], dead[2]], first));
    assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 4));
    assert_eq!(zone(&g, dead[1]), Zone::Graveyard);
    let held = |g: &Game| [0, 2].iter().filter(|&&i| zone(g, dead[i]) == Zone::Hand).count();
    g.objects[card.0 as usize].since_turn = 0;
    attack(&mut g, &[(card, 1)]);
    to_blocks(&mut g, 0);
    assert_eq!(held(&g), 1, "one at random as it attacks");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    run(&mut g, answers(&[Target::Object(card)], &[]));
    assert_eq!(
        (zone(&g, card), held(&g)),
        (Zone::Graveyard, 2),
        "and one as it dies"
    );
}

#[test]
fn rooftop_storm_casts_zombies_for_nothing() {
    let mut g = game2();
    put(&mut g, 0, "Rooftop Storm");
    let zombie = hand(&mut g, 0, "Gorex, the Tombshell");
    let other = hand(&mut g, 0, "Forgotten Creation");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(zombie));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::ZeroInstead));
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!((zone(&g, zombie), tapped_lands(&g, 0)), (Zone::Battlefield, 0));
    act(&mut g, Action::Cast(other));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 4, "you may");
    leave_each(&mut g, 0, 0);
    let last = hand(&mut g, 0, "Forgotten Creation");
    assert!(
        can(&g, Action::Cast(last)) && !can(&g, Action::Cast(bear)),
        "Zombies only"
    );
    act(&mut g, Action::Cast(last));
    assert_eq!(asked(&g), None, "{{0}} is the only way");
    settle(&mut g);
    assert_eq!(zone(&g, last), Zone::Battlefield);
}

#[test]
fn rooftop_storm_leaves_additional_costs_to_pay() {
    // CR 118.9d: Skaab Ruinator's three creature cards are still exiled.
    let mut g = game2();
    put(&mut g, 0, "Rooftop Storm");
    let card = hand(&mut g, 0, "Skaab Ruinator");
    leave_each(&mut g, 0, 0);
    let dead: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
    assert!(!castable(&g, card));
    let third = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastWith(card, third));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert!(dead.iter().chain([&third]).all(|&x| zone(&g, x) == Zone::Exile));
}

#[test]
fn rooftop_storm_casts_gravecrawler_from_the_graveyard() {
    let mut g = game2();
    put(&mut g, 0, "Rooftop Storm");
    let card = graveyard(&mut g, 0, "Gravecrawler");
    assert!(!can(&g, Action::Cast(card)), "no Zombie yet");
    put(&mut g, 0, "Forgotten Creation");
    act(&mut g, Action::Cast(card));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::ZeroInstead));
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 0));
    let second = graveyard(&mut g, 0, "Gravecrawler");
    leave_each(&mut g, 0, 0);
    act(&mut g, Action::Cast(second));
    settle(&mut g);
    assert_eq!(zone(&g, second), Zone::Battlefield, "with no mana at all");
}

#[test]
fn rooftop_storm_works_with_another_cards_permission() {
    // Karador lets you cast it, and names no cost.
    let mut g = game2();
    put(&mut g, 0, "Rooftop Storm");
    put(&mut g, 0, "Karador, Ghost Chieftain");
    let card = graveyard(&mut g, 0, "Forgotten Creation");
    leave_each(&mut g, 0, 0);
    let l = g.legal_actions();
    let way = l
        .iter()
        .find(|a| matches!(a, Action::CastFromGraveyardAs(c, _) if *c == card));
    act(&mut g, *way.expect("cast for {0}"));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Battlefield);
}

// Cap: with Underworld Breach and another permission that isn't the card's own (Karador), Breach's
// escape is told apart only when it's the one way to cast the card.
#[test]
fn rooftop_storm_doesnt_pay_for_an_escape() {
    // CR 118.9a: Underworld Breach's escape is an alternative cost already.
    let mut g = game2();
    put(&mut g, 0, "Rooftop Storm");
    put(&mut g, 0, "Underworld Breach");
    let card = graveyard(&mut g, 0, "Forgotten Creation");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Sol Ring");
    }
    let way = Action::CastFromGraveyard(card);
    assert!(can(&g, way));
    let mut poor = g.clone();
    leave_each(&mut poor, 0, 0);
    assert!(!can(&poor, way));
    act(&mut g, way);
    run(&mut g, |g| {
        assert_eq!(asked(g), None);
        first(g)
    });
    assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 4));
}

// ---------------------------------------------------------------- one card, one cost (CR 601.2h)

/// Discards `p`'s hand without a trace, so that only what the test adds can pay.
fn empty_hand(g: &mut Game, p: usize) {
    for x in std::mem::take(&mut g.players[p].hand) {
        g.objects[x.0 as usize].zone = Zone::Exile;
        g.exile.push(x);
    }
}

/// Leaves `p` only `n` untapped Swamps.
fn leave_swamps(g: &mut Game, p: usize, n: usize) {
    leave_each(g, p, 0);
    for x in named(g, p, "Swamp").into_iter().take(n) {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn most_to_delve(g: &Game) -> Option<u8> {
    match &g.decision {
        Some(Decision::ChooseDelve { max, .. }) => Some(*max),
        _ => None,
    }
}

#[test]
fn a_card_exiled_for_the_spell_isnt_delved_too() {
    // (the spell, its CastX count, the cards it exiles, the lands left to tap with one card delved)
    let cards = [
        ("Gorex, the Tombshell", 2, 2, 3),
        ("Ruthless Radrat", 1, 4, 2),
        ("Redemptor Dreadnought", 0, 1, 4),
        ("Skaab Ruinator", 0, 3, 2),
        ("Soaring Stoneglider", 0, 2, 2),
    ];
    for n in [2, 4] {
        for (name, x, used, lands) in cards {
            let mut g = multi(n);
            put(&mut g, 0, "Teval, Arbiter of Virtue");
            let card = hand(&mut g, 0, name);
            let dead: Vec<ObjId> = (0..used + 2)
                .map(|_| graveyard(&mut g, 0, "Grizzly Bears"))
                .collect();
            let way = if x > 0 {
                Action::CastX(card, x)
            } else {
                Action::CastWith(card, dead[0])
            };
            act(&mut g, way);
            for &d in &dead {
                if asked(&g) == Some(W4cAddcostAsk::ExileFromGraveyard) && can(&g, Action::Pick(d)) {
                    act(&mut g, Action::Pick(d));
                }
            }
            let most = most_to_delve(&g).unwrap_or_else(|| panic!("{name}: {:?}", g.decision));
            assert!(most <= 2, "{name}, {n} seats: {most} of the two cards left");
            act(&mut g, Action::Amount(1));
            assert!(
                dead[..used].iter().all(|&d| !can(&g, Action::Pick(d))),
                "{name}, {n} seats: spoken for"
            );
            act(&mut g, Action::Pick(dead[used + 1]));
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Battlefield, "{name}, {n} seats");
            assert_eq!(g.players[0].graveyard, vec![dead[used]], "{name}, {n} seats");
            assert_eq!(tapped_lands(&g, 0), lands, "{name}, {n} seats");
        }
    }
}

#[test]
fn with_every_card_exiled_for_the_spell_there_is_nothing_to_delve() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Teval, Arbiter of Virtue");
        let card = hand(&mut g, 0, "Gorex, the Tombshell");
        for _ in 0..2 {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        act(&mut g, Action::CastX(card, 2));
        assert_eq!(most_to_delve(&g), None, "{n} seats");
        settle(&mut g);
        assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 4));
    }
}

// ---------------------------------------------------------------- with another card's permission

/// Begins to cast `card` from seat 0's graveyard with another card's permission. Underworld Breach's
/// three cards are the first ones offered.
fn from_graveyard(g: &mut Game, card: ObjId) {
    let way = permitted(g, card).expect("a permission to cast it");
    act(g, way);
    while matches!(g.decision, Some(Decision::EscapeExile { .. })) {
        let a = first(g);
        act(g, a);
    }
}

fn permitted(g: &Game, card: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFromGraveyardAs(c, _) | Action::CastFromGraveyard(c) if *c == card))
}

const PERMISSIONS: [&str; 3] = [
    "Karador, Ghost Chieftain",
    "Muldrotha, the Gravetide",
    "Underworld Breach",
];

#[test]
fn dusk_mangler_asks_how_to_pay_from_the_graveyard() {
    for n in [2, 4] {
        for permission in PERMISSIONS {
            for way in 0..3 {
                let mut g = multi(n);
                put(&mut g, 0, permission);
                let bear = put(&mut g, 0, "Grizzly Bears");
                let ring = hand(&mut g, 0, "Sol Ring");
                for _ in 0..3 {
                    graveyard(&mut g, 0, "Sol Ring");
                }
                let card = graveyard(&mut g, 0, "Dusk Mangler");
                from_graveyard(&mut g, card);
                let at = format!("{permission}, {n} seats");
                assert_eq!(asked(&g), Some(W4cAddcostAsk::AdditionalCost), "{at}");
                let ways = [Action::Pick(bear), Action::Pick(ring), Action::No];
                assert!(ways.iter().all(|&a| can(&g, a)), "{at}: {:?}", g.legal_actions());
                assert!(!can(&g, Action::Pick(card)));
                act(&mut g, ways[way]);
                assert_eq!(zone(&g, bear) == Zone::Graveyard, way == 0, "{at}");
                assert_eq!(zone(&g, ring) == Zone::Graveyard, way == 1, "{at}");
                assert_eq!(life(&g)[0], if way == 2 { 36 } else { 40 }, "{at}");
                settle(&mut g);
                assert_eq!(zone(&g, card), Zone::Battlefield, "{at}");
                assert!((1..n).all(|q| life(&g)[q] == 36), "{at}");
            }
        }
    }
}

#[test]
fn dusk_mangler_from_the_graveyard_with_too_little_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Underworld Breach");
        empty_hand(&mut g, 0);
        for _ in 0..3 {
            graveyard(&mut g, 0, "Sol Ring");
        }
        let card = graveyard(&mut g, 0, "Dusk Mangler");
        g.players[0].life = 3;
        assert_eq!(permitted(&g, card), None, "CR 119.4");
        let ring = hand(&mut g, 0, "Sol Ring");
        let mut one = g.clone();
        from_graveyard(&mut one, card);
        assert_eq!(asked(&one), None, "one way to pay");
        assert_eq!((zone(&one, ring), life(&one)[0]), (Zone::Graveyard, 3));
        let bear = put(&mut g, 0, "Grizzly Bears");
        from_graveyard(&mut g, card);
        assert!(can(&g, Action::Pick(ring)) && can(&g, Action::Pick(bear)) && !can(&g, Action::No));
    }
}

#[test]
fn gorex_exiles_creature_cards_from_the_graveyard_he_is_cast_from() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Karador, Ghost Chieftain");
        let card = graveyard(&mut g, 0, "Gorex, the Tombshell");
        let dead: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
        graveyard(&mut g, 0, "Sol Ring");
        let amounts = |k: std::ops::RangeInclusive<u8>| k.map(Action::Amount).collect::<Vec<_>>();
        let mut poor = g.clone();
        from_graveyard(&mut g, card);
        assert_eq!(asked(&g), Some(W4cAddcostAsk::AdditionalCost));
        assert_eq!(g.legal_actions(), amounts(0..=3), "creature cards, not himself");
        act(&mut g, Action::Amount(2));
        assert_eq!(asked(&g), Some(W4cAddcostAsk::ExileFromGraveyard));
        run(&mut g, picks_then(&[dead[0], dead[2]], first));
        assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 4));
        let left = [0, 1, 2].map(|i| zone(&g, dead[i]) == Zone::Graveyard);
        assert_eq!(left, [false, true, false]);
        // With four Swamps he has to cost at least {4} less.
        leave_swamps(&mut poor, 0, 4);
        let mut fewer = poor.clone();
        from_graveyard(&mut poor, card);
        assert_eq!(poor.legal_actions(), amounts(2..=3), "{n} seats");
        leave_swamps(&mut fewer, 0, 1);
        assert_eq!(permitted(&fewer, card), None);
    }
}

#[test]
fn underworld_breach_leaves_gorex_the_cards_he_needs() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Underworld Breach");
        let card = graveyard(&mut g, 0, "Gorex, the Tombshell");
        let dead: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
        for _ in 0..2 {
            graveyard(&mut g, 0, "Sol Ring");
        }
        leave_swamps(&mut g, 0, 4);
        assert_eq!(permitted(&g, card), None, "three for the escape, two for him");
        graveyard(&mut g, 0, "Sol Ring");
        let way = permitted(&g, card).expect("five other cards");
        act(&mut g, way);
        assert!(dead.iter().all(|&d| !can(&g, Action::Pick(d))), "{n} seats");
        for _ in 0..3 {
            let a = first(&g);
            act(&mut g, a);
        }
        settle(&mut g);
        assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 25));
        assert!(dead.iter().all(|&d| zone(&g, d) == Zone::Exile));
    }
}

#[test]
fn hierophant_bio_titan_removes_counters_from_the_graveyard_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Muldrotha, the Gravetide");
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[bear.0 as usize].counters = 3;
        let card = graveyard(&mut g, 0, "Hierophant Bio-Titan");
        from_graveyard(&mut g, card);
        assert_eq!(asked(&g), Some(W4cAddcostAsk::AdditionalCost));
        assert_eq!(g.legal_actions(), (0..=3).map(Action::Amount).collect::<Vec<_>>());
        act(&mut g, Action::Amount(2));
        settle(&mut g);
        assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 8));
        assert_eq!(counters(&g, bear), 1, "{n} seats");
    }
}

#[test]
fn redemptor_dreadnought_may_exile_a_card_from_the_graveyard_too() {
    for n in [2, 4] {
        for exiled in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Muldrotha, the Gravetide");
            let angel = graveyard(&mut g, 0, "Serra Angel");
            let ring = graveyard(&mut g, 0, "Sol Ring");
            let card = graveyard(&mut g, 0, "Redemptor Dreadnought");
            from_graveyard(&mut g, card);
            assert_eq!(asked(&g), Some(W4cAddcostAsk::AdditionalCost));
            assert!(can(&g, Action::No) && !can(&g, Action::Pick(ring)) && !can(&g, Action::Pick(card)));
            act(&mut g, if exiled { Action::Pick(angel) } else { Action::No });
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Battlefield);
            assert_eq!(zone(&g, angel) == Zone::Exile, exiled, "{n} seats");
        }
    }
}

#[test]
fn squad_is_paid_from_the_graveyard_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Karador, Ghost Chieftain");
        let card = graveyard(&mut g, 0, "Ruthless Radrat");
        for _ in 0..9 {
            graveyard(&mut g, 0, "Sol Ring");
        }
        from_graveyard(&mut g, card);
        assert_eq!(asked(&g), Some(W4cAddcostAsk::AdditionalCost));
        assert_eq!(g.legal_actions(), (0..=2).map(Action::Amount).collect::<Vec<_>>());
        act(&mut g, Action::Amount(2));
        settle(&mut g);
        assert_eq!((g.players[0].graveyard.len(), tapped_lands(&g, 0)), (1, 3));
        assert_eq!(tokens(&g, 0, "Ruthless Radrat").len(), 2, "{n} seats");

        let mut g = multi(n);
        put(&mut g, 0, "Karador, Ghost Chieftain");
        empty_hand(&mut g, 0);
        let ring = hand(&mut g, 0, "Sol Ring");
        let card = graveyard(&mut g, 0, "Thrill-Kill Disciple");
        from_graveyard(&mut g, card);
        assert_eq!(g.legal_actions(), (0..=1).map(Action::Amount).collect::<Vec<_>>());
        act(&mut g, Action::Amount(1));
        settle(&mut g);
        assert_eq!((zone(&g, ring), tapped_lands(&g, 0)), (Zone::Graveyard, 4));
        assert_eq!(tokens(&g, 0, "Thrill-Kill Disciple").len(), 1, "{n} seats");
    }
}

#[test]
fn soaring_stoneglider_asks_from_the_graveyard_too() {
    // Lane addcost's "exile two cards from your graveyard or pay {1}{W}".
    for n in [2, 4] {
        for exiled in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Karador, Ghost Chieftain");
            let dead: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Sol Ring")).collect();
            let card = graveyard(&mut g, 0, "Soaring Stoneglider");
            from_graveyard(&mut g, card);
            assert_eq!(asked(&g), Some(W4cAddcostAsk::AdditionalCost));
            if exiled {
                act(&mut g, Action::Pick(dead[1]));
                act(&mut g, Action::Pick(dead[2]));
            } else {
                act(&mut g, Action::No);
            }
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Battlefield);
            assert_eq!(tapped_lands(&g, 0), if exiled { 3 } else { 5 });
            let left = [0, 1, 2].map(|i| zone(&g, dead[i]) == Zone::Graveyard);
            assert_eq!(left, [true, !exiled, !exiled], "{n} seats");
        }
    }
}

#[test]
fn yawgmoths_will_asks_about_additional_costs() {
    for n in [2, 4] {
        for kicked in [true, false] {
            let mut g = multi(n);
            let will = hand(&mut g, 0, "Yawgmoth's Will");
            let kick = graveyard(&mut g, 0, "Eject the Warp Core");
            let bear = put(&mut g, 0, "Grizzly Bears");
            let angel = put(&mut g, n - 1, "Serra Angel");
            cast_with(&mut g, will, first);
            from_graveyard(&mut g, kick);
            assert_eq!(asked(&g), Some(W4cAddcostAsk::AdditionalCost));
            assert!(can(&g, Action::No));
            act(&mut g, if kicked { Action::Pick(bear) } else { Action::No });
            run(&mut g, pick(vec![obj(angel)]));
            assert_eq!(zone(&g, bear) == Zone::Battlefield, !kicked);
            assert_eq!(zone(&g, angel) == Zone::Battlefield, !kicked, "-6/-6, or -2/-2");
        }
        // "Sacrifice X creatures. Destroy X target creatures."
        let mut g = multi(n);
        let will = hand(&mut g, 0, "Yawgmoth's Will");
        let card = graveyard(&mut g, 0, "Eliminate the Competition");
        let mine: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let angel = put(&mut g, n - 1, "Serra Angel");
        cast_with(&mut g, will, first);
        from_graveyard(&mut g, card);
        assert!(can(&g, Action::Amount(0)) && can(&g, Action::Amount(2)));
        act(&mut g, Action::Amount(1));
        act(&mut g, Action::Pick(mine[1]));
        run(&mut g, pick(vec![obj(angel)]));
        let there = [mine[0], mine[1], angel].map(|x| zone(&g, x) == Zone::Battlefield);
        assert_eq!(there, [true, false, false], "{n} seats");
    }
}

#[test]
fn a_cast_whose_action_names_the_cost_isnt_asked_again() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = graveyard(&mut g, 0, "Gorex, the Tombshell");
        for _ in 0..2 {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        g.objects[card.0 as usize].playable = Some((0, g.turn));
        assert!(can(&g, Action::Cast(card)) && can(&g, Action::CastX(card, 2)));
        for (way, tapped) in [(Action::Cast(card), 8), (Action::CastX(card, 2), 4)] {
            let mut g = g.clone();
            act(&mut g, way);
            assert_eq!(asked(&g), None, "{n} seats");
            settle(&mut g);
            assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, tapped));
        }
        leave_swamps(&mut g, 0, 4);
        assert!(!can(&g, Action::Cast(card)) && can(&g, Action::CastX(card, 2)));
    }
}

// ---------------------------------------------------------------- a creature as it last existed

#[test]
fn ashad_counts_what_was_a_creature_as_it_was_sacrificed() {
    // CR 603.10a: it looks back in time.
    for n in [2, 4] {
        for animated in [true, false] {
            let mut g = multi(n);
            let ashad = put(&mut g, 0, "Ashad, the Lone Cyberman");
            let orb = put(&mut g, 0, "Zuran Orb"); // Sacrifice a land: You gain 2 life.
            let vault = put(&mut g, 0, "Mutavault");
            if animated {
                act(&mut g, Action::Activate(vault, 0));
                settle(&mut g);
            }
            assert_eq!(g.types_of(vault).creature, animated);
            act(&mut g, Action::ActivateWith(orb, 0, vault));
            settle(&mut g);
            assert_eq!(zone(&g, vault), Zone::Graveyard);
            assert_eq!(counters(&g, ashad), i32::from(animated), "{n} seats");
        }
        // A creature card that was a Forest and not a creature.
        let mut g = multi(n);
        let ashad = put(&mut g, 0, "Ashad, the Lone Cyberman");
        let orb = put(&mut g, 0, "Zuran Orb");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let song = hand(&mut g, 0, "Song of the Dryads");
        cast_with(&mut g, song, pick(vec![obj(bear)]));
        assert!(g.types_of(bear).land && !g.types_of(bear).creature);
        act(&mut g, Action::ActivateWith(orb, 0, bear));
        settle(&mut g);
        assert_eq!((zone(&g, bear), counters(&g, ashad)), (Zone::Graveyard, 0));
    }
}

#[test]
fn ashad_counts_your_sacrifices_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ashad = put(&mut g, 0, "Ashad, the Lone Cyberman");
        let seer = put(&mut g, 0, "Viscera Seer"); // Sacrifice a creature: Scry 1.
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Viscera Seer");
        act(&mut g, Action::ActivateWith(seer, 0, bear));
        settle(&mut g);
        assert_eq!(counters(&g, ashad), 1, "for something other than casualty");
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::ActivateWith(theirs, 0, theirs));
        settle(&mut g);
        assert_eq!((zone(&g, theirs), counters(&g, ashad)), (Zone::Graveyard, 1));
    }
}

// ---------------------------------------------------------------- existing cards unchanged

/// Plays the same random game twice, one with this lane's hooks on, and checks that every offer,
/// in content and order, and every outcome is the same.
fn same_with_hooks_on(n: usize, seed: u64, cards: &[&str]) {
    let mut a = multi(n);
    for p in 0..n {
        for (i, name) in cards.iter().enumerate() {
            let zones = [
                Zone::Hand,
                Zone::Library,
                Zone::Hand,
                Zone::Graveyard,
                Zone::Battlefield,
            ];
            a.add_card(p, cid(name), zones[(i + p + seed as usize) % 5]);
        }
    }
    let mut b = a.clone();
    assert!(!a.w4ac.on);
    b.w4ac.on = true;
    let mut r = seed | 1;
    for step in 0..600 {
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "seed {seed} step {step}: {:?}", a.pending);
        if l.is_empty() {
            break;
        }
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        let x = l[(r >> 8) as usize % l.len()];
        let (ea, eb) = (act(&mut a, x), act(&mut b, x));
        assert_eq!(
            format!("{ea:?}"),
            format!("{eb:?}"),
            "seed {seed} step {step}: {x:?}"
        );
        assert_eq!(life(&a), life(&b));
        assert_eq!((a.turn, a.step, a.pending), (b.turn, b.step, b.pending));
        assert_eq!(a.objects.len(), b.objects.len());
        for (x, y) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (x.zone, x.controller, x.tapped, x.counters, x.zcc, x.x, x.kicked),
                (y.zone, y.controller, y.tapped, y.counters, y.zcc, y.x, y.kicked)
            );
        }
    }
}

#[test]
fn games_without_this_lanes_cards_are_unchanged() {
    // Existing cards at each hook: emerge, replicate, escape, overload, kicker, multikicker with X,
    // delve, alternative costs, X abilities, searches, cards that destroy permanents.
    let cards = [
        "Cyclonic Rift",
        "Comet Storm",
        "Woe Strider",
        "Treasure Cruise",
        "Burst Lightning",
        "Force of Will",
        "Disenchant",
        "Captain Sisay",
        "Bonesplitter",
        "Snapcaster Mage",
        "Fierce Guardianship",
        "Starstorm",
        "Skirk Prospector",
        "Viscera Seer",
        "Dread Return",
        "Think Twice",
        "Llanowar Elves",
        "Grizzly Bears",
        "Rhystic Study",
        "Loxodon Warhammer",
        "Dig Through Time",
        "Birthing Pod",
        "Reverberate",
        "Wrath of God",
        "Goblin Instigator",
        "Dalek Drone",
        "Tear Asunder",
        "Cut Down",
    ];
    let known: Vec<&str> = cards
        .into_iter()
        .filter(|n| {
            set("CMD")
                .unwrap()
                .index_of(n)
                .is_some_and(|i| set("CMD").unwrap().supported[i])
        })
        .collect();
    assert!(known.len() >= 20, "{known:?}");
    for seed in 1..=8 {
        same_with_hooks_on(2, seed * 7919, &known);
    }
    for seed in 1..=4 {
        same_with_hooks_on(4, seed * 104_729, &known);
    }
}

/// Random games with this lane's own cards: nothing offered is ever unpayable, and nothing panics.
#[test]
fn random_games_with_this_lanes_cards() {
    for seed in 1..=12u64 {
        let n = if seed % 3 == 0 { 4 } else { 2 };
        let mut g = multi(n);
        let names = bolt_cards::scripts::W4_C_CASTCOST_SCRIPTED;
        for p in 0..n {
            for (i, name) in names.iter().enumerate() {
                let zones = [
                    Zone::Hand,
                    Zone::Library,
                    Zone::Graveyard,
                    Zone::Library,
                    Zone::Battlefield,
                ];
                let z = zones[(i + p + seed as usize) % 5];
                let spell = !set("CMD").unwrap().defs[cid(name)].types.is_permanent();
                g.add_card(
                    p,
                    cid(name),
                    if spell && z == Zone::Battlefield {
                        Zone::Hand
                    } else {
                        z
                    },
                );
            }
        }
        g.cast_guard = false; // an offered cast that can't be paid panics instead of rolling back
        let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for _ in 0..500 {
            let l = g.legal_actions();
            if l.is_empty() {
                break;
            }
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            act(&mut g, l[(r >> 8) as usize % l.len()]);
        }
    }
}
