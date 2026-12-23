//! Push 4 core, lane LAST6. Scripts in src/scripts/w4_c_last6.rs, engine in bolt-core/src/game/w4c_last6.rs.
//! Helpers copied from tests/w3_s18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::Outcome;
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- this lane's helpers

/// Sorted, for comparing.
fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

/// Answers targets with `want`, "you may" with yes, anything else with the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

/// Passes until seat `p` is asked for a target.
fn until_target(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::ChooseTarget(p));
}

/// Destroys `victim` with Murder, wherever it goes.
fn kill(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn disenchant(g: &mut Game, victim: ObjId) {
    let c = hand(g, 0, "Disenchant");
    cast_with(g, c, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

/// `p`'s untapped lands.
fn open_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Answers with the first of `want` that is legal, else the first legal action.
fn answer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

#[test]
fn every_card_of_the_lane_is_supported() {
    for name in bolt_cards::scripts::W4_C_LAST6_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Eldrazi Displacer

#[test]
fn eldrazi_displacer_blinks_another_creature_tapped_under_its_owners_control() {
    let mut g = multi(4);
    put(&mut g, 0, "Sol Ring");
    let displacer = put(&mut g, 0, "Eldrazi Displacer");
    assert_eq!(g.colors_of(displacer), [false; 5], "devoid");
    let stolen = put(&mut g, 2, "Elvish Visionary");
    g.objects[stolen.0 as usize].controller = 1;
    act(&mut g, Action::Activate(displacer, 0));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&stolen) && !offered.contains(&displacer),
        "another"
    );
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    run(&mut g, pick(t(stolen)));
    let o = g.obj(stolen);
    assert_eq!((o.zone, o.tapped, o.controller), (Zone::Battlefield, true, 2));
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        vec![hands[0], hands[1], hands[2] + 1, hands[3]],
        "it entered, for its owner"
    );
    ok(&g);
}

// ---------------------------------------------------------------- Riveteers Confluence

/// The Confluence's combined mode for printed modes `a <= b <= c`.
fn confluence(a: u8, b: u8, c: u8) -> u8 {
    let mut n = 0;
    for x in 0..3 {
        for y in x..3 {
            for z in y..3 {
                if (x, y, z) == (a, b, c) {
                    return n;
                }
                n += 1;
            }
        }
    }
    unreachable!()
}

#[test]
fn riveteers_confluence_draws_sweeps_and_puts_a_land() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    let buried = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Riveteers Confluence");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, confluence(0, 1, 2)));
    run(&mut g, answer(vec![Action::Pick(buried)]));
    assert_eq!(hand_len(&g, 0), n, "the Confluence left, a card came");
    assert_eq!(life(&g), vec![39, 40, 40, 40], "no damage to players");
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    for x in theirs {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(
        (g.obj(buried).zone, g.obj(buried).tapped),
        (Zone::Battlefield, true)
    );
    let forest = hand(&mut g, 0, "Forest");
    assert!(can(&g, Action::PlayLand(forest)), "not a land play");
    ok(&g);
}

#[test]
fn riveteers_confluence_may_repeat_a_mode() {
    let mut g = game2();
    let mut hand_lands: Vec<ObjId> = Vec::new();
    for _ in 0..3 {
        hand_lands.push(hand(&mut g, 0, "Forest"));
    }
    let c = hand(&mut g, 0, "Riveteers Confluence");
    act(&mut g, Action::CastModal(c, confluence(2, 2, 2)));
    let picks: Vec<Action> = hand_lands.iter().map(|&x| Action::Pick(x)).collect();
    run(&mut g, answer(picks));
    assert!(hand_lands
        .iter()
        .all(|&x| g.obj(x).zone == Zone::Battlefield && g.obj(x).tapped));
    let mut g = game2();
    let land = hand(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Riveteers Confluence");
    act(&mut g, Action::CastModal(c, confluence(0, 0, 2)));
    run(&mut g, answer(vec![Action::No]));
    assert_eq!(life(&g), vec![38, 40]);
    assert_eq!(g.obj(land).zone, Zone::Hand, "you may");
}

// ---------------------------------------------------------------- Cramped Vents // Access Maze

const VENTS: &str = "Cramped Vents // Access Maze";

#[test]
fn cramped_vents_deals_six_and_gains_the_excess() {
    for (name, gained) in [("Grizzly Bears", 4), ("Colossal Dreadmaw", 0)] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 2, name);
        let room = hand(&mut g, 0, VENTS);
        act(&mut g, Action::Cast(room));
        until_target(&mut g, 0);
        assert!(!object_targets(&g).contains(&mine), "an opponent's");
        run(&mut g, pick(t(theirs)));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        assert_eq!(life(&g), vec![40 + gained, 40, 40, 40], "{name}");
        // The Maze is still locked.
        let angel = hand(&mut g, 0, "Serra Angel");
        assert_eq!(for_life(&g, angel), None);
        ok(&g);
    }
}

