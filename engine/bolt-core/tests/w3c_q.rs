//! Cards push 3, core lane Q: firebending (game/w3c_q.rs), on small made-up cards.

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Controller, Effect, Filter, G9Effect, Game, Keywords, LpDEffect,
    LpPbEffect, ManaCost, ManaSource, ObjId, Pending, Recipient, Step, Target, Trigger, W3cQEffect, When,
    Zone,
};
use common::act;

const MOUNTAIN: usize = 0;
const FILLER: usize = 1;
/// 2/2 vigilance, firebending 2.
const BENDER: usize = 2;
/// 3/3, firebending X, its power.
const POWER: usize = 3;
/// 1/1, firebending X, the creatures you control.
const CROWD: usize = 4;
/// 1/1: attacks, one {R} until end of turn (Birgi's).
const BIRGI: usize = 5;
/// 1/1: attacks, {R}{R}{R}{G}{G}{G} until end of turn (Savage Ventmaw's).
const VENTMAW: usize = 6;
/// 0/4: unspent mana becomes colorless instead (Kruphix's).
const KRUPHIX: usize = 7;
/// 2/2, firebending 2: unspent mana becomes red instead (Ozai's).
const OZAI: usize = 8;
/// 1/1: attacks, {R}{R}, the plain kind.
const RITUALIST: usize = 9;
/// 1/1: attacks, {G}, the plain kind.
const DRUID: usize = 10;
/// 1/1: attacks, one mana of any color, the plain kind.
const PRISM: usize = 11;
/// 1/1 first strike.
const FENCER: usize = 12;
/// {0}: destroy target creature.
const ZAP: usize = 13;
/// {1}: 1 damage to each opponent.
const PING: usize = 14;
/// {U}: 1 damage to each opponent.
const SPLASH: usize = 15;
/// {0}: end the turn.
const STOP: usize = 16;
/// {0}: after this phase, there's an additional combat phase.
const AGAIN: usize = 17;
/// {0}: creatures you control gain firebending 5 until end of turn (Sozin's Comet's).
const COMET: usize = 18;
/// {0}: a token copy of target creature.
const COPY: usize = 19;
/// {0}: gain control of target creature until end of turn; it gains haste.
const THREATEN: usize = 20;
/// {0}: target player's creatures lose all abilities until end of turn.
const MUTE: usize = 21;
/// "{1}: Add {U}{R}", as a Signet.
const SIGNET: usize = 22;
/// 1/1: enters, 1 damage to each opponent.
const HERALD: usize = 23;
/// 1/1: another creature you control enters, 1 damage to each opponent.
const GREETER: usize = 24;
/// {0}: exile target creature, then return it under your control.
const BLINK: usize = 25;

fn w(e: W3cQEffect) -> Effect {
    Effect::LaneW3cQ(e)
}

fn attacker(name: &str, p: i32, t: i32, k: Keywords, when: When, effect: Effect) -> CardDef {
    let mut d = CardDef::creature(name, "{9}{W}", p, t, k);
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(vec![], vec![effect]),
    });
    d
}

