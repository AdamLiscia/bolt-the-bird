//! Cards push 5, core lane oth1: the cards its pieces unlock (src/scripts/w5_oth1.rs).
//! Helpers copied from tests/w5_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (s.card_count()..s.defs.len())
        .find(|&i| s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn game2() -> Game {
    game_with(2, 3)
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("no legal action at {:?} {:?} {:?}", g.pending, g.step, g.decision))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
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
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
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

/// Answers with the first of these actions that's legal (else the first legal action).
fn want(acts: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        acts.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

fn face(p: usize) -> Target {
    Target::Player(p)
}

/// Casts with `action`, answering targets with `want` in order, and resolves everything.
fn cast_at(g: &mut Game, action: Action, want: Vec<Target>) {
    act(g, action);
    run(g, pick(want));
}

/// Passes priority around until seat `q` has it.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// The active player declares these attackers (at `at` with three or more players).
fn declare(g: &mut Game, attackers: &[ObjId], at: usize) {
    let p = g.active;
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(q) if q == p));
    for &a in attackers {
        let action = if g.n_players() > 2 {
            Action::AttackPlayer(a, at)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// To the defending player's declare-blockers decision (or to the second main phase, when no
/// block was possible and the step was skipped).
fn to_blocks(g: &mut Game, defender: usize) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(q) if q == defender) || g.step == Step::Main2
    });
}

fn is_decision(g: &Game, kind: &str) -> bool {
    format!("{:?}", g.decision).contains(kind)
}

/// Seat 0 casts Murder at `x` (with three new Swamps to pay for it) and resolves it.
fn murder(g: &mut Game, x: ObjId) {
    for _ in 0..3 {
        put(g, 0, "Swamp");
    }
    let m = hand(g, 0, "Murder");
    cast_at(g, Action::Cast(m), vec![obj(x)]);
}

/// Seat `p` (with priority) casts Shock at `t` and resolves it.
fn shock(g: &mut Game, p: usize, t: Target) {
    put(g, p, "Mountain");
    let s = hand(g, p, "Shock");
    cast_at(g, Action::Cast(s), vec![t]);
}

// ---- dies triggers ----

#[test]
fn locthwain_lancer_drains_for_each_nontoken_knight_its_own_death_included() {
    supported("Locthwain Lancer");
    let mut g = game_with(4, 3);
    let lancer = put(&mut g, 0, "Locthwain Lancer");
    let knight = put(&mut g, 0, "Knights of the Black Rose");
    let token = put_token(&mut g, 0, "Knight");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let their = put(&mut g, 2, "Knights of the Black Rose");
    let h = hand_len(&g, 0);
    murder(&mut g, token);
    murder(&mut g, bear);
    murder(&mut g, their);
    assert_eq!(
        life(&g),
        vec![40; 4],
        "a token, a non-Knight and another player's Knight don't count"
    );
    assert_eq!(hand_len(&g, 0), h);
    murder(&mut g, knight);
    assert_eq!(life(&g), vec![40, 39, 39, 39], "each opponent loses 1");
    assert_eq!(hand_len(&g, 0), h + 1);
    murder(&mut g, lancer);
    assert_eq!(life(&g), vec![40, 38, 38, 38], "its own death counts");
    assert_eq!(hand_len(&g, 0), h + 2);
}

#[test]
fn thopter_shop_draws_once_each_turn_however_many_die() {
    supported("Thopter Shop");
    let mut g = game_with(2, 4);
    put(&mut g, 0, "Thopter Shop");
    let a = put(&mut g, 0, "Ornithopter");
    let b = put(&mut g, 0, "Ornithopter");
    let c = put(&mut g, 0, "Ornithopter");
    let theirs = put(&mut g, 1, "Ornithopter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    murder(&mut g, bear);
    murder(&mut g, theirs);
    assert_eq!(
        hand_len(&g, 0),
        h,
        "a nonartifact creature, another player's artifact creature: nothing"
    );
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    let w = hand(&mut g, 0, "Wrath of God");
    cast_at(&mut g, Action::Cast(w), vec![]);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1, "three died together: one card");
    // The token maker; the next death this turn draws nothing.
    let shop = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Thopter Shop")
        .unwrap();
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    act(&mut g, Action::Activate(shop, 0));
    settle(&mut g);
    let thopter = tokens(&g, 0, "Thopter")[0];
    assert!(g.keywords(thopter).has(Keywords::FLYING));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    murder(&mut g, thopter);
    assert_eq!(hand_len(&g, 0), h + 1, "only once each turn");
}

