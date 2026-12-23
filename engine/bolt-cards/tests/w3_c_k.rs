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

// ---- Queue 6: ExileTopToPlayAll lasts until the end of your next turn at any table ----

fn playable_lands(g: &Game, cards: &[ObjId]) -> usize {
    let l = g.legal_actions();
    cards
        .iter()
        .filter(|&&c| l.contains(&Action::PlayLand(c)))
        .count()
}

#[test]
fn light_up_the_stage_lasts_through_your_next_turn_at_four_seats() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let top: Vec<ObjId> = g.players[0].library.iter().rev().take(2).copied().collect();
        let lights = hand(&mut g, 0, "Light Up the Stage");
        cast_with(&mut g, lights, first);
        assert!(top.iter().all(|&c| g.obj(c).zone == Zone::Exile), "{seats} seats");
        // Seat 0's next turn: turn 3 + the number of seats.
        let next = 3 + seats as u32;
        turn_of(&mut g, next, 0);
        assert_eq!(
            playable_lands(&g, &top),
            2,
            "{seats} seats: still playable on your next turn"
        );
        turn_of(&mut g, next + 1, 1);
        g.start_turn(next + seats as u32, 0);
        advance(&mut g, |g| {
            g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert_eq!(playable_lands(&g, &top), 0, "{seats} seats: not after it");
    }
}

// ---- Queue 7: Mayhem Devil sees its own sacrifice ----

#[test]
fn mayhem_devil_triggers_on_its_own_sacrifice() {
    for seats in [2, 4] {
        // Seat 2 is a non-adjacent opponent at four seats.
        let foe = if seats > 2 { 2 } else { 1 };
        let mut g = multi(seats);
        let devil = put(&mut g, 0, "Mayhem Devil");
        let altar = put(&mut g, 0, "Ashnod's Altar");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let before = life(&g)[foe];
        act(&mut g, Action::ActivateWith(altar, 0, bears));
        run(&mut g, only(vec![Target::Player(foe)]));
        assert_eq!(life(&g)[foe], before - 1, "{seats} seats: another permanent");
        act(&mut g, Action::ActivateWith(altar, 0, devil));
        run(&mut g, only(vec![Target::Player(foe)]));
        assert_eq!(g.obj(devil).zone, Zone::Graveyard);
        assert_eq!(life(&g)[foe], before - 2, "{seats} seats: itself too");
    }
}

// ---- Queue 9: legendary_only on graveyard targets (Loyal Retainers) ----

#[test]
fn loyal_retainers_returns_only_a_legendary_creature_card() {
    let mut g = game2();
    let lr = put(&mut g, 0, "Loyal Retainers");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let legend = graveyard(&mut g, 0, "Captain Sisay");
    act(&mut g, Action::Activate(lr, 0));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&legend) && !offered.contains(&bears),
        "{offered:?}"
    );
    run(&mut g, pick(vec![Target::Object(legend)]));
    assert_eq!(g.obj(lr).zone, Zone::Graveyard, "sacrificed");
    assert_eq!(g.obj(legend).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    // Not on another player's turn.
    let lr = put(&mut g, 0, "Loyal Retainers");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(!g.legal_actions().contains(&Action::Activate(lr, 0)));
}

// ---- Queue 11/15: "one or more ... deal combat damage to a player", once per player hit ----

/// Seat 0 attacks seat `a` with `x` and seat `b` with `y` (four seats); combat resolves.
fn attack_two(g: &mut Game, x: ObjId, a: usize, y: ObjId, b: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::AttackPlayer(x, a));
    act(g, Action::AttackPlayer(y, b));
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

