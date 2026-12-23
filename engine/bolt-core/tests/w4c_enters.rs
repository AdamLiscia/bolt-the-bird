//! Push 4 core, lane enters: enters triggers with a test (src/game/w4c_enters.rs).

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Condition, Effect, EntryDoubler, Event, Filter, Game, Keywords, ObjId,
    Pending, Recipient, Scope, StackKind, Static, Step, Suppression, Target, Trigger, W4cEntersEffect,
    W4cEntersFrom, W4cEntersSelf, W4cEntersTest, W4cEntersWhose, When, Who, Zone,
};
use common::act;

const LAND: usize = 0;
const BEAR: usize = 1; // 2/2, mana value 2
const OGRE: usize = 2; // 5/5, mana value 5
const GROWER: usize = 3; // 2/2, enters with a +1/+1 counter
const SOURCE: usize = 4; // the permanent under test, 0/4
const LORD: usize = 5; // 1/1, other creatures you control get +1/+1
const PLAGUE: usize = 6; // creatures you control get -2/-2 (an enchantment-like 0/9 creature of seat 1)
const TOKEN: usize = 7; // 1/1 token
const RAISE: usize = 8; // {R} sorcery: all creature cards from your graveyard onto the battlefield
const TWINS: usize = 9; // {R} sorcery: two TOKENs
const PUMPED: usize = 10; // {R} sorcery: a TOKEN, then two +1/+1 counters on each creature you control
const NOTICER: usize = 11; // 0/4, whenever another creature you control enters, you gain 1 life
const TWICE: usize = 12; // 0/4, Panharmonicon
const HUSH: usize = 13; // 0/4, Torpor Orb
const CHIEF: usize = 14; // legendary 2/2 Elf
const RAISE_ONE: usize = 15; // {R} sorcery: target creature card from a graveyard, under your control
const THREE_ONE: usize = 16; // 3/1
const DEFS: usize = 17;

const ANOTHER: W4cEntersTest = W4cEntersTest {
    creature: true,
    ..W4cEntersTest::ANOTHER
};

