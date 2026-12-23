//! Push 4 core, lane batch: combat-damage triggers for a group (src/game/w4c_batch.rs; CR 510.3a,
//! 603.2c).

use std::sync::Arc;

use bolt_core::game::{LpPbWhy, StackItem, StackKind};
use bolt_core::{
    Ability, Action, Activated, CardDef, Color, CommanderOptions, Decision, Effect, Event, Filter, Game,
    Keywords, ObjId, Pending, Recipient, Step, Target, Trigger, W4cBatchAsk, W4cBatchCounters,
    W4cBatchEffect, W4cBatchGroup, W4cBatchTo, W4cBatchWhen, When, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 Bear
const NINJA: usize = 2; // 1/1 Human Ninja
const ROGUE: usize = 3; // 3/3 Rogue
const TWICE: usize = 4; // 1/1 double strike Rogue
const TRAMPLER: usize = 5; // 5/5 trample Rogue
const WITHERER: usize = 6; // 5/5 with infect
const AURA: usize = 7;
const TOKEN: usize = 8; // 2/2 token
const LEGEND: usize = 9; // legendary 2/2
const WATCHER: usize = 10; // 1/1, the permanent under test
const WALKER: usize = 11; // a planeswalker
const CHIEF: usize = 12; // everyone's commander but seat 1's, which is LEGEND (the legend rule)
const PINGER: usize = 13; // Rogue: deals 1 damage to each opponent, then 1 more to each
const RELIC: usize = 14; // {T}: draw a card, if an opponent was hit by a legendary creature
const OLD: usize = 15; // an existing card: "one or more Rogues ... draw a card", and more
const DEFS: usize = 16;

const YOURS: W4cBatchGroup = W4cBatchGroup::YOURS;
const ANYONES: W4cBatchGroup = W4cBatchGroup::ANYONES;
const LEGENDS: W4cBatchGroup = W4cBatchGroup {
    legendary: true,
    ..ANYONES
};

fn draw() -> Effect {
    Effect::Draw { who: Who::You, n: 1 }
}

fn on(d: &mut CardDef, when: When, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(vec![], effects),
    });
}

fn creature(name: &str, p: i32, t: i32, k: Keywords, subtypes: &[&str]) -> CardDef {
    let mut d = CardDef::creature(name, "{1}{R}", p, t, k);
    d.subtypes = subtypes.iter().map(|s| s.to_string()).collect();
    d.colors = [false, false, false, true, false];
    d
}

fn defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let mut witherer = creature("Witherer", 5, 5, k, &[]);
    witherer.infect = true;
    let mut aura = CardDef::creature("Aura", "{W}", 0, 0, k);
    aura.types.creature = false;
    aura.types.enchantment = true;
    aura.aura = true;
    aura.subtypes = vec!["Aura".to_string()];
    let mut token = creature("Token", 2, 2, k, &[]);
    token.token = true;
    token.colors = [false; 5];
    let mut legend = creature("Legend", 2, 2, k, &[]);
    legend.types.legendary = true;
    let mut walker = CardDef::creature("Walker", "{3}", 0, 0, k);
    walker.types.creature = false;
    walker.types.planeswalker = true;
    walker.loyalty = Some(5);
    let mut chief = creature("Chief", 2, 2, k, &[]);
    chief.types.legendary = true;
    let ping = Effect::Damage {
        amount: 1,
        kicked: None,
        to: Recipient::EachOpponent,
    };
    let mut pinger = creature("Pinger", 1, 1, k, &["Rogue"]);
    pinger.activated.push(Activated {
        ability: Ability::new(vec![], vec![ping, ping]),
        ..Activated::default()
    });
    let mut relic = CardDef::creature("Relic", "{3}", 0, 0, k);
    relic.types.creature = false;
    relic.types.artifact = true;
    relic.activated.push(Activated {
        tap: true,
        ability: Ability::new(vec![], vec![draw()]),
        w4c_batch_opponent_hit_by: Some(&LEGENDS),
        ..Activated::default()
    });
    let mut old = creature("Old", 1, 1, k, &["Rogue"]);
    let gain = Effect::GainLife { who: Who::You, n: 1 };
    on(
        &mut old,
        When::YourSubtypeDealCombatDamageToPlayer("Rogue"),
        vec![draw()],
    );
    on(&mut old, When::YourSubtypeDealDamageToPlayer("Rogue"), vec![gain]);
    on(&mut old, When::YourCreaturesDealCombatDamageToPlayer, vec![gain]);
    on(&mut old, When::YouAttack, vec![draw()]);
    old.activated.push(Activated {
        tap: true,
        ability: Ability::new(
            vec![Filter::ANY],
            vec![Effect::Damage {
                amount: 1,
                kicked: None,
                to: Recipient::Target(0),
            }],
        ),
        ..Activated::default()
    });
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        creature("Bear", 2, 2, k, &["Bear"]),
        creature("Ninja", 1, 1, k, &["Human", "Ninja"]),
        creature("Rogue", 3, 3, k, &["Rogue"]),
        creature("Twice", 1, 1, Keywords::DOUBLE_STRIKE, &["Rogue"]),
        creature("Trampler", 5, 5, Keywords::TRAMPLE, &["Rogue"]),
        witherer,
        aura,
        token,
        legend,
        creature("Watcher", 1, 1, k, &["Bird"]),
        walker,
        chief,
        pinger,
        relic,
        old,
    ];
    assert_eq!(v.len(), DEFS);
    v
}

