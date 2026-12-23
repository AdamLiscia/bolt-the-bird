//! Cards push 4, lane PC7: Commander precon cards. Scripts in src/scripts/w4_pc7.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn commander(g: &Game, p: usize) -> ObjId {
    let mut all = g.command.iter().copied();
    all.find(|&c| g.obj(c).owner == p).expect("the commander")
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Declares `attackers` against seat `q`, with the attack triggers still to resolve.
fn declare(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
}

/// Casts Chromeshell Crab face down and turns it up, answering its trigger with `f`.
fn crab_up(g: &mut Game, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, "Chromeshell Crab");
    act(g, Action::CastAlternative(c));
    settle(g);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2), "face down");
    let lands = untapped_lands(g, 0);
    act(g, Action::Activate(c, 0));
    assert_eq!(untapped_lands(g, 0), lands - 5, "morph {{4}}{{U}}");
    run(g, f);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3), "face up");
    c
}

#[test]
fn chromeshell_crab_turned_up_exchanges_two_creatures() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n / 2; // seat 1 of 2, seat 2 of 4
        let lions = put(&mut g, 0, "Savannah Lions");
        let angel = put(&mut g, q, "Serra Angel");
        let mut offers = Vec::new();
        let crab = crab_up(&mut g, |g| {
            let l = object_targets(g);
            if !l.is_empty() {
                offers.push(l.clone());
            }
            let wanted = [lions, angel].into_iter().find(|x| l.contains(x));
            wanted.map_or_else(|| yes_or_first(g), |x| Action::Target(obj(x)))
        });
        assert_eq!(offers.len(), 2, "{n} seats: two targets");
        assert!(offers[0].contains(&crab) && offers[0].contains(&lions) && !offers[0].contains(&angel));
        assert_eq!(offers[1], [angel], "{n} seats: only an opponent's creature");
        assert_eq!(g.obj(angel).controller, 0, "{n} seats");
        assert_eq!(g.obj(lions).controller, q, "{n} seats");
        // The exchange has no duration.
        let (turn, next) = (g.turn + 1, (g.active + 1) % n);
        turn_of(&mut g, turn, next);
        assert_eq!((g.obj(angel).controller, g.obj(lions).controller), (0, q));
    }
}

#[test]
fn chromeshell_crab_may_decline_and_does_nothing_cast_face_up() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let angel = put(&mut g, 1, "Serra Angel");
    let mut asked = false;
    crab_up(&mut g, |g| {
        asked |= g.legal_actions().contains(&Action::No);
        no_or_first(g)
    });
    assert!(asked, "you may");
    assert_eq!((g.obj(lions).controller, g.obj(angel).controller), (0, 1));
    let c = hand(&mut g, 0, "Chromeshell Crab");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!((g.power(c), g.obj(c).zone), (3, Zone::Battlefield));
    assert_eq!((g.obj(lions).controller, g.obj(angel).controller), (0, 1));
}

#[test]
fn road_of_return_returns_a_permanent_card_or_your_commander() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let (mine, other) = (commander(&g, 0), commander(&g, 1));
    let road = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(road, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert!(!offered.contains(&bolt) && !offered.contains(&theirs));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(mine).zone, Zone::Command, "only the first mode");
    assert_eq!(untapped_lands(&g, 0), 25 - 2, "{{G}}{{G}}");

    let ring = graveyard(&mut g, 0, "Sol Ring");
    let road = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(road, 1));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(other).zone, Zone::Command);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard, "only the second mode");
}

#[test]
fn road_of_return_entwined_does_both_for_two_more() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let mine = commander(&g, 0);
    let road = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(road, 2));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!((g.obj(ring).zone, g.obj(mine).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(untapped_lands(&g, 0), 25 - 4, "{{G}}{{G}} and {{2}}");
}

#[test]
fn victorys_herald_gives_the_attackers_flying_and_lifelink() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let herald = put(&mut g, 0, "Victory's Herald");
        let lions = put(&mut g, 0, "Savannah Lions");
        let home = put(&mut g, 0, "Grizzly Bears");
        let both = Keywords::FLYING.with(Keywords::LIFELINK);
        declare(&mut g, &[herald, lions], q);
        settle(&mut g);
        for x in [herald, lions] {
            assert!(g.keywords(x).has(both), "{n} seats");
        }
        assert!(!g.keywords(home).has(Keywords::FLYING) && !g.keywords(home).has(Keywords::LIFELINK));
        let before = life(&g);
        let turn = g.turn;
        advance(&mut g, |g| g.step == Step::Main2);
        let mut want = before;
        want[0] += 4 + g.power(lions);
        want[q] -= 4 + g.power(lions);
        assert_eq!(life(&g), want, "{n} seats");
        turn_of(&mut g, turn + 1, 1);
        assert!(!g.keywords(lions).has(Keywords::FLYING) && !g.keywords(lions).has(Keywords::LIFELINK));
        assert!(g.keywords(herald).has(Keywords::FLYING), "its own");
        assert!(!g.keywords(herald).has(Keywords::LIFELINK));
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// `cast_with` for a kicked spell, a split card's other half or X.
fn play_with(g: &mut Game, how: Action, f: impl FnMut(&Game) -> Action) {
    act(g, how);
    run(g, f);
}

/// Passes priority until seat `q` has it.
fn pass_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 10, "seat {q} never gets priority: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn orims_thunder_kicked_deals_the_destroyed_permanents_mana_value() {
    for kicked in [false, true] {
        let mut g = game2();
        let tax = put(&mut g, 1, "Propaganda"); // mana value 3
        let ring = put(&mut g, 1, "Sol Ring");
        let angel = put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Orim's Thunder");
        let how = if kicked {
            Action::CastKicked(c)
        } else {
            Action::Cast(c)
        };
        let mut offers = Vec::new();
        play_with(&mut g, how, |g| {
            let l = object_targets(g);
            offers.push(l.clone());
            let want = if l.contains(&tax) { tax } else { angel };
            Action::Target(obj(want))
        });
        assert_eq!(untapped_lands(&g, 0), if kicked { 25 - 4 } else { 25 - 3 });
        assert_eq!(offers.len(), if kicked { 2 } else { 1 });
        assert!(
            offers[0].contains(&ring) && !offers[0].contains(&angel),
            "artifact or enchantment"
        );
        assert_eq!(zone(&g, tax), Zone::Graveyard);
        assert_eq!(zone(&g, ring), Zone::Battlefield);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        assert_eq!(g.obj(angel).damage, if kicked { 3 } else { 0 });
    }
}

