//! Cards push 4, engine lane untilnext2: "until your next turn" kept as a turn number (goad, The One
//! Ring, Teferi's Protection, ...) ends as that player's next turn begins, also when an extra turn, a
//! reversed turn order or a player leaving comes after the effect (game/w4c_untilnext2.rs).
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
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

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// On to the end step of seat 0's turn `turn`, where it has priority with the Lightning Bolt in exile:
/// it could cast the Bolt before that step, and can't in it (CR 500.4).
fn over_in_the_end_step(g: &mut Game, turn: u32, bolt: ObjId) {
    let at = |step| move |g: &Game| (g.turn, g.step, g.pending) == (turn, step, Pending::Priority(0));
    advance(g, at(Step::Main2));
    assert!(can(g, Action::Cast(bolt)), "turn {turn}: up to its end step");
    advance(g, at(Step::End));
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert!(
        !can(g, Action::Cast(bolt)),
        "turn {turn}: over as its end step begins"
    );
}

/// On to seat 0's next priority.
fn my_priority(g: &mut Game) {
    advance(g, |g| g.pending == Pending::Priority(0));
}

/// Seat `p` takes an extra turn after this one, by a spell.
fn time_warp(g: &mut Game, p: usize) {
    let warp = hand(g, p, "Temporal Manipulation");
    act(g, Action::Cast(warp));
    settle(g);
}

/// Casts seat 0's `name`.
fn play(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    settle(g);
}

// ---- 1. Goad ----

/// Seat 0 goads the last seat's Wall of Omens (a defender: it never attacks) with Disrupt Decorum.
fn goaded(n: usize) -> (Game, ObjId) {
    let mut g = multi(n);
    let wall = put(&mut g, n - 1, "Wall of Omens");
    play(&mut g, "Disrupt Decorum");
    assert!(g.is_goaded(wall), "{n} seats");
    (g, wall)
}

#[test]
fn goad_lasts_through_the_other_seats_turns() {
    for n in [2, 4] {
        let (mut g, wall) = goaded(n);
        for q in 1..n {
            turn_of(&mut g, 3 + q as u32, q);
            assert!(g.is_goaded(wall), "{n} seats, seat {q}'s turn");
        }
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.is_goaded(wall), "{n} seats: your next turn");
        turn_of(&mut g, 4 + n as u32, 1);
        assert!(!g.is_goaded(wall), "{n} seats: it stays over");
    }
}

#[test]
fn goad_then_time_warp_ends_with_the_extra_turn() {
    for n in [2, 4] {
        let (mut g, wall) = goaded(n);
        time_warp(&mut g, 0);
        turn_of(&mut g, 4, 0);
        assert!(!g.is_goaded(wall), "{n} seats: the extra turn is your next turn");
        turn_of(&mut g, 5, 1);
        assert!(!g.is_goaded(wall), "{n} seats: over");
    }
}

#[test]
fn another_players_extra_turn_doesnt_shorten_goad() {
    for n in [2, 4] {
        let (mut g, wall) = goaded(n);
        turn_of(&mut g, 4, 1);
        time_warp(&mut g, 1);
        turn_of(&mut g, 5, 1);
        assert!(g.is_goaded(wall), "{n} seats: seat 1's extra turn");
        for q in 2..n {
            turn_of(&mut g, 4 + q as u32, q);
            assert!(g.is_goaded(wall), "{n} seats, seat {q}'s turn");
        }
        turn_of(&mut g, 4 + n as u32, 0);
        assert!(!g.is_goaded(wall), "{n} seats: your next turn");
    }
}

#[test]
fn goad_ends_early_as_the_turn_order_is_reversed() {
    let (mut g, wall) = goaded(4);
    turn_of(&mut g, 4, 1);
    g.lppc.reversed = true; // Aeon Engine
    assert!(g.is_goaded(wall));
    turn_of(&mut g, 5, 0);
    assert!(!g.is_goaded(wall), "your next turn");
}

#[test]
fn goad_ends_early_as_a_player_before_you_leaves() {
    let (mut g, wall) = goaded(4);
    g.concede(2);
    turn_of(&mut g, 5, 3);
    assert!(g.is_goaded(wall));
    turn_of(&mut g, 6, 0);
    assert!(!g.is_goaded(wall), "your next turn");
}

