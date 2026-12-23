//! Push 4 core lane monarch. Scripts in src/scripts/w4_c_monarch.rs. Helpers copied from
//! tests/w4_c_dmgtrig.rs. The trigger for The Spear of Bashenga is tested in bolt-core.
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

fn monarch(g: &Game) -> Option<usize> {
    g.monarch.map(|m| m.0)
}

fn target(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

/// Seat `q`'s turn, attackers not declared yet.
fn attacks_of(g: &mut Game, turn: u32, q: usize) {
    turn_of(g, turn, q);
    advance(g, |g| g.pending == Pending::DeclareAttackers(q));
}

fn in_exile(g: &Game, x: ObjId) -> bool {
    g.obj(x).zone == Zone::Exile
}

/// Seat 0 casts Palace Jailer, exiling `x`.
fn jail(g: &mut Game, x: ObjId) -> ObjId {
    let jailer = hand(g, 0, "Palace Jailer");
    cast_with(g, jailer, pick(vec![obj(x)]));
    assert!(in_exile(g, x));
    assert_eq!(monarch(g), Some(0));
    jailer
}

#[test]
fn every_lane_w4_c_monarch_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_MONARCH_SCRIPTED {
        supported(name);
    }
}

#[test]
fn mbaku_crowns_an_opponent_only_while_there_is_no_monarch() {
    let mut g = multi(4);
    let mbaku = put(&mut g, 0, "M'Baku, Jabari Chieftain");
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    assert_eq!((g.turn, g.step), (3, Step::End));
    assert_eq!(g.legal_actions(), [target(1), target(2), target(3)]);
    act(&mut g, target(2));
    // Someone else becomes the monarch in response: it does nothing.
    let mut other = g.clone();
    other.monarch = Some((3, mbaku));
    settle(&mut other);
    assert_eq!(monarch(&other), Some(3));
    settle(&mut g);
    assert_eq!(monarch(&g), Some(2));
    // There's a monarch at seat 0's next end step: no trigger, so no target.
    advance(&mut g, |g| {
        assert_ne!(g.pending, Pending::ChooseTarget(0));
        g.turn == 8
    });
    assert_eq!(monarch(&g), Some(2));
}

#[test]
fn mbaku_pumps_any_creature_attacking_an_opponent_who_is_the_monarch() {
    let mut g = multi(4);
    let mbaku = put(&mut g, 0, "M'Baku, Jabari Chieftain");
    let (a, b, c) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    let walker = put(&mut g, 1, "The Wanderer");
    g.objects[walker.0 as usize].loyalty = 5;
    g.monarch = Some((1, mbaku));
    attacks_of(&mut g, 3, 0);
    act(&mut g, Action::AttackPlayer(a, 1));
    act(&mut g, Action::AttackPlayer(b, 2));
    act(&mut g, Action::AttackPlaneswalker(c, walker));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.items.len(), 1, "one creature attacks the monarch");
    // The monarch has changed by the time it resolves.
    let mut late = g.clone();
    late.monarch = Some((3, mbaku));
    settle(&mut late);
    assert_eq!(late.power(a), 2);
    settle(&mut g);
    assert_eq!([a, b, c].map(|x| g.power(x)), [3, 2, 2]);
    assert!(g.keywords(a).has(Keywords::TRAMPLE) && !g.keywords(b).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(a), 2, "until end of turn");

    // Seat 2's creature attacks the monarch: seat 1 (seat 0's opponent), then seat 0.
    for (q, power) in [(1, 3), (0, 2)] {
        let mut g = multi(4);
        let mbaku = put(&mut g, 0, "M'Baku, Jabari Chieftain");
        let bear = put(&mut g, 2, "Grizzly Bears");
        g.monarch = Some((q, mbaku));
        attacks_of(&mut g, 5, 2);
        act(&mut g, Action::AttackPlayer(bear, q));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.power(bear), power, "attacking {q}");
    }
}

