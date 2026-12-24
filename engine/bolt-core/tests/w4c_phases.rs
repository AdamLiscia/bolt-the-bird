//! Push 4 core, lane phases (src/game/w4c_phases.rs): phasing until something leaves, additional
//! phases, group untaps, tokens for one turn, and that games with older cards only are unchanged.
//! The one-card pieces (Goblin Welder, Magma Opus, Overmaster, soulbond) are in bolt-cards'
//! tests/w4_c_phases.rs.

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, CommanderOptions, Effect, Event, Filter, Game, Keywords,
    ManaCost, ObjId, Pending, Scope, Static, Step, Target, Trigger, Types, W4cPhasesAmount, W4cPhasesEffect,
    W4cPhasesGroup, W4cPhasesPhase, When, Who, Zone,
};

// Cards as the engine had them.
const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {R}
const SOUL: usize = 2; // 1/1 {R}, soulbond
const LEADER: usize = 3; // 3/3 haste {R}, "attacks for the first time each turn": another combat
const MUSE: usize = 4; // untaps your permanents during each other player's untap step
const ZAP: usize = 5; // {R} instant, destroy target creature
const COUNTER: usize = 6; // {R} instant, counter target spell
const COMBAT_MAIN: usize = 7; // {R} Relentless Assault without the untap
const AFTER_SECOND: usize = 8; // {R} World at War without rebound
const PHASE_ALL: usize = 9; // {R} instant, your permanents phase out
const PHASE_ONE: usize = 10; // {R} instant, target creature phases out
const SPLIT: usize = 11; // {R} 3 damage divided among one, two or three creatures
const AURA: usize = 12; // {R} enchanted creature gets +1/+1
const MAKER: usize = 13; // {R} two 2/2 tokens
const BIG: usize = 14; // {4}{R} sorcery, draw a card
const BLAST: usize = 15; // {X}{R} sorcery, draw a card
const RAZE: usize = 16; // {R} instant, destroy target permanent
const CHIEF: usize = 17; // everyone's commander, which nobody can cast
const OLD: usize = 18;

// The lane's own.
const THROTTLE: usize = 18; // {R} two additional combats, attackers untap at each
const SUN: usize = 19; // 1/1, an additional beginning phase after your postcombat main phases
const CELL: usize = 20; // {R} target creature phases out until this leaves, tapped
const VOID: usize = 21; // {R} every creature phases out until this leaves
const MASTERY: usize = 22; // {R} Aura: "{T}: X 1/1 tokens, X is this creature's power; exile them"
const KITE: usize = 23; // noncreature spell: an X/X token, X the mana spent on it; exile it
const SPARK: usize = 24; // the 1/1 token
const DRAGON: usize = 25; // the X/X token
const WARDEN: usize = 26; // untaps your green and/or blue creatures on others' untap steps
const GREEN: usize = 27; // 1/1 {G}

fn permanent() -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        any_permanent: true,
        ..Filter::ANY
    }
}

fn stack_spell() -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        spells: true,
        ..Filter::ANY
    }
}

fn on(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    let ability = Ability::new(targets, effects);
    d.triggers.push(Trigger { when, ability });
}

fn lane(d: &mut CardDef, e: W4cPhasesEffect) -> Effect {
    d.mana_ext.w4c_phases.card = true;
    Effect::LaneW4cPhases(e)
}

fn draw() -> Effect {
    Effect::Draw { who: Who::You, n: 1 }
}

