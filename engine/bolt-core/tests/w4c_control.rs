//! Push 4 core, lane control: control effects, how long they last and which one wins
//! (game/w4c_control.rs).

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Effect, Filter, Game, Keywords, ObjId, Pending, Step, Target, W4cControlDo,
    W4cControlEffect, W4cControlTo, W4cControlUntil as Until, W4cControlWhat, Zone,
};
use common::*;

const STEAL: usize = 19; // {0} instant: gain control of target creature until end of turn
const KEEP: usize = 20; // the same, for good
const LONGER: usize = 21; // the same, until the end of your next turn
const TAP: usize = 22; // {0} instant: tap target creature
const PLAIN: usize = 23; // {0} instant with no effect of the lane

fn lane_defs(lane: bool) -> Arc<Vec<CardDef>> {
    let mut v = (*defs()).clone();
    let what = W4cControlWhat::Slot(0);
    let gain = |until| W4cControlEffect::Gain {
        what,
        to: W4cControlTo::You,
        until,
    };
    for (name, e) in [
        ("Steal", gain(Until::EndOfTurn)),
        ("Keep", gain(Until::Forever)),
        ("Longer", gain(Until::EndOfYourNextTurn)),
        ("Tap", W4cControlEffect::Each(what, W4cControlDo::Tap)),
    ] {
        let ability = Ability::new(vec![Filter::CREATURE], vec![Effect::LaneW4cControl(e)]);
        let mut d = CardDef::spell(name, "{0}", true, ability);
        d.mana_ext.w4c_control.effects = lane;
        v.push(d);
    }
    let gain = Effect::GainLife {
        who: bolt_core::Who::You,
        n: 1,
    };
    v.push(CardDef::spell(
        "Plain",
        "{0}",
        true,
        Ability::new(vec![], vec![gain]),
    ));
    Arc::new(v)
}

/// `n` seats at seat 0's turn 3, every priority stop shown.
fn board_n(n: usize) -> Game {
    let deck = vec![OGRE; 40];
    let decks: Vec<&[usize]> = (0..n).map(|_| deck.as_slice()).collect();
    let cmd = [LEGEND];
    let cmds: Vec<&[usize]> = (0..n).map(|_| cmd.as_slice()).collect();
    let options = bolt_core::CommanderOptions {
        starting_life: 40,
        auto_command_zone: [true; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(lane_defs(true), &decks, &cmds, options, 7, 0);
    g.multi_combat = n > 2;
    g.auto_pass = false;
    g.start_turn(3, 0);
    g
}

fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} on turn {}", g.pending, g.turn);
        let l = g.legal_actions();
        let a = [Action::PassPriority, Action::FinishAttacks, Action::FinishBlocks]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0]);
        act(g, a);
    }
}

fn main_of(g: &mut Game, turn: u32, p: usize) {
    until(g, |g| {
        assert!(g.turn <= turn);
        (g.turn, g.step, &g.pending) == (turn, Step::Main1, &Pending::Priority(p)) && g.items.is_empty()
    });
}

/// `p` casts `def` at `x` the next time they have priority, and it resolves.
fn cast(g: &mut Game, p: usize, def: usize, x: ObjId) {
    let c = g.add_card(p, def, Zone::Hand);
    until(g, |g| g.pending == Pending::Priority(p));
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Object(x)));
    until(g, |g| g.obj(c).zone == Zone::Graveyard);
}

fn who(g: &Game, x: ObjId) -> usize {
    g.obj(x).controller
}

#[test]
fn the_newest_effect_wins_and_the_older_comes_back() {
    // CR 613.7: seat 0's for good, then seat 1's until end of turn.
    let mut g = board_n(4);
    let x = put(&mut g, 2, BEAR);
    main_of(&mut g, 3, 0);
    cast(&mut g, 0, KEEP, x);
    assert_eq!(who(&g, x), 0);
    cast(&mut g, 1, STEAL, x);
    assert_eq!((who(&g, x), g.obj(x).owner), (1, 2));
    main_of(&mut g, 4, 1);
    assert_eq!(who(&g, x), 0);
}