fn defs() -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let red = |n| Effect::AddMana { color: Color::Red, n };
    let instant = |name: &str, cost: &str, targets, effects| {
        CardDef::spell(name, cost, true, Ability::new(targets, effects))
    };
    let ping = || Effect::Damage {
        amount: 1,
        kicked: None,
        to: Recipient::EachOpponent,
    };
    let bend = |name: &str, p, t, k, e| attacker(name, p, t, k, When::W3cQFirebending, w(e));
    let mut kruphix = CardDef::creature("Kruphix", "{9}{W}", 0, 4, k);
    kruphix.unspent_mana_becomes_colorless = true;
    let mut ozai = bend("Ozai", 2, 2, k, W3cQEffect::Firebend(2));
    ozai.mana_ext.unspent_mana_becomes_red = true;
    let mut comet = instant(
        "Comet",
        "{0}",
        vec![],
        vec![w(W3cQEffect::YourCreaturesGainAttackTrigger { trigger: 0 })],
    );
    comet.triggers.push(Trigger {
        when: When::LpPbGrantedOnly,
        ability: Ability::new(vec![], vec![w(W3cQEffect::Firebend(5))]),
    });
    let copy = Effect::TokenCopyOfSlot {
        slot: 0,
        subtype: None,
        nonlegendary: false,
    };
    let threaten = vec![
        Effect::GainControlUntilEot(0),
        Effect::Grant {
            slot: 0,
            keywords: Keywords::HASTE,
        },
    ];
    let mute = Effect::PlayersCreaturesLoseAbilitiesBaseEot {
        slot: 0,
        power: 1,
        toughness: 1,
    };
    let mut signet = CardDef::creature("Signet", "{9}{W}", 0, 1, k);
    signet.paid_mana = Some((
        ManaCost::parse("{1}").expect("cost"),
        [ManaSource::of(&[Color::Blue]), ManaSource::of(&[Color::Red])],
    ));
    let any = Filter {
        controller: Controller::Any,
        ..Filter::CREATURE
    };
    Arc::new(vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Filler", "{9}{W}", 5, 5, k),
        bend("Bender", 2, 2, Keywords::VIGILANCE, W3cQEffect::Firebend(2)),
        bend("Power", 3, 3, k, W3cQEffect::FirebendSourcePower),
        bend("Crowd", 1, 1, k, W3cQEffect::FirebendPerCreatureYouControl),
        attacker(
            "Birgi",
            1,
            1,
            k,
            When::Attacks,
            Effect::LaneLpD(LpDEffect::AddRedUntilEndOfTurn),
        ),
        attacker(
            "Ventmaw",
            1,
            1,
            k,
            When::Attacks,
            Effect::LaneLpPb(LpPbEffect::G9(G9Effect::VentmawMana)),
        ),
        kruphix,
        ozai,
        attacker("Ritualist", 1, 1, k, When::Attacks, red(2)),
        attacker(
            "Druid",
            1,
            1,
            k,
            When::Attacks,
            Effect::AddMana {
                color: Color::Green,
                n: 1,
            },
        ),
        attacker("Prism", 1, 1, k, When::Attacks, Effect::AddManaAnyColor),
        CardDef::creature("Fencer", "{9}{W}", 1, 1, Keywords::FIRST_STRIKE),
        instant("Zap", "{0}", vec![any], vec![Effect::Destroy(0)]),
        instant("Ping", "{1}", vec![], vec![ping()]),
        instant("Splash", "{U}", vec![], vec![ping()]),
        instant("Stop", "{0}", vec![], vec![Effect::EndTheTurn]),
        instant(
            "Again",
            "{0}",
            vec![],
            vec![Effect::AdditionalCombatAfterThisPhase],
        ),
        comet,
        instant("Copy", "{0}", vec![any], vec![copy]),
        instant("Threaten", "{0}", vec![any], threaten),
        instant("Mute", "{0}", vec![Filter::PLAYER], vec![mute]),
        signet,
        attacker("Herald", 1, 1, k, When::Enters, ping()),
        attacker("Greeter", 1, 1, k, When::AnotherCreatureYouControlEnters, ping()),
        instant("Blink", "{0}", vec![any], vec![Effect::BlinkSlot(0)]),
    ])
}

/// `n` seats at player 0's first main phase on turn 3, with these permanents for player 0.
fn game(n: usize, mine: &[usize]) -> (Game, Vec<ObjId>) {
    let mut g = Game::empty(defs(), 1, 0);
    g.n_players = n as u8;
    g.multi_combat = n > 2;
    g.auto_pass = false;
    for p in 0..n {
        for _ in 0..10 {
            g.add_card(p, FILLER, Zone::Library);
        }
    }
    let ids = mine.iter().map(|&d| put(&mut g, 0, d)).collect();
    g.start_turn(3, 0);
    to(&mut g, Step::Main1);
    (g, ids)
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Passes (no attacks, no blocks) until `step`, with an empty stack.
fn to(g: &mut Game, step: Step) {
    let mut guard = 0;
    while g.step != step || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.step, g.pending);
        one(g);
    }
}