fn old_defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let creature = |name: &str, p, t| CardDef::creature(name, "{R}", p, t, k);
    let spell = |name: &str, instant, targets, effects| {
        CardDef::spell(name, "{R}", instant, Ability::new(targets, effects))
    };
    let mut soul = creature("Soul", 1, 1);
    on(&mut soul, When::Enters, vec![], vec![Effect::SoulbondPairOnEnter]);
    let it = Filter {
        triggering: true,
        ..Filter::CREATURE
    };
    let pair = vec![Effect::SoulbondPairWith(0)];
    on(&mut soul, When::AnotherCreatureYouControlEnters, vec![it], pair);
    let mut leader = CardDef::creature("Leader", "{R}", 3, 3, Keywords::HASTE);
    let again = vec![
        Effect::UntapCreaturesYouControl,
        Effect::AdditionalCombatAfterThisPhase,
    ];
    on(&mut leader, When::AttacksFirstTimeEachTurn, vec![], again);
    let mut muse = creature("Muse", 2, 4);
    muse.untaps_on_others_untap = true;
    let mut split = Ability::new(vec![Filter::CREATURE; 3], vec![Effect::DividedDamage]);
    split.min_targets = Some(1);
    split.divide = 3;
    let mut aura = spell("Aura", false, vec![Filter::CREATURE], vec![]);
    aura.types = Types {
        enchantment: true,
        ..Types::default()
    };
    aura.aura = true;
    aura.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::Attached,
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: k,
        set_colors: None,
        becomes_land: false,
    });
    let bears = Effect::CreateToken {
        who: Who::You,
        def: BEAR,
        n: 2,
    };
    let mut chief = CardDef::creature("Chief", "{W}{W}", 2, 2, k);
    chief.types.legendary = true;
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        creature("Bear", 2, 2),
        soul,
        leader,
        muse,
        spell("Zap", true, vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
        spell("Counter", true, vec![stack_spell()], vec![Effect::Counter(0)]),
        spell(
            "Combat Main",
            false,
            vec![],
            vec![Effect::AdditionalCombatAndMain],
        ),
        spell(
            "After Second",
            false,
            vec![],
            vec![Effect::AdditionalCombatAfterSecondMainUntapAttackers],
        ),
        spell("Phase All", true, vec![], vec![Effect::PhaseOut { all: true }]),
        spell(
            "Phase One",
            true,
            vec![Filter::CREATURE],
            vec![Effect::PhaseOutSlot(0)],
        ),
        CardDef::spell("Split", "{R}", false, split),
        aura,
        spell("Maker", false, vec![], vec![bears]),
        CardDef::spell("Big", "{4}{R}", false, Ability::new(vec![], vec![draw()])),
        CardDef::spell("Blast", "{X}{R}", false, Ability::new(vec![], vec![draw()])),
        spell("Raze", true, vec![permanent()], vec![Effect::Destroy(0)]),
        chief,
    ];
    assert_eq!(v.len(), OLD);
    v
}

/// The Aura's permanent type, for the lane's enchantments.
fn enchantment(name: &str) -> CardDef {
    let mut d = old_defs().swap_remove(AURA);
    d.name = name.to_string();
    d.aura = false;
    d.statics.clear();
    d.spell = None;
    d
}

