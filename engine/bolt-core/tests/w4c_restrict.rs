//! Push 4 core, lane restrict: rules on attacking and blocking (game/w4c_restrict.rs).

mod common;

use std::sync::Arc;

use bolt_core::fuzz::random_deck;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Filter, Game, Keywords, LpPbWhy, ObjId,
    Pending, Target, W4cRestrictAsk, W4cRestrictBlockers, W4cRestrictEffect, W4cRestrictGoal,
    W4cRestrictHolds, W4cRestrictOn, W4cRestrictRule as Rule, W4cRestrictUntil, W4cRestrictWhen as When,
    W4cRestrictWhich as Which, W4cRestrictWho as Who, W4cRestrictWhom, W4cRestrictWhose as Whose, Zone,
};
use common::*;

const SKULKER: usize = 19; // 2/2 skulk
const RIDER: usize = 20; // 2/2 horsemanship
const BRIDGE: usize = 21; // 0/1, Ensnaring Bridge's rule
const WARDEN: usize = 22; // 0/1, opponents' creatures can't attack you
const TYRANT: usize = 23; // 0/1 defender, all creatures attack each combat if able
const STALKER: usize = 24; // 3/3, attacks an opponent with the most life
const LURE: usize = 25; // 2/5, all creatures able to block it do so
const GUARD: usize = 26; // 3/3, your creatures can block an additional creature
const PACK: usize = 27; // 2/2, can't attack alone
const KRAKEN: usize = 28; // 8/8, blocked by all or none
const TROLL: usize = 29; // 6/5, your power 4+ can't be blocked by more than one
const DREAD: usize = 30; // 4/4 menace
const TAXER: usize = 31; // 0/1, {2} for each creature attacking you
const LONER: usize = 32; // 5/5, can't attack or block unless you control another with power 4+
const RITE: usize = 33; // {0} instant: until your next turn, all attack, and a player other than you
const ORDER: usize = 34; // {0} instant: opponents' creatures block, and you choose how
const WALKER: usize = 35; // planeswalker, loyalty 4
const HASTY: usize = 36; // 2/2, can't be blocked except by creatures with haste
const SQUEAK: usize = 37; // {0} instant: target creature can't be blocked by power 3+ this turn