fn anthem(scope: Scope, n: i32) -> Static {
    Static {
        scope,
        your_turn_only: false,
        condition: None,
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: n,
        toughness: n,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

fn gain(n: i32) -> Vec<Effect> {
    vec![Effect::GainLife { who: Who::You, n }]
}

/// "Whenever [`test`], you gain 10 life" on SOURCE, or with no test nothing of this lane at all.
fn defs(test: Option<&'static W4cEntersTest>) -> Vec<CardDef> {
    let k = Keywords::NONE;
    let on = |d: &mut CardDef, when: When, effects: Vec<Effect>| {
        d.triggers.push(Trigger {
            when,
            ability: Ability::new(vec![], effects),
        });
    };
    let mut grower = CardDef::creature("Grower", "{1}{R}", 2, 2, k);
    grower.enters_counters = Some((1, Condition::Always));
    let mut source = CardDef::creature("Source", "{1}{R}", 0, 4, k);
    if let Some(t) = test {
        on(&mut source, When::W4cEnters(t), gain(10));
    }
    let mut lord = CardDef::creature("Lord", "{1}{R}", 1, 1, k);
    lord.statics.push(anthem(Scope::OtherYourCreatures, 1));
    let mut plague = CardDef::creature("Plague", "{1}{R}", 0, 9, k);
    plague.statics.push(anthem(Scope::OpponentsCreatures, -2));
    let mut token = CardDef::creature("Token", "{0}", 1, 1, k);
    token.token = true;
    let all = Effect::ReanimateAll {
        all_graveyards: false,
        max_mana_value: None,
    };
    let make = |n| Effect::CreateToken {
        who: Who::You,
        def: TOKEN,
        n,
    };
    let sorcery = |name: &str, targets: Vec<Filter>, effects: Vec<Effect>| {
        CardDef::spell(name, "{R}", false, Ability::new(targets, effects))
    };
    let mut noticer = CardDef::creature("Noticer", "{1}{R}", 0, 4, k);
    on(&mut noticer, When::AnotherCreatureYouControlEnters, gain(1));
    let mut twice = CardDef::creature("Twice", "{1}{R}", 0, 4, k);
    twice.entering_triggers_again = Some(EntryDoubler::ArtifactOrCreature);
    let mut hush = CardDef::creature("Hush", "{1}{R}", 0, 4, k);
    hush.suppresses_triggers = Some(Suppression::CreaturesEntering);
    let mut chief = CardDef::creature("Chief", "{1}{R}", 2, 2, k);
    chief.types.legendary = true;
    chief.subtypes.push("Elf".into());
    let card = Filter {
        graveyard: Some(true),
        ..Filter::ANY
    };
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{1}{R}", 2, 2, k),
        CardDef::creature("Ogre", "{4}{R}", 5, 5, k),
        grower,
        source,
        lord,
        plague,
        token,
        sorcery("Raise", vec![], vec![all]),
        sorcery("Twins", vec![], vec![make(2)]),
        sorcery(
            "Pumped",
            vec![],
            vec![make(1), Effect::CountersAll { who: Who::You, n: 2 }],
        ),
        noticer,
        twice,
        hush,
        chief,
        sorcery("Raise One", vec![card], vec![Effect::Reanimate(0)]),
        CardDef::creature("Raider", "{2}{R}", 3, 1, k),
    ];
    assert_eq!(v.len(), DEFS);
    v
}

/// Player 0's first main phase on turn 3, twenty Mountains each, every priority stop visible.
fn table(defs: Vec<CardDef>) -> Game {
    let mut g = Game::empty(Arc::new(defs), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..20 {
            g.add_card(p, LAND, Zone::Library);
            g.add_card(p, LAND, Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game(test: &'static W4cEntersTest) -> (Game, ObjId) {
    let mut g = table(defs(Some(test)));
    let s = put(&mut g, 0, SOURCE);
    (g, s)
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Battlefield)
}

fn grave(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Graveyard)
}

/// Casts `def` from player 0's hand (at `target`) and resolves everything. The card, and what happened.
fn cast(g: &mut Game, def: usize, target: Option<ObjId>) -> (ObjId, Vec<Event>) {
    let c = g.add_card(0, def, Zone::Hand);
    let mut events = act(g, Action::Cast(c));
    if let Some(t) = target {
        events.extend(act(g, Action::Target(Target::Object(t))));
    }
    while !g.items.is_empty() {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        events.extend(act(g, Action::PassPriority));
    }
    (c, events)
}

/// `cast`: the card, and the life player 0 gained: 10 for each of the lane's triggers, 1 for each of
/// Noticer's.
fn play(g: &mut Game, def: usize, target: Option<ObjId>) -> (ObjId, i32) {
    let before = g.players[0].life;
    let (c, _) = cast(g, def, target);
    (c, g.players[0].life - before)
}

fn gained(g: &mut Game, def: usize) -> i32 {
    play(g, def, None).1
}

static SMALL: W4cEntersTest = W4cEntersTest {
    power_at_most: Some(2),
    ..ANOTHER
};

#[test]
fn power_is_read_with_counters_and_static_bonuses() {
    // CR 603.6d: as it exists on the battlefield just after it enters.
    let (mut g, _) = game(&SMALL);
    assert_eq!(gained(&mut g, BEAR), 10);
    assert_eq!(gained(&mut g, OGRE), 0);
    assert_eq!(gained(&mut g, GROWER), 0, "a 2/2 that enters as a 3/3");
    put(&mut g, 0, LORD);
    assert_eq!(gained(&mut g, BEAR), 0, "3/3 beside the lord");
    put(&mut g, 1, PLAGUE);
    assert_eq!(gained(&mut g, BEAR), 10, "1/1");
}

#[test]
fn a_creature_that_dies_at_once_still_counts() {
    let (mut g, _) = game(&SMALL);
    put(&mut g, 1, PLAGUE);
    let (c, n) = play(&mut g, THREE_ONE, None);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "1/-1 as it entered");
    assert_eq!(n, 10);
    let (c, n) = play(&mut g, BEAR, None);
    assert_eq!((g.obj(c).zone, n), (Zone::Graveyard, 10));
}

#[test]
fn power_is_read_before_the_next_instruction_and_not_again_later() {
    // The token enters as a 1/1; the counters are the spell's next instruction.
    let (mut g, _) = game(&SMALL);
    assert_eq!(gained(&mut g, PUMPED), 10);
    let token = g.permanents(0).find(|&x| g.is_token(x)).expect("a token");
    assert_eq!(g.power(token), 3);
    // Growing while the trigger is on the stack changes nothing: the test isn't an intervening "if".
    let c = g.add_card(0, BEAR, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.items.len(), 1);
    g.objects[c.0 as usize].counters = 5;
    let life = g.players[0].life;
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.players[0].life, life + 10);
}

#[test]
fn an_opponents_creature_and_the_source_itself_dont_count_as_another_of_yours() {
    let mut g = table(defs(Some(&SMALL)));
    assert_eq!(gained(&mut g, SOURCE), 0, "another");
    let life = g.players[0].life;
    let c = g.add_card(1, BEAR, Zone::Hand);
    g.start_turn(4, 1);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.items.is_empty());
    assert_eq!(g.players[0].life, life);
}