fn one(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

fn settle(g: &mut Game) {
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.step, g.pending);
        one(g);
    }
}

/// Declares `attackers`, leaving their triggers on the stack.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(0)) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let how = if g.multi_combat {
            Action::AttackPlayer(a, 2)
        } else {
            Action::Attack(a)
        };
        act(g, how);
    }
    act(g, Action::FinishAttacks);
}

fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    settle(g);
}

/// Player 0 casts a new `def` from hand and it resolves.
fn cast(g: &mut Game, def: usize, targets: &[Target]) {
    begin_cast(g, def, targets);
    settle(g);
}

fn begin_cast(g: &mut Game, def: usize, targets: &[Target]) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
}

/// Player `p`'s unspent mana of exactly `colors`.
fn pool(g: &Game, p: usize, colors: &[Color]) -> usize {
    let m = ManaSource::of(colors);
    g.players[p].pool.iter().filter(|&&x| x == m).count()
}

fn red(g: &Game) -> usize {
    pool(g, 0, &[Color::Red])
}

fn total(g: &Game) -> usize {
    g.players[0].pool.len()
}

// ---- How long it lasts ----

#[test]
fn it_uses_the_stack_and_lasts_until_end_of_combat() {
    let (mut g, c) = game(2, &[BENDER, FENCER]);
    declare(&mut g, &c);
    // A triggered ability, not a mana ability (CR 605.1b).
    assert_eq!((g.items.len(), total(&g)), (1, 0));
    settle(&mut g);
    assert_eq!((g.step, red(&g)), (Step::DeclareAttackers, 2));
    for step in [
        Step::DeclareBlockers,
        Step::FirstStrikeDamage,
        Step::CombatDamage,
        Step::EndCombat,
    ] {
        to(&mut g, step);
        assert_eq!(red(&g), 2, "{step:?}");
    }
    to(&mut g, Step::Main2);
    assert_eq!(total(&g), 0, "combat is over");
}

#[test]
fn it_can_be_spent_in_any_combat_step() {
    for step in [
        Step::DeclareAttackers,
        Step::DeclareBlockers,
        Step::CombatDamage,
        Step::EndCombat,
    ] {
        let (mut g, c) = game(2, &[BENDER]);
        attack(&mut g, &c);
        to(&mut g, step);
        let before = g.players[1].life;
        cast(&mut g, PING, &[]);
        assert_eq!((g.players[1].life, red(&g)), (before - 1, 1), "{step:?}");
    }
}

#[test]
fn it_is_gone_when_another_combat_phase_begins() {
    let (mut g, c) = game(2, &[BENDER]);
    attack(&mut g, &c);
    cast(&mut g, AGAIN, &[]);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 2);
    to(&mut g, Step::BeginCombat);
    assert_eq!(total(&g), 0);
    attack(&mut g, &c); // vigilance
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 2, "the second combat's");
    to(&mut g, Step::Main2);
    assert_eq!(total(&g), 0);
}

#[test]
fn it_is_gone_when_the_turn_ends_in_combat() {
    let (mut g, c) = game(2, &[BENDER]);
    attack(&mut g, &c);
    begin_cast(&mut g, STOP, &[]);
    while g.step == Step::DeclareAttackers {
        one(&mut g);
    }
    assert_eq!(total(&g), 0);
}

#[test]
fn it_lasts_with_no_attacker_left() {
    let (mut g, c) = game(2, &[BENDER]);
    attack(&mut g, &c);
    cast(&mut g, ZAP, &[Target::Object(c[0])]);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 2, "it's tied to the combat, not to the creature");
    to(&mut g, Step::Main2);
    assert_eq!(total(&g), 0);
}