fn lane_defs() -> Arc<Vec<CardDef>> {
    let mut v = (*defs()).clone();
    let k = Keywords::NONE;
    let mut add = |name: &str, p: i32, t: i32, k: Keywords, rules: Vec<(When, Rule)>| {
        let mut d = CardDef::creature(name, "{9}{W}{W}{W}", p, t, k);
        d.mana_ext.w4c_restrict.rules = rules;
        v.push(d);
    };
    let on = |r: Rule| vec![(When::Always, r)];
    let big = |n: i32| Who::that(Whose::Yours, Which::PowerAtLeast(n));
    add("Skulker", 2, 2, k, on(Rule::Skulk(Who::THIS)));
    add("Rider", 2, 2, k, on(Rule::Horsemanship(Who::THIS)));
    let above = Who::that(Whose::Anyone, Which::PowerAboveYourHand);
    add(
        "Bridge",
        0,
        1,
        k,
        on(Rule::CantAttack(above, W4cRestrictWhom::Anyone)),
    );
    add(
        "Warden",
        0,
        1,
        k,
        on(Rule::CantAttack(Who::OPPONENTS, W4cRestrictWhom::You)),
    );
    let all = Rule::MustAttack(Who::ANYONES, W4cRestrictGoal::Any);
    add("Tyrant", 0, 1, Keywords::DEFENDER, on(all));
    let most = Rule::MustAttack(Who::THIS, W4cRestrictGoal::MostLifeOpponent);
    add("Stalker", 3, 3, k, on(most));
    add("Lure", 2, 5, k, on(Rule::AllMustBlock(Who::THIS)));
    add("Guard", 3, 3, k, on(Rule::BlocksExtra(Who::YOURS, 1)));
    add("Pack", 2, 2, k, on(Rule::CantAttackAlone(Who::THIS)));
    add("Kraken", 8, 8, k, on(Rule::BlockedByAllOrNone(Who::THIS)));
    add("Troll", 6, 5, k, on(Rule::BlockersAtMost(big(4), 1)));
    add("Dread", 4, 4, Keywords::MENACE, vec![]);
    add("Taxer", 0, 1, k, on(Rule::AttackTax(2)));
    let unless = When::Unless(W4cRestrictHolds::AnotherWithPower(4));
    let loner = vec![
        (unless, Rule::CantAttack(Who::THIS, W4cRestrictWhom::Anyone)),
        (unless, Rule::CantBlock(Who::THIS, W4cRestrictWhom::Anyone)),
    ];
    add("Loner", 5, 5, k, loner);
    let spell = |name: &str, on: W4cRestrictOn, rules: Vec<Rule>, until: W4cRestrictUntil| {
        let effects = rules
            .into_iter()
            .map(|rule| Effect::LaneW4cRestrict(W4cRestrictEffect::Rule { rule, on, until }))
            .collect();
        let targets = match on {
            W4cRestrictOn::Slot(_) => vec![Filter::CREATURE],
            _ => vec![],
        };
        let mut d = CardDef::spell(name, "{0}", true, Ability::new(targets, effects));
        d.mana_ext.w4c_restrict.effects = true;
        d
    };
    let not_you = Rule::MustAttack(Who::ANYONES, W4cRestrictGoal::NotYou);
    v.push(spell(
        "Rite",
        W4cRestrictOn::Nothing,
        vec![all, not_you],
        W4cRestrictUntil::YourNextTurn,
    ));
    let must_block = Rule::MustBlock(Who::OPPONENTS);
    v.push(spell(
        "Order",
        W4cRestrictOn::Nothing,
        vec![must_block, Rule::YouChooseOpponentsBlocks],
        W4cRestrictUntil::EndOfTurn,
    ));
    let mut walker = CardDef::creature("Walker", "{9}{W}", 0, 0, k);
    walker.types.creature = false;
    walker.types.planeswalker = true;
    walker.loyalty = Some(4);
    v.push(walker);
    let mut hasty = CardDef::creature("Hasty", "{9}{W}", 2, 2, k);
    let by = W4cRestrictBlockers::Without(Keywords::HASTE);
    hasty.mana_ext.w4c_restrict.rules = on(Rule::CantBeBlockedBy(Who::THIS, by));
    v.push(hasty);
    let small = Rule::CantBeBlockedBy(Who::THIS, W4cRestrictBlockers::PowerAtLeast(3));
    v.push(spell(
        "Squeak",
        W4cRestrictOn::Slot(0),
        vec![small],
        W4cRestrictUntil::EndOfTurn,
    ));
    Arc::new(v)
}

/// `common::board` with the lane's cards.
fn lane_board() -> Game {
    let mut g = Game::empty(lane_defs(), 1, 0);
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, OGRE, Zone::Library);
        }
    }
    g
}

/// `Walker` in play with its 4 loyalty (`put` alone leaves it with none, and it dies).
fn put_walker(g: &mut Game, p: usize) -> ObjId {
    let w = put(g, p, WALKER);
    g.objects[w.0 as usize].loyalty = 4;
    w
}

/// `n` seats, each attacker choosing whom to attack.
fn seats(n: usize) -> Game {
    let deck = vec![OGRE; 40];
    let decks: Vec<&[usize]> = (0..n).map(|_| deck.as_slice()).collect();
    let cmd = [LEGEND];
    let cmds: Vec<&[usize]> = (0..n).map(|_| cmd.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [true; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(lane_defs(), &decks, &cmds, options, 7, 0);
    g.multi_combat = true;
    g
}

/// Starts seat 0's turn 3, casts the free instant `def` for `p` at the first chance and resolves it.
fn cast_free(g: &mut Game, p: usize, def: usize, target: Option<ObjId>) {
    let c = g.add_card(p, def, Zone::Hand);
    g.start_turn(3, 0);
    let mut guard = 0;
    while !g.legal_actions().contains(&Action::Cast(c)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(c));
    if let Some(t) = target {
        act(g, Action::Target(Target::Object(t)));
    }
    while g.obj(c).zone != Zone::Graveyard {
        act(g, Action::PassPriority);
    }
}

fn until_attacks(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::DeclareAttackers(p) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = [Action::PassPriority, Action::FinishAttacks, Action::FinishBlocks]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0]);
        act(g, a);
    }
}

