//! Push 4 core, lane become: permanents that become a creature, or stop being one. Scripts in
//! src/scripts/w4_c_become.rs, engine in bolt-core/src/game/w4c_become.rs. Helpers from
//! handoff/push4/test_helpers.rs.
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

#[test]
fn every_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_BECOME_SCRIPTED {
        supported(name);
    }
}

// ----- Lair of the Hydra -----

#[test]
fn lair_of_the_hydra_becomes_an_x_x_for_the_turn_and_x_is_never_0() {
    let mut g = multi(4);
    let lair = put(&mut g, 0, "Lair of the Hydra");
    let xs: Vec<u8> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id, x, .. } if id == lair => Some(x),
            _ => None,
        })
        .collect();
    assert!(!xs.is_empty() && !xs.contains(&0), "X can't be 0: {xs:?}");
    let grow = |x| Action::ActivateX {
        id: lair,
        n: 0,
        victim: None,
        x,
    };
    act(&mut g, grow(3));
    settle(&mut g);
    assert_eq!(pt(&g, lair), (3, 3));
    let t = g.types_of(lair);
    assert!(t.creature && t.land, "it's still a land");
    assert!(g.has_subtype(lair, "Hydra"));
    assert_eq!(g.colors_of(lair), [false, false, false, false, true]);
    // A later activation this turn overwrites the earlier one (CR 613.7).
    act(&mut g, grow(1));
    settle(&mut g);
    assert_eq!(pt(&g, lair), (1, 1));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(lair).creature);
    assert!(!g.has_subtype(lair, "Hydra"));
    assert_eq!(g.colors_of(lair), [false; 5]);
}

#[test]
fn lair_of_the_hydra_enters_tapped_beside_two_other_lands() {
    let mut g = game2();
    let lair = hand(&mut g, 0, "Lair of the Hydra");
    act(&mut g, Action::PlayLand(lair));
    assert!(o(&g, lair).tapped);
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Forest");
    let lair = hand(&mut g, 0, "Lair of the Hydra");
    act(&mut g, Action::PlayLand(lair));
    assert!(!o(&g, lair).tapped);
}

// ----- Sage of the Maze -----

#[test]
fn sage_of_the_maze_counts_gates_once_as_it_resolves() {
    let mut g = multi(4);
    let sage = put(&mut g, 0, "Sage of the Maze");
    let gate = put(&mut g, 0, "Azorius Guildgate");
    put(&mut g, 0, "Dimir Guildgate");
    put(&mut g, 1, "Dimir Guildgate"); // not yours
    let theirs = named(&g, 1, "Plains")[0];
    act(&mut g, Action::Activate(sage, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&gate) && !offered.contains(&theirs));
    act(&mut g, Action::Target(at(gate)));
    settle(&mut g);
    assert_eq!(pt(&g, gate), (4, 4), "twice two Gates");
    let t = g.types_of(gate);
    assert!(t.creature && t.land);
    assert!(g.has_subtype(gate, "Citizen") && g.has_subtype(gate, "Gate"));
    assert!(g.keywords(gate).has(Keywords::HASTE));
    put(&mut g, 0, "Azorius Guildgate");
    assert_eq!(pt(&g, gate), (4, 4), "X is locked in (CR 608.2h)");
    assert!(o(&g, sage).tapped);
    // "Tap an untapped Gate you control: Untap this creature."
    let untap: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::ActivateWith(id, 1, _) if *id == sage))
        .collect();
    assert_eq!(untap.len(), 3, "each untapped Gate of yours: {untap:?}");
    act(&mut g, Action::ActivateWith(sage, 1, gate));
    settle(&mut g);
    assert!(!o(&g, sage).tapped && o(&g, gate).tapped);
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(gate).creature);
    priority_to(&mut g, 0);
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(id, 0) if *id == sage)),
        "only as a sorcery"
    );
}

#[test]
fn sage_of_the_maze_with_no_gates_makes_a_0_0_that_dies() {
    let mut g = game2();
    let sage = put(&mut g, 0, "Sage of the Maze");
    let land = named(&g, 0, "Plains")[0];
    activate(&mut g, sage, 0, pick(vec![at(land)]));
    assert_eq!(zone(&g, land), Zone::Graveyard);
}