// ---- Next to other mana ----

#[test]
fn other_red_mana_still_empties() {
    let (mut g, c) = game(2, &[BENDER, RITUALIST]);
    attack(&mut g, &c);
    assert_eq!(red(&g), 4);
    to(&mut g, Step::DeclareBlockers);
    assert_eq!(red(&g), 2);
}

#[test]
fn other_red_mana_is_spent_first() {
    let (mut g, c) = game(2, &[BENDER, RITUALIST]);
    attack(&mut g, &c);
    cast(&mut g, PING, &[]);
    cast(&mut g, PING, &[]);
    to(&mut g, Step::DeclareBlockers);
    assert_eq!(red(&g), 2, "both came from the mana that wouldn't last");
    cast(&mut g, PING, &[]);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 1);
}

#[test]
fn red_mana_added_after_some_was_spent_does_not_last() {
    let (mut g, c) = game(2, &[BENDER, MOUNTAIN]);
    g.manual_mana[0] = true;
    attack(&mut g, &c[..1]);
    cast(&mut g, PING, &[]);
    act(&mut g, Action::TapForMana(c[1], 3));
    assert_eq!(red(&g), 2);
    to(&mut g, Step::DeclareBlockers);
    assert_eq!(red(&g), 1);
}

#[test]
fn mana_that_would_be_lost_is_spent_first() {
    // In both orders: whichever is in the pool first.
    for mine in [[BENDER, DRUID], [DRUID, BENDER]] {
        let (mut g, c) = game(2, &mine);
        attack(&mut g, &c);
        cast(&mut g, PING, &[]);
        assert_eq!((red(&g), total(&g)), (2, 2), "the {{G}} paid");
    }
    // Mana of any color too, though red would be the narrower fit.
    let (mut g, c) = game(2, &[BENDER, PRISM, MOUNTAIN]);
    attack(&mut g, &c[..2]);
    cast(&mut g, PING, &[]);
    assert_eq!((red(&g), total(&g)), (2, 2));
    assert!(!g.obj(c[2]).tapped, "and no land is tapped to save it");
}

#[test]
fn it_is_spent_before_mana_that_stays_until_end_of_turn() {
    let (mut g, c) = game(2, &[BENDER, BIRGI]);
    attack(&mut g, &c);
    assert_eq!(red(&g), 3);
    cast(&mut g, PING, &[]);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 2);
    to(&mut g, Step::Main2);
    assert_eq!(red(&g), 1, "Birgi's stays");

    let (mut g, c) = game(2, &[BENDER, VENTMAW]);
    attack(&mut g, &c);
    assert_eq!(total(&g), 8);
    cast(&mut g, PING, &[]);
    cast(&mut g, PING, &[]);
    to(&mut g, Step::EndCombat);
    assert_eq!(total(&g), 6);
    to(&mut g, Step::Main2);
    assert_eq!((red(&g), pool(&g, 0, &[Color::Green])), (3, 3));
}

#[test]
fn all_of_it_next_to_birgis_lasts_and_then_only_birgis() {
    let (mut g, c) = game(2, &[BENDER, BIRGI]);
    attack(&mut g, &c);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 3);
    to(&mut g, Step::Main2);
    assert_eq!(red(&g), 1);
    to(&mut g, Step::End);
    assert_eq!(red(&g), 1);
}

#[test]
fn a_signets_spare_red_does_not_last() {
    let (mut g, c) = game(2, &[BENDER, SIGNET]);
    attack(&mut g, &c[..1]);
    cast(&mut g, SPLASH, &[]); // {1} into the Signet; its {U} pays and its {R} is left
    assert_eq!(red(&g), 2);
    to(&mut g, Step::DeclareBlockers);
    assert_eq!(red(&g), 1);
}