/// An `n`-seat game at player 0's main phase, turn 3.
fn game(defs: Vec<CardDef>, n: usize) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n)
        .map(|p| if p == 1 { &[LEGEND][..] } else { &[CHIEF][..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &chiefs, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// `game`, with the watcher under test, player 0's, waiting for `when` and gaining 1 life.
fn watching(when: &'static W4cBatchWhen, n: usize) -> (Game, ObjId) {
    let mut d = defs();
    on(
        &mut d[WATCHER],
        When::W4cBatch(when),
        vec![Effect::GainLife { who: Who::You, n: 1 }],
    );
    let mut g = game(d, n);
    let w = put(&mut g, 0, WATCHER);
    (g, w)
}

thread_local! {
    /// Every event `act` has seen in this test (each test has its own thread).
    static LOG: std::cell::RefCell<Vec<Event>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The events logged since the last call.
fn take_log() -> Vec<Event> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

fn act(g: &mut Game, a: Action) {
    let events = g
        .apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
    LOG.with(|l| l.borrow_mut().extend(events));
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, p: usize, to: ObjId) -> ObjId {
    let a = put(g, p, AURA);
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
    a
}

/// One step of the game with nothing to choose: pass, or no attacks and blocks.
fn step(g: &Game) -> Action {
    match g.pending {
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        Pending::Priority(_) => Action::PassPriority,
        _ => g.legal_actions()[0],
    }
}

/// Attacks with `attacks` (each at a player), blocks with `blocks` (blocker, attacker) and plays to
/// the second main phase. Returns every triggered ability put on the stack on the way.
fn fight(g: &mut Game, attacks: &[(ObjId, usize)], blocks: &[(ObjId, ObjId)]) -> Vec<StackItem> {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = step(g);
        act(g, a);
    }
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    let mut blocks = blocks.to_vec();
    let mut seen = Vec::new();
    let mut on_stack = 0;
    while g.step != Step::Main2 {
        let legal = g.legal_actions();
        let block = blocks.iter().position(|&(blocker, attacker)| {
            matches!(g.pending, Pending::DeclareBlockers(_))
                && legal.contains(&Action::Block { blocker, attacker })
        });
        let a = match block {
            Some(i) => {
                let (blocker, attacker) = blocks.remove(i);
                Action::Block { blocker, attacker }
            }
            None => step(g),
        };
        act(g, a);
        seen.extend(g.items.iter().skip(on_stack).cloned());
        on_stack = g.items.len();
    }
    assert!(blocks.is_empty(), "not blocked: {blocks:?}");
    seen
}

/// Plays on, without attacks, to player 0's first main phase of a later turn.
fn next_main1(g: &mut Game) {
    let turn = g.turn;
    let there = |g: &Game| {
        g.turn > turn && g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    };
    while !there(g) {
        let a = step(g);
        act(g, a);
    }
}

/// (player it's about, amount) of each of `w`'s triggers among `seen`.
fn about(seen: &[StackItem], w: ObjId) -> Vec<(Option<usize>, i32)> {
    let mut v: Vec<_> = seen
        .iter()
        .filter(|t| t.source == w && matches!(t.kind, StackKind::Trigger(_)))
        .map(|t| (t.about, t.amount))
        .collect();
    v.sort_unstable();
    v
}

const EITHER: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
    subtypes: &["Ninja", "Rogue"],
    ..YOURS
});

#[test]
fn one_or_more_triggers_once_for_each_player_hit() {
    // CR 603.2c. Two creatures at seat 2, one at seat 3, a Bear at seat 1.
    let (mut g, w) = watching(&EITHER, 4);
    let ninja = put(&mut g, 0, NINJA);
    let rogue = put(&mut g, 0, ROGUE);
    let other = put(&mut g, 0, ROGUE);
    let bear = put(&mut g, 0, BEAR);
    let seen = fight(&mut g, &[(ninja, 2), (rogue, 2), (other, 3), (bear, 1)], &[]);
    assert_eq!(about(&seen, w), [(Some(2), 4), (Some(3), 3)]);
    assert_eq!(g.players[0].life, 42);
    assert_eq!([1, 2, 3].map(|q| g.players[q].life), [38, 36, 37]);
}

#[test]
fn two_players_and_another_players_creatures() {
    let (mut g, w) = watching(&EITHER, 2);
    let rogue = put(&mut g, 0, ROGUE);
    let seen = fight(&mut g, &[(rogue, 1)], &[]);
    assert_eq!(about(&seen, w), [(Some(1), 3)]);
    // Seat 1's Rogue isn't "you control".
    let theirs = put(&mut g, 1, ROGUE);
    while g.turn == 3 {
        let a = step(&g);
        act(&mut g, a);
    }
    let seen = fight(&mut g, &[(theirs, 0)], &[]);
    assert_eq!(g.players[0].life, 41 - 3);
    assert_eq!(about(&seen, w), []);
}

#[test]
fn first_strike_and_regular_damage_are_two_events() {
    // CR 510.4.
    let (mut g, w) = watching(&EITHER, 4);
    let twice = put(&mut g, 0, TWICE);
    let rogue = put(&mut g, 0, ROGUE);
    let seen = fight(&mut g, &[(twice, 2), (rogue, 2)], &[]);
    assert_eq!(about(&seen, w), [(Some(2), 1), (Some(2), 4)]);
}

#[test]
fn creatures_that_die_in_the_same_damage_still_count() {
    // State-based actions come after the damage (CR 704.3): the attacker and the watcher both die.
    let (mut g, w) = watching(&EITHER, 4);
    let trampler = put(&mut g, 0, TRAMPLER);
    let wall = put(&mut g, 2, ROGUE);
    let killer = put(&mut g, 2, ROGUE);
    let bear = put(&mut g, 3, BEAR);
    g.objects[trampler.0 as usize].damage = 0;
    for c in [wall, killer] {
        g.objects[c.0 as usize].damage = 1; // 2 left each: 5 trample damage leaves 1 for seat 2
    }
    let seen = fight(
        &mut g,
        &[(trampler, 2), (w, 3)],
        &[(wall, trampler), (killer, trampler), (bear, w)],
    );
    assert_eq!(g.obj(trampler).zone, Zone::Graveyard);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(about(&seen, w), [(Some(2), 1)]);
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn a_planeswalker_isnt_a_player_and_prevented_damage_isnt_dealt() {
    let (mut g, w) = watching(&EITHER, 4);
    let rogue = put(&mut g, 0, ROGUE);
    let walker = put(&mut g, 2, WALKER);
    g.objects[walker.0 as usize].loyalty = 5;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlaneswalker(rogue, walker));
    let seen = fight(&mut g, &[], &[]);
    assert_eq!(g.obj(walker).loyalty, 2);
    assert_eq!(about(&seen, w), []);

    let (mut g, w) = watching(&EITHER, 4);
    let (rogue, other) = (put(&mut g, 0, ROGUE), put(&mut g, 0, ROGUE));
    g.damage_to_player_prevented_turn[2] = Some(3);
    let seen = fight(&mut g, &[(rogue, 2), (other, 3)], &[]);
    assert_eq!(g.players[2].life, 40);
    assert_eq!(about(&seen, w), [(Some(3), 3)]);
}

/// Attacks seat 2 with each of `attackers` alone in its own game; the ones that trigger `when`.
fn triggers_for(when: &'static W4cBatchWhen, setup: fn(&mut Game) -> Vec<ObjId>) -> Vec<bool> {
    let n = setup(&mut watching(when, 4).0).len();
    (0..n)
        .map(|i| {
            let (mut g, w) = watching(when, 4);
            let c = setup(&mut g)[i];
            !about(&fight(&mut g, &[(c, 2)], &[]), w).is_empty()
        })
        .collect()
}

#[test]
fn groups() {
    const NONHUMAN: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
        not_subtypes: &["Human"],
        ..YOURS
    });
    assert_eq!(
        triggers_for(&NONHUMAN, |g| vec![put(g, 0, NINJA), put(g, 0, BEAR)]),
        [false, true]
    );
    const NONTOKEN: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
        token: Some(false),
        ..YOURS
    });
    assert_eq!(
        triggers_for(&NONTOKEN, |g| vec![put(g, 0, TOKEN), put(g, 0, BEAR)]),
        [false, true]
    );
    const COLORLESS: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
        colorless: true,
        ..YOURS
    });
    assert_eq!(
        triggers_for(&COLORLESS, |g| vec![put(g, 0, TOKEN), put(g, 0, BEAR)]),
        [true, false]
    );
    const NAMED: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
        named: Some("Legend"),
        ..YOURS
    });
    assert_eq!(
        triggers_for(&NAMED, |g| vec![put(g, 0, LEGEND), put(g, 0, BEAR)]),
        [true, false]
    );
    // Another player's Aura enchants it too; an unattached Aura doesn't.
    const ENCHANTED: W4cBatchWhen = W4cBatchWhen::each(W4cBatchGroup {
        enchanted: true,
        ..YOURS
    });
    assert_eq!(
        triggers_for(&ENCHANTED, |g| {
            let (a, b) = (put(g, 0, BEAR), put(g, 0, BEAR));
            attach(g, 3, a);
            vec![a, b]
        }),
        [true, false]
    );
}