#[test]
fn great_fierce_bee_scries_when_other_creatures_die_anyones() {
    supported("Great Fierce Bee");
    let mut g = game2();
    put(&mut g, 0, "Great Fierce Bee");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    let mut scried = 0;
    run(&mut g, |g| {
        if is_decision(g, "Scry") {
            scried += 1;
        }
        pick(vec![obj(theirs)])(g)
    });
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert!(scried > 0, "another player's creature dying scries 1");
}

// ---- the monarch ----

#[test]
fn knights_of_the_black_rose_drains_the_new_monarch_only_if_you_were_it_as_the_turn_began() {
    supported("Knights of the Black Rose");
    supported("Azure Fleet Admiral");
    let mut g = game_with(4, 3);
    let k = hand(&mut g, 0, "Knights of the Black Rose");
    cast_at(&mut g, Action::Cast(k), vec![]);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    // Seat 2's turn: seat 0 was the monarch as it began; seat 2 takes the crown.
    turn_of(&mut g, 5, 2);
    let admiral = hand(&mut g, 2, "Azure Fleet Admiral");
    cast_at(&mut g, Action::Cast(admiral), vec![]);
    assert_eq!(g.monarch.map(|m| m.0), Some(2));
    assert_eq!(life(&g), vec![42, 40, 38, 40], "that player loses 2, you gain 2");
}

#[test]
fn knights_of_the_black_rose_does_nothing_if_you_became_the_monarch_during_the_turn() {
    let mut g = game_with(4, 3);
    let k = put(&mut g, 0, "Knights of the Black Rose");
    let other = put(&mut g, 1, "Grizzly Bears");
    g.monarch = Some((1, other));
    turn_of(&mut g, 5, 2);
    // Seat 1 was the monarch as seat 2's turn began; seat 0 gets the crown now, then loses it.
    g.monarch = Some((0, k));
    let admiral = hand(&mut g, 2, "Azure Fleet Admiral");
    cast_at(&mut g, Action::Cast(admiral), vec![]);
    assert_eq!(g.monarch.map(|m| m.0), Some(2));
    assert_eq!(life(&g), vec![40; 4]);
}

#[test]
fn azure_fleet_admiral_cant_be_blocked_by_the_monarchs_creatures() {
    supported("Azure Fleet Admiral");
    let mut g = game2();
    let admiral = put(&mut g, 0, "Azure Fleet Admiral");
    put(&mut g, 1, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    g.monarch = Some((1, blocker));
    declare(&mut g, &[admiral], 1);
    to_blocks(&mut g, 1);
    // The defender's only creatures can't block it: the declare-blockers decision is skipped.
    assert_eq!(g.step, Step::Main2, "the monarch's creatures");
    assert_eq!(life(&g)[1], 37);
    assert_eq!(g.monarch.map(|m| m.0), Some(0), "combat damage to the monarch");
    // Once seat 0 is the monarch, seat 1's creatures may block it.
    let mut g = game2();
    let admiral = put(&mut g, 0, "Azure Fleet Admiral");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    g.monarch = Some((0, admiral));
    declare(&mut g, &[admiral], 1);
    to_blocks(&mut g, 1);
    assert!(can(
        &g,
        Action::Block {
            blocker,
            attacker: admiral
        }
    ));
}

#[test]
fn serra_redeemer_grows_small_creatures_that_enter() {
    supported("Serra Redeemer");
    let mut g = game_with(2, 4);
    let redeemer = put(&mut g, 0, "Serra Redeemer");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Cast(bear), vec![]);
    assert_eq!(counters(&g, bear), 2, "power 2: two counters on that creature");
    assert_eq!(g.power(bear), 4);
    let angel = hand(&mut g, 0, "Serra Angel");
    cast_at(&mut g, Action::Cast(angel), vec![]);
    assert_eq!(counters(&g, angel), 0, "power 4: nothing");
    assert_eq!(counters(&g, redeemer), 0);
}