#[test]
fn it_stays_red_until_combat_ends_with_kruphix() {
    let (mut g, c) = game(2, &[BENDER, RITUALIST, KRUPHIX]);
    attack(&mut g, &c[..2]);
    to(&mut g, Step::DeclareBlockers);
    // The Ritualist's would have been lost, so it became colorless; the Bender's wouldn't.
    assert_eq!((red(&g), total(&g)), (2, 4));
    to(&mut g, Step::Main2);
    assert_eq!(
        (red(&g), total(&g)),
        (0, 4),
        "now it would be lost, so it's colorless"
    );
}

#[test]
fn it_becomes_red_mana_that_stays_with_ozai() {
    let (mut g, c) = game(2, &[OZAI, DRUID]);
    attack(&mut g, &c);
    to(&mut g, Step::DeclareBlockers);
    assert_eq!((red(&g), total(&g)), (3, 3));
    to(&mut g, Step::Main2);
    assert_eq!((red(&g), total(&g)), (3, 3));
    // Without him, what was firebending mana is ordinary mana now.
    cast(&mut g, ZAP, &[Target::Object(c[0])]);
    to(&mut g, Step::End);
    assert_eq!(total(&g), 0);
}

#[test]
fn ozais_own_lasts_until_end_of_combat_without_him() {
    let (mut g, c) = game(2, &[OZAI, DRUID]);
    attack(&mut g, &c);
    cast(&mut g, ZAP, &[Target::Object(c[0])]);
    to(&mut g, Step::DeclareBlockers);
    assert_eq!((red(&g), total(&g)), (2, 2), "the {{G}} is lost");
    to(&mut g, Step::Main2);
    assert_eq!(total(&g), 0);
}

// ---- Whose, how much, and when ----

#[test]
fn a_copied_or_stolen_firebender_bends_for_its_controller() {
    let (mut g, _) = game(2, &[]);
    let theirs = put(&mut g, 1, BENDER);
    cast(&mut g, THREATEN, &[Target::Object(theirs)]);
    attack(&mut g, &[theirs]);
    to(&mut g, Step::EndCombat);
    assert_eq!((red(&g), g.players[1].pool.len()), (2, 0));

    let (mut g, c) = game(2, &[BENDER]);
    cast(&mut g, COPY, &[Target::Object(c[0])]);
    let token = g.permanents(0).find(|&x| g.is_token(x)).expect("a token");
    g.objects[token.0 as usize].since_turn = 0;
    attack(&mut g, &[c[0], token]);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 4);
    to(&mut g, Step::Main2);
    assert_eq!(total(&g), 0);
}

#[test]
fn firebending_x_counts_as_it_resolves() {
    let (mut g, c) = game(2, &[CROWD, FENCER, FENCER]);
    declare(&mut g, &c[..1]);
    cast_in_response(&mut g, ZAP, c[1]);
    settle(&mut g);
    assert_eq!(red(&g), 2);

    let (mut g, c) = game(2, &[POWER]);
    declare(&mut g, &c);
    cast_in_response(&mut g, ZAP, c[0]);
    settle(&mut g);
    assert_eq!(red(&g), 3, "its power as it last existed");
}

fn cast_in_response(g: &mut Game, def: usize, target: ObjId) {
    begin_cast(g, def, &[Target::Object(target)]);
}

#[test]
fn granted_firebending_lasts_the_turn_and_covers_only_creatures_there_then() {
    let (mut g, c) = game(2, &[FENCER, FENCER]);
    cast(&mut g, COMET, &[]);
    let late = put(&mut g, 0, FENCER);
    attack(&mut g, &[c[0], c[1], late]);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 10);
    to(&mut g, Step::Main2);
    assert_eq!(total(&g), 0);
    while g.turn < 5 || g.step != Step::Main1 {
        one(&mut g);
    }
    attack(&mut g, &c);
    assert_eq!(total(&g), 0, "until end of turn");
}