#[test]
fn counters() {
    const ANY: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
        counters: Some(W4cBatchCounters::Any),
        ..YOURS
    });
    const PLUS: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
        counters: Some(W4cBatchCounters::PlusOne),
        ..YOURS
    });
    fn four(g: &mut Game) -> Vec<ObjId> {
        let v: Vec<ObjId> = (0..4).map(|_| put(g, 0, ROGUE)).collect();
        g.objects[v[1].0 as usize].counters = 1;
        g.objects[v[2].0 as usize].counters = -1;
        g.objects[v[3].0 as usize].time_counters = 2;
        v
    }
    assert_eq!(triggers_for(&ANY, four), [false, true, true, true]);
    assert_eq!(triggers_for(&PLUS, four), [false, true, false, false]);
}

#[test]
fn counters_are_those_it_had_as_the_damage_was_dealt() {
    // An infect blocker's -1/-1 counters come with the same damage as the trample damage.
    const PLUS: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
        counters: Some(W4cBatchCounters::PlusOne),
        ..YOURS
    });
    let (mut g, w) = watching(&PLUS, 4);
    let trampler = put(&mut g, 0, TRAMPLER);
    g.objects[trampler.0 as usize].counters = 1; // 6/6
    let blocker = put(&mut g, 2, WITHERER);
    let seen = fight(&mut g, &[(trampler, 2)], &[(blocker, trampler)]);
    assert_eq!(g.obj(trampler).damage, 0, "infect deals its damage as counters");
    assert_eq!(about(&seen, w), [(Some(2), 1)]);
}