#[test]
fn goad_of_a_player_who_left_ends_when_their_turn_would_have_begun() {
    // CR 800.4m.
    let (mut g, wall) = goaded(4);
    g.concede(0);
    for q in 1..4 {
        turn_of(&mut g, 3 + q as u32, q);
        assert!(g.is_goaded(wall), "seat {q}'s turn");
    }
    turn_of(&mut g, 7, 1);
    assert!(!g.is_goaded(wall), "past the seat that left");
}

#[test]
fn another_players_extra_turn_doesnt_end_the_goad_of_a_player_who_left() {
    // CR 800.4m: seat 3's extra turn passes nobody; the order goes on from seat 1, to seat 2.
    let (mut g, wall) = goaded(4);
    g.concede(0);
    turn_of(&mut g, 4, 1);
    g.extra_turns.push(3);
    for (turn, q) in [(5, 3), (6, 2), (7, 3)] {
        turn_of(&mut g, turn, q);
        assert!(g.is_goaded(wall), "turn {turn}, seat {q}'s");
    }
    turn_of(&mut g, 8, 1);
    assert!(!g.is_goaded(wall), "past the seat that left");
}

#[test]
fn each_goading_players_goad_ends_with_their_own_turn() {
    let (mut g, wall) = goaded(4);
    turn_of(&mut g, 4, 1);
    let decorum = hand(&mut g, 1, "Disrupt Decorum");
    act(&mut g, Action::Cast(decorum));
    settle(&mut g);
    turn_of(&mut g, 7, 0);
    assert!(g.is_goaded(wall), "seat 0's is over, seat 1's isn't");
    turn_of(&mut g, 8, 1);
    assert!(!g.is_goaded(wall), "both over");
}

#[test]
fn goad_for_the_rest_of_the_game_never_ends() {
    for n in [2, 4] {
        let mut g = multi(n);
        let wall = put(&mut g, n - 1, "Wall of Omens");
        let zcc = g.obj(wall).zcc;
        g.goaded.push((wall, zcc, u32::MAX, 0)); // as Rendmaw's Birds
        turn_of(&mut g, 4 + n as u32, 1);
        assert!(g.is_goaded(wall), "{n} seats");
    }
}

#[test]
fn taunt_from_the_rampart_lets_them_block_on_your_extra_turn() {
    for n in [2, 4] {
        for warp in [true, false] {
            let mut g = multi(n);
            put(&mut g, 1, "Wall of Omens");
            let bears = put(&mut g, 0, "Grizzly Bears");
            play(&mut g, "Taunt from the Rampart");
            if warp {
                time_warp(&mut g, 0);
                turn_of(&mut g, 4, 0);
            }
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
            let attack = if n == 2 {
                Action::Attack(bears)
            } else {
                Action::AttackPlayer(bears, 1)
            };
            act(&mut g, attack);
            act(&mut g, Action::FinishAttacks);
            advance(&mut g, |g| {
                matches!(g.pending, Pending::DeclareBlockers(1)) || g.step == Step::Main2
            });
            let blocks = g
                .legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Block { .. }));
            assert_eq!(blocks, warp, "{n} seats, the extra turn: {warp}");
        }
    }
}

// ---- 2. Protection for a player, a locked life total ----

/// Whether `caster` (with priority) may aim a Lightning Bolt at seat 0; it's cast at something else
/// if it can be.
fn can_bolt_seat0(g: &mut Game, caster: usize) -> bool {
    let bolt = hand(g, caster, "Lightning Bolt");
    act(g, Action::Cast(bolt));
    let l = g.legal_actions();
    let offered = l.contains(&at_player(0));
    let other = *l.iter().find(|&&a| a != at_player(0)).unwrap_or(&l[0]);
    act(g, other);
    settle(g);
    offered
}

#[test]
fn the_one_rings_protection_ends_with_your_extra_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        play(&mut g, "The One Ring");
        assert!(!can_bolt_seat0(&mut g, 0), "{n} seats: protected");
        time_warp(&mut g, 0);
        turn_of(&mut g, 4, 0);
        assert!(can_bolt_seat0(&mut g, 0), "{n} seats: the extra turn");
        turn_of(&mut g, 5, 1);
        assert!(can_bolt_seat0(&mut g, 1), "{n} seats: after it");
    }
}

