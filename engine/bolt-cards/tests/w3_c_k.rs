//! Push 3 core, lane K (bugs). Scripts in src/scripts/w3_c_k.rs. Helpers copied from
//! tests/w2_l8.rs.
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

// ---- Bug 1: madness costs no life ----

/// Answers the first of `want` offered; once none is, stops choosing optional targets (No, or
/// passing) if it can, else the first legal answer.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .or_else(|| {
                [Action::No, Action::PassPriority]
                    .into_iter()
                    .find(|a| l.contains(a))
            })
            .unwrap_or(l[0])
    }
}

/// Seat 0 discards `card` to a Thrill of Possibility and waits at the madness cast window.
fn discard_to_madness(g: &mut Game, card: ObjId) {
    let thrill = hand(g, 0, "Thrill of Possibility");
    act(g, Action::CastWith(thrill, card));
    assert_eq!(g.obj(card).zone, Zone::Exile, "discarded into exile");
    advance(g, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert!(g.legal_actions().contains(&Action::CastAlternative(card)));
}

#[test]
fn madness_permanents_cost_their_madness_cost_and_no_life() {
    for seats in [2, 4] {
        for name in [
            "Necrogoyf",
            "Markov Baron",
            "Stromkirk Occultist",
            "Stensia Masquerade",
        ] {
            let mut g = multi(seats);
            let card = hand(&mut g, 0, name);
            let before = life(&g);
            discard_to_madness(&mut g, card);
            act(&mut g, Action::CastAlternative(card));
            settle(&mut g);
            assert_eq!(g.obj(card).zone, Zone::Battlefield, "{name}, {seats} seats");
            assert_eq!(life(&g), before, "{name}, {seats} seats: no 2 life paid");
        }
    }
}

#[test]
fn mayhem_costs_no_life() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Abomination, World Ravager");
    let thrill = hand(&mut g, 0, "Thrill of Possibility");
    act(&mut g, Action::CastWith(thrill, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    let before = life(&g);
    act(&mut g, Action::CastAlternative(card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    assert_eq!(life(&g), before, "no 2 life paid");
}

#[test]
fn violent_eruption_madness_divides_four_and_costs_no_life() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let foe = seats - 1;
        let bears = put(&mut g, foe, "Grizzly Bears");
        let ve = hand(&mut g, 0, "Violent Eruption");
        discard_to_madness(&mut g, ve);
        act(&mut g, Action::CastAlternative(ve));
        run(&mut g, only(vec![Target::Object(bears), Target::Player(foe)]));
        assert_eq!(g.obj(ve).zone, Zone::Graveyard, "{seats} seats");
        let lost = 40 - g.players[foe].life;
        if g.obj(bears).zone == Zone::Battlefield {
            assert_eq!(lost + g.obj(bears).damage as i32, 4, "{seats} seats: 4 divided");
        } else {
            assert!(
                (1..=2).contains(&lost),
                "{seats} seats: 4 divided, 2+ to the Bears"
            );
        }
        assert!(lost > 0, "{seats} seats: the player was a target");
        assert_eq!(g.players[0].life, 40, "{seats} seats: madness costs no life");
        // Hard cast for {1}{R}{R}{R}: no life either.
        put(&mut g, 0, "Mountain");
        let ve2 = hand(&mut g, 0, "Violent Eruption");
        act(&mut g, Action::Cast(ve2));
        run(&mut g, only(vec![Target::Player(foe)]));
        assert_eq!(g.players[0].life, 40);
        assert_eq!(
            g.players[foe].life,
            40 - lost - 4,
            "{seats} seats: 4 to the player"
        );
    }
}

// ---- Bug 2: "defending player" at more than two seats ----

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// Seat 0 crews an Aerial Surveyor and attacks `q` with it; returns seat 0's land count after.
fn surveyor_attacks(g: &mut Game, q: usize) -> usize {
    let s = put(g, 0, "Aerial Surveyor");
    let bears = put(g, 0, "Grizzly Bears");
    act(g, Action::ActivateWith(s, 0, bears)); // Crew 2
    settle(g);
    assert!(g.types_of(s).creature, "crewed");
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    if g.multi_combat {
        act(g, Action::AttackPlayer(s, q));
    } else {
        act(g, Action::Attack(s));
    }
    act(g, Action::FinishAttacks);
    settle(g);
    lands(g, 0)
}

#[test]
fn aerial_surveyor_checks_the_defending_player_two_seats() {
    let mut g = multi(2);
    let before = lands(&g, 0);
    assert_eq!(surveyor_attacks(&mut g, 1), before, "equal lands: no Plains");
    let mut g = multi(2);
    put(&mut g, 1, "Plains");
    let before = lands(&g, 0);
    assert_eq!(surveyor_attacks(&mut g, 1), before + 1, "more lands: a Plains");
    let p = g.permanents(0).filter(|&x| g.types_of(x).land).last().unwrap();
    assert!(
        g.obj(p).tapped && g.def_of(p).name == "Plains",
        "a basic Plains, tapped"
    );
}

#[test]
fn aerial_surveyor_checks_the_defending_player_four_seats() {
    // Seat 2 has more lands than seat 0; seats 1 and 3 don't.
    let mut g = multi(4);
    put(&mut g, 2, "Plains");
    let before = lands(&g, 0);
    assert_eq!(
        surveyor_attacks(&mut g, 1),
        before,
        "seat 1 is defending: no Plains"
    );
    let mut g = multi(4);
    put(&mut g, 2, "Plains");
    let before = lands(&g, 0);
    assert_eq!(
        surveyor_attacks(&mut g, 2),
        before + 1,
        "seat 2 is defending: a Plains"
    );
}

// ---- Bug 4: each mode a different player (Vindictive Lich) ----

/// Seat 0's Vindictive Lich dies to its own Murder; stops at the mode choice.
fn lich_dies(g: &mut Game) {
    let lich = put(g, 0, "Vindictive Lich");
    let murder = hand(g, 0, "Murder");
    act(g, Action::Cast(murder));
    act(g, Action::Target(obj(lich)));
    advance(g, |g| g.decision == Some(Decision::ChooseMode));
}

fn modes(g: &Game) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Mode(m) => Some(m),
            _ => None,
        })
        .collect()
}