#[test]
fn once_for_all_opponents_hit() {
    const OPPONENTS: W4cBatchWhen = W4cBatchWhen::opponents(W4cBatchGroup {
        subtypes: &["Rogue"],
        ..YOURS
    });
    let (mut g, w) = watching(&OPPONENTS, 4);
    let r: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, ROGUE)).collect();
    let seen = fight(&mut g, &[(r[0], 1), (r[1], 3), (r[2], 3)], &[]);
    assert_eq!(about(&seen, w), [(None, 2)]); // two opponents, one trigger
}

#[test]
fn any_players_creature_hitting_an_opponent_or_you() {
    const THEIRS: W4cBatchWhen = W4cBatchWhen::opponents(ANYONES);
    const YOU: W4cBatchWhen = W4cBatchWhen {
        to: W4cBatchTo::You,
        ..W4cBatchWhen::one_or_more(ANYONES)
    };
    let mut d = defs();
    let gain = Effect::GainLife { who: Who::You, n: 1 };
    on(&mut d[WATCHER], When::W4cBatch(&THEIRS), vec![gain]);
    on(&mut d[LEGEND], When::W4cBatch(&YOU), vec![gain]);
    let mut g = game(d, 4);
    let (w, l) = (put(&mut g, 2, WATCHER), put(&mut g, 2, LEGEND));
    let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 0, ROGUE));
    // Seat 0 hits seats 2 and 3: seat 2's opponent 3, and seat 2.
    let seen = fight(&mut g, &[(a, 2), (b, 3)], &[]);
    assert_eq!(about(&seen, w), [(None, 1)]);
    assert_eq!(about(&seen, l), [(Some(2), 2)]);
}