// ----- Cacophony Unleashed -----

#[test]
fn cacophony_unleashed_cast_destroys_the_rest_and_becomes_a_god() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Llanowar Elves");
    let angel = put(&mut g, 2, "Serra Angel");
    let eidolon = put(&mut g, 3, "Eidolon of Blossoms"); // an enchantment creature
    let ring = put(&mut g, 1, "Sol Ring");
    let cacophony = hand(&mut g, 0, "Cacophony Unleashed");
    cast_with(&mut g, cacophony, first);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(zone(&g, eidolon), Zone::Battlefield);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(zone(&g, cacophony), Zone::Battlefield);
    assert_eq!(pt(&g, cacophony), (6, 6));
    let t = g.types_of(cacophony);
    assert!(t.creature && t.enchantment && t.legendary);
    for sub in ["Nightmare", "God"] {
        assert!(g.has_subtype(cacophony, sub), "{sub}");
    }
    let k = g.keywords(cacophony);
    assert!(k.has(Keywords::MENACE) && k.has(Keywords::DEATHTOUCH));
    assert_eq!(g.colors_of(cacophony), [false, false, true, false, false]);
    turn_of(&mut g, 4, 1);
    let t = g.types_of(cacophony);
    assert!(!t.creature && !t.legendary && t.enchantment);
}

#[test]
fn cacophony_unleashed_not_cast_destroys_nothing_but_other_enchantments_wake_it() {
    let mut g = game2();
    let cacophony = put(&mut g, 0, "Cacophony Unleashed");
    let angel = put(&mut g, 1, "Serra Angel");
    assert!(!g.types_of(cacophony).creature);
    let eidolon = hand(&mut g, 0, "Eidolon of Blossoms");
    cast_with(&mut g, eidolon, first);
    assert!(g.types_of(cacophony).creature);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
}

#[test]
fn two_cacophonies_awake_together_meet_the_legend_rule() {
    let mut g = game2();
    put(&mut g, 0, "Cacophony Unleashed");
    put(&mut g, 0, "Cacophony Unleashed");
    let eidolon = hand(&mut g, 0, "Eidolon of Blossoms");
    cast_with(&mut g, eidolon, first);
    assert_eq!(named(&g, 0, "Cacophony Unleashed").len(), 1, "CR 704.5j");
}

// ----- Sarkhan the Masterless -----

#[test]
fn sarkhan_the_masterless_turns_planeswalkers_into_dragons_that_keep_their_loyalty() {
    let mut g = multi(4);
    let sarkhan = walker(&mut g, 0, "Sarkhan the Masterless", 5);
    let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 3);
    let theirs = walker(&mut g, 2, "Garruk Wildspeaker", 3);
    act(&mut g, Action::Loyalty(sarkhan, 0));
    settle(&mut g);
    for x in [sarkhan, garruk] {
        let t = g.types_of(x);
        assert!(t.creature && !t.planeswalker && t.legendary);
        assert_eq!(pt(&g, x), (4, 4));
        assert_eq!(g.colors_of(x), [false, false, false, true, false]);
        assert!(g.has_subtype(x, "Dragon") && g.keywords(x).has(Keywords::FLYING));
    }
    assert!(g.types_of(theirs).planeswalker && !g.types_of(theirs).creature);
    assert_eq!((o(&g, sarkhan).loyalty, o(&g, garruk).loyalty), (6, 3));
    // One that enters later isn't one of them (CR 611.2c).
    let late = walker(&mut g, 0, "Sarkhan Unbroken", 4);
    assert!(g.types_of(late).planeswalker && !g.types_of(late).creature);
    // Its loyalty abilities still work, and damage doesn't touch its loyalty (CR 120.3c).
    act(&mut g, Action::Loyalty(garruk, 1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Beast").len(), 1);
    assert_eq!(o(&g, garruk).loyalty, 2);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![at(garruk)]));
    assert_eq!((o(&g, garruk).loyalty, o(&g, garruk).damage), (2, 3));
    turn_of(&mut g, 4, 1);
    let t = g.types_of(garruk);
    assert!(t.planeswalker && !t.creature);
    assert_eq!(o(&g, garruk).loyalty, 2);
    assert_eq!(zone(&g, sarkhan), Zone::Battlefield);
}