fn defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let mut v = old_defs();
    let mut d = CardDef::spell("Throttle", "{R}", false, Ability::new(vec![], vec![]));
    let phases = lane(
        &mut d,
        W4cPhasesEffect::AdditionalPhases {
            phase: W4cPhasesPhase::Combat,
            n: 2,
        },
    );
    let each = lane(&mut d, W4cPhasesEffect::EachCombatThisTurn { trigger: 0 });
    let untap = lane(&mut d, W4cPhasesEffect::UntapCreaturesThatAttacked);
    d.spell = Some(Ability::new(vec![], vec![phases, each]));
    on(&mut d, When::Never, vec![], vec![untap]);
    v.push(d);

    let mut d = CardDef::creature("Sun", "{R}", 1, 1, k);
    let e = lane(
        &mut d,
        W4cPhasesEffect::AdditionalPhases {
            phase: W4cPhasesPhase::Beginning,
            n: 1,
        },
    );
    on(&mut d, When::PostcombatMainYourTurn, vec![], vec![e]);
    v.push(d);

    let mut d = enchantment("Cell");
    let e = lane(
        &mut d,
        W4cPhasesEffect::PhaseOutUntilSourceLeaves {
            slot: 0,
            tapped: true,
        },
    );
    on(&mut d, When::Enters, vec![Filter::CREATURE], vec![e]);
    v.push(d);

    let mut d = enchantment("Void");
    let e = lane(
        &mut d,
        W4cPhasesEffect::UntapAndPhaseOutAllCreaturesUntilSourceLeaves,
    );
    on(&mut d, When::Enters, vec![], vec![e]);
    v.push(d);

    let mut d = enchantment("Mastery");
    d.aura = true;
    d.spell = Some(Ability::new(vec![Filter::CREATURE], vec![]));
    d.mana_ext.w4c_phases.remembers_attached = true;
    let make = W4cPhasesEffect::TokensExiledNextEnd {
        def: SPARK,
        n: W4cPhasesAmount::GrantedToPower,
        xx: None,
        trigger: 0,
    };
    let e = lane(&mut d, make);
    d.activated.push(Activated {
        mana: ManaCost::default(),
        tap_attached: true,
        granted_to_attached: true,
        ability: Ability::new(vec![], vec![e]),
        ..Activated::default()
    });
    let e = lane(&mut d, W4cPhasesEffect::ExileNotedTokens);
    on(&mut d, When::Never, vec![], vec![e]);
    v.push(d);

    let mut d = CardDef::creature("Kite", "{R}", 4, 4, k);
    let make = W4cPhasesEffect::TokensExiledNextEnd {
        def: DRAGON,
        n: W4cPhasesAmount::Fixed(1),
        xx: Some(W4cPhasesAmount::ManaSpentOnTriggeringSpell),
        trigger: 1,
    };
    let e = lane(&mut d, make);
    // Not `YouCastNoncreature`, which doesn't say which spell it was.
    on(&mut d, When::YouCastNoncreatureMvAtLeast(0), vec![], vec![e]);
    let e = lane(&mut d, W4cPhasesEffect::ExileNotedTokens);
    on(&mut d, When::Never, vec![], vec![e]);
    v.push(d);

    v.push(CardDef::creature("Spark", "{0}", 1, 1, Keywords::HASTE));
    v.push(CardDef::creature("Dragon", "{0}", 0, 0, Keywords::HASTE));

    let mut d = CardDef::creature("Warden", "{R}", 2, 2, k);
    d.mana_ext.w4c_phases.card = true;
    d.mana_ext.w4c_phases.others_untap = Some(W4cPhasesGroup::YourGreenOrBlueCreatures);
    v.push(d);
    v.push(CardDef::creature("Green", "{G}", 1, 1, k));
    assert_eq!(v.len(), GREEN + 1);
    v
}

