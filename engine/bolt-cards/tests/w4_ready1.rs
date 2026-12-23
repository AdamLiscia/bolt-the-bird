//! Cards push 4, lane ready1. Scripts in src/scripts/w4_ready1.rs. Helpers from handoff/push4/test_helpers.rs.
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
use bolt_core::{Effect, W4cBecomeEffect, W4cBecomeForm, W4cBecomePt, W4cBecomeWho};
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

#[test]
fn every_card_is_supported() {
    for &name in bolt_cards::scripts::W4_READY1_SCRIPTED {
        supported(name);
    }
}

#[test]
fn thraben_doomsayer_helps_the_others_at_5_life() {
    let mut g = game_n(4);
    let doomsayer = put(&mut g, 0, "Thraben Doomsayer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, doomsayer, 0, first);
    let human = tokens(&g, 0, "Human");
    assert_eq!(human.len(), 1);
    // An opponent's life doesn't matter.
    g.players[1].life = 3;
    for (life, bonus) in [(40, 0), (6, 0), (5, 2), (1, 2), (6, 0)] {
        g.players[0].life = life;
        let got = [human[0], bear, doomsayer, theirs].map(|x| pt(&g, x));
        let (h, b) = (1 + bonus, 2 + bonus);
        assert_eq!(got, [(h, h), (b, b), (2, 2), (2, 2)], "at {life} life");
    }
}

#[test]
fn decree_of_justice_makes_x_angels() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Decree of Justice");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 2);
    assert_eq!(pt(&g, angels[0]), (4, 4));
    assert!(g.keywords(angels[0]).has(Keywords::FLYING));
    assert_eq!(tapped_lands(&g, 0), 8, "{{X}}{{X}}{{2}}{{W}}{{W}}");
}

#[test]
fn decree_of_justice_cycled_makes_x_soldiers_for_x_mana() {
    for x in [Some(3), None] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Decree of Justice");
        let before = g.players[0].hand.len();
        act(&mut g, Action::Activate(c, 0));
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            let l = g.legal_actions();
            assert!(
                l.contains(&Action::Mode(22)) && !l.contains(&Action::Mode(23)),
                "{l:?}"
            );
            x.map_or(Action::No, Action::Mode)
        });
        assert_eq!(asked, 1);
        let n = x.unwrap_or(0) as usize;
        let soldiers = tokens(&g, 0, "Soldier");
        assert_eq!(soldiers.len(), n);
        assert!(soldiers.iter().all(|&s| pt(&g, s) == (1, 1)));
        assert_eq!(tapped_lands(&g, 0), 3 + n);
        assert_eq!((zone(&g, c), g.players[0].hand.len()), (Zone::Graveyard, before));
    }
}

#[test]
fn fractal_harness_brings_an_x_x_and_doubles_its_counters_as_it_attacks() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Fractal Harness");
    act(&mut g, Action::CastX(c, 3));
    settle(&mut g);
    let fractals = tokens(&g, 0, "Fractal");
    assert_eq!(fractals.len(), 1);
    let f = fractals[0];
    assert_eq!((pt(&g, f), o(&g, f).counters), ((3, 3), 3));
    assert_eq!(o(&g, c).attached_to, Some((f, o(&g, f).zcc)));
    g.objects[f.0 as usize].since_turn = 0;
    declare(&mut g, &[f], 1);
    settle(&mut g);
    assert_eq!((pt(&g, f), o(&g, f).counters), ((6, 6), 6));
}

#[test]
fn fractal_harness_for_0_brings_a_fractal_that_dies() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Fractal Harness");
    act(&mut g, Action::CastX(c, 0));
    settle(&mut g);
    assert!(tokens(&g, 0, "Fractal").is_empty());
    assert_eq!((zone(&g, c), o(&g, c).attached_to), (Zone::Battlefield, None));
}

#[test]
fn bounty_of_skemfar_takes_a_land_and_an_elf() {
    for (both, zones) in [
        (true, (Zone::Battlefield, Zone::Hand)),
        (false, (Zone::Library, Zone::Library)),
    ] {
        let mut g = game2();
        let seventh = library(&mut g, 0, "Llanowar Elves");
        let names = [
            "Forest",
            "Island",
            "Llanowar Elves",
            "Llanowar Elves",
            "Lightning Bolt",
            "Grizzly Bears",
        ];
        let top = names.map(|n| library(&mut g, 0, n));
        let c = hand(&mut g, 0, "Bounty of Skemfar");
        let want = if both { vec![top[0], top[2]] } else { vec![] };
        cast_with(&mut g, c, take(want));
        assert_eq!((zone(&g, top[0]), zone(&g, top[2])), zones);
        assert_eq!(o(&g, top[0]).tapped, both, "enters tapped");
        for i in [1, 3, 4, 5] {
            assert_eq!(zone(&g, top[i]), Zone::Library, "one of each at most");
        }
        assert_eq!(g.players[0].library.last(), Some(&seventh), "the rest went down");
    }
}