#[test]
fn hydra_assault_robot_pings_for_each_villain_or_artifact_once() {
    supported("HYDRA Assault Robot");
    let mut g = game_with(4, 3);
    put(&mut g, 0, "HYDRA Assault Robot");
    let thopter = hand(&mut g, 0, "Ornithopter");
    act(&mut g, Action::Cast(thopter));
    run(&mut g, pick(vec![face(2)]));
    assert_eq!(
        life(&g),
        vec![40, 40, 39, 40],
        "an artifact: 1 to the target opponent"
    );
    let villain = hand(&mut g, 0, "Serpent Specialist");
    act(&mut g, Action::Cast(villain));
    run(&mut g, pick(vec![face(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40], "a Villain");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Cast(bear), vec![face(2)]);
    assert_eq!(life(&g), vec![40, 40, 38, 40], "neither");
}

// ---- attack triggers ----

#[test]
fn glimmer_lens_draws_when_its_creature_and_another_attack() {
    supported("Glimmer Lens");
    let mut g = game2();
    let lens = hand(&mut g, 0, "Glimmer Lens");
    cast_at(&mut g, Action::Cast(lens), vec![]);
    let rebel = tokens(&g, 0, "Rebel")[0];
    assert_eq!(g.objects[lens.0 as usize].attached_to.map(|a| a.0), Some(rebel));
    g.objects[rebel.0 as usize].since_turn = 0;
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    declare(&mut g, &[rebel, bear], 1);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 1);
    // Alone: nothing.
    let mut g = game2();
    let lens = hand(&mut g, 0, "Glimmer Lens");
    cast_at(&mut g, Action::Cast(lens), vec![]);
    let rebel = tokens(&g, 0, "Rebel")[0];
    g.objects[rebel.0 as usize].since_turn = 0;
    let h = hand_len(&g, 0);
    declare(&mut g, &[rebel], 1);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h);
}

#[test]
fn j_jonah_jameson_suspects_and_makes_treasure_for_menace_attackers() {
    supported("J. Jonah Jameson");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let jjj = hand(&mut g, 0, "J. Jonah Jameson");
    cast_at(&mut g, Action::Cast(jjj), vec![obj(theirs)]);
    assert!(g.keywords(theirs).has(Keywords::MENACE), "suspected");
    let lancer = put(&mut g, 0, "Locthwain Lancer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[lancer, bear], 1);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "one menace attacker");
}

#[test]
fn district_mascot_grows_when_it_attacks_saddled() {
    supported("District Mascot");
    let mut g = game2();
    let m = hand(&mut g, 0, "District Mascot");
    cast_at(&mut g, Action::Cast(m), vec![]);
    assert_eq!(counters(&g, m), 1, "enters with a counter");
    g.objects[m.0 as usize].since_turn = 0;
    let rider = put(&mut g, 0, "Grizzly Bears");
    let saddle = g.def_of(m).activated.len() - 1;
    act(&mut g, Action::ActivateWith(m, saddle, rider));
    settle(&mut g);
    declare(&mut g, &[m], 1);
    settle(&mut g);
    assert_eq!(counters(&g, m), 2, "attacked while saddled");
    // Not saddled: nothing.
    let mut g = game2();
    let m = hand(&mut g, 0, "District Mascot");
    cast_at(&mut g, Action::Cast(m), vec![]);
    g.objects[m.0 as usize].since_turn = 0;
    declare(&mut g, &[m], 1);
    settle(&mut g);
    assert_eq!(counters(&g, m), 1);
}

#[test]
fn district_mascot_removes_two_counters_to_destroy_an_artifact() {
    let mut g = game2();
    let m = put(&mut g, 0, "District Mascot");
    let thopter = put(&mut g, 1, "Ornithopter");
    assert!(!can(&g, Action::Activate(m, 0)), "no counters");
    g.objects[m.0 as usize].counters = 2;
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![obj(thopter)]));
    assert_eq!(zone(&g, thopter), Zone::Graveyard);
    assert_eq!(counters(&g, m), 0);
}