/// An `n`-seat game at player 0's main phase, turn 3, `lands` Mountains each.
fn game_of(defs: Vec<CardDef>, n: usize, lands: usize, seed: u64) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n).map(|_| &[CHIEF][..]).collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &chiefs, options, seed, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    for p in 0..n {
        for _ in 0..lands {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game(n: usize) -> Game {
    game_of(defs(), n, 12, 7)
}

fn act(g: &mut Game, a: Action) -> Vec<Event> {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()))
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// One step of a player who attacks and blocks with nothing and answers with the first legal action.
fn idle(g: &mut Game) {
    let a = match g.pending {
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        Pending::Priority(_) => Action::PassPriority,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        idle(g);
    }
}

fn settle(g: &mut Game) {
    until(g, |g| {
        g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

/// Player 0 casts `def` from hand at `targets`; it and what it triggers resolve.
fn play(g: &mut Game, def: usize, targets: &[ObjId]) -> ObjId {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    for &t in targets {
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(g, Action::PassPriority);
        }
        act(g, Action::Target(Target::Object(t)));
    }
    settle(g);
    c
}

fn on_field(g: &Game, x: ObjId) -> bool {
    g.battlefield.contains(&x)
}

fn count(g: &Game, def: usize) -> usize {
    g.battlefield.iter().filter(|&&x| g.obj(x).def == def).count()
}

/// The phases from here to the end of this turn, shown by a step of each with a priority stop; `each`
/// is called once as each step begins.
fn phases(g: &mut Game, mut each: impl FnMut(&mut Game)) -> Vec<Step> {
    let turn = g.turn;
    let mut v = vec![g.step];
    while g.turn == turn {
        let before = g.step;
        idle(g);
        if g.turn == turn && g.step != before {
            v.push(g.step);
            each(g);
        }
    }
    v.retain(|s| {
        matches!(
            s,
            Step::Upkeep | Step::Main1 | Step::BeginCombat | Step::Main2 | Step::End
        )
    });
    v
}

const U: Step = Step::Upkeep;
const C: Step = Step::BeginCombat;
const M1: Step = Step::Main1;
const M2: Step = Step::Main2;
const E: Step = Step::End;

// ---- Additional phases ----

#[test]
fn phases_of_two_sources_come_newest_first() {
    // CR 500.8. Each older effect with two additional combats, resolving in either order.
    for n in [2, 4] {
        for (order, want) in [
            (vec![THROTTLE, THROTTLE], vec![M1, C, C, C, C, C, M2, E]),
            (vec![THROTTLE, COMBAT_MAIN], vec![M1, C, M2, C, C, C, M2, E]),
            (vec![COMBAT_MAIN, THROTTLE], vec![M1, C, C, C, M2, C, M2, E]),
            (
                vec![COMBAT_MAIN, THROTTLE, COMBAT_MAIN],
                vec![M1, C, M2, C, C, C, M2, C, M2, E],
            ),
            // After the second main phase, not this one.
            (vec![AFTER_SECOND, THROTTLE], vec![M1, C, C, C, M2, C, M2, E]),
            (vec![THROTTLE, AFTER_SECOND], vec![M1, C, C, C, M2, C, M2, E]),
        ] {
            let mut g = game(n);
            for &d in &order {
                play(&mut g, d, &[]);
            }
            assert_eq!(phases(&mut g, |_| {}), want, "{n} seats, {order:?}");
            assert_eq!((g.turn, g.active), (4, 1));
            assert_eq!(
                phases(&mut g, |_| {}).last(),
                Some(&E),
                "the next turn is a plain one"
            );
        }
    }
}

#[test]
fn phases_added_in_the_second_main_phase() {
    for n in [2, 4] {
        for (order, want) in [
            (vec![THROTTLE], vec![M2, C, C, E]),
            (vec![THROTTLE, COMBAT_MAIN], vec![M2, C, M2, C, C, E]),
            (vec![COMBAT_MAIN, THROTTLE], vec![M2, C, C, C, M2, E]),
            (vec![AFTER_SECOND, THROTTLE], vec![M2, C, C, C, M2, E]),
            (vec![THROTTLE, AFTER_SECOND], vec![M2, C, M2, C, C, E]),
        ] {
            let mut g = game(n);
            until(&mut g, |g| g.step == M2);
            for &d in &order {
                play(&mut g, d, &[]);
            }
            assert_eq!(phases(&mut g, |_| {}), want, "{n} seats, {order:?}");
        }
    }
}

#[test]
fn a_combat_after_this_phase_comes_before_the_waiting_ones() {
    for n in [2, 4] {
        let mut g = game(n);
        let leader = put(&mut g, 0, LEADER);
        play(&mut g, THROTTLE, &[]);
        until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let a = if n > 2 {
            Action::AttackPlayer(leader, 2)
        } else {
            Action::Attack(leader)
        };
        act(&mut g, a);
        act(&mut g, Action::FinishAttacks);
        assert_eq!(phases(&mut g, |_| {}), [C, C, C, M2, E]);
        assert!(g.obj(leader).zone == Zone::Battlefield);
    }
}

#[test]
fn an_additional_beginning_phase_untaps_upkeeps_and_draws() {
    for n in [2, 4] {
        let mut g = game(n);
        put(&mut g, 0, SUN);
        until(&mut g, |g| g.step == M2);
        let (cards, others) = (g.players[0].hand.len(), g.players[1].hand.len());
        g.players[0].lands_played = 1;
        let land = g.permanents(0).next().unwrap();
        g.objects[land.0 as usize].tapped = true;
        assert_eq!(phases(&mut g, |g| assert_eq!(g.active, 0)), [M2, U, E]);
        assert_eq!(g.players[0].hand.len(), cards + 1);
        assert_eq!(g.players[1].hand.len(), others, "nobody else draws");
        assert!(!g.obj(land).tapped);
        assert_eq!((g.turn, g.active), (4, 1));
    }
}

#[test]
fn two_additional_beginning_phases_and_an_additional_main_phase() {
    for n in [2, 4] {
        let mut g = game(n);
        put(&mut g, 0, SUN);
        put(&mut g, 0, SUN);
        play(&mut g, COMBAT_MAIN, &[]);
        // Both main phases are postcombat ones: each gets both.
        assert_eq!(phases(&mut g, |_| {}), [M1, C, M2, U, U, C, M2, U, U, E]);
    }
}

#[test]
fn a_beginning_phase_keeps_the_land_drop() {
    let mut g = game(2);
    put(&mut g, 0, SUN);
    play(&mut g, AFTER_SECOND, &[]);
    let first = g.add_card(0, MOUNTAIN, Zone::Hand);
    let second = g.add_card(0, MOUNTAIN, Zone::Hand);
    act(&mut g, Action::PlayLand(first));
    until(&mut g, |g| g.step == U);
    assert_eq!(g.turn, 3);
    until(&mut g, |g| g.step == M2);
    settle(&mut g);
    assert_eq!(g.step, M2);
    assert_eq!(g.turn, 3);
    assert!(!g.legal_actions().contains(&Action::PlayLand(second)), "CR 305.2");
}

// ---- Phasing ----

#[test]
fn held_permanents_keep_everything_and_come_back_with_the_source_gone() {
    for n in [2, 4] {
        let far = n / 2;
        let mut g = game(n);
        let bear = put(&mut g, far, BEAR);
        play(&mut g, AURA, &[bear]);
        g.objects[bear.0 as usize].counters = 1;
        g.objects[bear.0 as usize].damage = 2;
        let zcc = g.obj(bear).zcc;
        let cell = play(&mut g, CELL, &[bear]);
        assert!(g.phased_out_now(bear));
        assert_eq!((count(&g, AURA), g.creatures(far).count()), (0, 0));
        until(&mut g, |g| g.turn == 3 + 2 * n as u32 && g.step == M1);
        assert!(g.phased_out_now(bear), "through its controller's untap steps");
        play(&mut g, RAZE, &[cell]);
        assert!(on_field(&g, bear) && g.obj(bear).tapped);
        assert_eq!((g.obj(bear).zcc, g.obj(bear).damage), (zcc, 0), "CR 514.2");
        assert_eq!((g.power(bear), count(&g, AURA)), (4, 1));
        assert!(g.w4cphases.held.is_empty());
        // Back to usual: it untaps in its controller's next untap step.
        until(&mut g, |g| g.active == far && g.step == M1);
        assert!(!g.obj(bear).tapped);
    }
}

#[test]
fn damage_stays_within_the_turn() {
    let mut g = game(2);
    let bear = put(&mut g, 1, BEAR);
    let cell = play(&mut g, CELL, &[bear]);
    g.objects[bear.0 as usize].damage = 1;
    play(&mut g, RAZE, &[cell]);
    assert_eq!(g.obj(bear).damage, 1);
}

#[test]
fn phasing_out_and_in_triggers_nothing() {
    let mut g = game(2);
    let soul = put(&mut g, 0, SOUL); // "whenever another creature you control enters"
    let bear = put(&mut g, 0, BEAR);
    let cell = play(&mut g, CELL, &[bear]);
    let raze = g.add_card(0, RAZE, Zone::Hand);
    act(&mut g, Action::Cast(raze));
    act(&mut g, Action::Target(Target::Object(cell)));
    let mut events = Vec::new();
    while !g.items.is_empty() {
        events.extend(act(&mut g, Action::PassPriority));
    }
    assert!(on_field(&g, bear) && on_field(&g, soul));
    assert!(!events.iter().any(|e| matches!(e, Event::Triggered { .. })));
}

#[test]
fn a_source_gone_first_phases_nothing_out() {
    // CR 610.4a: the duration ended before it began.
    for def in [CELL, VOID] {
        let mut g = game(2);
        let bear = put(&mut g, 1, BEAR);
        let c = g.add_card(0, def, Zone::Hand);
        act(&mut g, Action::Cast(c));
        until(&mut g, |g| {
            on_field(g, c) && (matches!(g.pending, Pending::ChooseTarget(_)) || !g.items.is_empty())
        });
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::Target(Target::Object(bear)));
        }
        play(&mut g, RAZE, &[c]);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert!(on_field(&g, bear) && !g.obj(bear).tapped);
        assert!(g.phased_out.is_empty() && g.w4cphases.held.is_empty());
    }
}

#[test]
fn a_source_that_phases_out_still_holds() {
    for def in [CELL, VOID] {
        let mut g = game(2);
        let bear = put(&mut g, 1, BEAR);
        let targets = [bear];
        let c = play(&mut g, def, if def == CELL { &targets[..] } else { &[] });
        play(&mut g, PHASE_ALL, &[]);
        assert!(g.phased_out_now(c) && g.phased_out_now(bear));
        until(&mut g, |g| g.turn == 5 && g.step == M1);
        assert!(on_field(&g, c) && g.phased_out_now(bear));
        play(&mut g, RAZE, &[c]);
        assert!(on_field(&g, bear));
        assert_eq!(g.obj(bear).tapped, def == CELL);
    }
}

#[test]
fn two_sources_hold_their_own() {
    let mut g = game(2);
    let (a, b) = (put(&mut g, 1, BEAR), put(&mut g, 1, BEAR));
    let cell = play(&mut g, CELL, &[a]);
    let void = play(&mut g, VOID, &[]);
    assert!(g.phased_out_now(a) && g.phased_out_now(b));
    play(&mut g, RAZE, &[cell]);
    assert!(on_field(&g, a) && g.phased_out_now(b));
    play(&mut g, RAZE, &[void]);
    assert!(on_field(&g, b) && !g.obj(b).tapped);
}

// ---- Untapping ----

#[test]
fn a_group_untaps_in_each_other_players_untap_step() {
    for n in [2, 4] {
        let mut g = game(n);
        put(&mut g, 0, WARDEN);
        let (green, bear) = (put(&mut g, 0, GREEN), put(&mut g, 0, BEAR));
        let theirs = put(&mut g, n - 1, GREEN);
        for k in 1..n {
            for x in [green, bear, theirs] {
                g.objects[x.0 as usize].tapped = true;
            }
            until(&mut g, |g| g.active == k && g.step == M1);
            assert!(!g.obj(green).tapped && g.obj(bear).tapped);
            assert_eq!(g.obj(theirs).tapped, k != n - 1, "only yours");
        }
    }
}

// ---- Tokens for one turn ----

#[test]
fn tokens_are_exiled_by_a_trigger_at_the_next_end_step() {
    for n in [2, 4] {
        let mut g = game(n);
        let bear = put(&mut g, 0, BEAR);
        let aura = play(&mut g, MASTERY, &[bear]);
        g.objects[bear.0 as usize].counters = 1;
        act(&mut g, Action::Activate(aura, 0));
        assert!(g.obj(bear).tapped);
        settle(&mut g);
        assert_eq!(count(&g, SPARK), 3, "its power");
        until(&mut g, |g| g.step == E);
        assert_eq!(
            (g.turn, g.items.len(), count(&g, SPARK)),
            (3, 1, 3),
            "on the stack"
        );
        settle(&mut g);
        assert_eq!(count(&g, SPARK), 0);
        // In another player's turn: that turn's end step.
        until(&mut g, |g| {
            g.turn == 4 && g.step == M1 && g.pending == Pending::Priority(1)
        });
        g.objects[bear.0 as usize].tapped = false;
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Activate(aura, 0));
        settle(&mut g);
        assert_eq!(count(&g, SPARK), 3);
        until(&mut g, |g| g.turn == 5);
        assert_eq!(count(&g, SPARK), 0);
    }
}