#[test]
fn vindictive_lich_two_seats_offers_only_single_modes() {
    let mut g = multi(2);
    lich_dies(&mut g);
    // Modes are the nonempty sets of the three, by bit mask - 1: single modes are 0, 1 and 3.
    assert_eq!(modes(&g), vec![0, 1, 3], "one opponent: one mode");
    let before = life(&g)[1];
    act(&mut g, Action::Mode(3));
    run(&mut g, only(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before - 5);
}

#[test]
fn vindictive_lich_four_seats_all_three_modes_hit_three_players() {
    let mut g = multi(4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    for _ in 0..3 {
        hand(&mut g, 2, "Plains");
    }
    lich_dies(&mut g);
    assert_eq!(
        modes(&g),
        (0..7).collect::<Vec<u8>>(),
        "three opponents: every set"
    );
    let (h2, before) = (g.players[2].hand.len(), life(&g));
    act(&mut g, Action::Mode(6));
    let mut seats = vec![1, 2, 3].into_iter();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            // A player already chosen isn't offered again.
            let q = seats.next().expect("three targets");
            assert!(l.contains(&Action::Target(Target::Player(q))));
            for &a in &l {
                if let Action::Target(Target::Player(x)) = a {
                    assert!(x >= q, "seat {x} was already chosen");
                }
            }
            return Action::Target(Target::Player(q));
        }
        l[0]
    });
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "seat 1 sacrificed");
    assert_eq!(g.players[2].hand.len(), h2 - 2, "seat 2 discarded two");
    assert_eq!(life(&g)[3], before[3] - 5, "seat 3 lost 5");
    assert_eq!(life(&g)[1], before[1]);
}

// ---- Bug 5: an enters trigger attaching to its own source (Heavenly Blademaster) ----

#[test]
fn heavenly_blademaster_attaches_any_number_to_itself_and_pumps_the_others() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let hammer = put(&mut g, 0, "Loxodon Warhammer");
        let sword = put(&mut g, 0, "Buster Sword");
        let keep = put(&mut g, 0, "Bonesplitter");
        let bm = hand(&mut g, 0, "Heavenly Blademaster");
        act(&mut g, Action::Cast(bm));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            [Action::Pick(hammer), Action::Pick(sword), Action::No]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(g.obj(bm).zone, Zone::Battlefield);
        assert_eq!(g.obj(hammer).attached_to.map(|x| x.0), Some(bm), "{seats} seats");
        assert_eq!(g.obj(sword).attached_to.map(|x| x.0), Some(bm), "{seats} seats");
        assert_eq!(g.obj(keep).attached_to, None, "not chosen");
        assert_eq!(
            (g.power(bears), g.toughness(bears)),
            (4, 4),
            "+1/+1 for each of two"
        );
    }
    // "You may": none attached, no pump.
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hammer = put(&mut g, 0, "Loxodon Warhammer");
    let bm = hand(&mut g, 0, "Heavenly Blademaster");
    act(&mut g, Action::Cast(bm));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(hammer).attached_to, None);
    assert_eq!(g.power(bears), 2);
}

#[test]
fn every_lane_w3_c_k_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_K_SCRIPTED {
        supported(name);
    }
}