#[test]
fn sarkhan_the_masterless_former_planeswalker_at_loyalty_0_dies_only_at_end_of_turn() {
    let mut g = game2();
    let sarkhan = walker(&mut g, 0, "Sarkhan the Masterless", 5);
    let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 1);
    act(&mut g, Action::Loyalty(sarkhan, 0));
    settle(&mut g);
    act(&mut g, Action::Loyalty(garruk, 1));
    settle(&mut g);
    assert_eq!(o(&g, garruk).loyalty, 0);
    assert_eq!(zone(&g, garruk), Zone::Battlefield, "not a planeswalker now");
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, garruk), Zone::Graveyard, "CR 704.5i");
}

#[test]
fn sarkhan_the_masterless_dragons_burn_whatever_attacks_you() {
    let mut g = multi(4);
    let sarkhan = walker(&mut g, 1, "Sarkhan the Masterless", 5);
    put(&mut g, 1, "Shivan Dragon");
    put(&mut g, 1, "Shivan Dragon");
    put(&mut g, 2, "Shivan Dragon"); // not Sarkhan's controller's
    let angel = put(&mut g, 0, "Serra Angel");
    let elsewhere = put(&mut g, 0, "Serra Angel");
    let at_him = put(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(angel, 1));
    act(&mut g, Action::AttackPlayer(elsewhere, 2));
    act(&mut g, Action::AttackPlaneswalker(at_him, sarkhan));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(o(&g, angel).damage, 2, "1 from each of the two Dragons");
    assert_eq!(o(&g, at_him).damage, 2, "a planeswalker you control");
    assert_eq!(o(&g, elsewhere).damage, 0, "it attacks another player");
}

#[test]
fn sarkhan_the_masterless_makes_a_dragon() {
    let mut g = game2();
    let sarkhan = walker(&mut g, 0, "Sarkhan the Masterless", 5);
    act(&mut g, Action::Loyalty(sarkhan, 1));
    settle(&mut g);
    let dragon = tokens(&g, 0, "Dragon")[0];
    assert_eq!(pt(&g, dragon), (4, 4));
    assert_eq!(o(&g, sarkhan).loyalty, 2);
}

// ----- Sarkhan, the Dragonspeaker -----

#[test]
fn sarkhan_the_dragonspeaker_attacks_as_a_dragon() {
    let mut g = multi(4);
    let sarkhan = walker(&mut g, 0, "Sarkhan, the Dragonspeaker", 4);
    act(&mut g, Action::Loyalty(sarkhan, 0));
    settle(&mut g);
    let t = g.types_of(sarkhan);
    assert!(t.creature && t.legendary && !t.planeswalker);
    let k = g.keywords(sarkhan);
    for w in [Keywords::FLYING, Keywords::INDESTRUCTIBLE, Keywords::HASTE] {
        assert!(k.has(w));
    }
    declare(&mut g, &[sarkhan], 3);
    to_main2(&mut g);
    assert_eq!(life(&g), [40, 40, 40, 36]);
    assert_eq!(o(&g, sarkhan).loyalty, 5);
}

#[test]
fn sarkhan_the_dragonspeakers_emblem_draws_in_your_draw_step_and_discards_in_your_end_step() {
    let mut g = multi(4);
    let sarkhan = walker(&mut g, 0, "Sarkhan, the Dragonspeaker", 6);
    hand(&mut g, 0, "Sol Ring");
    hand(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Loyalty(sarkhan, 2));
    settle(&mut g);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[0].hand.len(), 0, "discarded at your end step");
    assert_eq!(g.players[1].hand.len(), 2, "their own draw only");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.players[0].hand.len(), 3, "one draw and two more");
}

// ----- Sparkshaper Visionary -----

