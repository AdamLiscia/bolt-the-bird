//! Push 4 core, lane p1: triggers on a permanent dying or leaving that remember it as it was
//! (src/game/w4c_p1.rs; CR 603.6c, 603.10a).

use std::sync::Arc;

use bolt_core::W4cP1Was::*;
use bolt_core::{
    Ability, Action, CardDef, Color, CommanderOptions, Effect, Filter, Game, Keywords, ObjId, Pending, Step,
    Target, Trigger, W4cP1Amount, W4cP1Effect, W4cP1Event, W4cP1Group, W4cP1Return, W4cP1When, W4cP1Who,
    W4cP1Whose, When, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2
const WATCHER: usize = 2; // 1/1 with the trigger under test
const KILL: usize = 3; // {R} instant, destroy target creature
const KILL_TWO: usize = 4; // {R} instant, destroy two target creatures
const KILL_THEN: usize = 5; // {R} instant, destroy target creature; then destroy target land or creature
const BOUNCE: usize = 6; // {R} instant, return target creature
const EXILE: usize = 7; // {R} instant, exile target creature
const WRATH: usize = 8; // {R} sorcery, destroy all creatures
const CHIEF: usize = 9; // everyone's commander, 3/3 {R}
const SHRUNK: usize = 10; // -1/2

fn defs(when: W4cP1When) -> Vec<CardDef> {
    let k = Keywords::NONE;
    let one = |e| Ability::new(vec![Filter::CREATURE], vec![e]);
    let two = |second| {
        Ability::new(
            vec![Filter::CREATURE, second],
            vec![Effect::Destroy(0), Effect::Destroy(1)],
        )
    };
    let other_word = Filter {
        lands: true,
        ..Filter::CREATURE
    };
    let mut watcher = CardDef::creature("Watcher", "{R}", 1, 1, k);
    watcher.triggers.push(Trigger {
        when: When::LaneW4cP1(when),
        ability: Ability::new(
            vec![],
            vec![Effect::GainLife { who: Who::You, n: 1 }, Effect::GainLifeAmount],
        ),
    });
    let mut chief = CardDef::creature("Chief", "{R}", 3, 3, k);
    chief.types.legendary = true;
    let wrath = Effect::LaneW4cP1(W4cP1Effect::DestroyEach(W4cP1Group::Creatures));
    vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{R}", 2, 2, k),
        watcher,
        CardDef::spell("Kill", "{R}", true, one(Effect::Destroy(0))),
        CardDef::spell("Kill Two", "{R}", true, two(Filter::CREATURE)),
        CardDef::spell("Kill Then", "{R}", true, two(other_word)),
        CardDef::spell("Bounce", "{R}", true, one(Effect::Bounce(0))),
        CardDef::spell("Exile", "{R}", true, one(Effect::Exile(0))),
        CardDef::spell("Wrath", "{R}", false, Ability::new(vec![], vec![wrath])),
        chief,
        CardDef::creature("Shrunk", "{R}", -1, 2, k),
    ]
}

const fn when(event: W4cP1Event, who: W4cP1Who, whose: W4cP1Whose) -> W4cP1When {
    W4cP1When::new(event, who, whose, &[Creature])
}

const ANOTHER_DIES: W4cP1When = when(W4cP1Event::Dies, W4cP1Who::Another, W4cP1Whose::Anyone);