#[test]
fn tokens_made_during_an_end_step_wait_for_the_next() {
    let mut g = game(2);
    let bear = put(&mut g, 0, BEAR);
    let aura = play(&mut g, MASTERY, &[bear]);
    until(&mut g, |g| g.step == E && g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(aura, 0));
    settle(&mut g);
    until(&mut g, |g| g.turn == 4 && g.step == M2);
    assert_eq!(count(&g, SPARK), 2);
    until(&mut g, |g| g.turn == 5);
    assert_eq!(count(&g, SPARK), 0);
}

#[test]
fn a_token_phased_out_then_is_kept() {
    let mut g = game(2);
    let bear = put(&mut g, 0, BEAR);
    let aura = play(&mut g, MASTERY, &[bear]);
    act(&mut g, Action::Activate(aura, 0));
    settle(&mut g);
    let spark = *g.battlefield.iter().find(|&&x| g.obj(x).def == SPARK).unwrap();
    play(&mut g, PHASE_ONE, &[spark]);
    until(&mut g, |g| g.turn == 6);
    assert_eq!(count(&g, SPARK), 1, "the trigger is used up (CR 603.7b)");
}

#[test]
fn the_granted_ability_uses_the_last_power() {
    // CR 608.2h: the creature and the Aura are gone as it resolves.
    let mut g = game(2);
    let bear = put(&mut g, 0, BEAR);
    let aura = play(&mut g, MASTERY, &[bear]);
    g.objects[bear.0 as usize].counters = 2;
    act(&mut g, Action::Activate(aura, 0));
    play(&mut g, ZAP, &[bear]);
    assert_eq!(g.obj(aura).zone, Zone::Graveyard);
    assert_eq!(count(&g, SPARK), 4);
    until(&mut g, |g| g.turn == 4);
    assert_eq!(count(&g, SPARK), 0);
}