/// The action that casts the card in hand for life.
fn for_life(g: &Game, card: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(c, k) if c == card && k >= bolt_core::W3CE_WAY))
}

/// A game with seat 0's Access Maze unlocked.
fn maze(n: usize) -> Game {
    let mut g = multi(n);
    let room = hand(&mut g, 0, VENTS);
    act(&mut g, Action::CastOmen(room));
    settle(&mut g);
    assert_eq!(g.obj(room).zone, Zone::Battlefield);
    assert_eq!(life(&g), vec![40; n], "the Vents are locked");
    g
}

/// Begins to cast `card` for life: the ways offered.
fn begin_for_life(g: &mut Game, card: ObjId) -> Vec<Action> {
    let a = for_life(g, card).expect("castable for life");
    act(g, a);
    g.legal_actions()
}

#[test]
fn access_maze_casts_one_spell_for_life_on_each_of_your_turns() {
    let mut g = maze(4);
    let angel = hand(&mut g, 0, "Serra Angel");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let land = hand(&mut g, 0, "Forest");
    assert_eq!(for_life(&g, land), None, "a land isn't cast");
    let open = open_lands(&g, 0);
    assert_eq!(begin_for_life(&mut g, angel), vec![Action::Cast(angel)]);
    act(&mut g, Action::Cast(angel));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(life(&g), vec![35, 40, 40, 40]);
    assert_eq!(open_lands(&g, 0), open, "no mana");
    assert_eq!(for_life(&g, bears), None, "once");
    assert!(can(&g, Action::Cast(bears)), "for its mana cost still");
    ok(&g);
    // Not on another player's turn, whoever's; then again on your next one.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert!(can(&g, Action::Cast(bolt)));
    assert_eq!(for_life(&g, bolt), None);
    turn_of(&mut g, 7, 0);
    assert!(for_life(&g, bears).is_some() && for_life(&g, bolt).is_some());
}

#[test]
fn access_maze_is_yours_only_and_goes_with_the_room() {
    let mut g = maze(2);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(can(&g, Action::Cast(bolt)));
    assert_eq!(for_life(&g, bolt), None);
    let mut g = maze(2);
    let room = named(&g, 0, VENTS)[0];
    let angel = hand(&mut g, 0, "Serra Angel");
    assert!(for_life(&g, angel).is_some());
    disenchant(&mut g, room);
    assert_eq!(for_life(&g, angel), None);
}

#[test]
fn access_maze_keeps_a_spells_own_timing() {
    let mut g = maze(2);
    let angel = hand(&mut g, 0, "Serra Angel");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert_eq!(for_life(&g, angel), None);
    begin_for_life(&mut g, bolt);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, answer(vec![Action::Target(Target::Player(1))]));
    assert_eq!(life(&g), vec![39, 37]);
}

#[test]
fn access_maze_needs_that_much_life() {
    let mut g = maze(2);
    let angel = hand(&mut g, 0, "Serra Angel");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    g.players[0].life = 4;
    assert_eq!(for_life(&g, angel), None, "CR 119.4");
    assert!(for_life(&g, bears).is_some());
    g.players[0].life = 5;
    assert!(for_life(&g, angel).is_some());
}

#[test]
fn access_maze_still_takes_kickers_and_taxes() {
    let mut g = maze(2);
    let whacker = hand(&mut g, 0, "Goblin Bushwhacker");
    let open = open_lands(&g, 0);
    let ways = begin_for_life(&mut g, whacker);
    assert!(ways.contains(&Action::Cast(whacker)) && ways.contains(&Action::CastKicked(whacker)));
    act(&mut g, Action::CastKicked(whacker));
    settle(&mut g);
    assert_eq!(life(&g)[0], 39);
    assert_eq!(open_lands(&g, 0), open - 1, "the kicker's {{R}}");
    let mut g = maze(2);
    put(&mut g, 1, "Thalia, Guardian of Thraben");
    let spell = hand(&mut g, 0, "Divination");
    let open = open_lands(&g, 0);
    begin_for_life(&mut g, spell);
    act(&mut g, Action::Cast(spell));
    settle(&mut g);
    assert_eq!(life(&g)[0], 37);
    assert_eq!(open_lands(&g, 0), open - 1, "Thalia's {{1}}");
}