#[test]
fn each_creature_that_deals_damage() {
    const EACH: W4cBatchWhen = W4cBatchWhen::each(YOURS);
    let (mut g, w) = watching(&EACH, 4);
    let (a, b, c) = (put(&mut g, 0, BEAR), put(&mut g, 0, ROGUE), put(&mut g, 0, NINJA));
    let seen = fight(&mut g, &[(a, 2), (b, 2), (c, 3)], &[]);
    assert_eq!(about(&seen, w), [(Some(2), 2), (Some(2), 3), (Some(3), 1)]);
    let mut extra: Vec<_> = seen.iter().filter_map(|t| t.extra).collect();
    extra.sort_unstable();
    assert_eq!(extra, [a, b, c]);
}

#[test]
fn your_commander_is_the_one_you_own() {
    const COMMANDER: W4cBatchWhen = W4cBatchWhen::each(W4cBatchGroup {
        your_commander: true,
        ..ANYONES
    });
    let (mut g, w) = watching(&COMMANDER, 4);
    let (mine, theirs) = (g.commanders[0].unwrap(), g.commanders[1].unwrap());
    for c in [mine, theirs] {
        // Seat 0 controls both.
        let o = &mut g.objects[c.0 as usize];
        (o.zone, o.controller, o.since_turn) = (Zone::Battlefield, 0, 0);
        g.command.retain(|&x| x != c);
        g.battlefield.push(c);
    }
    let bear = put(&mut g, 0, BEAR); // not a commander
    let seen = fight(&mut g, &[(mine, 2), (theirs, 3), (bear, 3)], &[]);
    assert_eq!(about(&seen, w), [(Some(2), 2)]);
}

#[test]
fn noncombat_damage_by_one_effect_is_one_event() {
    const PIRATES: W4cBatchWhen = W4cBatchWhen {
        any_damage: true,
        ..W4cBatchWhen::opponents(W4cBatchGroup {
            subtypes: &["Rogue"],
            ..YOURS
        })
    };
    let (mut g, w) = watching(&PIRATES, 4);
    let pinger = put(&mut g, 0, PINGER);
    act(&mut g, Action::Activate(pinger, 0));
    while !g.items.iter().any(|t| t.source == w) {
        act(&mut g, Action::PassPriority);
    }
    // Two effects, each 1 damage to all three opponents.
    assert_eq!(about(&g.items, w), [(None, 3), (None, 3)]);
    // A combat-only trigger ignores it.
    let (mut g, w) = watching(&EITHER, 4);
    let pinger = put(&mut g, 0, PINGER);
    act(&mut g, Action::Activate(pinger, 0));
    for _ in 0..4 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.players[3].life, 38);
    assert_eq!(about(&g.items, w), []);
}