#[test]
fn the_one_rings_protection_lasts_past_another_players_extra_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        play(&mut g, "The One Ring");
        turn_of(&mut g, 4, 1);
        assert!(!can_bolt_seat0(&mut g, 1), "{n} seats");
        time_warp(&mut g, 1);
        turn_of(&mut g, 5, 1);
        assert!(!can_bolt_seat0(&mut g, 1), "{n} seats: seat 1's extra turn");
        let last = n - 1;
        if last > 1 {
            turn_of(&mut g, 4 + last as u32, last);
            assert!(!can_bolt_seat0(&mut g, last), "{n} seats: just before yours");
        }
        turn_of(&mut g, 4 + n as u32, 0);
        assert!(can_bolt_seat0(&mut g, 0), "{n} seats: your next turn");
    }
}

#[test]
fn the_one_rings_protection_ends_early_as_the_order_is_reversed() {
    let mut g = multi(4);
    play(&mut g, "The One Ring");
    turn_of(&mut g, 4, 1);
    g.lppc.reversed = true; // Aeon Engine
    turn_of(&mut g, 5, 0);
    assert!(can_bolt_seat0(&mut g, 0), "your next turn");
}

#[test]
fn teferis_protection_ends_with_your_extra_turn() {
    for n in [2, 4] {
        for warp in [true, false] {
            let mut g = multi(n);
            play(&mut g, "Teferi's Protection");
            if warp {
                g.extra_turns.push(0); // after the effect (the lands are phased out)
                turn_of(&mut g, 4, 0);
                let bolt = hand(&mut g, 0, "Lightning Bolt");
                act(&mut g, Action::Cast(bolt));
                act(&mut g, at_player(0));
                settle(&mut g);
                assert_eq!(life(&g)[0], 37, "{n} seats: your life total changes again");
            } else {
                turn_of(&mut g, 4, 1);
                assert!(!can_bolt_seat0(&mut g, 1), "{n} seats: protected");
            }
        }
    }
}

// ---- 3. "Until your next end step" ----

#[test]
fn until_your_next_end_step_ends_with_an_extra_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        turn_of(&mut g, 4, 1);
        my_priority(&mut g);
        top(&mut g, 0, "Lightning Bolt");
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let song = hand(&mut g, 0, "Opera Love Song");
        act(&mut g, Action::CastModal(song, 0));
        settle(&mut g);
        assert_eq!(g.obj(bolt).zone, Zone::Exile);
        g.extra_turns.push(0);
        turn_of(&mut g, 5, 0);
        assert!(can(&g, Action::Cast(bolt)), "{n} seats: before that end step");
        over_in_the_end_step(&mut g, 5, bolt);
        turn_of(&mut g, 6, if n == 2 { 0 } else { 2 });
        my_priority(&mut g);
        assert!(!can(&g, Action::Cast(bolt)), "{n} seats: after it");
    }
}

#[test]
fn until_your_next_end_step_is_this_turns_or_the_next_one_once_that_has_begun() {
    for n in [2, 4] {
        // In the main phase: this turn's end step.
        let mut g = multi(n);
        top(&mut g, 0, "Lightning Bolt");
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let song = hand(&mut g, 0, "Opera Love Song");
        act(&mut g, Action::CastModal(song, 0));
        settle(&mut g);
        assert_eq!(g.obj(bolt).zone, Zone::Exile);
        over_in_the_end_step(&mut g, 3, bolt);
        // In the end step: it lasts through this one, to the one of your next turn.
        let mut g = multi(n);
        advance(&mut g, |g| {
            g.step == Step::End && g.pending == Pending::Priority(0)
        });
        top(&mut g, 0, "Lightning Bolt");
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let song = hand(&mut g, 0, "Opera Love Song");
        act(&mut g, Action::CastModal(song, 0));
        settle(&mut g);
        my_priority(&mut g);
        assert_eq!((g.turn, g.step), (3, Step::End));
        assert!(can(&g, Action::Cast(bolt)), "{n} seats: still in this end step");
        turn_of(&mut g, 4, 1);
        my_priority(&mut g);
        assert!(can(&g, Action::Cast(bolt)), "{n} seats: another player's turn");
        let next = 3 + n as u32;
        turn_of(&mut g, next, 0);
        over_in_the_end_step(&mut g, next, bolt);
    }
}