#[test]
fn a_token_as_big_as_the_mana_spent() {
    let mut g = game(2);
    put(&mut g, 0, KITE);
    let size = |g: &Game| {
        let v: Vec<_> = g
            .battlefield
            .iter()
            .filter(|&&x| g.obj(x).def == DRAGON)
            .collect();
        v.into_iter()
            .map(|&x| (g.power(x), g.toughness(x)))
            .collect::<Vec<_>>()
    };
    play(&mut g, BIG, &[]);
    assert_eq!(size(&g), [(5, 5)]);
    let blast = g.add_card(0, BLAST, Zone::Hand);
    act(&mut g, Action::CastX(blast, 3));
    settle(&mut g);
    assert_eq!(size(&g), [(5, 5), (4, 4)]);
    // A creature spell: none.
    play(&mut g, BEAR, &[]);
    assert_eq!(size(&g).len(), 2);
    until(&mut g, |g| g.turn == 4);
    assert!(size(&g).is_empty());
}

// ---- Games with older cards only ----

#[test]
fn only_a_lane_card_turns_the_hooks_on() {
    for def in 0..=GREEN {
        let mut g = game(2);
        assert!(!g.w4cphases.on);
        g.add_card(1, def, Zone::Library);
        let lane = (OLD..=KITE).contains(&def) || def == WARDEN;
        assert_eq!(g.w4cphases.on, lane, "{}", g.defs[def].name);
    }
}