// ---- explore, casts, damage, losing, loyalty ----

#[test]
fn merfolk_cave_diver_grows_and_slips_through_when_a_creature_explores() {
    supported("Merfolk Cave-Diver");
    let mut g = game_with(2, 4);
    let diver = put(&mut g, 0, "Merfolk Cave-Diver");
    put(&mut g, 0, "Path of Discovery");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(g.power(diver), 3);
    assert!(g.keywords(diver).has(Keywords::UNBLOCKABLE));
}

#[test]
fn mold_adder_grows_on_an_opponents_blue_or_black_spell() {
    supported("Mold Adder");
    let mut g = game2();
    let adder = put(&mut g, 0, "Mold Adder");
    put(&mut g, 1, "Grizzly Bears");
    priority_to(&mut g, 1);
    let opt = hand(&mut g, 1, "Opt");
    act(&mut g, Action::Cast(opt));
    run(&mut g, want(vec![Action::Yes]));
    assert_eq!(counters(&g, adder), 1, "blue");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, want(vec![Action::Target(face(0)), Action::Yes]));
    assert_eq!(counters(&g, adder), 1, "red: nothing");
    let mine = hand(&mut g, 0, "Opt");
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(mine));
    run(&mut g, want(vec![Action::Yes]));
    assert_eq!(counters(&g, adder), 1, "your own spell: nothing");
}

#[test]
fn tuvasa_grows_per_enchantment_and_draws_on_the_first_enchantment_spell() {
    supported("Tuvasa the Sunlit");
    let mut g = game_with(2, 6);
    let t = put(&mut g, 0, "Tuvasa the Sunlit");
    put(&mut g, 0, "Path of Discovery");
    assert_eq!((g.power(t), g.toughness(t)), (2, 2));
    let h = hand_len(&g, 0);
    let a = hand(&mut g, 0, "Path of Discovery");
    cast_at(&mut g, Action::Cast(a), vec![]);
    assert_eq!(hand_len(&g, 0), h + 1, "the first enchantment spell draws");
    let b = hand(&mut g, 0, "Path of Discovery");
    cast_at(&mut g, Action::Cast(b), vec![]);
    assert_eq!(hand_len(&g, 0), h + 1, "the second doesn't");
    assert_eq!((g.power(t), g.toughness(t)), (4, 4));
}

#[test]
fn niv_mizzet_draws_when_it_damages_any_player() {
    supported("Niv-Mizzet, Dracogenius");
    let mut g = game_with(4, 3);
    let niv = put(&mut g, 0, "Niv-Mizzet, Dracogenius");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(niv, 0));
    run(&mut g, want(vec![Action::Target(face(2)), Action::Yes]));
    assert_eq!(life(&g)[2], 39);
    assert_eq!(hand_len(&g, 0), h + 1);
    act(&mut g, Action::Activate(niv, 0));
    run(&mut g, want(vec![Action::Target(face(0)), Action::Yes]));
    assert_eq!(hand_len(&g, 0), h + 2, "you're a player too");
    act(&mut g, Action::Activate(niv, 0));
    run(&mut g, want(vec![Action::Target(obj(bear)), Action::Yes]));
    assert_eq!(hand_len(&g, 0), h + 2, "a creature: nothing");
}

#[test]
fn blood_tyrant_counts_the_life_lost_and_a_player_losing() {
    supported("Blood Tyrant");
    let mut g = game_with(4, 3);
    let t = put(&mut g, 0, "Blood Tyrant");
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![39; 4]);
    assert_eq!(counters(&g, t), 4, "one for each 1 life lost");
    g.players[3].life = 0;
    shock(&mut g, 0, face(2));
    assert!(g.players[3].lost);
    assert_eq!(counters(&g, t), 9, "a player lost the game: five more");
}