#[test]
fn the_monarchy_passes_by_combat_damage_and_as_the_monarch_leaves() {
    let mut g = multi(4);
    let mbaku = put(&mut g, 0, "M'Baku, Jabari Chieftain");
    let bear = put(&mut g, 2, "Grizzly Bears");
    g.monarch = Some((1, mbaku));
    // Seat 2 hits seat 3, who isn't the monarch, then the monarch.
    let mut miss = g.clone();
    attacks_of(&mut miss, 5, 2);
    fight(&mut miss, 3, &[bear], &[], first);
    assert_eq!(monarch(&miss), Some(1));
    attacks_of(&mut g, 5, 2);
    fight(&mut g, 1, &[bear], &[], first);
    assert_eq!(monarch(&g), Some(2));
    // Seat 2 leaves on its own turn: the next player in turn order. Then seat 3 on seat 0's turn: the
    // active player.
    g.concede(2);
    assert_eq!(monarch(&g), Some(3));
    advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
    assert_eq!(monarch(&g), Some(3));
    g.concede(3);
    assert_eq!(monarch(&g), Some(0));
}

#[test]
fn palace_jailer_holds_a_creature_until_an_opponent_becomes_the_monarch() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let x = put(&mut g, 1, "Grizzly Bears");
    let hitter = put(&mut g, 2, "Grizzly Bears");
    let jailer = hand(&mut g, 0, "Palace Jailer");
    act(&mut g, Action::Cast(jailer));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if g.pending == Pending::ChooseTarget(0) {
            offered = object_targets(g);
            return Action::Target(obj(x));
        }
        first(g)
    });
    assert_eq!(
        offered,
        [x, hitter],
        "creatures an opponent controls, not {mine:?}"
    );
    assert!(in_exile(&g, x));
    assert_eq!(monarch(&g), Some(0));
    // Palace Jailer dies: the creature stays exiled.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(jailer)]));
    assert_eq!(g.obj(jailer).zone, Zone::Graveyard);
    assert!(in_exile(&g, x));
    // Seat 2 takes the monarchy: it's back, under seat 1's control, though seat 2 took it.
    attacks_of(&mut g, 5, 2);
    assert!(in_exile(&g, x));
    act(&mut g, Action::AttackPlayer(hitter, 0));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        assert_eq!(in_exile(g, x), monarch(g) == Some(0), "back at once");
        monarch(g) == Some(2)
    });
    assert!(alive(&g, x));
    assert_eq!(g.obj(x).controller, 1);
}

#[test]
fn palace_jailer_ignores_an_opponent_who_is_the_monarch_already() {
    let mut g = multi(4);
    let x = put(&mut g, 1, "Grizzly Bears");
    let jailer = hand(&mut g, 0, "Palace Jailer");
    g.monarch = Some((3, x));
    act(&mut g, Action::Cast(jailer));
    // Whichever trigger resolves first, seat 3 was the monarch before.
    run(&mut g, pick(vec![obj(x)]));
    assert!(in_exile(&g, x));
    assert_eq!(monarch(&g), Some(0));
    // The monarchy goes back to seat 3 by an effect.
    g.monarch = Some((3, x));
    act(&mut g, Action::PassPriority);
    assert!(alive(&g, x));
}

#[test]
fn palace_jailers_controller_leaving_as_the_monarch_ends_the_exile() {
    let mut g = multi(4);
    let x = put(&mut g, 3, "Grizzly Bears");
    jail(&mut g, x);
    turn_of(&mut g, 4, 1);
    // Another player leaving changes nothing.
    g.concede(2);
    assert!(in_exile(&g, x));
    assert_eq!(monarch(&g), Some(0));
    g.concede(0);
    assert_eq!(monarch(&g), Some(1), "the active player");
    assert!(alive(&g, x), "at once");
    assert_eq!(g.obj(x).controller, 3);
    // The exiled card's owner leaving instead: there's nothing to come back.
    let mut g = multi(4);
    let x = put(&mut g, 3, "Grizzly Bears");
    let jailer = jail(&mut g, x);
    g.concede(3);
    g.monarch = Some((1, jailer));
    act(&mut g, Action::PassPriority);
    assert!(!alive(&g, x));
}