#[test]
fn a_creature_that_lost_its_abilities_does_not_bend() {
    let (mut g, c) = game(2, &[BENDER]);
    cast(&mut g, MUTE, &[Target::Player(0)]);
    attack(&mut g, &c);
    assert_eq!(total(&g), 0);
}

#[test]
fn it_lasts_at_four_seats() {
    let (mut g, c) = game(4, &[BENDER, RITUALIST]);
    attack(&mut g, &c);
    to(&mut g, Step::EndCombat);
    assert_eq!(red(&g), 2);
    to(&mut g, Step::Main2);
    assert_eq!(total(&g), 0);
}

// ---- The hooks change nothing for other cards ----

/// A turn with plain, Birgi's and Ventmaw's mana, spent here and there: the pools and tapped
/// permanents after every action.
fn played(extra: usize) -> (bool, Vec<String>) {
    let (mut g, c) = game(
        2,
        &[
            RITUALIST, DRUID, BIRGI, VENTMAW, PRISM, SIGNET, MOUNTAIN, MOUNTAIN,
        ],
    );
    g.add_card(1, extra, Zone::Graveyard);
    let mut log = Vec::new();
    let mut note = |g: &Game| {
        let tapped: Vec<bool> = g.battlefield.iter().map(|&x| g.obj(x).tapped).collect();
        log.push(format!(
            "{:?} {:?} {:?} {tapped:?}",
            g.step, g.pending, g.players[0].pool
        ));
    };
    declare(&mut g, &c[..5]);
    for def in [PING, SPLASH] {
        settle(&mut g);
        note(&g);
        cast(&mut g, def, &[]);
    }
    // Few enough cards that the cleanup step has nothing to discard and nobody dies.
    let pings: Vec<ObjId> = (0..5).map(|_| g.add_card(0, PING, Zone::Hand)).collect();
    let mut cast_now = 0;
    while g.turn == 3 {
        note(&g);
        let next = pings.iter().map(|&c| Action::Cast(c));
        let next = next.filter(|a| g.legal_actions().contains(a)).last();
        match next {
            Some(a) if g.step == Step::CombatDamage => {
                act(&mut g, a);
                cast_now += 1;
            }
            _ => one(&mut g),
        }
    }
    assert_eq!(cast_now, 5, "all were cast with what was left by then");
    (g.w3cq.on, log)
}

#[test]
fn a_firebender_elsewhere_changes_no_other_mana() {
    let (off, plain) = played(FILLER);
    let (on, gated) = played(BENDER);
    assert!(!off && on);
    assert_eq!(plain, gated);
}

/// Creatures with enters triggers return from exile, one of them from the other player's side: the
/// stack and life totals after every action.
fn blinked(extra: usize) -> (bool, Vec<String>) {
    let (mut g, c) = game(2, &[HERALD, GREETER, GREETER]);
    let theirs = put(&mut g, 1, HERALD);
    g.add_card(1, extra, Zone::Graveyard);
    let mut log = Vec::new();
    for id in [c[0], c[1], theirs] {
        begin_cast(&mut g, BLINK, &[Target::Object(id)]);
        while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
            let stack: Vec<_> = g.items.iter().map(|i| (i.kind, i.source)).collect();
            let life = (g.players[0].life, g.players[1].life);
            log.push(format!("{:?} {stack:?} {life:?}", g.pending));
            one(&mut g);
        }
    }
    // The Herald and both Greeters; one Greeter; the other Herald, now yours, and both Greeters.
    assert_eq!((g.players[0].life, g.players[1].life), (20, 13));
    (g.w3cq.on, log)
}

#[test]
fn a_firebender_elsewhere_changes_no_return_from_exile() {
    let (off, plain) = blinked(FILLER);
    let (on, gated) = blinked(BENDER);
    assert!(!off && on);
    assert_eq!(plain, gated);
}
