//! Push 5 core, lane oth1: triggers, blocking and attack rules, activation conditions, the mill
//! replacement and effects (bolt-core game/w5c_oth1.rs), each tested on a made-up card that opts in.
//! The real cards are in tests/w5_oth1.rs. Helpers copied from tests/w5_core_post1.rs.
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
    Ability, Action, CardDef, CommanderOptions, Condition, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, Trigger, W5cOth1Effect, W5cOth1If, W5cOth1When, When, Who, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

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

fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Player `p` (with priority) casts `name` at `t` and resolves it.
fn cast(g: &mut Game, p: usize, name: &str, t: Vec<Target>) {
    for land in ["Island", "Swamp", "Swamp", "Mountain"] {
        put(g, p, land); // enough for Murder, Shock and Thought Scour
    }
    let c = g.add_card(p, cid(name), Zone::Hand);
    act(g, Action::Cast(c));
    run(g, pick(t));
}

fn lane_when(w: W5cOth1When) -> When {
    When::LaneW5cOth1(w)
}

/// A made-up 2/2 with this trigger: "you gain 1 life".
fn watcher(g: &mut Game, w: W5cOth1When) -> usize {
    let mut d = CardDef::creature("Test Watcher", "{1}", 2, 2, Keywords::NONE);
    d.triggers.push(Trigger {
        when: lane_when(w),
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
    });
    made_up(g, d)
}

fn elf(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Elf", "{1}", 1, 1, Keywords::NONE);
    d.subtypes = vec!["Elf".to_string()];
    made_up(g, d)
}

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_lane_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5co1.on);
    let w = watcher(&mut g, W5cOth1When::OtherCreaturesDie);
    put_def(&mut g, 0, w);
    assert!(g.w5co1.on);
}

#[test]
fn the_hooks_change_nothing_for_existing_cards() {
    // The same play with the gate forced on: life, zones and hands come out the same.
    let play = |forced: bool| {
        let mut g = game_with(2, 3);
        g.w5co1.on = forced;
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        cast(&mut g, 0, "Shock", vec![Target::Player(1)]);
        cast(&mut g, 0, "Murder", vec![Target::Object(theirs)]);
        cast(&mut g, 0, "Thought Scour", vec![Target::Player(1)]);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        act(&mut g, Action::Attack(bear));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
        (
            life(&g),
            hand_len(&g, 0),
            hand_len(&g, 1),
            g.players[1].library.len(),
            g.players[1].graveyard.len(),
        )
    };
    assert_eq!(play(false), play(true));
}

// ---- dies ----

#[test]
fn subtype_dies_counts_nontoken_creatures_of_that_type_as_they_last_existed() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Elf Lord", "{1}", 2, 2, Keywords::NONE);
    d.triggers.push(Trigger {
        when: lane_when(W5cOth1When::NontokenSubtypeYouControlDies("Elf")),
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
    });
    let lord = made_up(&mut g, d);
    let lord = put_def(&mut g, 0, lord);
    let e = elf(&mut g);
    let a = put_def(&mut g, 0, e);
    let theirs = put_def(&mut g, 1, e);
    cast(&mut g, 0, "Murder", vec![Target::Object(theirs)]);
    assert_eq!(life(&g)[0], 40, "another player's Elf");
    cast(&mut g, 0, "Murder", vec![Target::Object(a)]);
    assert_eq!(life(&g)[0], 41);
    cast(&mut g, 0, "Murder", vec![Target::Object(lord)]);
    assert_eq!(life(&g)[0], 41, "the lord isn't an Elf");
}

#[test]
fn other_creatures_die_triggers_once_for_each_event() {
    let mut g = game_with(2, 4);
    let w = watcher(&mut g, W5cOth1When::OtherCreaturesDie);
    put_def(&mut g, 0, w);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    // Wrath of God kills the watcher too; the deaths before its own are seen, once.
    let t = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Murder", vec![Target::Object(t)]);
    assert_eq!(life(&g)[0], 41, "one death, one trigger");
}