#[test]
fn sublime_exhalation_costs_one_less_per_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let all: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Serra Angel")).collect();
        let c = hand(&mut g, 0, "Sublime Exhalation");
        cast_with(&mut g, c, first);
        assert_eq!(untapped_lands(&g, 0), 25 - (7 - (n - 1)), "{n} seats");
        assert!(all.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    }
}

#[test]
fn curtains_call_destroys_two_different_creatures_undaunted() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n / 2;
        let a = put(&mut g, q, "Serra Angel");
        let b = put(&mut g, n - 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Savannah Lions");
        let c = hand(&mut g, 0, "Curtains' Call");
        let mut offers = Vec::new();
        cast_with(&mut g, c, |g| {
            let l = object_targets(g);
            offers.push(l.clone());
            Action::Target(obj(if l.contains(&a) { a } else { b }))
        });
        assert_eq!(untapped_lands(&g, 0), 25 - (6 - (n - 1)), "{n} seats");
        assert_eq!(offers.len(), 2, "two targets");
        assert!(offers[1].contains(&b) && offers[1].contains(&mine) && !offers[1].contains(&a));
        assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
        assert_eq!(zone(&g, mine), Zone::Battlefield);
    }
}

#[test]
fn full_flowering_populates_x_times() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Full Flowering");
    play_with(&mut g, Action::CastX(c, 1), first);
    assert_eq!(
        g.permanents(0).filter(|&x| g.is_token(x)).count(),
        0,
        "no token to copy"
    );
    let mut g = game2();
    let outburst = hand(&mut g, 0, "Hordeling Outburst");
    cast_with(&mut g, outburst, first);
    let made = tokens(&g, 0, "Goblin").len();
    assert_eq!(made, 3);
    let before = untapped_lands(&g, 0);
    let c = hand(&mut g, 0, "Full Flowering");
    play_with(&mut g, Action::CastX(c, 2), first);
    assert_eq!(untapped_lands(&g, 0), before - 5, "{{X}}{{X}}{{G}}");
    assert_eq!(tokens(&g, 0, "Goblin").len(), made + 2);
}

#[test]
fn heart_piercer_manticore_throws_the_sacrificed_creatures_power() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n / 2;
        let angel = put(&mut g, 0, "Serra Angel");
        let c = hand(&mut g, 0, "Heart-Piercer Manticore");
        let mut own = false;
        let before = life(&g);
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            own |= l.contains(&Action::Pick(c));
            [
                Action::Yes,
                Action::Pick(angel),
                Action::Target(Target::Player(q)),
            ]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
        });
        assert!(!own, "another creature");
        assert_eq!(
            (zone(&g, angel), zone(&g, c)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        let mut want = before;
        want[q] -= 4;
        assert_eq!(life(&g), want, "{n} seats");
    }
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Heart-Piercer Manticore");
    let before = life(&g);
    cast_with(&mut g, c, no_or_first);
    assert_eq!(
        (zone(&g, angel), life(&g)),
        (Zone::Battlefield, before),
        "you may"
    );
}

#[test]
fn heart_piercer_manticore_embalms_as_a_white_zombie() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Heart-Piercer Manticore");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g);
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Exile, "exiled as a cost");
    assert_eq!(untapped_lands(&g, 0), 25 - 6);
    run(&mut g, |g| {
        let l = g.legal_actions();
        [
            Action::Yes,
            Action::Pick(bears),
            Action::Target(Target::Player(1)),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    let made = tokens(&g, 0, "Heart-Piercer Manticore");
    assert_eq!(made.len(), 1);
    let t = made[0];
    assert_eq!(g.colors_of(t), [true, false, false, false, false]);
    assert!(g.has_subtype(t, "Zombie") && g.has_subtype(t, "Manticore"));
    assert_eq!(
        (g.power(t), g.toughness(t), g.def_of(t).cost.mana_value()),
        (4, 3, 0)
    );
    assert_eq!(life(&g)[1], before[1] - 2, "it has the enters trigger");
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    // Only as a sorcery.
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Heart-Piercer Manticore");
    turn_of(&mut g, 4, 1);
    pass_to(&mut g, 0);
    assert!(!can(&g, Action::Activate(c, 0)));
}

#[test]
fn enchanters_bane_burns_the_controller_unless_they_sacrifice() {
    for n in [2, 4] {
        for pays in [false, true] {
            let mut g = game_n(n);
            let q = n / 2;
            put(&mut g, 0, "Enchanter's Bane");
            let study = put(&mut g, q, "Rhystic Study"); // mana value 3
            let ring = put(&mut g, q, "Sol Ring");
            let before = life(&g);
            advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
            assert_eq!(g.step, Step::End);
            assert!(object_targets(&g).contains(&study) && !object_targets(&g).contains(&ring));
            let mut asked = Vec::new();
            run(&mut g, |g| {
                if can(g, Action::No) {
                    asked.push(g.pending);
                    return if pays { Action::Yes } else { Action::No };
                }
                pick(vec![obj(study)])(g)
            });
            assert_eq!(asked, [Pending::Decide(q)], "that player's choice");
            let mut want = before;
            if !pays {
                want[q] -= 3;
            }
            assert_eq!(life(&g), want, "{n} seats");
            let there = if pays { Zone::Graveyard } else { Zone::Battlefield };
            assert_eq!(zone(&g, study), there);
        }
    }
}

#[test]
fn giggling_skitterspike_hits_each_opponent_and_becomes_monstrous_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let spike = put(&mut g, 0, "Giggling Skitterspike");
        let less = |v: &[i32], k: i32| -> Vec<i32> {
            v.iter()
                .enumerate()
                .map(|(p, x)| if p == 0 { *x } else { x - k })
                .collect()
        };
        act(&mut g, Action::Activate(spike, 0));
        settle(&mut g);
        assert_eq!((g.power(spike), g.obj(spike).counters), (6, 5));
        act(&mut g, Action::Activate(spike, 0));
        settle(&mut g);
        assert_eq!(g.obj(spike).counters, 5, "monstrous already");
        // The target of a spell: before the spell resolves.
        let before = life(&g);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(spike)]));
        assert_eq!(life(&g), less(&before, 6), "{n} seats: targeted");
        assert_eq!(zone(&g, spike), Zone::Battlefield, "indestructible");
        // Attacking.
        let before = life(&g);
        declare(&mut g, &[spike], q);
        settle(&mut g);
        assert_eq!(life(&g), less(&before, 6), "{n} seats: attacks");
        // Blocking, on seat 1's turn.
        let bears = put(&mut g, 1, "Grizzly Bears");
        let next = g.turn + 1;
        turn_of(&mut g, next, 1);
        g.objects[spike.0 as usize].tapped = false; // it attacked
        declare(&mut g, &[bears], 0);
        settle(&mut g);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        let before = life(&g);
        act(
            &mut g,
            Action::Block {
                blocker: spike,
                attacker: bears,
            },
        );
        act(&mut g, Action::FinishBlocks);
        settle(&mut g);
        assert_eq!(life(&g), less(&before, 6), "{n} seats: blocks");
    }
}