#[test]
fn sparkshaper_visionary_makes_birds_of_the_chosen_planeswalkers() {
    let mut g = multi(4);
    put(&mut g, 0, "Sparkshaper Visionary");
    let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 3);
    let sarkhan = walker(&mut g, 0, "Sarkhan Unbroken", 4);
    let left = walker(&mut g, 0, "Elspeth, Sun's Champion", 4);
    let theirs = walker(&mut g, 1, "Garruk Wildspeaker", 3);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let offered = object_targets(&g);
    assert_eq!(offered.len(), 3);
    assert!(!offered.contains(&theirs));
    act(&mut g, Action::Target(at(garruk)));
    act(&mut g, Action::Target(at(sarkhan)));
    act(&mut g, Action::No); // enough
    settle(&mut g);
    for x in [garruk, sarkhan] {
        let t = g.types_of(x);
        assert!(t.creature && !t.planeswalker);
        assert_eq!(pt(&g, x), (3, 3));
        assert!(g.has_subtype(x, "Bird"));
        assert_eq!(g.colors_of(x), [false, true, false, false, false]);
        let k = g.keywords(x);
        assert!(k.has(Keywords::FLYING) && k.has(Keywords::HEXPROOF));
    }
    assert!(g.types_of(left).planeswalker && !g.types_of(left).creature);
    // Both connect: scry 1 twice.
    declare(&mut g, &[garruk, sarkhan], 2);
    let mut scries = 0;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "{:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => {
                scries += usize::from(matches!(g.decision, Some(Decision::Scry { .. })));
                first(&g)
            }
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g), [40, 40, 34, 40]);
    assert_eq!(scries, 2);
    turn_of(&mut g, 4, 1);
    assert!(g.types_of(garruk).planeswalker && o(&g, garruk).loyalty == 3);
}

// ----- Weeping Angel -----

#[test]
fn weeping_angel_freezes_when_an_opponent_casts_a_creature_spell() {
    let mut g = multi(4);
    let angel = put(&mut g, 1, "Weeping Angel");
    let mine = put(&mut g, 0, "Weeping Angel");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, first);
    let t = g.types_of(angel);
    assert!(t.artifact && !t.creature);
    for sub in ["Alien", "Angel"] {
        assert!(!g.has_subtype(angel, sub), "{sub}");
        assert!(g.has_subtype(mine, sub), "{sub}");
    }
    assert!(g.types_of(mine).creature, "its own controller cast it");
    turn_of(&mut g, 4, 1);
    assert!(g.types_of(angel).creature && g.has_subtype(angel, "Angel"));
}

#[test]
fn weeping_angel_doesnt_mind_noncreature_spells() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Weeping Angel");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert!(g.types_of(angel).creature);
}

#[test]
fn weeping_angel_shuffles_away_what_it_would_hurt_in_combat() {
    let mut g = multi(4);
    let angel = put(&mut g, 1, "Weeping Angel");
    let serra = put(&mut g, 0, "Shivan Dragon");
    let grounded = put(&mut g, 0, "Necron Deathmark");
    let library = g.players[0].library.len();
    declare(&mut g, &[serra, grounded], 1);
    block(&mut g, &[(angel, grounded)]);
    to_main2(&mut g);
    // First strike: it's gone before it deals damage back.
    assert_eq!(zone(&g, grounded), Zone::Library);
    assert_eq!(g.players[0].library.len(), library + 1);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(zone(&g, serra), Zone::Battlefield);
    assert_eq!(life(&g)[1], 35, "the Dragon wasn't blocked");
}

#[test]
fn weeping_angel_hurts_players_as_usual() {
    let mut g = multi(4);
    let angel = put(&mut g, 0, "Weeping Angel");
    declare(&mut g, &[angel], 2);
    to_main2(&mut g);
    assert_eq!(life(&g), [40, 40, 38, 40]);
}

#[test]
fn a_frozen_weeping_angel_leaves_combat_and_what_it_blocked_stays_blocked() {
    let mut g = multi(4);
    let angel = put(&mut g, 1, "Weeping Angel");
    let attacker = put(&mut g, 0, "Necron Deathmark");
    let flash = hand(&mut g, 0, "Cloistered Telepath");
    declare(&mut g, &[attacker], 1);
    block(&mut g, &[(angel, attacker)]);
    priority_to(&mut g, 0);
    cast_with(&mut g, flash, first);
    assert!(!g.types_of(angel).creature);
    to_main2(&mut g);
    assert_eq!(zone(&g, attacker), Zone::Battlefield, "the Angel dealt no damage");
    assert_eq!(o(&g, attacker).damage, 0);
    assert_eq!(o(&g, angel).damage, 0);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(life(&g)[1], 40, "still blocked (CR 509.1h)");
}