#[test]
fn ajani_unrelenting_makes_a_cadet_for_each_loyalty_ability() {
    supported("Ajani Unrelenting");
    let mut g = game_with(2, 6);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let their_token = put_token(&mut g, 1, "Knight");
    let a = hand(&mut g, 0, "Ajani Unrelenting");
    cast_at(&mut g, Action::Cast(a), vec![]);
    act(&mut g, Action::Loyalty(a, 0));
    settle(&mut g);
    let cadets = tokens(&g, 0, "Cadet");
    assert_eq!(cadets.len(), 1);
    assert_eq!(g.power(bear), 3);
    assert!(g.keywords(bear).has(Keywords::HASTE));
    // Next turn, -3: 4 to each creature except tokens you control.
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Loyalty(a, 2));
    settle(&mut g);
    assert_eq!(
        tokens(&g, 0, "Cadet").len(),
        2,
        "the Cadet made by this activation survives too"
    );
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_ne!(zone(&g, their_token), Zone::Battlefield, "another player's token");
}

#[test]
fn ajani_unrelenting_minus_two_discards_and_draws_per_creature() {
    let mut g = game_with(2, 6);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Ajani Unrelenting");
    cast_at(&mut g, Action::Cast(a), vec![]);
    act(&mut g, Action::Loyalty(a, 1));
    settle(&mut g);
    // The Cadet resolves first (it's put on the stack over the ability): three creatures.
    assert_eq!(hand_len(&g, 0), 3);
}

#[test]
fn nanoform_sentinel_untaps_another_permanent_once_each_turn() {
    supported("Nanoform Sentinel");
    let mut g = game2();
    let s = put(&mut g, 0, "Nanoform Sentinel");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let crew = g
        .def_of(copter)
        .activated
        .iter()
        .position(|a| a.crew > 0)
        .unwrap();
    let tapped_lands = |g: &Game| -> Vec<ObjId> {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && g.objects[x.0 as usize].tapped)
            .collect()
    };
    // Shock taps a land to pay for it; crewing taps the Sentinel, whose trigger untaps that land.
    shock(&mut g, 0, face(1));
    let land = tapped_lands(&g)[0];
    act(&mut g, Action::ActivateWith(copter, crew, s));
    assert!(!object_targets(&g).contains(&s), "another target permanent");
    run(&mut g, pick(vec![obj(land)]));
    assert!(g.objects[s.0 as usize].tapped);
    assert!(!g.objects[land.0 as usize].tapped, "untapped");
    // Untapped (as an untap effect would), another land tapped for a second Shock, and the
    // Sentinel tapped again this turn by crewing: nothing.
    g.objects[s.0 as usize].tapped = false;
    shock(&mut g, 0, face(1));
    let still = tapped_lands(&g);
    assert!(!still.is_empty());
    act(&mut g, Action::ActivateWith(copter, crew, s));
    settle(&mut g);
    assert!(g.objects[s.0 as usize].tapped, "crewing tapped it");
    assert_eq!(tapped_lands(&g), still, "only once each turn");
}

// ---- blocking and attacking ----

#[test]
fn challenger_troll_allows_one_blocker_on_big_creatures() {
    supported("Challenger Troll");
    let mut g = game2();
    let troll = put(&mut g, 0, "Challenger Troll");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (b1, b2) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    declare(&mut g, &[troll, bear], 1);
    to_blocks(&mut g, 1);
    act(
        &mut g,
        Action::Block {
            blocker: b1,
            attacker: troll,
        },
    );
    assert!(
        !can(
            &g,
            Action::Block {
                blocker: b2,
                attacker: troll
            }
        ),
        "a second blocker"
    );
    act(&mut g, Action::ResetBlocks);
    act(
        &mut g,
        Action::Block {
            blocker: b1,
            attacker: bear,
        },
    );
    assert!(
        can(
            &g,
            Action::Block {
                blocker: b2,
                attacker: bear
            }
        ),
        "power 2: any number"
    );
}