#[test]
fn gleeful_arsonist_burns_the_caster_and_has_undying() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n / 2;
        let arsonist = put(&mut g, 0, "Gleeful Arsonist");
        let mine = hand(&mut g, 0, "Lightning Bolt");
        let before = life(&g);
        cast_with(&mut g, mine, pick(vec![Target::Player(q)]));
        let mut want = before;
        want[q] -= 3;
        assert_eq!(life(&g), want, "not for your own spell");
        // Seat q bolts it: 1 damage first, then it dies and comes back.
        let bolt = hand(&mut g, q, "Lightning Bolt");
        pass_to(&mut g, q);
        cast_with(&mut g, bolt, pick(vec![obj(arsonist)]));
        want[q] -= 1;
        assert_eq!(life(&g), want, "{n} seats");
        assert_eq!(zone(&g, arsonist), Zone::Battlefield);
        assert_eq!((g.power(arsonist), g.toughness(arsonist)), (2, 3), "undying");
        let bolt = hand(&mut g, q, "Lightning Bolt");
        pass_to(&mut g, q);
        cast_with(&mut g, bolt, pick(vec![obj(arsonist)]));
        want[q] -= 2;
        assert_eq!(life(&g), want, "its power now");
        assert_eq!(zone(&g, arsonist), Zone::Graveyard, "it had a +1/+1 counter");
    }
}

#[test]
fn gleeful_arsonist_ignores_creature_spells() {
    let mut g = game2();
    put(&mut g, 0, "Gleeful Arsonist");
    turn_of(&mut g, 4, 1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    let before = life(&g);
    cast_with(&mut g, bears, first);
    assert_eq!(life(&g), before);
}

#[test]
fn leechridden_swamp_drains_with_two_black_permanents() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let swamp = hand(&mut g, 0, "Leechridden Swamp");
        act(&mut g, Action::PlayLand(swamp));
        assert!(g.obj(swamp).tapped, "enters tapped");
        let swamp = put(&mut g, 0, "Leechridden Swamp");
        assert!(g.has_subtype(swamp, "Swamp"));
        put(&mut g, 0, "Highborn Vampire");
        put(&mut g, n - 1, "Highborn Vampire");
        put(&mut g, 0, "Serra Angel");
        assert!(
            !can(&g, Action::Activate(swamp, 0)),
            "one black permanent of yours"
        );
        put(&mut g, 0, "Highborn Vampire");
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::Activate(swamp, 0));
        settle(&mut g);
        assert_eq!(untapped_lands(&g, 0), lands - 2, "{{B}}, {{T}}");
        let want: Vec<i32> = (0..n).map(|p| if p == 0 { 40 } else { 39 }).collect();
        assert_eq!(life(&g), want, "{n} seats");
    }
}

#[test]
fn oversimplify_gives_each_player_a_fractal_as_big_as_what_they_lost() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n / 2;
        let angel = put(&mut g, 0, "Serra Angel");
        let bears = put(&mut g, 0, "Grizzly Bears");
        // Theirs, but controlled by seat q: it counts for its controller.
        let stolen = put(&mut g, 0, "Highborn Vampire");
        g.objects[stolen.0 as usize].controller = q;
        let c = hand(&mut g, 0, "Oversimplify");
        cast_with(&mut g, c, first);
        for x in [angel, bears, stolen] {
            assert_eq!(zone(&g, x), Zone::Exile);
        }
        for p in 0..n {
            let made = tokens(&g, p, "Fractal");
            let want = [(0, 6), (q, 4)].into_iter().find(|w| w.0 == p);
            let got: Vec<(i32, i32)> = made.iter().map(|&x| (g.power(x), g.toughness(x))).collect();
            let want: Vec<(i32, i32)> = want.into_iter().map(|w| (w.1, w.1)).collect();
            assert_eq!(got, want, "seat {p} of {n}: a 0/0 dies");
            for &x in &made {
                assert_eq!(g.colors_of(x), [false, true, false, false, true]);
            }
        }
    }
}