fn attack(g: &mut Game, attackers: &[ObjId]) {
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

#[test]
fn skulk_stops_only_creatures_with_greater_power() {
    // CR 702.118b.
    let mut g = lane_board();
    let a = put(&mut g, 0, SKULKER);
    let bear = put(&mut g, 1, BEAR);
    let ogre = put(&mut g, 1, OGRE);
    to_attacks(&mut g);
    attack(&mut g, &[a]);
    assert_eq!(g.legal_actions(), vec![block(bear, a), Action::FinishBlocks]);
    assert!(g.apply(block(ogre, a)).is_err());
}

#[test]
fn horsemanship_needs_horsemanship() {
    // CR 702.31b, and a creature with horsemanship can block any creature.
    let mut g = lane_board();
    let a = put(&mut g, 0, RIDER);
    let b = put(&mut g, 0, BEAR);
    put(&mut g, 1, BEAR);
    let rider = put(&mut g, 1, RIDER);
    to_attacks(&mut g);
    attack(&mut g, &[a, b]);
    let l = g.legal_actions();
    let at_rider: Vec<&Action> = l
        .iter()
        .filter(|x| matches!(x, Action::Block { attacker, .. } if *attacker == a))
        .collect();
    assert_eq!(at_rider, [&block(rider, a)]);
    assert!(l.contains(&block(rider, b)));
}

#[test]
fn except_by_creatures_with_haste() {
    let mut g = lane_board();
    let a = put(&mut g, 0, HASTY);
    put(&mut g, 1, BEAR);
    let runner = put(&mut g, 1, RUNNER);
    to_attacks(&mut g);
    attack(&mut g, &[a]);
    assert_eq!(g.legal_actions(), vec![block(runner, a), Action::FinishBlocks]);
}

#[test]
fn a_rule_about_one_target_this_turn() {
    let mut g = lane_board();
    let a = put(&mut g, 0, BEAR);
    let other = put(&mut g, 0, BEAR);
    let ogre = put(&mut g, 1, OGRE);
    let bear = put(&mut g, 1, BEAR);
    cast_free(&mut g, 0, SQUEAK, Some(a));
    until_attacks(&mut g, 0);
    attack(&mut g, &[a, other]);
    assert_eq!(
        g.legal_actions(),
        vec![
            block(bear, a),
            block(ogre, other),
            block(bear, other),
            Action::FinishBlocks
        ]
    );
}

#[test]
fn power_above_your_hand_cant_attack() {
    let mut g = lane_board();
    let bear = put(&mut g, 0, BEAR);
    let ogre = put(&mut g, 0, OGRE);
    put(&mut g, 1, BRIDGE);
    for _ in 0..2 {
        g.add_card(1, OGRE, Zone::Hand);
    }
    to_attacks(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![Action::Attack(bear), Action::FinishAttacks]
    );
    assert!(g.apply(Action::Attack(ogre)).is_err());
}

#[test]
fn cant_attack_you_leaves_the_other_players() {
    let mut g = seats(4);
    let bear = put(&mut g, 0, BEAR);
    put(&mut g, 2, WARDEN);
    let mine = put_walker(&mut g, 2);
    let theirs = put_walker(&mut g, 3);
    to_attacks(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![
            Action::AttackPlayer(bear, 1),
            Action::AttackPlayer(bear, 3),
            Action::AttackPlaneswalker(bear, theirs),
            Action::FinishAttacks,
        ]
    );
    assert!(g.apply(Action::AttackPlaneswalker(bear, mine)).is_err());
}

#[test]
fn must_attack_never_overrides_a_restriction() {
    // CR 508.1c-d: the Ogre can't attack, so only the Bear has to; a summoning-sick one doesn't.
    let mut g = lane_board();
    let bear = put(&mut g, 0, BEAR);
    put(&mut g, 0, OGRE);
    let sick = put(&mut g, 0, BEAR);
    g.objects[sick.0 as usize].since_turn = 3;
    put(&mut g, 1, BRIDGE);
    put(&mut g, 1, TYRANT);
    for _ in 0..2 {
        g.add_card(1, OGRE, Zone::Hand);
    }
    to_attacks(&mut g);
    assert_eq!(g.legal_actions(), vec![Action::Attack(bear)]);
    act(&mut g, Action::Attack(bear));
    assert_eq!(g.legal_actions(), vec![Action::FinishAttacks]);
}

#[test]
fn nobody_pays_to_meet_a_requirement() {
    // CR 508.1d: with the tax payable, the Bear may attack, but doesn't have to.
    let mut g = lane_board();
    let bear = put(&mut g, 0, BEAR);
    for _ in 0..2 {
        put(&mut g, 0, MOUNTAIN);
    }
    put(&mut g, 1, TYRANT);
    put(&mut g, 1, TAXER);
    to_attacks(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![Action::Attack(bear), Action::FinishAttacks]
    );
}

#[test]
fn an_untaxed_opponent_must_be_attacked() {
    // 4 seats: seat 1's tax excuses only attacks at seat 1, and there's no mana for it.
    let mut g = seats(4);
    let bear = put(&mut g, 0, BEAR);
    put(&mut g, 1, TYRANT);
    put(&mut g, 1, TAXER);
    to_attacks(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![Action::AttackPlayer(bear, 2), Action::AttackPlayer(bear, 3)]
    );
}

#[test]
fn attacks_an_opponent_with_the_most_life() {
    let mut g = seats(4);
    let a = put(&mut g, 0, STALKER);
    let w = put_walker(&mut g, 2);
    g.players[2].life = 45;
    to_attacks(&mut g);
    assert_eq!(g.legal_actions(), vec![Action::AttackPlayer(a, 2)]);
    assert!(g.apply(Action::AttackPlaneswalker(a, w)).is_err());

    let mut g = seats(4);
    let a = put(&mut g, 0, STALKER);
    g.players[1].life = 30;
    to_attacks(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![Action::AttackPlayer(a, 2), Action::AttackPlayer(a, 3)]
    );
}

#[test]
fn goad_adds_to_the_lanes_requirements() {
    // Seat 2's Rite ("a player other than you") and seat 1's goad: only seat 3 obeys everything
    // (CR 508.1d, 701.15b).
    let mut g = seats(4);
    let bear = put(&mut g, 0, BEAR);
    let other = put(&mut g, 0, BEAR);
    let zcc = g.obj(bear).zcc;
    g.goaded.push((bear, zcc, 5, 1));
    cast_free(&mut g, 2, RITE, None);
    until_attacks(&mut g, 0);
    assert_eq!(
        g.legal_actions(),
        vec![
            Action::AttackPlayer(other, 1),
            Action::AttackPlayer(bear, 3),
            Action::AttackPlayer(other, 3),
        ]
    );
}

#[test]
fn until_your_next_turn_ends_as_that_turn_begins() {
    let mut g = seats(4);
    let mine = put(&mut g, 0, BEAR);
    let theirs = put(&mut g, 3, BEAR);
    cast_free(&mut g, 0, RITE, None);
    until_attacks(&mut g, 0);
    // Your own creatures have to attack too.
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
    act(&mut g, Action::AttackPlayer(mine, 1));
    act(&mut g, Action::FinishAttacks);
    until_attacks(&mut g, 3);
    assert_eq!(
        g.legal_actions(),
        vec![Action::AttackPlayer(theirs, 1), Action::AttackPlayer(theirs, 2)]
    );
    act(&mut g, Action::AttackPlayer(theirs, 1));
    act(&mut g, Action::FinishAttacks);
    until_attacks(&mut g, 0);
    assert!(g.turn > 3);
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn cant_attack_alone_needs_company() {
    let mut g = lane_board();
    put(&mut g, 0, PACK);
    to_attacks(&mut g);
    assert_eq!(g.legal_actions(), vec![Action::FinishAttacks]);

    let mut g = lane_board();
    let pack = put(&mut g, 0, PACK);
    let bear = put(&mut g, 0, BEAR);
    to_attacks(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![Action::Attack(bear), Action::FinishAttacks]
    );
    act(&mut g, Action::Attack(bear));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Attack(pack), Action::FinishAttacks]
    );

    // Two of them: after the first, the second has to come along.
    let mut g = lane_board();
    let one = put(&mut g, 0, PACK);
    let two = put(&mut g, 0, PACK);
    to_attacks(&mut g);
    act(&mut g, Action::Attack(one));
    assert_eq!(g.legal_actions(), vec![Action::Attack(two)]);
    act(&mut g, Action::Attack(two));
    assert_eq!(g.legal_actions(), vec![Action::FinishAttacks]);
}