#[test]
fn elderfang_venom_gives_attacking_elves_deathtouch() {
    let mut g = multi(4);
    put(&mut g, 0, "Elderfang Venom");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let home = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let deadly = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::DEATHTOUCH);
    assert!(!deadly(&g, elf));
    declare(&mut g, &[elf, bear], 2);
    assert_eq!([elf, home, bear].map(|x| deadly(&g, x)), [true, false, false]);
}

#[test]
fn elderfang_venom_drains_each_opponent_when_your_elf_dies() {
    let mut g = game_with(4, 8); // Swamps for every Murder
    put(&mut g, 0, "Elderfang Venom");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Llanowar Elves");
    murder(&mut g, bear);
    murder(&mut g, theirs);
    assert_eq!(life(&g), [40; 4]);
    murder(&mut g, elf);
    assert_eq!(life(&g), [41, 39, 39, 39]);
}

#[test]
fn robe_of_stars_phases_its_creature_out_until_your_next_turn() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let robe = put(&mut g, 0, "Robe of Stars");
    wear(&mut g, robe, bear);
    assert_eq!(pt(&g, bear), (2, 5));
    let here = |g: &Game| [bear, robe].map(|x| g.permanents(0).any(|y| y == x));
    activate(&mut g, robe, 0, first);
    assert_eq!(here(&g), [false, false], "with what's attached to it");
    turn_of(&mut g, 4, 1);
    assert_eq!(here(&g), [false, false]);
    turn_of(&mut g, 5, 0);
    assert_eq!(here(&g), [true, true]);
    assert_eq!(pt(&g, bear), (2, 5), "still attached");
}

#[test]
fn serpents_soul_jar_exiles_your_elves_and_lets_you_cast_one() {
    let mut g = game_with(4, 8); // Swamps for every Murder
    let jar = put(&mut g, 0, "Serpent's Soul-Jar");
    let elves = [0, 0].map(|p| put(&mut g, p, "Llanowar Elves"));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Llanowar Elves");
    for x in [elves[0], elves[1], bear, theirs] {
        murder(&mut g, x);
    }
    let zones = [elves[0], elves[1], bear, theirs].map(|x| zone(&g, x));
    use Zone::{Exile, Graveyard};
    assert_eq!(zones, [Exile, Exile, Graveyard, Graveyard]);
    let castable = |g: &Game, x: ObjId| g.legal_actions().contains(&Action::Cast(x));
    assert!(!castable(&g, elves[0]));
    activate(&mut g, jar, 0, first);
    assert_eq!(life(&g), [38, 40, 40, 40]);
    assert!(castable(&g, elves[0]) && castable(&g, elves[1]));
    act(&mut g, Action::Cast(elves[0]));
    settle(&mut g);
    assert_eq!(zone(&g, elves[0]), Zone::Battlefield);
    assert!(!castable(&g, elves[1]), "a creature spell: one");
    assert_eq!(zone(&g, elves[1]), Exile);
}

#[test]
fn serpents_soul_jar_lasts_until_end_of_turn() {
    let mut g = game2();
    let jar = put(&mut g, 0, "Serpent's Soul-Jar");
    let elf = put(&mut g, 0, "Llanowar Elves");
    murder(&mut g, elf);
    activate(&mut g, jar, 0, first);
    turn_of(&mut g, 5, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(elf)));
}

#[test]
fn fractal_harness_doubles_the_attackers_counters_even_if_it_left_or_moved() {
    // "It" is the creature that attacked: the Harness destroyed in response, or on
    // another creature by then.
    for seats in [2, 4] {
        for gone in [true, false] {
            let mut g = multi(seats);
            let (bear, other) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
            let harness = put(&mut g, 0, "Fractal Harness");
            wear(&mut g, harness, bear);
            for x in [bear, other] {
                g.objects[x.0 as usize].counters = 2;
            }
            declare(&mut g, &[bear], seats - 1);
            assert_eq!(g.items.len(), 1, "one trigger");
            if gone {
                let c = hand(&mut g, 0, "Disenchant");
                act(&mut g, Action::Cast(c));
                act(&mut g, Action::Target(at(harness)));
            } else {
                wear(&mut g, harness, other);
            }
            settle(&mut g);
            assert_eq!(zone(&g, harness) == Zone::Graveyard, gone);
            let counters = [bear, other].map(|x| o(&g, x).counters);
            assert_eq!(counters, [4, 2], "{seats} seats, gone: {gone}");
        }
    }
}