#[test]
fn ramonda_keeps_small_creatures_from_attacking_her_controller() {
    let mut g = multi(4);
    let card = hand(&mut g, 0, "Queen Mother Ramonda");
    cast_with(&mut g, card, first);
    assert_eq!(monarch(&g), Some(0));
    let walker = put(&mut g, 0, "The Wanderer");
    g.objects[walker.0 as usize].loyalty = 5;
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "M'Baku, Jabari Chieftain");
    attacks_of(&mut g, 4, 1);
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::AttackPlayer(small, 0)));
    assert!(legal.contains(&Action::FinishAttacks));
    for a in [
        Action::AttackPlayer(small, 2),
        Action::AttackPlayer(small, 3),
        Action::AttackPlayer(big, 0),
        Action::AttackPlaneswalker(small, walker),
    ] {
        assert!(legal.contains(&a), "{a:?}");
    }
    // Someone else is the monarch: she stops nothing, for either of them.
    let mut other = g.clone();
    other.monarch = Some((2, card));
    for q in [0, 2] {
        assert!(other.legal_actions().contains(&Action::AttackPlayer(small, q)));
    }
    assert!(g.apply(Action::AttackPlayer(small, 0)).is_err());
    act(&mut g, Action::AttackPlaneswalker(small, walker));
    act(&mut g, Action::AttackPlayer(big, 0));

    // Two players.
    let mut g = game2();
    let card = put(&mut g, 0, "Queen Mother Ramonda");
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "M'Baku, Jabari Chieftain");
    g.monarch = Some((0, card));
    attacks_of(&mut g, 4, 1);
    assert!(g.apply(Action::Attack(small)).is_err());
    act(&mut g, Action::Attack(big));
}

#[test]
fn faramir_is_crowned_by_big_legends_and_musters_soldiers() {
    let mut g = multi(4);
    put(&mut g, 0, "Faramir, Steward of Gondor");
    // Mana value 2: no.
    let small = hand(&mut g, 0, "Thalia, Guardian of Thraben");
    cast_with(&mut g, small, first);
    assert_eq!(monarch(&g), None);
    let mut none = g.clone();
    turn_of(&mut none, 4, 1);
    assert!(tokens(&none, 0, "Human Soldier").is_empty(), "not the monarch");
    let big = hand(&mut g, 0, "Kiki-Jiki, Mirror Breaker");
    cast_with(&mut g, big, first);
    assert_eq!(monarch(&g), Some(0));
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Human Soldier").len(), 2);
}

#[test]
fn crown_of_gondor_crowns_once_and_equips_for_less() {
    let mut g = multi(4);
    let crown = put(&mut g, 0, "Crown of Gondor");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let tapped = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    let equip = |g: &mut Game| {
        let before = tapped(g);
        equip_to(g, crown, bear);
        tapped(g) - before
    };
    assert_eq!(equip(&mut g.clone()), 4);
    let legend = hand(&mut g, 0, "Thalia, Guardian of Thraben");
    // There's a monarch already: nothing.
    let mut other = g.clone();
    other.monarch = Some((3, crown));
    cast_with(&mut other, legend, first);
    assert_eq!(monarch(&other), Some(3));
    assert_eq!(equip(&mut other), 4);
    cast_with(&mut g, legend, first);
    assert_eq!(monarch(&g), Some(0));
    assert_eq!(equip(&mut g), 1);
    assert_eq!(g.power(bear), 4, "two creatures");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(bear), 5);
}

#[test]
fn knights_of_the_black_rose_punish_whoever_takes_the_monarchy() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let knights = hand(&mut g, 0, "Knights of the Black Rose");
    cast_with(&mut g, knights, first);
    assert_eq!(monarch(&g), Some(0));
    let crown = |g: &mut Game, q: usize| {
        g.monarch = Some((q, knights));
        act(g, Action::PassPriority);
        settle(g);
    };
    // Seat 0 wasn't the monarch as this turn began.
    let mut early = g.clone();
    assert_eq!(change(&mut early, |g| crown(g, 1)), [0; 4]);
    // Seat 2 takes it by combat damage on its own turn: seat 0 loses 2 to the Bears and gains 2.
    attacks_of(&mut g, 5, 2);
    let hit = change(&mut g, |g| fight(g, 0, &[bear], &[], first));
    assert_eq!(monarch(&g), Some(2));
    assert_eq!(hit, [0, 0, -2, 0]);
    // Seat 3 takes it from seat 2 the same turn: again (ruling, 2016-08-23). Seat 0 taking it back: no.
    assert_eq!(change(&mut g, |g| crown(g, 3)), [2, 0, 0, -2]);
    assert_eq!(change(&mut g, |g| crown(g, 0)), [0; 4]);
}