/// Every hook in existing code, with older cards at each: the same random games with the hooks off
/// and on, comparing every offer (content and order), event, step and board. The hooks: phasing out,
/// leaving the battlefield, divided damage (offers and the last share), target filters, paying,
/// attacking, casting, ending a step, a new turn, others' untap steps, the beginning of combat, and
/// the end step.
#[test]
fn older_cards_play_the_same_at_every_hook() {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for seed in 0..60u64 {
        let n = if seed % 2 == 0 { 2 } else { 4 };
        let mut a = game_of(old_defs(), n, 8, seed);
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut roll = |k: usize| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 11) as usize % k
        };
        // A paired creature phasing out is left out (no Soul with the phasing cards): with a lane
        // card in the game it's unpaired, as CR 702.95e says, and otherwise it isn't.
        let phasing = seed % 4 < 2;
        for p in 0..n {
            for def in [BEAR, LEADER, MUSE] {
                put(&mut a, p, def);
            }
            for _ in 0..9 {
                let def = BEAR + roll(RAZE - BEAR + 1);
                let def = match (def, phasing) {
                    (SOUL, true) => PHASE_ONE,
                    (PHASE_ALL | PHASE_ONE, false) => SOUL,
                    _ => def,
                };
                a.add_card(p, def, Zone::Hand);
            }
        }
        let mut b = a.clone();
        b.w4cphases.on = true;
        for step in 0..700 {
            if a.is_over() {
                break;
            }
            let legal = a.legal_actions();
            assert_eq!(legal, b.legal_actions(), "seed {seed}");
            // Half the time on with the turn, so games get past the first one.
            let on = [Action::FinishAttacks, Action::FinishBlocks, Action::PassPriority]
                .into_iter()
                .find(|x| legal.contains(x))
                .filter(|_| roll(2) == 0);
            let act_ = on.unwrap_or_else(|| legal[roll(legal.len())]);
            if matches!(a.pending, Pending::Divide(_)) {
                seen.insert("divided");
            }
            let (ea, eb) = (act(&mut a, act_), act(&mut b, act_));
            assert_eq!(format!("{ea:?}"), format!("{eb:?}"), "seed {seed}");
            assert_eq!(
                (a.turn, a.step, &a.battlefield, &a.phased_out),
                (b.turn, b.step, &b.battlefield, &b.phased_out),
                "seed {seed}"
            );
            if step % 20 == 0 {
                assert_eq!(
                    format!("{:?}", a.objects),
                    format!("{:?}", b.objects),
                    "seed {seed}"
                );
            }
            if !a.phased_out.is_empty() {
                seen.insert("phased out");
            }
            if a.battlefield.iter().any(|&x| a.paired_partner(x).is_some()) {
                seen.insert("paired");
            }
            if a.combats_this_turn > 1 {
                seen.insert("additional combat");
            }
            if a.battlefield.iter().any(|&x| a.obj(x).def == AURA) {
                seen.insert("aura");
            }
            for (i, e) in ea.iter().enumerate() {
                match e {
                    Event::Moved { card, from, .. } if *from == Zone::Battlefield => {
                        seen.insert(if a.obj(*card).def == AURA {
                            "aura left"
                        } else {
                            "left"
                        });
                    }
                    Event::TurnBegan { .. } if i > 0 || a.turn > 3 => {
                        seen.insert("new turn");
                    }
                    Event::Cast { .. } => {
                        seen.insert("cast");
                    }
                    _ => {}
                }
            }
        }
    }
    let want = [
        "additional combat",
        "aura",
        "aura left",
        "cast",
        "divided",
        "left",
        "new turn",
        "paired",
        "phased out",
    ];
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        want,
        "every hook was reached"
    );
}