/// On seat 1's turn 4, seat 0 (holding priority) has `play` exile the Lightning Bolt on top of its
/// library until its next end step, then takes an extra turn. It may cast the Bolt until that turn's
/// end step.
fn ends_with_the_extra_turn(n: usize, name: &str, play: impl Fn(&mut Game)) {
    let mut g = multi(n);
    turn_of(&mut g, 4, 1);
    my_priority(&mut g);
    let bolt = top(&mut g, 0, "Lightning Bolt");
    play(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Exile, "{name}, {n} seats");
    g.extra_turns.push(0);
    turn_of(&mut g, 5, 0);
    assert!(
        can(&g, Action::Cast(bolt)),
        "{name}, {n} seats: before that end step"
    );
    over_in_the_end_step(&mut g, 5, bolt);
    turn_of(&mut g, 6, if n == 2 { 0 } else { 2 });
    my_priority(&mut g);
    assert!(!can(&g, Action::Cast(bolt)), "{name}, {n} seats: after it");
}

#[test]
fn haste_magics_card_is_playable_to_the_extra_turns_end_step() {
    for n in [2, 4] {
        ends_with_the_extra_turn(n, "Haste Magic", |g| {
            let bears = put(g, 0, "Grizzly Bears");
            let magic = hand(g, 0, "Haste Magic");
            act(g, Action::Cast(magic));
            run(g, want(vec![at_object(bears)]));
        });
    }
}

#[test]
fn intis_card_is_playable_to_the_extra_turns_end_step() {
    for n in [2, 4] {
        ends_with_the_extra_turn(n, "Inti", |g| {
            put(g, 0, "Inti, Seneschal of the Sun");
            // Drawn and discarded; the Bolt is the top card then.
            top(g, 0, "Plains");
            top(g, 0, "Plains");
            let search = hand(g, 0, "Frantic Search");
            act(g, Action::Cast(search));
            settle(g);
        });
    }
}

#[test]
fn dragonhawks_cards_and_damage_come_with_the_extra_turns_end_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Vedalken Orrery"); // spells as though they had flash
        turn_of(&mut g, 4, 1);
        my_priority(&mut g);
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let hawk = hand(&mut g, 0, "Dragonhawk, Fate's Tempest");
        act(&mut g, Action::Cast(hawk));
        settle(&mut g);
        assert_eq!(g.obj(bolt).zone, Zone::Exile, "one creature with power 4 or more");
        g.extra_turns.push(0);
        turn_of(&mut g, 5, 0);
        assert!(can(&g, Action::Cast(bolt)), "{n} seats: before that end step");
        assert_eq!(life(&g), vec![40; n], "{n} seats: no damage yet");
        over_in_the_end_step(&mut g, 5, bolt);
        turn_of(&mut g, 6, if n == 2 { 0 } else { 2 });
        let lives: Vec<i32> = (0..n).map(|q| if q == 0 { 40 } else { 38 }).collect();
        assert_eq!(life(&g), lives, "{n} seats: 2 for the card still exiled");
        my_priority(&mut g);
        assert!(!can(&g, Action::Cast(bolt)), "{n} seats: after it");
        turn_of(&mut g, 7, if n == 2 { 1 } else { 3 });
        assert_eq!(life(&g), lives, "{n} seats: only once");
    }
}

// ---- 4. Every other duration kept as a turn number, set as its effect sets it ----

/// Turn 3 at 4 seats: each of seat 0's durations expects its next turn to be turn 7.
fn all_durations() -> (Game, ObjId) {
    let mut g = multi(4);
    let wall = put(&mut g, 3, "Wall of Omens");
    let zcc = g.obj(wall).zcc;
    g.instant_sorcery_discount_until.push((0, 7, 1)); // Ral, Leyline Prodigy
    g.damage_to_you_prevented_until[0] = Some(7); // Morningtide's Light
    g.player_protected_until[0] = Some(7);
    g.lppc.protected_from.push((0, 1, 7)); // Eon Frolicker
    g.lpo.cant_attack_until.push((1, 0, 7)); // Orzhov Advokist
    g.lppb.g5.life_tax.push((0, 7)); // Sivitri, Dragon Master
    g.life_locked_until[0] = Some(7);
    g.w4cuntilnext2.life_locks[0] = true;
    g.cant_attack_until.push((wall, zcc, 7)); // Twisted Caverns
    g.w4cuntilnext2.cant_attack.push((wall, zcc, 7, 0));
    g.lppd.cant_block.push((wall, zcc, 7)); // Taunt from the Rampart
    g.w4cuntilnext2.cant_block.push((wall, zcc, 7, 0));
    g.goaded.push((wall, zcc, 7, 0));
    (g, wall)
}