#[test]
fn thopter_spy_network_draws_once_for_each_player_hit() {
    // Seats 1 and 3 (seat 3 not adjacent to seat 1's side; seat 2 untouched), then two attackers
    // at the same player: one draw.
    for (a, b, draws) in [(1, 3, 2), (2, 2, 1)] {
        let mut g = multi(4);
        put(&mut g, 0, "Thopter Spy Network");
        let x = put(&mut g, 0, "Solemn Simulacrum");
        let y = put(&mut g, 0, "Solemn Simulacrum");
        let h = g.players[0].hand.len();
        attack_two(&mut g, x, a, y, b);
        assert_eq!(g.players[0].hand.len(), h + draws, "seats {a} and {b}");
    }
    // Two players: once per step, as before.
    let mut g = multi(2);
    put(&mut g, 0, "Thopter Spy Network");
    let x = put(&mut g, 0, "Solemn Simulacrum");
    let y = put(&mut g, 0, "Solemn Simulacrum");
    let h = g.players[0].hand.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(x));
    act(&mut g, Action::Attack(y));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(g.players[0].hand.len(), h + 1);
}

// ---- Queue 19: tribal lords count changelings ----

#[test]
fn lords_pump_changelings() {
    let mut g = game2();
    put(&mut g, 0, "Squirrel Sovereign");
    let mv = put(&mut g, 0, "Masked Vandal"); // 1/3 changeling
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(mv), g.toughness(mv)), (2, 4), "a Squirrel too");
    assert_eq!(g.power(bears), 2);
}

// ---- Queue 13: surveil puts the kept cards back in any order ----

#[test]
fn otherworldly_gaze_surveil_orders_the_kept_cards() {
    let mut g = game2();
    let a = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let b = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let c = g.add_card(0, cid("Llanowar Elves"), Zone::Library); // the top card
    let gaze = hand(&mut g, 0, "Otherworldly Gaze");
    act(&mut g, Action::Cast(gaze));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Surveil { .. })));
    act(&mut g, Action::No); // keep the Elves
    act(&mut g, Action::Yes); // Sol Ring to the graveyard
    act(&mut g, Action::No); // keep the Bears
    assert!(
        matches!(g.decision, Some(Decision::ScryOrder { .. })),
        "{:?}",
        g.decision
    );
    act(&mut g, Action::Pick(a)); // the Bears on top
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let lib = &g.players[0].library;
    assert_eq!(&lib[lib.len() - 2..], &[c, a], "the Bears on top, then the Elves");
}

// ---- Queue 20: an Adventure or prepared half is cast as an instant or sorcery ----

#[test]
fn spell_halves_trigger_prowess() {
    let mut g = game2();
    let mentor = put(&mut g, 0, "Stormcatch Mentor"); // prowess, 1/1
    let base = g.power(mentor);
    // A sorcery Adventure half (Fetch Quest).
    let bramble = hand(&mut g, 0, "Bramble Familiar // Fetch Quest");
    act(&mut g, Action::CastOmen(bramble));
    settle(&mut g);
    assert_eq!(g.power(mentor), base + 1, "Fetch Quest is a sorcery spell");
    // An instant Adventure half (Profane Insight).
    let knight = hand(&mut g, 0, "Foulmire Knight // Profane Insight");
    act(&mut g, Action::CastOmen(knight));
    settle(&mut g);
    assert_eq!(g.power(mentor), base + 2, "Profane Insight is an instant spell");
    // A prepared permanent's spell (Wheel of Fortune).
    let lore = put(&mut g, 0, "Naktamun Lorespinner // Wheel of Fortune");
    g.become_prepared(lore);
    act(&mut g, Action::CastOmen(lore));
    settle(&mut g);
    assert_eq!(g.power(mentor), base + 3, "Wheel of Fortune is a sorcery spell");
    // The creature halves still aren't noncreature spells.
    let bramble2 = hand(&mut g, 0, "Bramble Familiar // Fetch Quest");
    cast_with(&mut g, bramble2, first);
    assert_eq!(g.power(mentor), base + 3);
}

// ---- Queue 8: a resolved copy of a prepare spell doesn't leave your graveyard ----