#[test]
fn unless_you_control_another_big_creature() {
    let mut g = lane_board();
    let loner = put(&mut g, 0, LONER);
    put(&mut g, 0, BEAR);
    to_attacks(&mut g);
    assert!(!g.legal_actions().contains(&Action::Attack(loner)));

    let mut g = lane_board();
    let loner = put(&mut g, 0, LONER);
    put(&mut g, 0, OGRE);
    to_attacks(&mut g);
    assert!(g.legal_actions().contains(&Action::Attack(loner)));
}

#[test]
fn all_able_creatures_block_the_lure() {
    // CR 509.1c: both Bears block; the tapped Ogre can't.
    let mut g = lane_board();
    let lure = put(&mut g, 0, LURE);
    let other = put(&mut g, 0, BEAR);
    let b1 = put(&mut g, 1, BEAR);
    let b2 = put(&mut g, 1, BEAR);
    let ogre = put(&mut g, 1, OGRE);
    g.objects[ogre.0 as usize].tapped = true;
    to_attacks(&mut g);
    attack(&mut g, &[lure, other]);
    assert!(!g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, block(b1, lure));
    assert!(!g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, block(b2, other));
    assert_eq!(g.legal_actions(), vec![Action::ResetBlocks]);
    act(&mut g, Action::ResetBlocks);
    act(&mut g, block(b1, lure));
    act(&mut g, block(b2, lure));
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
}