/// How many of them still last this turn.
fn lasting(g: &Game) -> usize {
    let on = |until: u32| usize::from(g.turn < until);
    let some = |until: Option<u32>| until.map_or(0, on);
    g.instant_sorcery_discount_until
        .iter()
        .map(|e| on(e.1))
        .sum::<usize>()
        + some(g.damage_to_you_prevented_until[0])
        + some(g.player_protected_until[0])
        + g.lppc.protected_from.iter().map(|e| on(e.2)).sum::<usize>()
        + g.lpo.cant_attack_until.iter().map(|e| on(e.2)).sum::<usize>()
        + g.lppb.g5.life_tax.iter().map(|e| on(e.1)).sum::<usize>()
        + some(g.life_locked_until[0])
        + g.cant_attack_until.iter().map(|e| on(e.2)).sum::<usize>()
        + g.lppd.cant_block.iter().map(|e| on(e.2)).sum::<usize>()
        + g.goaded.iter().map(|e| on(e.2)).sum::<usize>()
}

#[test]
fn every_duration_lasts_to_your_next_turn() {
    let (mut g, _) = all_durations();
    for q in 1..4 {
        turn_of(&mut g, 3 + q as u32, q);
        assert_eq!(lasting(&g), 10, "seat {q}'s turn");
    }
    turn_of(&mut g, 7, 0);
    assert_eq!(lasting(&g), 0, "your next turn");
    turn_of(&mut g, 8, 1);
    assert_eq!(lasting(&g), 0, "they stay over");
}

#[test]
fn every_duration_ends_with_your_extra_turn() {
    let (mut g, _) = all_durations();
    g.extra_turns.push(0);
    turn_of(&mut g, 4, 0);
    assert_eq!(lasting(&g), 0);
}

#[test]
fn every_duration_lasts_through_other_players_extra_turns() {
    let (mut g, _) = all_durations();
    g.extra_turns.extend([2, 3]);
    for (turn, q) in [(4, 3), (5, 2), (6, 1), (7, 2), (8, 3)] {
        turn_of(&mut g, turn, q);
        assert_eq!(lasting(&g), 10, "turn {turn}");
    }
    turn_of(&mut g, 9, 0);
    assert_eq!(lasting(&g), 0, "your next turn");
}

#[test]
fn every_duration_of_a_player_who_left_ends_in_time() {
    // Those that are about another player or a creature (CR 800.4m).
    let (mut g, wall) = all_durations();
    g.concede(0);
    turn_of(&mut g, 6, 3);
    assert!(g.cant_attack_until.iter().any(|e| e.0 == wall && g.turn < e.2));
    assert!(g.lppd.cant_block.iter().any(|e| e.0 == wall && g.turn < e.2));
    turn_of(&mut g, 7, 1);
    assert_eq!(lasting(&g), 0);
}

#[test]
fn the_second_doctors_ban_is_for_their_next_turn_whenever_it_comes() {
    let mut g = multi(4);
    g.lppd.cant_attack.push((1, 0, 4)); // seat 1 can't attack seat 0 during seat 1's next turn
    let now = |g: &Game| g.lppd.cant_attack.iter().any(|e| e.2 == g.turn);
    g.extra_turns.push(0);
    turn_of(&mut g, 4, 0);
    assert!(!now(&g), "not theirs yet");
    turn_of(&mut g, 5, 1);
    assert!(now(&g), "their next turn");
    turn_of(&mut g, 6, 2);
    assert!(!now(&g), "over");
    turn_of(&mut g, 9, 1);
    assert!(!now(&g), "only the one turn");
}