/// An `n`-seat game at player 0's main phase, turn 3, with ten Mountains each.
fn game(w: W4cP1When, n: usize) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n).map(|_| &[CHIEF][..]).collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs(w)), &decks, &chiefs, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for _ in 0..10 {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn resolve(g: &mut Game) {
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

fn cast(g: &mut Game, def: usize, at: &[ObjId]) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    for &x in at {
        act(g, Action::Target(Target::Object(x)));
    }
    resolve(g);
}

fn gained(g: &Game, p: usize) -> i32 {
    g.players[p].life - 40
}

#[test]
fn a_watcher_dying_first_or_last_sees_the_others() {
    for first in [true, false] {
        let mut g = game(ANOTHER_DIES, 4);
        if first {
            put(&mut g, 0, WATCHER);
        }
        for p in 0..4 {
            put(&mut g, p, BEAR);
        }
        if !first {
            put(&mut g, 0, WATCHER);
        }
        cast(&mut g, WRATH, &[]);
        assert_eq!(gained(&g, 0), 4, "watcher first: {first}");
    }
}

#[test]
fn two_targets_of_one_instruction_die_together() {
    // One "destroy": the Watcher dies first and still sees the Bear (CR 603.10a).
    let mut g = game(ANOTHER_DIES, 2);
    let w = put(&mut g, 0, WATCHER);
    let b = put(&mut g, 0, BEAR);
    cast(&mut g, KILL_TWO, &[w, b]);
    assert_eq!(gained(&g, 0), 1);
}

#[test]
fn separate_instructions_are_separate_events() {
    // "Destroy target creature. Destroy target [other]": the Watcher is gone by the second.
    let mut g = game(ANOTHER_DIES, 2);
    let w = put(&mut g, 0, WATCHER);
    let b = put(&mut g, 0, BEAR);
    cast(&mut g, KILL_THEN, &[w, b]);
    assert_eq!(gained(&g, 0), 0);
    // And a Watcher that is long gone sees nothing.
    let b = put(&mut g, 0, BEAR);
    cast(&mut g, KILL, &[b]);
    assert_eq!(gained(&g, 0), 0);
}

#[test]
fn dying_is_not_leaving() {
    for (event, spell, n) in [
        (W4cP1Event::Dies, KILL, 1),
        (W4cP1Event::Dies, BOUNCE, 0),
        (W4cP1Event::Dies, EXILE, 0),
        (W4cP1Event::Leaves, KILL, 1),
        (W4cP1Event::Leaves, BOUNCE, 1),
        (W4cP1Event::Leaves, EXILE, 1),
    ] {
        let mut g = game(when(event, W4cP1Who::Another, W4cP1Whose::Anyone), 2);
        put(&mut g, 0, WATCHER);
        let b = put(&mut g, 1, BEAR);
        cast(&mut g, spell, &[b]);
        assert_eq!(gained(&g, 0), n, "{event:?} {spell}");
    }
}

#[test]
fn whose_it_was_is_its_last_controller() {
    for (whose, by_owner, by_controller) in [
        (W4cP1Whose::You, false, true),
        (W4cP1Whose::Opponent, true, false),
        (W4cP1Whose::Anyone, true, true),
        (W4cP1Whose::YourGraveyard, true, false),
    ] {
        // Owned by seat 0, controlled by seat 2.
        let mut g = game(when(W4cP1Event::Dies, W4cP1Who::Another, whose), 4);
        put(&mut g, 0, WATCHER);
        put(&mut g, 2, WATCHER);
        let b = put(&mut g, 0, BEAR);
        g.objects[b.0 as usize].controller = 2;
        cast(&mut g, KILL, &[b]);
        assert_eq!(
            (gained(&g, 0) == 1, gained(&g, 2) == 1),
            (by_owner, by_controller),
            "{whose:?}"
        );
    }
}

#[test]
fn the_amount_is_its_last_power_and_never_negative() {
    let mut g = game(ANOTHER_DIES.amount(W4cP1Amount::Power), 2);
    put(&mut g, 0, WATCHER);
    let b = put(&mut g, 1, BEAR);
    g.objects[b.0 as usize].counters = 3;
    cast(&mut g, KILL, &[b]);
    assert_eq!(gained(&g, 0), 1 + 5);
    let s = put(&mut g, 1, SHRUNK);
    cast(&mut g, KILL, &[s]);
    assert_eq!(gained(&g, 0), 7, "0 for a power of -1 (CR 107.1b)");
}

#[test]
fn once_each_turn_and_on_your_turn() {
    let mut g = game(ANOTHER_DIES.once_each_turn(), 2);
    put(&mut g, 0, WATCHER);
    for _ in 0..3 {
        put(&mut g, 1, BEAR);
    }
    // They die with it, all at once: one trigger.
    cast(&mut g, WRATH, &[]);
    assert_eq!(gained(&g, 0), 1);

    let mut g = game(ANOTHER_DIES.your_turn(), 4);
    put(&mut g, 0, WATCHER);
    put(&mut g, 2, WATCHER);
    let b = put(&mut g, 1, BEAR);
    cast(&mut g, KILL, &[b]);
    assert_eq!((gained(&g, 0), gained(&g, 2)), (1, 0));
}

#[test]
fn a_commander_that_goes_to_the_command_zone_died() {
    // CR 903.9a: it went to the graveyard first.
    let mut g = game(ANOTHER_DIES, 4);
    put(&mut g, 0, WATCHER);
    let chief = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(chief));
    resolve(&mut g);
    assert_eq!(g.obj(chief).zone, Zone::Battlefield);
    cast(&mut g, KILL, &[chief]);
    assert_ne!(g.obj(chief).zone, Zone::Battlefield);
    assert_eq!(gained(&g, 0), 1);
}

#[test]
fn a_returned_card_is_a_new_object() {
    // "Return it": only the card the event put there (CR 400.7).
    let this = when(W4cP1Event::Dies, W4cP1Who::This, W4cP1Whose::Anyone);
    let mut d = defs(this);
    d[WATCHER].triggers[0].ability.effects =
        vec![Effect::LaneW4cP1(W4cP1Effect::ReturnIt(W4cP1Return::OWNERS))];
    let mut g = game(this, 2);
    g.defs = Arc::new(d);
    let w = put(&mut g, 0, WATCHER);
    let zcc = g.obj(w).zcc;
    cast(&mut g, KILL, &[w]);
    assert_eq!((g.obj(w).zone, g.obj(w).zcc), (Zone::Battlefield, zcc + 2));
}

#[test]
fn the_hooks_are_off_without_a_lane_card() {
    let mut g = game(ANOTHER_DIES, 2);
    let b = put(&mut g, 0, BEAR);
    cast(&mut g, KILL, &[b]);
    assert!(!g.w4p1.on);
    put(&mut g, 0, WATCHER);
    assert!(g.w4p1.on);
}
