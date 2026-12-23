//! Push 4 core, lane cond (src/game/w4c_cond.rs): one test in each place a card can use it, what it
//! remembers, and that games without the lane's cards are unchanged. The cards themselves are tested
//! in bolt-cards' tests/w4_c_cond.rs.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, CommanderOptions, Condition, Controller, Decision, Effect,
    Filter, Game, Keywords, ManaCost, ObjId, Pending, Scope, Static, StaticCondition, Step, Target, Trigger,
    W3cBCond, W3cBEffect, W4cCond, W4cCondCount, W4cCondWho, When, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {R}
const ZAP: usize = 2; // {R} instant, destroy target creature
const CYCLER: usize = 3; // {R} sorcery, cycling {R}
const CHIEF: usize = 4; // everyone's commander, which nobody can cast
const GRAVE: usize = 5; // an older intervening "if": each end step, if a creature died, scry 1
const UNEARTH: usize = 6; // {R} return target creature card from your graveyard to your hand
const PLAIN: usize = 7; // a card without text ...
const FLAG: usize = 8; // ... and the same one with the lane's flag
const CARD: usize = 9; // the card under test

const THREE: W4cCond = W4cCond::AtLeast(W4cCondWho::You, W4cCondCount::Creatures, 3);

fn draw() -> Effect {
    Effect::Draw { who: Who::You, n: 1 }
}

fn trigger(d: &mut CardDef, when: When, condition: Option<Condition>, effects: Vec<Effect>) {
    let mut ability = Ability::new(vec![], effects);
    ability.condition = condition;
    d.triggers.push(Trigger { when, ability });
}

fn defs(card: CardDef) -> Vec<CardDef> {
    let k = Keywords::NONE;
    let kill = Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]);
    let one = Ability::new(vec![], vec![draw()]);
    let mut cycler = CardDef::spell("Cycler", "{R}", false, one.clone());
    cycler.activated.push(Activated {
        mana: ManaCost::parse("{R}").unwrap(),
        from_hand_discard: true,
        ability: one,
        ..Activated::default()
    });
    let mut chief = CardDef::creature("Chief", "{W}{W}", 2, 2, k);
    chief.types.legendary = true;
    let mut grave = CardDef::creature("Grave", "{R}", 1, 1, k);
    let end = When::EndStep {
        your_turn_only: false,
    };
    let died = Some(Condition::CreatureDiedThisTurn);
    trigger(&mut grave, end, died, vec![Effect::Scry { n: 1 }]);
    let from_graveyard = Filter {
        players: false,
        planeswalkers: false,
        graveyard: Some(true),
        controller: Controller::You,
        ..Filter::ANY
    };
    let unearth = Ability::new(vec![from_graveyard], vec![Effect::Bounce(0)]);
    let plain = CardDef::creature("Plain", "{R}", 1, 1, k);
    let mut flag = plain.clone();
    flag.mana_ext.w4c_cond.card = true;
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{R}", 2, 2, k),
        CardDef::spell("Zap", "{R}", true, kill),
        cycler,
        chief,
        grave,
        CardDef::spell("Unearth", "{R}", false, unearth),
        plain,
        flag,
        card,
    ];
    assert_eq!(v.len(), CARD + 1);
    v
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