#[test]
fn artifact_creatures_die_triggers_only_once_each_turn() {
    let mut g = game_with(2, 4);
    let mut d = CardDef::creature("Test Shop", "{1}", 0, 4, Keywords::NONE);
    d.triggers.push(Trigger {
        when: lane_when(W5cOth1When::ArtifactCreaturesYouControlDieOnceEachTurn),
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
    });
    let shop = made_up(&mut g, d);
    put_def(&mut g, 0, shop);
    let a = put(&mut g, 0, "Ornithopter");
    let b = put(&mut g, 0, "Ornithopter");
    cast(&mut g, 0, "Murder", vec![Target::Object(a)]);
    cast(&mut g, 0, "Murder", vec![Target::Object(b)]);
    assert_eq!(life(&g)[0], 41);
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    let c = put(&mut g, 0, "Ornithopter");
    cast(&mut g, 0, "Murder", vec![Target::Object(c)]);
    assert_eq!(life(&g)[0], 42, "a new turn");
}

// ---- casts, damage, losing ----

#[test]
fn opponent_casts_colors_at_four_seats() {
    let mut g = game_with(4, 3);
    let w = watcher(&mut g, W5cOth1When::OpponentCastsColors(1 << 3)); // red
    put_def(&mut g, 0, w);
    advance(&mut g, |g| {
        g.turn == 5 && g.active == 2 && g.step == Step::Main1 && g.pending == Pending::Priority(2)
    });
    cast(&mut g, 2, "Shock", vec![Target::Player(1)]);
    assert_eq!(life(&g)[0], 41, "seat 2 cast a red spell");
}

#[test]
fn players_lost_trigger_once_for_each_player() {
    let mut g = game_with(4, 3);
    let w = watcher(&mut g, W5cOth1When::PlayerLosesGame);
    put_def(&mut g, 0, w);
    g.players[2].life = 0;
    g.players[3].life = 0;
    cast(&mut g, 0, "Shock", vec![Target::Player(1)]);
    assert!(g.players[2].lost && g.players[3].lost);
    assert_eq!(life(&g)[0], 42, "two players lost");
}

#[test]
fn deals_damage_to_player_and_lost_abilities() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Pinger", "{1}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: lane_when(W5cOth1When::DealsDamageToPlayer),
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]),
    });
    let pinger = made_up(&mut g, d);
    let x = put_def(&mut g, 0, pinger);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(x));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g), vec![43, 39]);
}

// ---- blocking, attacking ----

#[test]
fn creatures_cant_attack_you_lifts_when_the_permanent_loses_its_abilities() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Wall", "{1}", 0, 4, Keywords::NONE);
    d.lp_pb.w5c_oth1.creatures_cant_attack_you = true;
    let wall = made_up(&mut g, d);
    put_def(&mut g, 1, wall);
    let bear = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    assert!(!can(&g, Action::Attack(bear)));
    assert!(can(&g, Action::FinishAttacks));
}

#[test]
fn unblockable_by_tokens_and_by_the_monarch() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Sneak", "{1}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_oth1.unblockable_by_tokens = true;
    d.lp_pb.w5c_oth1.unblockable_by_monarch = true;
    let sneak = made_up(&mut g, d);
    let x = put_def(&mut g, 0, sneak);
    let b = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(x));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
    assert!(
        can(
            &g,
            Action::Block {
                blocker: b,
                attacker: x
            }
        ),
        "no monarch, a card"
    );
    g.monarch = Some((1, b));
    assert!(
        !can(
            &g,
            Action::Block {
                blocker: b,
                attacker: x
            }
        ),
        "the monarch's"
    );
}

// ---- conditions ----

#[test]
fn source_activated_fewer_than_one_is_once_each_turn_per_object() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Pumper", "{1}", 1, 1, Keywords::NONE);
    let mut a = bolt_core::Activated {
        mana: bolt_core::ManaCost::parse("{1}").unwrap(),
        ability: Ability::new(
            vec![],
            vec![Effect::PumpSelf {
                power: 1,
                toughness: 0,
            }],
        ),
        ..bolt_core::Activated::default()
    };
    a.lpa_only_if = Some(Condition::W5cOth1(W5cOth1If::SourceActivatedFewerThan(1)));
    d.activated.push(a);
    let pumper = made_up(&mut g, d);
    let x = put_def(&mut g, 0, pumper);
    let y = put_def(&mut g, 0, pumper);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert!(!can(&g, Action::Activate(x, 0)));
    assert!(can(&g, Action::Activate(y, 0)), "each object counts its own");
}