#[test]
fn duskwatch_hunter_counters_and_cant_be_blocked_by_tokens() {
    supported("Duskwatch Hunter");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Duskwatch Hunter");
    cast_at(&mut g, Action::Cast(h), vec![obj(bear)]);
    assert_eq!(counters(&g, bear), 1);
    g.objects[h.0 as usize].since_turn = 0;
    let token = put_token(&mut g, 1, "Knight");
    let card = put(&mut g, 1, "Grizzly Bears");
    declare(&mut g, &[h], 1);
    to_blocks(&mut g, 1);
    assert!(!can(
        &g,
        Action::Block {
            blocker: token,
            attacker: h
        }
    ));
    assert!(can(
        &g,
        Action::Block {
            blocker: card,
            attacker: h
        }
    ));
}

#[test]
fn blazing_archon_stops_attacks_on_its_controller_not_their_planeswalkers() {
    supported("Blazing Archon");
    let mut g = game_with(4, 3);
    put(&mut g, 1, "Blazing Archon");
    let bear = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    assert!(!can(&g, Action::AttackPlayer(bear, 1)), "seat 1 has the Archon");
    assert!(can(&g, Action::AttackPlayer(bear, 2)));
    // Two players: no attack at the player, a planeswalker still can be.
    let mut g = game2();
    put(&mut g, 1, "Blazing Archon");
    let walker = put(&mut g, 1, "Ajani Unrelenting");
    g.objects[walker.0 as usize].loyalty = 4;
    let bear = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    assert!(!can(&g, Action::Attack(bear)));
    assert!(can(&g, Action::AttackPlaneswalker(bear, walker)));
}

#[test]
fn starfleet_spanner_jockey_attacks_after_a_noncreature_spell() {
    supported("Starfleet Spanner Jockey");
    let mut g = game2();
    let j = put(&mut g, 0, "Starfleet Spanner Jockey");
    put(&mut g, 0, "Grizzly Bears"); // so the declare-attackers step isn't skipped
    let mut probe = g.clone();
    advance(&mut probe, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    assert!(!can(&probe, Action::Attack(j)), "defender");
    shock(&mut g, 0, face(1));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    assert!(can(&g, Action::Attack(j)));
}

// ---- conditions ----

#[test]
fn wary_farmer_surveils_only_if_another_creature_entered() {
    supported("Wary Farmer");
    let mut g = game2();
    let f = hand(&mut g, 0, "Wary Farmer");
    cast_at(&mut g, Action::Cast(f), vec![]);
    let mut probe = g.clone();
    advance(&mut probe, |g| g.step == Step::End);
    let mut surveil = false;
    run(&mut probe, |g| {
        surveil |= is_decision(g, "Surveil");
        first(g)
    });
    assert!(!surveil, "only the Farmer itself entered");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Cast(bear), vec![]);
    advance(&mut g, |g| g.step == Step::End);
    let mut surveil = false;
    run(&mut g, |g| {
        surveil |= is_decision(g, "Surveil");
        first(g)
    });
    assert!(surveil);
}

#[test]
fn enterprising_scallywag_makes_treasure_after_you_descend() {
    supported("Enterprising Scallywag");
    let mut g = game2();
    put(&mut g, 0, "Enterprising Scallywag");
    let mut probe = g.clone();
    advance(&mut probe, |g| g.step == Step::Cleanup || (g.turn == 4));
    assert!(tokens(&probe, 0, "Treasure").is_empty());
    let bear = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bear);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(
        tokens(&g, 0, "Treasure").len(),
        1,
        "a permanent card went to your graveyard"
    );
}