/// An `n`-seat game at player 0's main phase, turn 3, eight Mountains each.
fn game(card: CardDef, n: usize) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n).map(|_| &[CHIEF][..]).collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs(card)), &decks, &chiefs, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for _ in 0..8 {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Passes to the end step, with what triggered then on the stack.
fn to_end(g: &mut Game) {
    while !(g.step == Step::End && matches!(g.pending, Pending::Priority(_))) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn settle(g: &mut Game) {
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

fn zap(g: &mut Game, x: ObjId) {
    let z = g.add_card(0, ZAP, Zone::Hand);
    act(g, Action::Cast(z));
    act(g, Action::Target(Target::Object(x)));
    while g.obj(z).zone == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// A 1/1 whose controller draws at their end step: `condition` is its intervening "if".
fn watcher(condition: Option<Condition>, effects: Vec<Effect>) -> CardDef {
    let mut d = CardDef::creature("Watcher", "{R}", 1, 1, Keywords::NONE);
    let end = When::EndStep { your_turn_only: true };
    trigger(&mut d, end, condition, effects);
    d
}

fn hand(g: &Game) -> usize {
    g.players[0].hand.len()
}

#[test]
fn an_intervening_if_is_checked_twice() {
    let card = || watcher(Some(Condition::W4cCond(&THREE)), vec![draw()]);
    // False as it would trigger: it doesn't.
    let mut g = game(card(), 2);
    put(&mut g, 0, CARD);
    put(&mut g, 0, BEAR);
    to_end(&mut g);
    assert!(g.items.is_empty());
    // True both times.
    let mut g = game(card(), 2);
    put(&mut g, 0, CARD);
    let bear = put(&mut g, 0, BEAR);
    put(&mut g, 0, BEAR);
    to_end(&mut g);
    assert_eq!(g.items.len(), 1);
    let mut again = g.clone();
    let before = hand(&g);
    settle(&mut g);
    assert_eq!(hand(&g), before + 1);
    // No longer true as it resolves: nothing.
    zap(&mut again, bear);
    let before = hand(&again);
    settle(&mut again);
    assert_eq!(hand(&again), before);
}

#[test]
fn an_if_in_the_effect_is_checked_once() {
    let branch = Effect::LaneW3cB(W3cBEffect::If {
        cond: &W3cBCond::W4cCond(&THREE),
        then: &[Effect::Draw { who: Who::You, n: 1 }],
        otherwise: &[],
    });
    let mut g = game(watcher(None, vec![branch]), 2);
    put(&mut g, 0, CARD);
    to_end(&mut g);
    assert_eq!(g.items.len(), 1, "it triggers whatever the condition says");
    let before = hand(&g);
    let mut without = g.clone();
    put(&mut g, 0, BEAR);
    put(&mut g, 0, BEAR);
    settle(&mut g);
    assert_eq!(hand(&g), before + 1);
    settle(&mut without);
    assert_eq!(hand(&without), before);
}

#[test]
fn it_limits_activating_and_not_resolving() {
    let mut card = CardDef::creature("Source", "{R}", 1, 1, Keywords::NONE);
    card.activated.push(Activated {
        ability: Ability::new(vec![], vec![draw()]),
        lpa_only_if: Some(Condition::W4cCond(&THREE)),
        ..Activated::default()
    });
    let mut g = game(card, 2);
    let x = put(&mut g, 0, CARD);
    let bear = put(&mut g, 0, BEAR);
    put(&mut g, 1, BEAR);
    let activate = Action::Activate(x, 0);
    assert!(!g.legal_actions().contains(&activate));
    put(&mut g, 0, BEAR);
    act(&mut g, activate);
    zap(&mut g, bear); // it was only a limit on activating (CR 602.5b)
    let before = hand(&g);
    settle(&mut g);
    assert_eq!(hand(&g), before + 1);
}

#[test]
fn it_turns_a_static_ability_on_and_off() {
    let mut card = CardDef::creature("Lord", "{R}", 1, 1, Keywords::NONE);
    card.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(StaticCondition::W4cCond(&THREE)),
        power: 2,
        toughness: 0,
        keywords: Keywords::FLYING,
        set_colors: None,
        becomes_land: false,
    });
    let mut g = game(card, 2);
    let x = put(&mut g, 0, CARD);
    let bear = put(&mut g, 0, BEAR);
    assert_eq!(g.power(x), 1);
    put(&mut g, 0, BEAR);
    assert!(g.power(x) == 3 && g.keywords(x).has(Keywords::FLYING));
    zap(&mut g, bear);
    assert!(g.power(x) == 1 && !g.keywords(x).has(Keywords::FLYING));
}

const BIG: W4cCond = W4cCond::SourcePowerAtLeast(6);
const SMALL: W4cCond = W4cCond::Not(&BIG);
const YES: W4cCond = W4cCond::AtLeast(W4cCondWho::You, W4cCondCount::Life, 1);
const NO: W4cCond = W4cCond::Not(&YES);
const COMBINED: [(W4cCond, bool); 8] = [
    (BIG, false),
    (SMALL, true),
    (W4cCond::All(&[YES, BIG]), false),
    (W4cCond::All(&[YES, SMALL]), true),
    (W4cCond::All(&[NO, SMALL]), false),
    (W4cCond::Any(&[NO, BIG]), false),
    (W4cCond::Any(&[NO, SMALL]), true),
    (W4cCond::Any(&[YES, BIG]), true),
];

#[test]
fn not_all_and_any_keep_a_test_that_needs_the_stack_entry() {
    // Without the stack entry the source's power can't be told: `condition_holds` must pass each of
    // these on to the check that has it, or "not" would turn "can't tell" into "no".
    for (cond, triggers) in COMBINED {
        let cond: &'static W4cCond = Box::leak(Box::new(cond));
        let mut g = game(watcher(Some(Condition::W4cCond(cond)), vec![draw()]), 2);
        put(&mut g, 0, CARD);
        to_end(&mut g);
        assert_eq!(g.items.len() == 1, triggers, "{cond:?}");
    }
}

#[test]
fn the_sources_power_is_its_last_once_it_left() {
    let mut card = watcher(Some(Condition::W4cCond(&BIG)), vec![draw()]);
    card.mana_ext.w4c_cond.card = true;
    for (counters, drawn) in [(5, 1), (4, 0)] {
        let mut g = game(card.clone(), 2);
        let x = put(&mut g, 0, CARD);
        g.objects[x.0 as usize].counters = 5;
        to_end(&mut g);
        assert_eq!(g.items.len(), 1);
        g.objects[x.0 as usize].counters = counters;
        zap(&mut g, x);
        let before = hand(&g);
        settle(&mut g);
        assert_eq!(hand(&g), before + drawn, "power {}", counters + 1);
    }
}

#[test]
fn an_opponent_is_one_opponent_four_seats() {
    const MORE: W4cCond = W4cCond::AnOpponentHasMore {
        count: W4cCondCount::Creatures,
        by: 2,
    };
    for (theirs, triggers) in [([1, 1, 1], false), ([0, 3, 0], true), ([0, 2, 0], false)] {
        let mut g = game(watcher(Some(Condition::W4cCond(&MORE)), vec![draw()]), 4);
        put(&mut g, 0, CARD);
        for (i, n) in theirs.into_iter().enumerate() {
            for _ in 0..n {
                put(&mut g, i + 1, BEAR);
            }
        }
        to_end(&mut g);
        assert_eq!(g.items.len() == 1, triggers, "{theirs:?}");
    }
}

#[test]
fn the_monarch_can_be_you_or_an_opponent_four_seats() {
    // Scry, so that it isn't mistaken for the monarch's own draw at the end step.
    for (cond, monarch) in [(&W4cCond::YouAreMonarch, 0), (&W4cCond::AnOpponentIsMonarch, 2)] {
        for q in [None, Some(0), Some(2)] {
            let mut g = game(
                watcher(Some(Condition::W4cCond(cond)), vec![Effect::Scry { n: 1 }]),
                4,
            );
            let x = put(&mut g, 0, CARD);
            g.monarch = q.map(|q| (q, x));
            to_end(&mut g);
            let mut scried = false;
            while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
                scried |= matches!(g.decision, Some(Decision::Scry { .. }));
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => g.legal_actions()[0],
                };
                act(&mut g, a);
            }
            assert_eq!(scried, q == Some(monarch), "{cond:?}, monarch {q:?}");
        }
    }
}