#[test]
fn filigree_racer_gives_an_instant_jump_start() {
    let mut g = game2();
    let racer = hand(&mut g, 0, "Filigree Racer");
    cast_with(&mut g, racer, first);
    assert_eq!(g.players[0].energy, 4);
    g.objects[racer.0 as usize].since_turn = 0;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let dead = graveyard(&mut g, 0, "Serra Angel");
    let ways = |g: &Game| -> Vec<Action> {
        let mut l = g.legal_actions();
        l.retain(
            |a| matches!(a, Action::CastFromGraveyardAs(c, _) | Action::CastFromGraveyard(c) if *c == bolt),
        );
        l
    };
    let fodder = hand(&mut g, 0, "Savannah Lions");
    assert!(ways(&g).is_empty());
    act(&mut g, Action::ActivateWith(racer, 0, bears));
    settle(&mut g);
    assert!(g.types_of(racer).creature && g.obj(bears).tapped, "crew 1");
    declare(&mut g, &[racer], 1);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        yes_or_first(g)
    });
    assert_eq!(offered, [bolt], "an instant or sorcery card");
    assert!(!offered.contains(&dead));
    assert_eq!(g.players[0].energy, 2);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    let before = life(&g);
    let way = ways(&g);
    assert_eq!(way.len(), 1, "jump-start");
    act(&mut g, way[0]);
    let mut guard = 0;
    while zone(&g, bolt) != Zone::Stack {
        guard += 1;
        assert!(guard < 5, "{:?}", g.pending);
        let l = g.legal_actions();
        let a = [Action::Pick(fodder), Action::Cast(bolt)]
            .into_iter()
            .find(|a| l.contains(a));
        act(&mut g, a.expect("the discard, then the cast"));
    }
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 3);
    assert_eq!((zone(&g, fodder), zone(&g, bolt)), (Zone::Graveyard, Zone::Exile));
}

#[test]
fn filigree_racer_may_keep_its_energy_and_jump_start_ends() {
    for pays in [false, true] {
        let mut g = game2();
        let racer = put(&mut g, 0, "Filigree Racer");
        g.players[0].energy = 4;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        hand(&mut g, 0, "Savannah Lions");
        act(&mut g, Action::ActivateWith(racer, 0, bears));
        settle(&mut g);
        declare(&mut g, &[racer], 1);
        run(&mut g, if pays { yes_or_first } else { no_or_first });
        assert_eq!(g.players[0].energy, if pays { 2 } else { 4 });
        turn_of(&mut g, 4, 1);
        pass_to(&mut g, 0);
        let any = |a: &Action| matches!(a, Action::CastFromGraveyardAs(c, _) | Action::CastFromGraveyard(c) if *c == bolt);
        assert!(!g.legal_actions().iter().any(any), "until end of turn");
    }
}

#[test]
fn find_returns_up_to_two_creature_cards() {
    let mut g = game2();
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Find // Finality");
    act(&mut g, Action::Cast(c));
    let mut offers = Vec::new();
    run(&mut g, |g| {
        offers.push(object_targets(g));
        pick(vec![obj(angel), obj(bears)])(g)
    });
    assert_eq!(untapped_lands(&g, 0), 25 - 2, "{{B/G}}{{B/G}}");
    assert!(offers.iter().all(|l| !l.contains(&bolt) && !l.contains(&theirs)));
    assert!(offers[1..].iter().all(|l| !l.contains(&angel)), "another card");
    assert_eq!((zone(&g, angel), zone(&g, bears)), (Zone::Hand, Zone::Hand));
    let c = hand(&mut g, 0, "Find // Finality");
    let lions = graveyard(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(c));
    assert!(can(&g, Action::No), "up to two");
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(zone(&g, lions), Zone::Graveyard);
}

#[test]
fn finality_shrinks_everything_after_the_counters() {
    for yes in [true, false] {
        let mut g = game_n(4);
        let mine = put(&mut g, 0, "Highborn Vampire"); // 4/3
        let other = put(&mut g, 0, "Serra Angel");
        let theirs = put(&mut g, 2, "Serra Angel");
        let c = hand(&mut g, 0, "Find // Finality");
        act(&mut g, Action::CastOmen(c));
        assert_eq!(untapped_lands(&g, 0), 25 - 6, "{{4}}{{B}}{{G}}");
        let (mut asked, mut offered) = (false, Vec::new());
        run(&mut g, |g| {
            let l = g.legal_actions();
            asked |= l.contains(&Action::No);
            offered.extend(l.iter().filter_map(|a| match a {
                Action::Pick(x) | Action::Target(Target::Object(x)) => Some(*x),
                _ => None,
            }));
            let onto = [Action::Pick(mine), Action::Target(obj(mine))]
                .into_iter()
                .find(|a| l.contains(a));
            onto.unwrap_or_else(|| if yes { yes_or_first(g) } else { no_or_first(g) })
        });
        assert!(asked, "you may");
        assert!(!offered.contains(&theirs), "a creature you control");
        assert_eq!(
            (zone(&g, other), zone(&g, theirs)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        if yes {
            assert!(offered.contains(&other), "your choice");
            assert_eq!((g.power(mine), g.toughness(mine)), (2, 1), "4/3, +2/+2, -4/-4");
            turn_of(&mut g, 4, 1);
            assert_eq!((g.power(mine), g.toughness(mine)), (6, 5));
        } else {
            assert_eq!(zone(&g, mine), Zone::Graveyard);
        }
    }
}

#[test]
fn sire_of_stagnation_exiles_two_of_that_players_cards() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n / 2;
        let sire = put(&mut g, 0, "Sire of Stagnation");
        assert_eq!(g.colors_of(sire), [false; 5], "devoid");
        let mine = hand(&mut g, 0, "Plains");
        let cards = |g: &Game| -> Vec<(usize, usize)> {
            (0..n)
                .map(|p| (g.players[p].library.len(), g.players[p].hand.len()))
                .collect()
        };
        let before = cards(&g);
        act(&mut g, Action::PlayLand(mine));
        settle(&mut g);
        assert_eq!(cards(&g)[0].0, before[0].0, "not for your own land");
        let turn = g.turn + q as u32;
        turn_of(&mut g, turn, q);
        let land = hand(&mut g, q, "Plains");
        let mut want = cards(&g);
        let exiled = g.exile.len();
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        want[q] = (want[q].0 - 2, want[q].1 - 1);
        want[0] = (want[0].0 - 2, want[0].1 + 2);
        assert_eq!(cards(&g), want, "{n} seats");
        assert_eq!(g.exile.len(), exiled + 2);
    }
}