#[test]
fn fire_belly_changeling_pumps_no_more_than_twice_each_turn() {
    supported("Fire-Belly Changeling");
    let mut g = game2();
    let c = put(&mut g, 0, "Fire-Belly Changeling");
    assert!(g.has_subtype(c, "Goblin"), "changeling");
    for _ in 0..2 {
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
    }
    assert_eq!(g.power(c), 3);
    assert!(!can(&g, Action::Activate(c, 0)), "a third time");
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Activate(c, 0)), "a new turn");
}

#[test]
fn blitzball_draws_only_after_a_legend_hits_an_opponent() {
    supported("Blitzball");
    let mut g = game2();
    let b = put(&mut g, 0, "Blitzball");
    assert!(!can(&g, Action::Activate(b, 0)));
    let legend = put(&mut g, 0, "Isamaru, Hound of Konda");
    declare(&mut g, &[legend], 1);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g)[1], 38);
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

// ---- effects ----

#[test]
fn living_library_shuffles_an_opponents_creature_into_its_owners_library() {
    supported("Living Library");
    let mut g = game_with(2, 3);
    let lib = put(&mut g, 0, "Living Library");
    let theirs = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(lib, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&theirs) && !offered.contains(&mine));
    run(&mut g, pick(vec![obj(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Library);
    assert!(g.players[1].library.contains(&theirs));
    assert_eq!(zone(&g, lib), Zone::Graveyard);
}

#[test]
fn the_water_crystal_adds_four_to_an_opponents_mill() {
    supported("The Water Crystal");
    let mut g = game_with(2, 3);
    put(&mut g, 0, "The Water Crystal");
    let before = g.players[1].library.len();
    let scour = hand(&mut g, 0, "Thought Scour");
    cast_at(&mut g, Action::Cast(scour), vec![face(1)]);
    assert_eq!(g.players[1].library.len(), before - 6, "two plus four");
    let mine = g.players[0].library.len();
    let scour = hand(&mut g, 0, "Thought Scour");
    cast_at(&mut g, Action::Cast(scour), vec![face(0)]);
    assert_eq!(g.players[0].library.len(), mine - 3, "you: two, then the draw");
}

#[test]
fn deep_space_scan_draws_per_land_name_and_lifts_the_hand_limit() {
    supported("Deep Space Scan");
    let mut g = game_with(2, 3);
    let h = hand_len(&g, 0);
    let scan = hand(&mut g, 0, "Deep Space Scan");
    cast_at(&mut g, Action::Cast(scan), vec![]);
    assert_eq!(hand_len(&g, 0), h + 5, "five differently named lands");
    for _ in 0..5 {
        hand(&mut g, 0, "Grizzly Bears");
    }
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(hand_len(&g, 0) > 7, "no discard at cleanup");
}

#[test]
fn deep_space_scan_ends_with_your_extra_turn() {
    let mut g = game_with(2, 3);
    let scan = hand(&mut g, 0, "Deep Space Scan");
    cast_at(&mut g, Action::Cast(scan), vec![]);
    for _ in 0..5 {
        hand(&mut g, 0, "Grizzly Bears");
    }
    let h = hand_len(&g, 0);
    g.extra_turns.push(0);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(g.active, 0, "the extra turn is your next turn");
    assert_eq!(hand_len(&g, 0), h + 1, "this turn's cleanup: no discard");
    advance(&mut g, |g| g.turn == 5);
    assert!(hand_len(&g, 0) <= 7, "the extra turn's cleanup discards");
}

#[test]
fn every_lane_w5_oth1_card_is_supported() {
    for name in bolt_cards::scripts::W5_OTH1_SCRIPTED {
        supported(name);
    }
}

/// Only this lane's cards use core lane oth1's pieces (`When::LaneW5cOth1`, `Condition::W5cOth1`,
/// `Effect::LaneW5cOth1`, `W5cOth1Ext`).
#[test]
fn only_lane_w5_oth1_cards_use_the_oth1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_OTH1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_oth1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.omen,
                    f.loyalty_abilities
                );
                s.contains("LaneW5cOth1") || s.contains("W5cOth1(")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane oth1's pieces",
                d.name
            );
        }
    }
}