#[test]
fn an_extra_block_and_its_damage() {
    let mut g = lane_board();
    let a = put(&mut g, 0, BEAR);
    let b = put(&mut g, 0, BEAR);
    let guard = put(&mut g, 1, GUARD);
    to_attacks(&mut g);
    attack(&mut g, &[a, b]);
    act(&mut g, block(guard, a));
    assert!(g.legal_actions().contains(&block(guard, b)));
    act(&mut g, block(guard, b));
    act(&mut g, Action::FinishBlocks);
    // CR 510.1d: its controller divides 3 damage among the two.
    assert_eq!(g.pending, Pending::Decide(1));
    let why = LpPbWhy::W4cRestrictPick(W4cRestrictAsk::BlockerDamage);
    assert_eq!(
        g.decision,
        Some(Decision::LpPbAsk {
            source: guard,
            player: 1,
            why
        })
    );
    assert_eq!(g.w4rs_damage_to(), Some((a, 3)));
    assert_eq!(g.legal_actions(), (0..=3).map(Action::Amount).collect::<Vec<_>>());
    let ev = act(&mut g, Action::Amount(1));
    assert_eq!((damage_to(&ev, a), damage_to(&ev, b)), (1, 2));
    assert!(alive(&g, a) && !alive(&g, b) && !alive(&g, guard));
}

#[test]
fn one_blocked_creature_asks_nothing() {
    let mut g = lane_board();
    let a = put(&mut g, 0, BEAR);
    let guard = put(&mut g, 1, GUARD);
    let ev = fight(&mut g, &[a], &[(guard, a)]);
    assert_eq!(damage_to(&ev, a), 3);
    assert!(!alive(&g, a) && alive(&g, guard));
}

#[test]
fn no_more_than_one_blocker() {
    let mut g = lane_board();
    let troll = put(&mut g, 0, TROLL);
    let dread = put(&mut g, 0, DREAD);
    let bear = put(&mut g, 0, BEAR);
    let b1 = put(&mut g, 1, BEAR);
    let b2 = put(&mut g, 1, BEAR);
    to_attacks(&mut g);
    attack(&mut g, &[troll, dread, bear]);
    act(&mut g, block(b1, troll));
    // The Troll has its one blocker, and the menace creature can't be blocked at all.
    assert_eq!(
        g.legal_actions(),
        vec![block(b2, bear), Action::ResetBlocks, Action::FinishBlocks]
    );
}