#[test]
fn a_prepare_spell_copy_ceasing_is_no_card_leaving_your_graveyard() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "Kishla Skimmer");
        let lore = put(&mut g, 0, "Naktamun Lorespinner // Wheel of Fortune");
        g.become_prepared(lore);
        act(&mut g, Action::CastOmen(lore));
        settle(&mut g);
        assert_eq!(
            g.players[0].hand.len(),
            7,
            "{seats} seats: Wheel's seven, no Skimmer draw"
        );
        // A real card leaving still triggers it.
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let crypt = put(&mut g, 0, "Tormod's Crypt");
        act(&mut g, Action::Activate(crypt, 0));
        run(&mut g, only(vec![Target::Player(0)]));
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        assert_eq!(g.players[0].hand.len(), 8, "{seats} seats");
    }
}

// ---- Queue 14: a shield counter on a target permanent ----

#[test]
fn protection_magic_shields_up_to_three_creatures() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, seats - 1, "Grizzly Bears"); // anyone's
        let pm = hand(&mut g, 0, "Protection Magic");
        act(&mut g, Action::Cast(pm));
        run(&mut g, only(vec![Target::Object(a), Target::Object(b)]));
        assert_eq!(g.obj(a).shield_counters, 1, "{seats} seats");
        assert_eq!(g.obj(b).shield_counters, 1, "{seats} seats");
        // The shield stops a destroy.
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        run(&mut g, only(vec![Target::Object(a)]));
        assert_eq!(g.obj(a).zone, Zone::Battlefield);
        assert_eq!(g.obj(a).shield_counters, 0);
    }
}

// ---- Queue 17: Malevolent Whispers for madness on an opponent's turn ----

#[test]
fn malevolent_whispers_madness_on_an_opponents_turn_steals_its_target() {
    for seats in [2, 4] {
        let foe = if seats > 2 { 2 } else { 1 }; // non-adjacent at four seats
        let mut g = multi(seats);
        let bears = put(&mut g, foe, "Grizzly Bears");
        g.objects[bears.0 as usize].tapped = true;
        let mw = hand(&mut g, 0, "Malevolent Whispers");
        let thrill = hand(&mut g, 0, "Thrill of Possibility");
        turn_of(&mut g, 4, 1);
        // Seat 1's main phase: seat 0 gets priority and discards to an instant.
        advance(&mut g, |g| {
            g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert_eq!(g.active, 1);
        act(&mut g, Action::CastWith(thrill, mw));
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
        let before = life(&g);
        act(&mut g, Action::CastAlternative(mw));
        run(&mut g, only(vec![Target::Object(bears)]));
        assert_eq!(g.obj(bears).controller, 0, "{seats} seats: stolen");
        assert!(!g.obj(bears).tapped, "untapped");
        assert_eq!(g.power(bears), 4, "+2/+0");
        assert_eq!(life(&g), before, "no life paid");
    }
}

// ---- Queue 12: enchanted_cant_attack_or_block on an Aura with no static ability ----

#[test]
fn an_aura_with_only_the_cant_attack_or_block_flag_works() {
    // Heliod's Punishment stripped to its flag: an Aura with no static ability (as Cage of Hands).
    let mut defs: Vec<bolt_core::CardDef> = set("CMD").unwrap().defs.as_ref().clone();
    let hp = cid("Heliod's Punishment");
    defs[hp].statics.clear();
    defs[hp].activated.clear();
    defs[hp].zones.enters_with_kind_counters = 0;
    assert!(defs[hp].zones.enchanted_cant_attack_or_block);
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains, &plains];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(
        std::sync::Arc::new(defs),
        &decks,
        &[&a[..], &b[..]],
        options,
        7,
        0,
    );
    g.auto_pass = false;
    g.start_turn(3, 0);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let free = put(&mut g, 0, "Grizzly Bears");
    let aura = put(&mut g, 1, "Heliod's Punishment");
    let zcc = g.obj(bears).zcc;
    g.objects[aura.0 as usize].attached_to = Some((bears, zcc));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Attack(bears)), "enchanted: can't attack");
    assert!(l.contains(&Action::Attack(free)));
}

#[test]
fn every_lane_w3_c_k_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_K_SCRIPTED {
        supported(name);
    }
}