static ELF_OR_ORC: W4cEntersTest = W4cEntersTest {
    subtypes: &["Orc", "Elf"],
    ..ANOTHER
};
static LEGEND: W4cEntersTest = W4cEntersTest {
    legendary: true,
    ..ANOTHER
};
static CHEAP: W4cEntersTest = W4cEntersTest {
    mana_value_at_most: Some(3),
    ..ANOTHER
};
static NONTOKEN: W4cEntersTest = W4cEntersTest {
    nontoken: true,
    ..ANOTHER
};

#[test]
fn types_supertypes_tokens_and_mana_value() {
    for (test, hits) in [
        (&ELF_OR_ORC, [0, 10, 0, 0]),
        (&LEGEND, [0, 10, 0, 0]),
        (&CHEAP, [10, 10, 0, 20]),
        (&NONTOKEN, [10, 10, 10, 0]),
    ] {
        let (mut g, _) = game(test);
        for (def, want) in [BEAR, CHIEF, OGRE, TWINS].into_iter().zip(hits) {
            assert_eq!(gained(&mut g, def), want, "{test:?} and card {def}");
        }
    }
}

static GROUP: W4cEntersTest = W4cEntersTest {
    grouped: true,
    ..SMALL
};
static GROUP_ONCE: W4cEntersTest = W4cEntersTest {
    grouped: true,
    once_each_turn: true,
    ..SMALL
};