#[test]
fn every_lane_w4_pc7_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC7_SCRIPTED {
        supported(name);
    }
    // Silumgar Assassin: already scripted on facedown
    // Round two, parked (claims released):
    // Disorienting Choice: [needs:group] "For each opponent, choose up to one ... that player controls" (chosen, not targeted), "its controller may exile it", then a search for up to as many land cards as chosen permanents are still there
    // Fear of Burning Alive: [needs:cond] delirium as a trigger's condition ("if there are four or more card types among cards in your graveyard": only StaticCondition has it); the damage trigger's "target creature that player controls" also has to be tied to the damaged opponent
    // Grist, the Hunger Tide: [needs:other] "As long as Grist isn't on the battlefield, it's a 1/1 Insect creature in addition to its other types", and "If an Insect card was milled this way, put a loyalty counter on Grist and repeat this process" (the Insect token exists now)
    // Ishkanah, Grafwidow: [needs:cond] delirium as a trigger's condition ("When Ishkanah enters, if there are four or more card types among cards in your graveyard"): nothing else is missing (spider_1_2_green_reach and the life loss per Spider exist)
    // Kefnet the Mindful: [needs:restrict2] "can't attack or block unless you have seven or more cards in hand"; also "you may return a land you control to its owner's hand" (ReturnLandYouControl is not optional by itself)
    // Kheru Spellsnatcher: [needs:zonecast2] CounterExilePermanent exiles and gives the lasting free cast for permanent spells only: here "exile it ... You may cast that card without paying its mana cost for as long as it remains exiled" holds for any spell, and only if it was countered
    // Old Stickfingers: [needs:reveal] "reveal cards from the top of your library until you reveal X creature cards. Put all creature cards revealed this way into your graveyard, then put the rest on the bottom", X the cast spell's X (the */* exists: w3c_a's cda)
    // Phenomenon Investigators: [needs:tokens][needs:token=2/2 black Horror enchantment creature] also "you may return a nonland permanent you own to your hand. If you do, draw a card" (chosen, not targeted)
    // Polluted Cistern // Dim Oubliette: [needs:count2] "Whenever one or more cards are put into your graveyard from your library, each opponent loses 1 life for each card type among those cards": the trigger doesn't say which cards
    // Primordial Mist: [needs:zonecast2][needs:actcost2] a cost "Exile a face-down permanent you control face up", then "You may play that card this turn"; and "you may manifest the top card of your library" as a plain effect
    // Rakdos, Lord of Riots: [needs:cond] "You can't cast Rakdos unless an opponent lost life this turn": a condition on casting the spell itself (the discount exists: W3cDCount::LifeOpponentsLostThisTurn)
    // Shriekwood Devourer: [needs:count2] "untap up to X lands, where X is the greatest power among those creatures": UntapLandsUpToChosen takes a fixed number (H's Repeat has no greatest power among the attackers)
    // Skaab Ruinator: [needs:castcost] "As an additional cost to cast this spell, exile three creature cards from your graveyard" from the hand as well (W3cEWay has it for the cast from the graveyard only)
    // Spiked Corridor // Torture Pit: [needs:prevent] Torture Pit: "If a source you control would deal noncombat damage to an opponent, it deals that much damage plus 2 instead", as a right door (devil_1_1_red_dies_damage exists)
    // Spirit-Sister's Call: [needs:choice] "You may sacrifice a permanent that shares a card type with the chosen card. If you do, return the chosen card", and the returned permanent's exile instead of leaving
    // Thirst for Meaning: [needs:choice] "discard two cards unless you discard an enchantment card": only DiscardTwoUnlessCreature exists, and W3cBAct::Discard has no filter
    // Verge Rangers: [needs:zonecast2] "As long as an opponent controls more lands than you, you may play lands from the top of your library": lands_from_top has no condition
    // Zimone's Hypothesis: [needs:choice] "choose odd or even. Return each creature with power of the chosen quality to its owner's hand": no choice of a parity, no power parity in a group
    // Aether Refinery: [needs:prevent][needs:token=X/X black Aetherborn creature] "If you would get one or more {E}, you get twice that many {E} instead": no replacement of energy gained
    // Altar of the Goyf: [needs:atktrig] "Whenever a creature you control attacks alone, it gets +X/+X": YouAttack doesn't say how many attacked or which one, and Exalted is a fixed +1/+1
    // Ancient Stirrings: [needs:choice] a colorless card as the Pick of a look at the top five
    // Angelic Aberration: [needs:choice] "sacrifice any number of creatures each with base power or toughness 1 or less. Create that many" tokens (eldrazi_angel_4_4_flying_vigilance exists)
    // Azlask, the Swelling Scourge: [needs:dietrig][needs:scope] "another colorless creature you control dies", and "Scions and Spawns you control gain indestructible and annihilator 1 until end of turn"
    // Benthic Anomaly: [needs:copy2][needs:group] a cast trigger: "for each opponent, choose a creature that player controls", then a copy of one of them with their total power and total toughness
    // Bismuth Mindrender: [needs:zonecast2] "You may cast that card by paying life equal to the spell's mana value rather than paying its mana cost" for a card exiled until a nonland card (W3cEPlay has no life payment)
    // Blaster Hulk: [needs:acttrig] "for each {E} you've paid or lost this turn": energy spent isn't tracked (the optional payment and the reflexive trigger exist)
    // Corrupted Crossroads: [needs:other] "Spend this mana only to cast a spell with devoid": no such use of restricted mana
    // Dark Depths: [needs:counters2][needs:token=Marit Lage, legendary 20/20 black Avatar creature with flying and indestructible] a state trigger "When Dark Depths has no ice counters on it" (YouRemoveLastOwnCounter wants you to remove one)
    // Desert Warfare: [needs:dietrig] "Whenever you sacrifice a Desert and whenever a Desert card is put into your graveyard from your hand or library", and that card onto the battlefield at your next end step
    // Eldrazi Displacer: [needs:other] "Exile another target creature, then return it to the battlefield tapped under its owner's control": the immediate return is always untapped
    // Exterminator Magmarch: [needs:copy2] "targets only a single nonland permanent an opponent controls", and a copy aimed at a chosen permanent of another opponent "that spell could target"
    // Finale of Revelation: [needs:other] "shuffle your graveyard into your library" and "you have no maximum hand size for the rest of the game" as effects of their own (they exist only inside Psychic Spiral's and Sea Gate Restoration's)
    // Infested Thrinax: [needs:delay] "until end of turn, whenever a nontoken creature you control dies, create a number of 1/1 green Saproling creature tokens equal to that creature's power" (saproling_1_1_green exists)
    // Inversion Behemoth: [needs:other] "switch the power and toughness of each of any number of target creatures until end of turn": no switching (layer 7d)
    // Izzet Generatorium: [needs:acttrig][needs:prevent] "you get that many plus one {E} instead", and "Activate only if you've paid or lost four or more {E} this turn"
    // Lair of the Hydra: [needs:count2] "this land becomes an X/X green Hydra creature. It's still a land. X can't be 0": BecomeCreatureUntilEotWith takes a fixed power and toughness
    // Mutated Cultist: [needs:counters2][needs:reduce] "The next spell you cast this turn costs {1} less to cast for each counter removed this way"; the removal has to take a permanent or an opponent as one target
    // Oblivion Sower: [needs:choice] "you may put any number of land cards that player owns from exile onto the battlefield under your control"
    // Overclocked Electromancer: [needs:count2] "if that creature was dealt excess damage this turn, you get X {E}, where X is that excess damage", and "double its power until end of turn" (the energy payment exists)
    // Razorfield Ripper: [needs:actcost2] "Reconfigure—Pay {2} or {E}{E}{E}"; also "this creature or equipped creature attacks ... it gets +X/+X", X your {E}
    // Sage of the Maze: [needs:count2] "target land you control becomes an X/X Citizen creature with haste ..., where X is twice the number of Gates you control" (Destiny Spinner's counts enchantments)
    // Sawhorn Nemesis: [needs:prevent] "If a source would deal damage to the chosen player or a permanent they control, it deals double that damage instead"
    // Scurry of Gremlins: [needs:tokens][needs:token=1/1 red Gremlin creature] the token is the only thing missing (energy per creature and the {E} cost exist)
    // Selective Obliteration: [needs:group] "Each player chooses a color. Then exile each permanent unless it's colorless or it's only the color its controller chose"
    // Suffer the Past: [needs:choice] "Exile X target cards from target player's graveyard": X targets, all from the graveyard of the player targeted (the life part: lane A's ThisWay)
    // Summary Dismissal: [needs:other] "Exile all other spells and counter all abilities"
    // Tarmogoyf Nest: [needs:tokens][needs:token={1}{G} Tarmogoyf, green Lhurgoyf creature with "Tarmogoyf's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1."] made by an ability the enchanted land has
    // Twins of Discord: [needs:restrict2] "choose odd or even. Creatures with mana value of that quality can't block this turn", and "Each other colorless creature you control has bloodthirst 2"
    // Unstable Amulet: [needs:zonecast2] "You may play it until you exile another card with this artifact": no such duration (the energy and the cast trigger, LpPbYouCastNotFromHand, exist)
    // Wastescape Battlemage: [needs:castcost] "Kicker {G} and/or {1}{U}", and cast triggers by which kicker was paid (as Stormscape Battlemage)
    // Wonderscape Sage: [needs:cond] "discard a card unless that land had a nonbasic land type": what was returned as the cost isn't readable (return_land exists)
    // Bladegriff Prototype: [needs:choice] "destroy target nonland permanent of that player's choice that one of your opponents controls": a target chosen by the damaged player
    // Dire Fleet Daredevil: [needs:zonecast2] "If that spell would be put into a graveyard, exile it instead" for a card cast later this turn from exile (W3cEPlay has no exile afterwards; the rest exists: ExileSlot, AnyType)
    // Discreet Retreat: [needs:other] "Spend this mana only to cast outlaw spells or activate abilities of outlaw sources", on an ability the enchanted land has; also "your first outlaw spell each turn"
    // Extract Brain: [needs:zonecast2] "Target opponent chooses X cards from their hand. Look at those cards. You may cast a spell from among them" free: CastNow has no pool in a hand
    // Fain, the Broker: [needs:counters2] "Remove a counter from a creature you control" as a cost, itself included (W3cHCost has another creature, or any permanent); the Inkling exists
    //
    // Round one, parked (claims released):
    // Inniaz, the Gale Force: [needs:keyword-trigger][needs:multiplayer][needs:choice] "Whenever three or more creatures you control with flying attack", and "each player gains control of a nonland permanent of your choice controlled by the player to their right"
    // Jeskai Infiltrator: [needs:other] a static condition "as long as you control no other creatures", and "exile it and the top card of your library in a face-down pile, shuffle that pile, then manifest those cards"
    // Journey to Eternity: [needs:other] "then return this card to the battlefield transformed under your control": the source Aura from the graveyard onto its land back, untapped (ReturnSelfTappedTransformed enters tapped)
    // Kolvori, God of Kinship: [needs:count] a static condition "As long as you control three or more legendary creatures"; a LookAtTop pick for a legendary creature card; back face: mana only for "a creature spell of the chosen type or a legendary creature spell"
    // Kytheon, Hero of Akros: [needs:keyword-trigger] "At end of combat, if Kytheon and at least two other creatures attacked this combat"; back face Gideon: "attacks Gideon during its controller's next turn if able", and a planeswalker that becomes a creature with its damage prevented
    // Leadership Vacuum: [needs:other] "Target player returns each commander they control from the battlefield to the command zone"
    // Ludevic, Necrogenius: [needs:cost][needs:copy] an activation cost "Exile X creature cards from your graveyard" (X not 0) that links them; back face: "As this creature transforms", it becomes a copy of one of them, with counters for each
    // Pack Leader: [needs:other] "prevent all combat damage that would be dealt this turn to Dogs you control": prevention for a group you control by subtype, combat damage, this turn
    // Seht's Tiger: [needs:other] "you gain protection from the color of your choice until end of turn": player protection from one colour (only from everything exists)
    // Shaile, Dean of Radiance: [needs:count] "each creature that entered the battlefield under your control this turn": the +1/+1 counters need who controlled it as it entered (lane A's entered_this_turn reads the controller now); back face: "a creature you control with a +1/+1 counter on it dies" is lane H's CreatureDiesWith
    // Shared Fate: [needs:choice][needs:zone-cast] draws replaced by "exiles the top card of one of their opponents' libraries face down", for every player, and each may play the cards they exiled
    // Soothsaying: [needs:count] "Look at the top X cards of your library, then put them back in any order": LookTopReorder takes a fixed number only
    // Tazri, Beacon of Unity: [needs:other] "You may reveal up to two Cleric, Rogue, Warrior, Wizard, and/or Ally cards ... rest on the bottom of your library in a random order": the look is engine lane p4's (UpTo(2)); the party reduction and the {2/U} costs exist
    // The Bears of Littjara: [needs:token=2/2 blue Shapeshifter creature with changeling][needs:other] "Any number of target Shapeshifter creatures you control have base power and toughness 4/4" with no duration, and "Each creature with power 4 or greater you control deals damage equal to its power to that permanent"
    // Bane of the Living: [needs:cost] morph with {X} ("Morph {X}{B}{B}": the engine never offers a morph cost with X), with that X known to "all creatures get -X/-X"
    // Champion of Stray Souls: [needs:cost][needs:choice] "Sacrifice X other creatures", chosen by the player, with X targets (sacrifice_x_of_subtype lets the engine pick, and only by subtype)
    // Doomed Artisan: [needs:token=colorless Sculpture artifact creature with "This token's power and toughness are each equal to the number of Sculptures you control."][needs:other] "Sculptures you control can't attack or block" (lane restrict: CantAttack, CantBlock)
    // Emmara Tandris: [needs:other] "Prevent all damage that would be dealt to creature tokens you control": a static prevention for your creature tokens (lane dmgmod's recipients have no tokens)
    // Fresh Meat: [needs:count] "for each creature put into your graveyard from the battlefield this turn": by owner, tokens included (lane A's CreaturesPutIntoGraveyard leaves tokens out, CreaturesDied goes by controller); the Beast is beast_3_3_green
    // From Under the Floorboards: [needs:madness][needs:count] madness with {X}, and "If this spell's madness cost was paid, instead create X of those tokens and you gain X life"
    // Gerrard, Weatherlight Hero: [needs:other] "exile it and return to the battlefield all artifact and creature cards in your graveyard that were put there from the battlefield this turn": untapped, those two types only (ReturnPermanentsDiedThisTurnTapped is tapped and takes enchantments and lands)
    // Gorgon Recluse: [needs:madness][needs:keyword-trigger] madness; blocks or becomes blocked by a nonblack creature, "destroy that creature at end of combat"
    // Ixidron: [needs:other][needs:count] "As this creature enters, turn all other nontoken creatures face down", and power and toughness equal to the number of face-down creatures
    // Mass Diminish: [needs:multiplayer][needs:other] "Until your next turn, creatures target player controls have base power and toughness 1/1": base power and toughness with that duration (lane type has end of turn and for good)
    // Nightshade Assassin: [needs:madness][needs:choice] madness; "you may reveal X black cards in your hand. If you do, target creature gets -X/-X"
    // Prismatic Strands: [needs:cost][needs:choice] "Prevent all damage that sources of the color of your choice would deal this turn", and "Flashback—Tap an untapped white creature you control"
    // Pristine Angel: [needs:other] "As long as this creature is untapped, it has protection from artifacts and from each color": Static::protection has colours only, no artifacts
    // Rayami, First of the Fallen: [needs:counters][needs:other] "If a nontoken creature would die, exile that card with a blood counter on it instead", and keywords shared from those exiled cards
    // Skyfire Phoenix: [needs:keyword-trigger] "When you cast your commander, return this card from your graveyard to the battlefield": a cast-your-commander trigger that works from the graveyard (lane p910's is enters or attacks)
    // Tahngarth, First Mate: [needs:choice][needs:multiplayer] an opponent gains control "until end of combat", then you choose the player or planeswalker it is attacking
    // Thought Sponge: [needs:count][needs:multiplayer] enters with counters equal to "the greatest number of cards an opponent has drawn this turn": the greatest over opponents (lane A's Drawn adds them up)
    // Vesuvan Shapeshifter: [needs:copy][needs:choice] a copy choice "As this creature enters or is turned face up", lasting until it's turned face down, and "you may turn this creature face down"
    // Vraska the Unseen: [needs:token=1/1 black Assassin creature with "Whenever this token deals combat damage to a player, that player loses the game."][needs:multiplayer] "Until your next turn, whenever a creature deals combat damage to Vraska, destroy that creature"
    // Adarkar Valkyrie: [needs:other] "When target creature other than this creature dies this turn, return that card to the battlefield under your control": DelayedWhenSlotDiesThisTurn doesn't pass on which creature died, and GrantDiesUnderYourControl only sees your own
    // Aethermage's Touch: [needs:other] "Reveal the top four cards", a creature onto the battlefield that "gains 'At the beginning of your end step, return this creature to its owner's hand.'", and the rest on the bottom in any order
    // Borderland Explorer: [needs:choice][needs:multiplayer] "each player may discard a card. Each player who discarded a card this way may search their library for a basic land card"
    // Conundrum Sphinx: [needs:choice][needs:multiplayer] "each player chooses a card name", then each reveals their top card and compares it
    // Djinn of Wishes: [needs:zone-cast] "Reveal the top card of your library. You may play that card without paying its mana cost. If you don't, exile it": as it resolves, lands too, exiled if not played (lane E's CastNow casts spells only and puts the rest on the bottom)
    // Emissary of Grudges: [needs:choice][needs:multiplayer] "secretly choose an opponent", an activation cost "Reveal the player you chose", and "Choose new targets" with a test on the chosen player
    // Genesis Storm: [needs:copy][needs:other] "copy it for each time you've cast your commander" is lane C's (CommanderCasts); "Reveal cards ... until you reveal a nonland permanent card. You may put that card onto the battlefield" is engine lane p4's (Until, UpTo(1))
    // Gyrus, Waker of Corpses: [needs:count][needs:copy] "enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it" (real mana spent, commander tax included); the attack trigger's copy is lane C's
    // Isolated Watchtower: [needs:count][needs:other] "Activate only if an opponent controls at least two more lands than you", and "you may reveal the top card of your library. If a basic land card is revealed this way, put it onto the battlefield tapped"
    // Kruphix's Insight: [needs:other] "Reveal the top six cards ... up to three enchantment cards ... into your hand and the rest ... into your graveyard": engine lane p4's (Reveal, UpTo(3), Graveyard)
    // Lightform: [needs:other] "it becomes an Aura with enchant creature. Manifest the top card of your library and attach this enchantment to it" (as Cloudform: lane facedown)
    // Loyal Unicorn: [needs:other] "prevent all combat damage that would be dealt to creatures you control this turn": prevention for your creatures, combat damage, this turn
    // Reality Scramble: [needs:other] "Put target permanent you own on the bottom of your library", then reveal until "a card that shares a card type with that permanent" (lane p4 compares with a sacrificed permanent only); retrace exists
    // Treasure Hunt: [needs:other] "Reveal cards from the top of your library until you reveal a nonland card, then put all cards revealed this way into your hand": engine lane p4's (Until, All, Hand)
    // Bitter Feud: [needs:multiplayer][needs:other] sources of one of two chosen players deal double damage to the other and their permanents ("choose two players" exists: MpPcRole::ChooseTwoPlayers)
    // Desecrator Hag: [needs:choice] "return to your hand the creature card in your graveyard with the greatest power", choosing among those tied
    // Disaster Radius: [needs:cost] "reveal a creature card from your hand" as an additional cost (RevealColorlessCreature is colorless only); X from the revealed card's mana value is engine lane mass's (RevealedManaValue)
    // Extractor Demon: [needs:keyword-trigger] "Whenever another creature leaves the battlefield": any player's, to any zone, and those leaving at the same time as this one (trap); unearth exists
    // Faith's Fetters: [needs:other] "its activated abilities can't be activated unless they're mana abilities": enchanted_stops_activations stops mana abilities too
    // Impact Resonance: [needs:count] X is "the greatest amount of damage dealt by a source to a permanent or player this turn"
    // Necroplasm: [needs:count] "destroy each creature with mana value equal to the number of +1/+1 counters on this creature" (Blast Zone's effect counts charge counters and hits every nonland permanent); dredge exists
    // Slipstream Eel: [needs:other] "This creature can't attack unless defending player controls an Island": an attack restriction read for each defending player
    // Spell Crumple: [needs:other] "If that spell is countered this way, put it on the bottom of its owner's library instead", and "Put Spell Crumple on the bottom of its owner's library" as it resolves
    // Stoneshock Giant: [needs:counters][needs:other] "Monstrosity 3" (MonstrosityX takes the ability's X), and "creatures without flying your opponents control can't block this turn" (the existing effect hits everyone's)
    // Svogthos, the Restless Tomb: [needs:count] an animated land whose "power and toughness are each equal to the number of creature cards in your graveyard" until end of turn, kept up to date
    // Triskelavus: [needs:token=1/1 colorless Triskelavite artifact creature with flying and "Sacrifice this token: This token deals 1 damage to any target."] the token is the only thing missing
    // Volcanic Offering: [needs:choice][needs:multiplayer] "target nonbasic land of an opponent's choice you don't control": targets chosen by an opponent
    // Bloodhusk Ritualist: [needs:count] "target opponent discards a card for each time it was kicked": an enters trigger that knows the times kicked (its X is always 0: engine gap 4)
    // Boneyard Scourge: [needs:keyword-trigger] "Whenever a Dragon you control dies while this card is in your graveyard": CreatureYouControlDiesFromGraveyard has no subtype and doesn't say which creature died
}