#[test]
fn an_attacking_weeping_angel_that_freezes_deals_no_damage() {
    let mut g = multi(4);
    let angel = put(&mut g, 0, "Weeping Angel");
    let flash = hand(&mut g, 1, "Cloistered Telepath");
    declare(&mut g, &[angel], 1);
    priority_to(&mut g, 1);
    cast_with(&mut g, flash, first);
    assert!(!g.types_of(angel).creature);
    to_main2(&mut g);
    assert_eq!(life(&g)[1], 40);
}

// ----- Corrupted Crossroads -----

#[test]
fn corrupted_crossroads_pays_for_devoid_and_nothing_else() {
    let mut g = game_with(2, 0);
    let crossroads = put(&mut g, 0, "Corrupted Crossroads");
    let slip = hand(&mut g, 0, "Slip Through Space"); // {U}, devoid
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let ring = hand(&mut g, 0, "Sol Ring"); // colorless, but without devoid
    let elves = put(&mut g, 0, "Llanowar Elves");
    g.objects[elves.0 as usize].tapped = true;
    act(&mut g, Action::Activate(crossroads, 0));
    assert_eq!(life(&g)[0], 39);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(slip)), "{l:?}");
    assert!(!l.contains(&Action::Cast(bolt)));
    assert!(!l.contains(&Action::Cast(ring)));
    cast_with(&mut g, slip, pick(vec![at(elves)]));
    assert_eq!(zone(&g, slip), Zone::Graveyard);
}

#[test]
fn devoid_is_read_from_the_card_text() {
    let set = set("CMD").unwrap();
    for name in ["Slip Through Space", "World Breaker", "Sifter of Skulls"] {
        assert!(set.defs[cid(name)].zones.w4c_become.devoid, "{name}");
    }
    for name in ["Sol Ring", "Lightning Bolt", "Weeping Angel"] {
        assert!(!set.defs[cid(name)].zones.w4c_become.devoid, "{name}");
    }
}

// ----- Obuun, Sydri, and two instants -----

#[test]
fn obuun_animates_a_land_with_his_power_as_it_resolves() {
    let mut g = multi(4);
    let obuun = put(&mut g, 0, "Obuun, Mul Daya Ancestor");
    let land = named(&g, 0, "Forest")[0];
    let play = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(play));
    run(&mut g, pick(vec![at(obuun)]));
    assert_eq!(pt(&g, obuun), (4, 4), "landfall");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(at(land)));
    settle(&mut g);
    assert_eq!(pt(&g, land), (4, 4));
    assert!(g.types_of(land).land && g.has_subtype(land, "Elemental"));
    let k = g.keywords(land);
    assert!(k.has(Keywords::TRAMPLE) && k.has(Keywords::HASTE));
    murder_at_combat(&mut g, obuun);
    assert_eq!(pt(&g, land), (4, 4), "locked in");
}

fn murder_at_combat(g: &mut Game, c: ObjId) {
    priority_to(g, 0);
    murder(g, c);
    assert_eq!(zone(g, c), Zone::Graveyard);
}

#[test]
fn sydri_animates_an_artifact_with_its_mana_value() {
    let mut g = game2();
    let sydri = put(&mut g, 0, "Sydri, Galvanic Genius");
    let stone = put(&mut g, 1, "Mind Stone");
    let robot = put(&mut g, 1, "Solemn Simulacrum");
    act(&mut g, Action::Activate(sydri, 0));
    assert_eq!(object_targets(&g), [stone], "a noncreature artifact");
    act(&mut g, Action::Target(at(stone)));
    settle(&mut g);
    assert_eq!(pt(&g, stone), (2, 2));
    act(&mut g, Action::Activate(sydri, 1));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, [stone, robot]);
    act(&mut g, Action::Target(at(stone)));
    settle(&mut g);
    let k = g.keywords(stone);
    assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::LIFELINK));
}