#[test]
fn one_or_more_is_once_for_each_group() {
    let (mut g, s) = game(&GROUP);
    for def in [BEAR, OGRE, BEAR, CHIEF] {
        grave(&mut g, 0, def);
    }
    let c = g.add_card(0, RAISE, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    let mine: Vec<i32> = g
        .items
        .iter()
        .filter(|i| i.source == s && matches!(i.kind, StackKind::Trigger(0)))
        .map(|i| i.amount)
        .collect();
    assert_eq!(mine, [3], "one trigger, for the three that are small enough");
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(gained(&mut g, TWINS), 10, "the next group triggers again");
    grave(&mut g, 0, OGRE);
    assert_eq!(gained(&mut g, RAISE), 0, "none of them fits");

    let (mut g, _) = game(&GROUP_ONCE);
    assert_eq!(gained(&mut g, OGRE), 0, "one that doesn't fit doesn't use it up");
    assert_eq!(gained(&mut g, TWINS), 10);
    assert_eq!(gained(&mut g, BEAR), 0, "only once each turn");
}

#[test]
fn permanents_entering_together_see_each_other() {
    // CR 603.6a. The source moves last, first or between the others.
    for order in [[BEAR, BEAR, SOURCE], [SOURCE, BEAR, BEAR], [BEAR, SOURCE, BEAR]] {
        let mut g = table(defs(Some(&SMALL)));
        for def in order {
            grave(&mut g, 0, def);
        }
        assert_eq!(gained(&mut g, RAISE), 20, "{order:?}");
    }
    // A lord entering with them counts, even moved after them.
    let (mut g, _) = game(&SMALL);
    grave(&mut g, 0, BEAR);
    grave(&mut g, 0, LORD);
    assert_eq!(gained(&mut g, RAISE), 10, "the lord itself, not the 3/3");
}

static FROM_ANY: W4cEntersTest = W4cEntersTest {
    whose: W4cEntersWhose::Anyone,
    this: W4cEntersSelf::Always,
    from: W4cEntersFrom::AnyGraveyard,
    ..ANOTHER
};
static FROM_YOURS: W4cEntersTest = W4cEntersTest {
    from: W4cEntersFrom::YourGraveyard,
    ..FROM_ANY
};
static STOLEN: W4cEntersTest = W4cEntersTest {
    opponent_owns: true,
    nonland: true,
    ..W4cEntersTest::ANOTHER
};

#[test]
fn from_a_graveyard_and_whose_it_was() {
    for (test, theirs, mine, own) in [
        (&FROM_ANY, 10, 10, 10),
        (&FROM_YOURS, 0, 10, 10),
        (&STOLEN, 10, 0, 0),
    ] {
        let (mut g, _) = game(test);
        assert_eq!(gained(&mut g, BEAR), 0, "from the stack");
        let c = grave(&mut g, 1, OGRE);
        assert_eq!(play(&mut g, RAISE_ONE, Some(c)).1, theirs, "{test:?}");
        let c = grave(&mut g, 0, OGRE);
        assert_eq!(play(&mut g, RAISE_ONE, Some(c)).1, mine, "{test:?}");
        // The source itself, returning with nobody else's copy of it around.
        let mut g = table(defs(Some(test)));
        let c = grave(&mut g, 0, SOURCE);
        assert_eq!(play(&mut g, RAISE_ONE, Some(c)).1, own, "{test:?}");
    }
}

static FREE: W4cEntersTest = W4cEntersTest {
    this: W4cEntersSelf::Always,
    nontoken: true,
    no_mana_spent: true,
    grouped: true,
    ..ANOTHER
};

#[test]
fn no_mana_spent() {
    let (mut g, _) = game(&FREE);
    assert_eq!(gained(&mut g, BEAR), 0, "paid for");
    assert_eq!(gained(&mut g, TWINS), 0, "tokens");
    let c = grave(&mut g, 0, BEAR);
    assert_eq!(play(&mut g, RAISE_ONE, Some(c)).1, 10, "not cast");
}

#[test]
fn panharmonicon_and_torpor_orb_apply() {
    let (mut g, _) = game(&SMALL);
    put(&mut g, 0, TWICE);
    assert_eq!(gained(&mut g, BEAR), 20);
    assert_eq!(gained(&mut g, OGRE), 0);
    let (mut g, _) = game(&GROUP);
    put(&mut g, 0, TWICE);
    assert_eq!(gained(&mut g, TWINS), 20, "one trigger for the group, twice");
    // The source returning after the others is doubled too.
    let mut g = table(defs(Some(&SMALL)));
    put(&mut g, 0, TWICE);
    grave(&mut g, 0, BEAR);
    grave(&mut g, 0, SOURCE);
    assert_eq!(gained(&mut g, RAISE), 20);

    let (mut g, _) = game(&SMALL);
    put(&mut g, 0, HUSH);
    assert_eq!(gained(&mut g, BEAR), 0);
    let mut g = table(defs(Some(&SMALL)));
    put(&mut g, 1, HUSH);
    grave(&mut g, 0, BEAR);
    grave(&mut g, 0, SOURCE);
    assert_eq!(gained(&mut g, RAISE), 0);
}

/// The sources of the triggers on the stack, bottom first, after BEAR resolves.
fn stack_after_a_bear(g: &mut Game) -> Vec<usize> {
    let c = g.add_card(0, BEAR, Zone::Hand);
    act(g, Action::Cast(c));
    act(g, Action::PassPriority);
    act(g, Action::PassPriority);
    g.items.iter().map(|i| g.obj(i.source).def).collect()
}

#[test]
fn existing_enters_triggers_keep_their_order() {
    // CR 603.3b. Two of the engine's own enters triggers beside one of this lane's: theirs go on the
    // stack as they do without it, in APNAP order, and the lane's after them for the same player.
    let run = |test: Option<&'static W4cEntersTest>, source_first: bool| {
        let mut g = table(defs(test));
        if source_first {
            put(&mut g, 0, SOURCE);
        }
        let ids = [put(&mut g, 0, NOTICER), put(&mut g, 0, NOTICER)];
        if !source_first {
            put(&mut g, 0, SOURCE);
        }
        let defs = stack_after_a_bear(&mut g);
        let order: Vec<usize> = g
            .items
            .iter()
            .filter_map(|i| ids.iter().position(|&x| x == i.source))
            .collect();
        (defs, order)
    };
    for source_first in [true, false] {
        let (plain, before) = run(None, source_first);
        let (with, after) = run(Some(&SMALL), source_first);
        assert_eq!(plain, [NOTICER, NOTICER]);
        assert_eq!(with, [NOTICER, NOTICER, SOURCE]);
        assert_eq!(before, after);
    }
}