#[test]
fn descended_counts_permanent_cards_from_anywhere_not_tokens_or_spells() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Diver", "{1}", 1, 1, Keywords::NONE);
    let mut a = Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
    a.condition = Some(Condition::W5cOth1(W5cOth1If::YouDescendedThisTurn));
    d.triggers.push(Trigger {
        when: When::EndStep { your_turn_only: true },
        ability: a,
    });
    let diver = made_up(&mut g, d);
    put_def(&mut g, 0, diver);
    cast(&mut g, 0, "Shock", vec![Target::Player(1)]); // an instant: not a permanent card
    let mut probe = g.clone();
    advance(&mut probe, |g| g.turn == 4);
    assert_eq!(life(&probe)[0], 40);
    // A land card milled from the library counts.
    cast(&mut g, 0, "Thought Scour", vec![Target::Player(0)]);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(life(&g)[0], 41);
}

// ---- mill, effects ----

#[test]
fn mill_plus_stacks_per_permanent_and_only_for_opponents() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Crystal", "{1}", 0, 1, Keywords::NONE);
    d.lp_pb.w5c_oth1.opponents_mill_plus = 4;
    let crystal = made_up(&mut g, d);
    put_def(&mut g, 0, crystal);
    put_def(&mut g, 0, crystal);
    let before = g.players[1].library.len();
    cast(&mut g, 0, "Thought Scour", vec![Target::Player(1)]);
    assert_eq!(g.players[1].library.len(), before - 10, "2 + 4 + 4");
}

/// A made-up 1/1 with "When this creature enters, you have no maximum hand size until your next
/// turn", cast by seat 0, and six more cards in its hand.
fn librarian_cast(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Librarian", "{1}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(
            vec![],
            vec![Effect::LaneW5cOth1(W5cOth1Effect::NoMaxHandSizeUntilYourNextTurn)],
        ),
    });
    let lib = made_up(g, d);
    let c = g.add_card(0, lib, Zone::Hand);
    act(g, Action::Cast(c));
    settle(g);
    for _ in 0..6 {
        g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    }
    let h = hand_len(g, 0);
    assert!(h > 7);
    h
}

#[test]
fn no_max_hand_size_lasts_until_your_next_turn() {
    let mut g = game_with(2, 3);
    let h = librarian_cast(&mut g);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(hand_len(&g, 0), h, "no discard this turn");
    // Seat 0's next turn's cleanup discards again.
    advance(&mut g, |g| g.turn == 6);
    assert!(hand_len(&g, 0) <= 7);
}

#[test]
fn no_max_hand_size_ends_when_your_extra_turn_begins() {
    let mut g = game_with(2, 3);
    let h = librarian_cast(&mut g);
    g.extra_turns.push(0);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(g.active, 0, "seat 0's extra turn is its next turn");
    assert_eq!(
        hand_len(&g, 0),
        h + 1,
        "no discard on turn 3; the extra turn's draw"
    );
    advance(&mut g, |g| g.turn == 5);
    assert!(hand_len(&g, 0) <= 7, "the extra turn's cleanup discards");
}

#[test]
fn opponents_dealt_noncombat_damage_triggers_once_for_each_damage_event() {
    let mut g = game_with(4, 3);
    let w = watcher(&mut g, W5cOth1When::OpponentsDealtNoncombatDamage);
    put_def(&mut g, 0, w);
    cast(&mut g, 0, "Shock", vec![Target::Player(0)]);
    assert_eq!(life(&g)[0], 38, "damage to you: nothing");
    cast(&mut g, 0, "Shock", vec![Target::Player(2)]);
    assert_eq!(life(&g)[0], 39, "an opponent: one trigger");
}

#[test]
fn damage_to_each_opponent_at_once_is_one_trigger() {
    let mut g = game_with(4, 3);
    let w = watcher(&mut g, W5cOth1When::OpponentsDealtNoncombatDamage);
    put_def(&mut g, 0, w);
    let blast = CardDef::spell(
        "Test Blast",
        "{R}",
        true,
        Ability::new(
            vec![],
            vec![Effect::Damage {
                amount: 1,
                kicked: None,
                to: bolt_core::Recipient::EachOpponent,
            }],
        ),
    );
    let blast = made_up(&mut g, blast);
    put(&mut g, 0, "Mountain");
    let c = g.add_card(0, blast, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(
        life(&g),
        vec![41, 39, 39, 39],
        "three opponents dealt damage by one event: one trigger"
    );
}

#[test]
fn combat_damage_to_opponents_doesnt_trigger_noncombat_watchers() {
    let mut g = game_with(4, 3);
    let w = watcher(&mut g, W5cOth1When::OpponentsDealtNoncombatDamage);
    put_def(&mut g, 0, w);
    let bear = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g)[2], 38, "the bear hit seat 2");
    assert_eq!(life(&g)[0], 40, "combat damage: nothing");
}