#[test]
fn an_older_effect_ending_under_a_newer_one() {
    let mut g = board_n(4);
    let x = put(&mut g, 2, BEAR);
    main_of(&mut g, 3, 0);
    cast(&mut g, 0, STEAL, x);
    cast(&mut g, 1, KEEP, x);
    main_of(&mut g, 4, 1);
    assert_eq!(who(&g, x), 1); // not back to seat 2
}

#[test]
fn until_the_end_of_your_next_turn() {
    let mut g = board_n(4);
    let x = put(&mut g, 2, BEAR);
    main_of(&mut g, 3, 0);
    cast(&mut g, 0, LONGER, x);
    main_of(&mut g, 7, 0);
    assert_eq!(who(&g, x), 0);
    main_of(&mut g, 8, 1);
    assert_eq!(who(&g, x), 2);
}

#[test]
fn it_ends_with_the_object() {
    // CR 400.7: a new object isn't controlled by anyone's effect.
    let mut g = board_n(2);
    let x = put(&mut g, 1, BEAR);
    main_of(&mut g, 3, 0);
    cast(&mut g, 0, KEEP, x);
    assert_eq!(g.w4cl.entries.len(), 1);
    g.objects[x.0 as usize].damage = 5;
    main_of(&mut g, 4, 1);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert!(g.players[1].graveyard.contains(&x));
    assert!(g.w4cl.entries.is_empty() && g.w4cl.base.is_empty());
}

#[test]
fn summoning_sick_and_out_of_combat() {
    // CR 302.6 and 506.4: seat 1 takes the attacker, and seat 0 takes it no damage.
    let mut g = board_n(2);
    let x = put(&mut g, 0, BEAR);
    g.objects[x.0 as usize].since_turn = 0;
    let steal = g.add_card(1, STEAL, Zone::Hand);
    until(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(x));
    act(&mut g, Action::FinishAttacks);
    until(&mut g, |g| g.pending == Pending::Priority(1));
    let life = g.players[1].life;
    act(&mut g, Action::Cast(steal));
    act(&mut g, Action::Target(Target::Object(x)));
    until(&mut g, |g| g.obj(steal).zone == Zone::Graveyard);
    assert_eq!((who(&g, x), g.obj(x).since_turn), (1, 3));
    main_of(&mut g, 4, 1);
    assert_eq!((who(&g, x), g.players[1].life), (0, life));
}

#[test]
fn a_player_who_left_controls_nothing() {
    // CR 800.4a: seat 1's effect ends as they leave, and seat 0's older one applies again.
    let mut g = board_n(4);
    let x = put(&mut g, 2, BEAR);
    main_of(&mut g, 3, 0);
    cast(&mut g, 0, KEEP, x);
    cast(&mut g, 1, KEEP, x);
    assert_eq!(who(&g, x), 1);
    g.concede(1);
    assert_eq!((who(&g, x), g.obj(x).zone), (0, Zone::Battlefield));
    // With no other effect, its owner has it.
    until(&mut g, |g| g.pending == Pending::Priority(0));
    g.concede(0);
    assert_eq!((who(&g, x), g.obj(x).zone), (2, Zone::Battlefield));
}

#[test]
fn off_without_a_card_of_the_lane() {
    let mut g = Game::empty(lane_defs(false), 1, 0);
    let x = put(&mut g, 0, BEAR);
    g.add_card(0, PLAIN, Zone::Hand);
    assert!(!g.w4cl.on);
    assert!(g.w4cl.entries.is_empty() && !g.keywords(x).has(Keywords::HASTE));
    let mut g = Game::empty(lane_defs(true), 1, 0);
    g.add_card(0, TAP, Zone::Hand);
    assert!(g.w4cl.on);
}

#[test]
fn the_shared_types_stay_small() {
    // Every card definition, filter and effect holds these: bigger ones made the token table's stack
    // frame outgrow a test thread's stack (12-23).
    assert_eq!(std::mem::size_of_val(&CardDef::default().mana_ext.w4c_control), 8);
    assert!(std::mem::size_of::<bolt_core::LpPdCheck>() <= 2);
}