#[test]
fn access_maze_makes_x_zero_and_adds_no_other_alternative_cost() {
    let mut g = maze(2);
    let krasis = hand(&mut g, 0, "Hydroid Krasis");
    assert_eq!(begin_for_life(&mut g, krasis), vec![Action::CastX(krasis, 0)]);
    act(&mut g, Action::CastX(krasis, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 38);
    assert_eq!(g.obj(krasis).zone, Zone::Graveyard, "a 0/0");
    // Force of Will: not by exiling a blue card as well.
    let mut g = maze(2);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    let force = hand(&mut g, 0, "Force of Will");
    let blue = hand(&mut g, 0, "Divination");
    assert!(can(&g, Action::CastWith(force, blue)));
    assert_eq!(begin_for_life(&mut g, force), vec![Action::Cast(force)]);
}

#[test]
fn access_maze_casts_a_card_without_a_mana_cost_for_nothing() {
    let mut g = maze(2);
    let vision = hand(&mut g, 0, "Ancestral Vision");
    assert!(!can(&g, Action::Cast(vision)));
    let n = hand_len(&g, 0);
    begin_for_life(&mut g, vision);
    act(&mut g, Action::Cast(vision));
    run(&mut g, answer(vec![Action::Target(Target::Player(0))]));
    assert_eq!(hand_len(&g, 0), n + 2, "CR 118.6a: one left, three came");
    assert_eq!(life(&g)[0], 40);
}

#[test]
fn access_maze_casts_either_half_or_both_for_that_mana_value() {
    for (way, cost) in [(0, 2), (1, 1), (2, 3)] {
        let mut g = maze(2);
        let rock = put(&mut g, 1, "Mind Stone");
        let anthem = put(&mut g, 1, "Anthem of Champions");
        let card = hand(&mut g, 0, "Wear // Tear");
        let casts = [
            Action::Cast(card),
            Action::CastOmen(card),
            Action::CastKicked(card),
        ];
        let open = open_lands(&g, 0);
        let ways = begin_for_life(&mut g, card);
        assert!(casts.iter().all(|a| ways.contains(a)), "{ways:?}");
        act(&mut g, casts[way]);
        run(&mut g, answer(vec![at(rock), at(anthem)]));
        assert_eq!(life(&g)[0], 40 - cost, "{:?}", casts[way]);
        assert_eq!(open_lands(&g, 0), open, "no mana for either half");
        let gone = |x: ObjId| g.obj(x).zone == Zone::Graveyard;
        assert_eq!((gone(rock), gone(anthem)), (way != 1, way != 0));
    }
}

#[test]
fn access_maze_casts_a_back_face_and_a_lands_adventure() {
    for (back, cost) in [(false, 3), (true, 1)] {
        let mut g = maze(2);
        for _ in 0..3 {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        let egon = hand(&mut g, 0, "Egon, God of Death // Throne of Death");
        let ways = begin_for_life(&mut g, egon);
        assert_eq!(ways, vec![Action::Cast(egon), Action::CastModal(egon, 1)]);
        let open = open_lands(&g, 0);
        act(&mut g, ways[back as usize]);
        settle(&mut g);
        assert_eq!(life(&g)[0], 40 - cost);
        assert_eq!(open_lands(&g, 0), open);
        assert_eq!(g.obj(egon).zone, Zone::Battlefield);
        assert_eq!(g.types_of(egon).creature, !back);
    }
    let mut g = maze(2);
    let midgar = hand(&mut g, 0, "Midgar, City of Mako // Reactor Raid");
    assert_eq!(begin_for_life(&mut g, midgar), vec![Action::CastOmen(midgar)]);
    act(&mut g, Action::CastOmen(midgar));
    run(&mut g, no_or_first);
    assert_eq!(life(&g)[0], 37);
    assert_eq!(g.obj(midgar).zone, Zone::Exile, "on an adventure");
    assert!(can(&g, Action::PlayLand(midgar)));
}

// ---------------------------------------------------------------- Blink

#[test]
fn blink_shuffles_a_creature_away_then_makes_an_alien_angel() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    g.objects[bears.0 as usize].controller = 1;
    let blink = hand(&mut g, 0, "Blink");
    cast_with(&mut g, blink, pick(t(bears)));
    assert_eq!(g.obj(bears).zone, Zone::Library);
    let clues: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Clue").len()).collect();
    assert_eq!(clues, vec![0, 0, 1, 0], "its owner investigates");
    turn_of(&mut g, 7, 0);
    let angels = tokens(&g, 0, "Alien Angel");
    assert_eq!(angels.len(), 1);
    let angel = angels[0];
    assert_eq!(pt(&g, angel), (2, 2));
    assert_eq!(g.colors_of(angel), [false, false, true, false, false]);
    assert!(has(&g, angel, Keywords::FIRST_STRIKE) && has(&g, angel, Keywords::VIGILANCE));
    // Your own creature spell, and an opponent's noncreature one, change nothing.
    let own = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, own, first);
    assert!(g.types_of(angel).artifact && g.types_of(angel).creature);
    turn_of(&mut g, 8, 1);
    let spell = hand(&mut g, 1, "Divination");
    cast_with(&mut g, spell, first);
    assert!(g.types_of(angel).creature);
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, theirs, first);
    assert!(g.types_of(angel).artifact && !g.types_of(angel).creature);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    ok(&g);
    turn_of(&mut g, 9, 2);
    assert!(g.types_of(angel).creature, "until end of turn");
}