#[test]
fn activate_only_if_an_opponent_was_hit_by_a_legendary_creature_this_turn() {
    for n in [2, 4] {
        let far = if n == 2 { 1 } else { 2 };
        let mut g = game(defs(), n);
        let relic = put(&mut g, 0, RELIC);
        let legend = put(&mut g, 0, LEGEND);
        let bear = put(&mut g, 0, BEAR);
        let can = |g: &Game| g.legal_actions().contains(&Action::Activate(relic, 0));
        assert!(!can(&g));
        fight(&mut g, &[(bear, far)], &[]);
        assert!(!can(&g), "the Bear isn't legendary");
        let turn = g.turn;
        next_main1(&mut g);
        fight(&mut g, &[(legend, far)], &[]);
        assert!(can(&g));
        // Not next turn, and it wasn't seat 1's opponents who were hit (at two seats).
        while g.turn == turn + n as u32 {
            let a = step(&g);
            act(&mut g, a);
        }
        while g.pending != Pending::Priority(0) {
            let a = step(&g);
            act(&mut g, a);
        }
        assert!(!can(&g));
    }
}

#[test]
fn returning_a_card_attacking_asks_whom_it_attacks() {
    // CR 508.4: any defending player, or a planeswalker one controls, attacked already or not.
    let mut d = defs();
    on(
        &mut d[WATCHER],
        When::W4cBatchYouAttackWithCommanderFromGraveyard,
        vec![Effect::LaneW4cBatch(W4cBatchEffect::MayReturnSelfAttacking)],
    );
    let mut g = game(d, 4);
    let card = g.add_card(0, WATCHER, Zone::Graveyard);
    let walker = put(&mut g, 2, WALKER);
    g.objects[walker.0 as usize].loyalty = 5;
    let c = g.commanders[0].unwrap();
    {
        let o = &mut g.objects[c.0 as usize];
        (o.zone, o.since_turn) = (Zone::Battlefield, 0);
    }
    g.command.retain(|&x| x != c);
    g.battlefield.push(c);
    let bear = put(&mut g, 0, BEAR);

    // Without the commander nothing happens.
    let mut quiet = g.clone();
    let seen = fight(&mut quiet, &[(bear, 1)], &[]);
    assert_eq!(about(&seen, card), []);

    for (answer, hit) in [
        (Action::ChoosePlayer(2), Some(2)),
        (Action::ChoosePlayer(1), Some(1)),
        (Action::Pick(walker), None),
    ] {
        let mut g = g.clone();
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::AttackPlayer(c, 3));
        act(&mut g, Action::FinishAttacks);
        while g.decision != Some(Decision::May) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Yes);
        assert_eq!(
            g.decision,
            Some(Decision::LpPbAsk {
                source: card,
                player: 0,
                why: LpPbWhy::W4cBatchPick(W4cBatchAsk::AttackWhom),
            })
        );
        assert_eq!(
            g.legal_actions(),
            [
                Action::ChoosePlayer(1),
                Action::ChoosePlayer(2),
                Action::Pick(walker),
                Action::ChoosePlayer(3),
            ]
        );
        act(&mut g, answer);
        assert!(g.obj(card).tapped && g.obj(card).zone == Zone::Battlefield);
        fight(&mut g, &[], &[]);
        for q in [1, 2] {
            assert_eq!(
                g.players[q].life,
                if hit == Some(q) { 39 } else { 40 },
                "seat {q}"
            );
        }
        assert_eq!(g.obj(walker).loyalty, if hit.is_none() { 4 } else { 5 });
        assert_eq!(g.players[3].life, 38);
    }

    // `No`: it stays.
    let mut g = g.clone();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(c, 3));
    act(&mut g, Action::FinishAttacks);
    while g.decision != Some(Decision::May) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::No);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
}