#[test]
fn devotion_is_counted_among_your_permanents() {
    const FOUR: W4cCond = W4cCond::AtLeast(
        W4cCondWho::You,
        W4cCondCount::Devotion([true, false, false, true, false]),
        4,
    );
    for (bears, triggers) in [(2, false), (3, true)] {
        let mut g = game(watcher(Some(Condition::W4cCond(&FOUR)), vec![draw()]), 2);
        put(&mut g, 0, CARD); // {R}
        for _ in 0..bears {
            put(&mut g, 0, BEAR); // {R}
            put(&mut g, 1, BEAR);
        }
        to_end(&mut g);
        assert_eq!(g.items.len() == 1, triggers);
    }
}

/// Logs what's offered, then does `a` and logs what happened.
fn step(g: &mut Game, log: &mut Vec<String>, a: Action) {
    log.push(format!(
        "{:?} {:?} {:?}",
        g.pending,
        g.decision,
        g.legal_actions()
    ));
    let events = g.apply(a).unwrap_or_else(|e| panic!("{e}"));
    log.push(format!("{a:?} {events:?}"));
}

/// A turn of older cards with the card `beside` in exile: a creature is cast, one attacks, one dies, a card is cycled, an older
/// intervening "if" with its question, and a graveyard target. Everything offered and done.
fn old_turn(n: usize, beside: usize) -> Vec<String> {
    let mut g = game(CardDef::creature("Unused", "{R}", 1, 1, Keywords::NONE), n);
    g.add_card(n - 1, beside, Zone::Exile);
    put(&mut g, 0, GRAVE);
    let bear = put(&mut g, 1, BEAR);
    let back = g.add_card(0, BEAR, Zone::Graveyard);
    let cycler = g.add_card(0, CYCLER, Zone::Hand);
    let unearth = g.add_card(0, UNEARTH, Zone::Hand);
    let z = g.add_card(0, ZAP, Zone::Hand);
    let cub = g.add_card(0, BEAR, Zone::Hand);
    let attacker = put(&mut g, 0, BEAR);
    let mut log = Vec::new();
    for a in [
        Action::Cast(cub),
        Action::Activate(cycler, 0),
        Action::Cast(z),
        Action::Target(Target::Object(bear)),
        Action::Cast(unearth),
        Action::Target(Target::Object(back)),
    ] {
        while !g.legal_actions().contains(&a) {
            step(&mut g, &mut log, Action::PassPriority);
            assert_eq!(g.step, Step::Main1);
        }
        step(&mut g, &mut log, a);
    }
    let mut scried = false;
    while g.turn == 3 {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        let a = match g.pending {
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::Attack(attacker)) => {
                Action::Attack(attacker)
            }
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        step(&mut g, &mut log, a);
    }
    assert!(scried, "the older trigger resolved and asked its question");
    assert_eq!(g.obj(cycler).zone, Zone::Graveyard);
    log
}

#[test]
fn older_cards_are_unchanged_by_the_hooks() {
    for n in [2, 4] {
        assert_eq!(old_turn(n, PLAIN), old_turn(n, FLAG));
    }
}