#[test]
fn blocked_by_all_or_none() {
    for tapped in [false, true] {
        let mut g = lane_board();
        let kraken = put(&mut g, 0, KRAKEN);
        let b: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, BEAR)).collect();
        g.objects[b[2].0 as usize].tapped = tapped;
        to_attacks(&mut g);
        attack(&mut g, &[kraken]);
        if tapped {
            assert_eq!(g.players[1].life, 12); // no block was possible
            continue;
        }
        act(&mut g, block(b[0], kraken));
        act(&mut g, block(b[1], kraken));
        assert!(!g.legal_actions().contains(&Action::FinishBlocks));
        act(&mut g, block(b[2], kraken));
        assert!(g.legal_actions().contains(&Action::FinishBlocks));
    }
}

#[test]
fn you_choose_how_they_block() {
    // 4 seats: seat 0 declares seat 2's blocks, and each able creature has to block.
    let mut g = seats(4);
    let a = put(&mut g, 0, BEAR);
    let c = put(&mut g, 0, BIRD);
    let b1 = put(&mut g, 2, BEAR);
    let b2 = put(&mut g, 2, OGRE);
    cast_free(&mut g, 0, ORDER, None);
    until_attacks(&mut g, 0);
    act(&mut g, Action::AttackPlayer(a, 2));
    act(&mut g, Action::AttackPlayer(c, 2));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.pending, Pending::DeclareBlockers(0));
    assert_eq!(g.legal_actions(), vec![block(b1, a), block(b2, a)]);
    act(&mut g, block(b1, a));
    assert!(!g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, block(b2, a));
    act(&mut g, Action::FinishBlocks);
    assert_eq!(g.players[2].life, 39);
}

/// Plays two copies of `g`, one with the lane's flag on and none of its cards, and checks that every
/// legal-action list is the same, in the same order: each hook leaves the existing cards alone.
fn same_with_the_flag_on(g: Game, seed: u64, steps: usize) -> (usize, usize) {
    let mut on = g.clone();
    let mut off = g;
    on.w4rs.on = true;
    assert!(!off.w4rs.on);
    let mut rng = Rng::new(seed);
    let (mut attacks, mut blocks) = (0, 0);
    for _ in 0..steps {
        if off.result.is_some() {
            break;
        }
        let l = off.legal_actions();
        assert_eq!(l, on.legal_actions(), "seed {seed}, turn {}", off.turn);
        attacks += usize::from(matches!(off.pending, Pending::DeclareAttackers(_)));
        blocks += usize::from(matches!(off.pending, Pending::DeclareBlockers(_)));
        let a = l[rng.below(l.len())];
        assert_eq!(
            act(&mut off, a),
            act(&mut on, a),
            "seed {seed}, turn {}",
            off.turn
        );
    }
    assert_eq!(off.result, on.result);
    (attacks, blocks)
}

#[test]
fn existing_cards_are_unchanged_with_two_players() {
    let defs = defs();
    let spells: Vec<usize> = (BEAR..defs.len()).collect();
    let (mut attacks, mut blocks) = (0, 0);
    for seed in 0..40 {
        let mut rng = Rng::new(seed);
        let a = random_deck(&[PLAINS, MOUNTAIN], &spells, &mut rng);
        let b = random_deck(&[PLAINS, MOUNTAIN], &spells, &mut rng);
        let g = Game::new(defs.clone(), [&a, &b], seed, 0);
        let n = same_with_the_flag_on(g, seed, 1500);
        attacks += n.0;
        blocks += n.1;
    }
    assert!(attacks > 100 && blocks > 100, "{attacks} {blocks}");
}

#[test]
fn existing_cards_are_unchanged_with_four_players() {
    let defs = defs();
    let spells: Vec<usize> = (BEAR..defs.len()).collect();
    let (mut attacks, mut blocks) = (0, 0);
    for seed in 0..20 {
        let mut rng = Rng::new(seed);
        let decks: Vec<Vec<usize>> = (0..4)
            .map(|_| random_deck(&[PLAINS, MOUNTAIN], &spells, &mut rng))
            .collect();
        let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
        let cmd = [LEGEND];
        let cmds: Vec<&[usize]> = (0..4).map(|_| cmd.as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [true; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs.clone(), &decks, &cmds, options, seed, 0);
        g.multi_combat = seed % 4 != 3; // and the combat-lite path
        let n = same_with_the_flag_on(g, seed, 1500);
        attacks += n.0;
        blocks += n.1;
    }
    assert!(attacks > 100 && blocks > 100, "{attacks} {blocks}");
}