/// Every hook of this lane passed with cards that existed before it: noncombat damage, an
/// activated ability, attackers declared, combat damage in both steps with four old triggers, and
/// effects resolving. The game must be the same with the lane's gate open (as when one of its cards is
/// somewhere in the game) as with it shut.
#[test]
fn existing_cards_are_unchanged_at_every_hook() {
    for n in [2, 4] {
        let far = if n == 2 { 1 } else { 2 };
        let play = |open: bool| {
            let mut g = game(defs(), n);
            assert!(!g.w4cbatch.on, "none of its cards is in the game");
            g.w4cbatch.on = open;
            let old = put(&mut g, 0, OLD);
            let other = put(&mut g, 0, OLD);
            let twice = put(&mut g, 0, TWICE);
            let rogue = put(&mut g, 0, ROGUE);
            take_log();
            act(&mut g, Action::Activate(old, 0));
            act(&mut g, Action::Target(Target::Player(far)));
            while !g.items.is_empty() {
                act(&mut g, Action::PassPriority);
            }
            let last = if n == 2 { 1 } else { 3 };
            let seen = fight(&mut g, &[(other, far), (twice, far), (rogue, last)], &[]);
            let hands: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            let life: Vec<i32> = (0..n).map(|p| g.players[p].life).collect();
            (take_log(), seen, hands, life)
        };
        let shut = play(false);
        assert!(!shut.0.is_empty());
        assert!(shut.1.len() >= 8, "the old triggers happened");
        assert_eq!(shut, play(true));
    }
}

#[test]
fn each_opponent_a_named_creature_hit_this_game_loses_the_life_you_gained() {
    const NAMED: W4cBatchGroup = W4cBatchGroup {
        named: Some("Legend"),
        ..ANYONES
    };
    let mut d = defs();
    // The watcher's own ability, here on attacking: whoever attacks, the count is of this game's hits.
    on(
        &mut d[WATCHER],
        When::YouAttack,
        vec![Effect::LaneW4cBatch(
            W4cBatchEffect::HitThisGameLoseLifeYouGained(&NAMED),
        )],
    );
    let mut g = game(d, 4);
    put(&mut g, 0, WATCHER);
    let legend = put(&mut g, 0, LEGEND);
    let second = put(&mut g, 1, LEGEND);
    let bear = put(&mut g, 0, BEAR);
    fight(&mut g, &[(legend, 2), (bear, 1)], &[]);
    // Seat 1's own creature of that name hits seat 3 on seat 1's turn: it counts too.
    fight(&mut g, &[(second, 3)], &[]);
    assert_eq!(
        [1, 2, 3].map(|q| g.players[q].life),
        [38, 38, 38],
        "no life gained yet"
    );
    next_main1(&mut g);
    g.life_gained_this_turn[0] = 3;
    // The Bear hits seat 1 again; the hits on seats 2 and 3 were on earlier turns.
    fight(&mut g, &[(bear, 1)], &[]);
    assert_eq!([1, 2, 3].map(|q| g.players[q].life), [36, 35, 35]);
}

#[test]
fn may_do_this_only_once_each_turn() {
    const EACH: W4cBatchWhen = W4cBatchWhen::one_or_more(YOURS);
    let mut d = defs();
    on(
        &mut d[WATCHER],
        When::W4cBatch(&EACH),
        vec![
            Effect::LaneW4cBatch(W4cBatchEffect::MayOnceEachTurn),
            Effect::GainLife { who: Who::You, n: 1 },
        ],
    );
    // (answers, times asked, life gained): `No` doesn't use it up.
    for (answers, asked, gained) in [
        ([Action::Yes, Action::Yes], 1, 1),
        ([Action::No, Action::Yes], 2, 1),
        ([Action::No, Action::No], 2, 0),
    ] {
        let mut g = game(d.clone(), 4);
        put(&mut g, 0, WATCHER);
        let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::AttackPlayer(a, 2));
        act(&mut g, Action::AttackPlayer(b, 3));
        act(&mut g, Action::FinishAttacks);
        let mut times = 0;
        while g.step != Step::Main2 {
            let next = if g.decision == Some(Decision::May) {
                times += 1;
                answers[times - 1]
            } else {
                step(&g)
            };
            act(&mut g, next);
        }
        assert_eq!((times, g.players[0].life - 40), (asked, gained), "{answers:?}");
    }
}