#[test]
fn custodi_lich_takes_a_creature_each_time_you_become_the_monarch() {
    let mut g = multi(4);
    let theirs = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears")];
    let safe = put(&mut g, 1, "Grizzly Bears");
    let lich = hand(&mut g, 0, "Custodi Lich");
    act(&mut g, Action::Cast(lich));
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    assert_eq!(monarch(&g), Some(0));
    assert_eq!(g.legal_actions(), [target(0), target(1), target(2), target(3)]);
    act(&mut g, target(2));
    // Seat 2 chooses which.
    advance(&mut g, |g| g.pending == Pending::Decide(2));
    act(&mut g, Action::Pick(theirs[1]));
    settle(&mut g);
    assert!(alive(&g, theirs[0]) && !alive(&g, theirs[1]) && alive(&g, safe));
    // The monarch already: a second Lich's own trigger doesn't happen, nor the first's again.
    let second = hand(&mut g, 0, "Custodi Lich");
    let mut again = g.clone();
    act(&mut again, Action::Cast(second));
    run(&mut again, |g| panic!("nothing to choose: {:?}", g.pending));
    assert!(alive(&again, second));
    // Seat 3 takes the monarchy (no trigger), then seat 0 takes it back.
    g.monarch = Some((3, lich));
    act(&mut g, Action::PassPriority);
    assert!(g.items.is_empty() && matches!(g.pending, Pending::Priority(_)));
    g.monarch = Some((0, lich));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::ChooseTarget(0));
}

#[test]
fn archon_of_coronation_damage_costs_the_monarch_no_life() {
    let mut g = multi(4);
    let archon = put(&mut g, 0, "Archon of Coronation");
    let bolted = |g: &Game, p: usize| {
        let mut g = g.clone();
        let card = hand(&mut g, 0, "Lightning Bolt");
        change(&mut g, |g| cast_with(g, card, pick(vec![Target::Player(p)])))
    };
    assert_eq!(bolted(&g, 0), [-3, 0, 0, 0], "not the monarch");
    g.monarch = Some((0, archon));
    assert_eq!(bolted(&g, 0), [0; 4]);
    assert_eq!(bolted(&g, 1), [0, -3, 0, 0], "damage to others does");
    g.monarch = Some((1, archon));
    assert_eq!(bolted(&g, 0), [-3, 0, 0, 0]);
    // A commander's combat damage still counts as such (CR 903.10a).
    let mut boss = g.clone();
    boss.monarch = Some((0, archon));
    let bear = put(&mut boss, 2, "Grizzly Bears");
    boss.commanders[2] = Some(bear);
    attacks_of(&mut boss, 5, 2);
    assert_eq!(change(&mut boss, |g| fight(g, 0, &[bear], &[], first)), [0; 4]);
    assert!(boss.commander_damage_from.contains(&(bear, 0, 2)));
    // Two attackers at once cost nothing, and still take the monarchy; the next combat costs life.
    g.monarch = Some((0, archon));
    let bears = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears")];
    attacks_of(&mut g, 5, 2);
    assert_eq!(change(&mut g, |g| fight(g, 0, &bears, &[], first)), [0; 4]);
    assert_eq!(monarch(&g), Some(2));
    attacks_of(&mut g, 9, 2);
    assert_eq!(change(&mut g, |g| fight(g, 0, &bears, &[], first)), [-4, 0, 0, 0]);
}

#[test]
fn a_lich_coming_back_from_palace_jailer_was_not_there_to_trigger() {
    let mut g = multi(4);
    let lich = put(&mut g, 1, "Custodi Lich");
    jail(&mut g, lich);
    // Seat 1 becomes the monarch: its Lich returns, and only the enters trigger happens.
    g.monarch = Some((1, lich));
    act(&mut g, Action::PassPriority);
    assert!(alive(&g, lich));
    assert_eq!(g.items.len(), 1);
    settle(&mut g);
    assert_eq!(monarch(&g), Some(1));
}