#[test]
fn a_game_without_the_lanes_cards_is_untouched() {
    // Every hook of the lane is passed: casts, enters, a group, tokens, two effects, a death. The same
    // plays with a card of the lane in the game whose test nothing passes give the same events.
    static NEVER: W4cEntersTest = W4cEntersTest {
        subtypes: &["Nobody"],
        ..ANOTHER
    };
    let run = |test: Option<&'static W4cEntersTest>| {
        let mut g = table(defs(test));
        put(&mut g, 0, SOURCE);
        put(&mut g, 0, NOTICER);
        grave(&mut g, 0, BEAR);
        grave(&mut g, 0, NOTICER);
        let mut events = Vec::new();
        for def in [RAISE, TWINS, PUMPED] {
            events.push(cast(&mut g, def, None).1);
        }
        put(&mut g, 1, PLAGUE);
        events.push(cast(&mut g, BEAR, None).1);
        assert_eq!(g.w4e.on, test.is_some());
        (events, g.players[0].life, g.battlefield.clone())
    };
    let plain = run(None);
    assert_eq!(plain, run(Some(&NEVER)));
    // Raise 2 (one Noticer saw them), Twins 4, Pumped 2, the Bear that dies 2.
    assert_eq!(plain.1, 20 + 10);
}

#[test]
fn effects() {
    let mut d = defs(Some(&SMALL));
    let that = Filter {
        triggering: true,
        ..Filter::ANY
    };
    d[SOURCE].triggers[0].ability = Ability::new(
        vec![that, Filter::ANY],
        vec![Effect::LaneW4cEnters(W4cEntersEffect::EnteredDealsPower {
            to: 1,
        })],
    );
    d[TWINS].spell = Some(Ability::new(
        vec![Filter::PLAYER, Filter::ANY],
        vec![
            Effect::LaneW4cEnters(W4cEntersEffect::TargetBecomesMonarch(0)),
            Effect::Damage {
                amount: 1,
                kicked: None,
                to: Recipient::Target(1),
            },
        ],
    ));
    let mut g = table(d);
    put(&mut g, 0, SOURCE);
    let c = g.add_card(0, BEAR, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Target(Target::Player(1)));
    // The Bear gets bigger, dies, and still deals the damage: its power as it last was (CR 608.2h).
    g.objects[c.0 as usize].counters = 2;
    g.objects[c.0 as usize].damage = 9;
    let life = g.players[1].life;
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.players[1].life, life - 4);

    let s = g.add_card(0, TWINS, Zone::Hand);
    act(&mut g, Action::Cast(s));
    for _ in 0..2 {
        act(&mut g, Action::Target(Target::Player(1)));
    }
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.monarch.map(|m| m.0), Some(1));
    assert_eq!(g.players[1].life, life - 5);
}