#[test]
fn i_am_iron_man_and_mind_transfer_protocol_set_base_power_and_toughness() {
    let mut g = game2();
    let elves = put(&mut g, 0, "Llanowar Elves");
    let ring = put(&mut g, 0, "Sol Ring");
    let iron = hand(&mut g, 0, "I Am Iron Man");
    let mind = hand(&mut g, 0, "Mind Transfer Protocol");
    let cards = g.players[0].hand.len();
    cast_with(&mut g, iron, pick(vec![at(elves)]));
    let t = g.types_of(elves);
    assert!(t.creature && t.artifact && g.has_subtype(elves, "Elf"));
    assert_eq!(pt(&g, elves), (4, 4));
    assert!(g.keywords(elves).has(Keywords::FLYING));
    cast_with(&mut g, mind, pick(vec![at(ring)]));
    assert_eq!(pt(&g, ring), (4, 5));
    assert!(!g.keywords(ring).has(Keywords::FLYING));
    assert_eq!(g.players[0].hand.len(), cards, "each draws a card");
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(ring).creature && !g.types_of(elves).artifact);
    assert_eq!(pt(&g, elves), (1, 1));
}

// ----- For good, and sacrificed at the next end step (Depthshaker Titan's first ability) -----

#[test]
fn artifacts_that_become_creatures_for_good_are_sacrificed_at_the_next_end_step() {
    static ROBOT: W4cBecomeForm = W4cBecomeForm {
        artifact: true,
        sacrificed_at_end: true,
        ..W4cBecomeForm::new(W4cBecomePt::Fixed(3, 3))
    };
    // Mind Transfer Protocol's spell with that form instead.
    let mut defs = set("CMD").unwrap().defs.as_ref().clone();
    let spell = defs[cid("Mind Transfer Protocol")].spell.as_mut().unwrap();
    spell.effects[0] = Effect::LaneW4cBecome(W4cBecomeEffect::Become(W4cBecomeWho::Targets, &ROBOT));
    let mut g = game2();
    g.defs = std::sync::Arc::new(defs);
    let ring = put(&mut g, 0, "Sol Ring");
    let stone = put(&mut g, 0, "Mind Stone");
    let card = hand(&mut g, 0, "Mind Transfer Protocol");
    cast_with(&mut g, card, pick(vec![at(ring)]));
    assert_eq!(pt(&g, ring), (3, 3));
    advance(&mut g, |g| g.step == Step::End);
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, stone), Zone::Battlefield);
}

// ----- Objects that left and came back, and the order of effects -----

/// Seat `p` exiles its creature `c` with Cloudshift and it comes back, before anything else resolves.
fn cloudshift(g: &mut Game, p: usize, c: ObjId) {
    let blink = hand(g, p, "Cloudshift");
    priority_to(g, p);
    let (zcc, waiting) = (o(g, c).zcc, g.items.len());
    act(g, Action::Cast(blink));
    let mut guard = 0;
    while o(g, c).zone != Zone::Battlefield || o(g, c).zcc == zcc {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(at(c)),
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    assert!(g.items.len() >= waiting, "what was on the stack still waits");
}

#[test]
fn a_weeping_angel_that_left_and_came_back_doesnt_freeze() {
    let mut g = multi(4);
    let angel = put(&mut g, 1, "Weeping Angel");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(elves));
    cloudshift(&mut g, 1, angel);
    settle(&mut g);
    assert!(g.types_of(angel).creature, "a new object (CR 400.7)");
    assert!(g.has_subtype(angel, "Angel"));
}

#[test]
fn obuun_uses_his_last_power_if_he_left_and_came_back() {
    let mut g = multi(4);
    let obuun = put(&mut g, 0, "Obuun, Mul Daya Ancestor");
    g.objects[obuun.0 as usize].counters = 2;
    let land = named(&g, 0, "Forest")[0];
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(at(land)));
    cloudshift(&mut g, 0, obuun);
    settle(&mut g);
    assert_eq!(pt(&g, obuun), (3, 3));
    assert_eq!(pt(&g, land), (5, 5), "CR 608.2h");
}

#[test]
fn sarkhans_dragons_dont_burn_an_attacker_that_left_and_came_back() {
    let mut g = multi(4);
    walker(&mut g, 1, "Sarkhan the Masterless", 5);
    put(&mut g, 1, "Shivan Dragon");
    let gone = put(&mut g, 0, "Serra Angel");
    let stays = put(&mut g, 0, "Serra Angel");
    declare(&mut g, &[gone, stays], 1);
    cloudshift(&mut g, 0, gone);
    settle(&mut g);
    assert_eq!((o(&g, gone).damage, o(&g, stays).damage), (0, 1));
}

#[test]
fn an_artifact_change_after_a_creature_form_counts() {
    let mut g = game2();
    let sarkhan = walker(&mut g, 0, "Sarkhan the Masterless", 5);
    let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 3);
    act(&mut g, Action::Loyalty(sarkhan, 0));
    settle(&mut g);
    let iron = hand(&mut g, 0, "I Am Iron Man");
    cast_with(&mut g, iron, pick(vec![at(garruk)]));
    let t = g.types_of(garruk);
    assert!(t.artifact && t.creature && t.legendary && !t.planeswalker);
    assert!(g.has_subtype(garruk, "Dragon"), "it keeps its creature types");
    assert!(!g.types_of(sarkhan).artifact);
}

#[test]
fn an_artifact_change_before_a_creature_form_is_gone() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let iron = hand(&mut g, 0, "I Am Iron Man");
    cast_with(&mut g, iron, pick(vec![at(bears)]));
    assert!(g.types_of(bears).artifact);
    let oko = walker(&mut g, 0, "Oko, Thief of Crowns", 4);
    act(&mut g, Action::Loyalty(oko, 1));
    run(&mut g, pick(vec![at(bears)]));
    let t = g.types_of(bears);
    assert!(t.creature && !t.artifact && g.has_subtype(bears, "Elk"));
}

// ----- Weeping Angel and other replacement effects -----

/// Seat 0's `name` attacks seat 2, whose Weeping Angel blocks it; `ready` first. The question asked
/// before the first-strike damage is answered with `a`.
fn angel_blocks(name: &str, ready: impl FnOnce(&mut Game, ObjId), a: Action) -> (Game, ObjId, ObjId) {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Weeping Angel");
    let c = put(&mut g, 0, name);
    ready(&mut g, c);
    declare(&mut g, &[c], 2);
    block(&mut g, &[(angel, c)]);
    let mut asked = 0;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "{:?}", g.pending);
        let answer = match &g.decision {
            Some(Decision::LaneW4cBecome {
                angel: x, creature, ..
            }) => {
                assert_eq!((*x, *creature), (angel, c));
                assert_eq!(g.pending, Pending::Decide(0), "the creature's controller");
                assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                assert_eq!(o(&g, c).damage, 0, "before any damage");
                asked += 1;
                a
            }
            _ if matches!(g.pending, Pending::Priority(_)) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, answer);
    }
    assert_eq!(asked, 1);
    (g, angel, c)
}

#[test]
fn weeping_angel_or_vigor_is_up_to_the_creatures_controller() {
    let vigor = |g: &mut Game, _: ObjId| {
        put(g, 0, "Vigor");
    };
    let (g, _, bears) = angel_blocks("Grizzly Bears", vigor, Action::Yes);
    assert_eq!(zone(&g, bears), Zone::Library);
    let (g, angel, bears) = angel_blocks("Grizzly Bears", vigor, Action::No);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!((pt(&g, bears), o(&g, bears).damage), ((4, 4), 0));
    assert_eq!(zone(&g, angel), Zone::Graveyard, "the Bears deal their damage");
}

#[test]
fn weeping_angel_or_a_shield_counter_is_up_to_the_creatures_controller() {
    let shield = |g: &mut Game, c: ObjId| g.objects[c.0 as usize].shield_counters = 1;
    let (g, _, bears) = angel_blocks("Grizzly Bears", shield, Action::Yes);
    assert_eq!(zone(&g, bears), Zone::Library);
    let (g, _, bears) = angel_blocks("Grizzly Bears", shield, Action::No);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!((o(&g, bears).shield_counters, o(&g, bears).damage), (0, 0));
}

#[test]
fn weeping_angel_alone_asks_nothing() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Weeping Angel");
    put(&mut g, 1, "Vigor"); // another player's
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[bears], 2);
    block(&mut g, &[(angel, bears)]);
    while g.step != Step::Main2 {
        assert!(!matches!(g.pending, Pending::Decide(_)), "{:?}", g.decision);
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(zone(&g, bears), Zone::Library);
}
