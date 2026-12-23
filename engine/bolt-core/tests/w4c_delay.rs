//! Push 4 core, lane delay (src/game/w4c_delay.rs): delayed triggers that know the creature, player and
//! amount they're about, how long they last, and that games with older cards only are unchanged. The
//! cards, and the four hooks in game/gr_pd.rs, are in bolt-cards' tests/w4_c_delay.rs.

use std::collections::BTreeSet;
use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, CommanderOptions, Effect, Event, Filter, Game, Keywords,
    ManaCost, ObjId, Pending, Step, Target, Trigger, W4cDelayBy, W4cDelayEffect, W4cDelayTo, W4cDelayUntil,
    W4cDelayWhen, When, Who, Zone,
};

// Cards as the engine had them.
const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {R}
const FROG: usize = 2; // 1/1 {R} Salamander
const ZAP: usize = 3; // {R} instant, destroy target creature
const BLINK: usize = 4; // {R} instant, exile target creature, then return it
const WIPE: usize = 5; // {R} sorcery, destroy all creatures
const MAKER: usize = 6; // {R} two Bear tokens
const RAISE: usize = 7; // {R} instant, target creature card in a graveyard to the battlefield
const BIG: usize = 8; // {4}{R} sorcery, draw a card
const BLAST: usize = 9; // {X}{R} instant, draw a card
const WALKER: usize = 10; // a planeswalker, loyalty 5
const GEAR: usize = 11; // {1}{R} Equipment-like: attached by the tests, no abilities
const CHIEF: usize = 12; // everyone's commander, which nobody can cast
const OLD: usize = 13;

// The lane's own, each {R} and an instant unless it says.
const AVENGE: usize = 13; // when target creature dies this turn, return that card under your control
const THORNS: usize = 14; // until end of turn, a creature dealing combat damage to you is destroyed
const VIGIL: usize = 15; // the same until your next turn
const RUSH: usize = 16; // target creature: whenever it attacks the monarch this turn, flying
const ECHO: usize = 17; // whenever a Salamander hits a player, that much to target creature of theirs
const LOOT: usize = 18; // your creatures exile the top card of whoever they hit
const HASTEN: usize = 19; // the next spell has flash; when you next cast one, X counters on a creature
const LATER: usize = 20; // sorcery-speed or not: at the next end step, return target graveyard creature
const BRAND: usize = 21; // creature 2/2, "{0}: until end of turn, whenever this hits an opponent, draw"
const COUNT: usize = 22;

fn on(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    let ability = Ability::new(targets, effects);
    d.triggers.push(Trigger { when, ability });
}

fn lane(d: &mut CardDef, e: W4cDelayEffect) -> Effect {
    d.mana_ext.w4c_delay.card = true;
    Effect::LaneW4cDelay(e)
}

fn draw() -> Effect {
    Effect::Draw { who: Who::You, n: 1 }
}

/// A creature card in any graveyard, or as a delayed trigger's first slot, "that card".
fn dead(triggering: bool) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(!triggering),
        triggering,
        ..Filter::ANY
    }
}

fn old_defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let spell = |name: &str, instant, targets, effects| {
        CardDef::spell(name, "{R}", instant, Ability::new(targets, effects))
    };
    let mut frog = CardDef::creature("Frog", "{R}", 1, 1, k);
    frog.subtypes = vec!["Salamander".to_string()];
    let bears = Effect::CreateToken {
        who: Who::You,
        def: BEAR,
        n: 2,
    };
    let mut walker = CardDef::creature("Walker", "{R}", 0, 0, k);
    walker.types.creature = false;
    walker.types.planeswalker = true;
    walker.loyalty = Some(5);
    let mut gear = CardDef::creature("Gear", "{1}{R}", 0, 0, k);
    gear.types.creature = false;
    gear.types.artifact = true;
    gear.subtypes = vec!["Equipment".to_string()];
    let mut chief = CardDef::creature("Chief", "{W}{W}", 2, 2, k);
    chief.types.legendary = true;
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{R}", 2, 2, k),
        frog,
        spell("Zap", true, vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
        spell(
            "Blink",
            true,
            vec![Filter::CREATURE],
            vec![Effect::BlinkSlotToOwner(0)],
        ),
        spell("Wipe", false, vec![], vec![Effect::DestroyAllCreatures]),
        spell("Maker", false, vec![], vec![bears]),
        spell("Raise", true, vec![dead(false)], vec![Effect::Reanimate(0)]),
        CardDef::spell("Big", "{4}{R}", false, Ability::new(vec![], vec![draw()])),
        CardDef::spell("Blast", "{X}{R}", true, Ability::new(vec![], vec![draw()])),
        walker,
        gear,
        chief,
    ];
    assert_eq!(v.len(), OLD);
    v
}

/// An instant for {R} whose effect sets up its trigger 0.
fn delayed(
    name: &str,
    targets: Vec<Filter>,
    when: W4cDelayWhen,
    until: W4cDelayUntil,
    ability: Ability,
) -> CardDef {
    let mut d = CardDef::spell(name, "{R}", true, Ability::new(vec![], vec![]));
    let e = W4cDelayEffect::DelayedTrigger {
        when,
        until,
        trigger: 0,
    };
    let e = lane(&mut d, e);
    d.spell = Some(Ability::new(targets, vec![e]));
    d.triggers.push(Trigger {
        when: When::Never,
        ability,
    });
    d
}

fn defs() -> Vec<CardDef> {
    use W4cDelayEffect as E;
    let this_turn = W4cDelayUntil::EndOfTurn;
    let creature = Filter::CREATURE;
    let plain = |e| Ability::new(vec![], vec![Effect::LaneW4cDelay(e)]);
    let mut v = old_defs();
    v.push(delayed(
        "Avenge",
        vec![creature],
        W4cDelayWhen::SlotDies(0),
        this_turn,
        Ability::new(vec![dead(true)], vec![Effect::Reanimate(0)]),
    ));
    let hits_you = W4cDelayWhen::CombatDamage {
        by: W4cDelayBy::AnyCreature,
        to: W4cDelayTo::You,
    };
    let destroy = plain(E::DestroyThatCreature);
    v.push(delayed("Thorns", vec![], hits_you, this_turn, destroy.clone()));
    v.push(delayed(
        "Vigil",
        vec![],
        hits_you,
        W4cDelayUntil::YourNextTurn,
        destroy,
    ));
    let it = Filter {
        triggering: true,
        ..creature
    };
    let flying = Effect::Grant {
        slot: 0,
        keywords: Keywords::FLYING,
    };
    v.push(delayed(
        "Rush",
        vec![creature],
        W4cDelayWhen::SlotAttacksMonarch(0),
        this_turn,
        Ability::new(vec![it], vec![flying]),
    ));
    let theirs = Filter {
        lppa_about_controls: true,
        ..creature
    };
    let hit = Effect::LaneW4cDelay(E::ThatCreatureDealsAmountToSlot(0));
    v.push(delayed(
        "Echo",
        vec![],
        W4cDelayWhen::CombatDamage {
            by: W4cDelayBy::AnySubtype("Salamander"),
            to: W4cDelayTo::AnyPlayer,
        },
        this_turn,
        Ability::new(vec![theirs], vec![hit]),
    ));

    let mut d = CardDef::spell("Loot", "{R}", true, Ability::new(vec![], vec![]));
    let e = lane(&mut d, E::DelayedGrantToYourCreatures { trigger: 0 });
    d.spell = Some(Ability::new(vec![], vec![e]));
    d.triggers.push(Trigger {
        when: When::Never,
        ability: plain(E::ExileTopOfThatPlayersLibraryToPlay),
    });
    v.push(d);

    let mut counters = Ability::new(vec![creature], vec![Effect::CountersAmount(0)]);
    counters.min_targets = Some(0);
    let next = W4cDelayWhen::YouNextCastSpell;
    let mut d = delayed("Hasten", vec![], next, this_turn, counters);
    let flash = lane(&mut d, E::NextSpellHasFlash);
    d.spell.as_mut().expect("a spell").effects.push(flash);
    v.push(d);

    let mut d = CardDef::spell("Later", "{R}", true, Ability::new(vec![], vec![]));
    let e = lane(&mut d, E::DelayedNextEndStep { slot: 0, trigger: 0 });
    d.spell = Some(Ability::new(vec![dead(false)], vec![e]));
    on(
        &mut d,
        When::Never,
        vec![dead(true)],
        vec![Effect::ReanimateUnderOwner(0)],
    );
    v.push(d);

    let mut d = CardDef::creature("Brand", "{R}", 2, 2, Keywords::NONE);
    let hits = W4cDelayEffect::DelayedTrigger {
        when: W4cDelayWhen::CombatDamage {
            by: W4cDelayBy::This,
            to: W4cDelayTo::Opponent,
        },
        until: this_turn,
        trigger: 0,
    };
    let e = lane(&mut d, hits);
    d.activated.push(Activated {
        mana: ManaCost::default(),
        ability: Ability::new(vec![], vec![e]),
        ..Activated::default()
    });
    on(&mut d, When::Never, vec![], vec![draw()]);
    v.push(d);

    assert_eq!(v.len(), COUNT);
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

/// The player with priority casts `def` from hand at `targets`; nothing resolves yet.
fn cast(g: &mut Game, def: usize, targets: &[ObjId]) -> ObjId {
    let Pending::Priority(p) = g.pending else {
        panic!("{:?}", g.pending)
    };
    let c = g.add_card(p, def, Zone::Hand);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(Target::Object(t)));
    }
    c
}

/// The same, and everything resolves.
fn play(g: &mut Game, def: usize, targets: &[ObjId]) -> ObjId {
    let c = cast(g, def, targets);
    settle(g);
    c
}

/// The top entry of the stack resolves.
fn resolve_one(g: &mut Game) {
    let n = g.items.len();
    until(g, |g| g.items.len() < n);
}

fn alive(g: &Game, x: ObjId) -> bool {
    g.battlefield.contains(&x)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

/// The active player attacks: each creature at its player.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    until(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The same, on to the second main phase.
fn fight(g: &mut Game, attackers: &[(ObjId, usize)]) {
    attack(g, attackers);
    until(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn main_of(g: &mut Game, turn: u32) {
    until(g, |g| {
        g.turn == turn && g.step == Step::Main1 && g.items.is_empty()
    });
}

// ---- "When that creature dies this turn" ----

#[test]
fn a_dead_creature_comes_back_once_for_whoever_cast_it() {
    for n in [2, 4] {
        let mut g = game(n);
        let q = n / 2;
        let (bear, other) = (put(&mut g, q, BEAR), put(&mut g, q, BEAR));
        play(&mut g, AVENGE, &[bear]);
        play(&mut g, ZAP, &[other]);
        assert!(!alive(&g, other), "not that creature");
        play(&mut g, ZAP, &[bear]);
        assert!(alive(&g, bear));
        assert_eq!((g.obj(bear).controller, g.obj(bear).owner), (0, q));
        play(&mut g, ZAP, &[bear]);
        assert!(!alive(&g, bear), "a new object since (CR 400.7)");
    }
}

#[test]
fn only_that_same_object_is_watched() {
    let mut g = game(2);
    let bear = put(&mut g, 1, BEAR);
    play(&mut g, AVENGE, &[bear]);
    play(&mut g, BLINK, &[bear]);
    play(&mut g, ZAP, &[bear]);
    assert!(!alive(&g, bear));
}

#[test]
fn a_noncreature_by_then_still_counts() {
    // CR 603.7c: the ability still finds the object after it stops being a creature.
    let mut g = game(2);
    let bear = put(&mut g, 1, BEAR);
    play(&mut g, AVENGE, &[bear]);
    let mut d = (*g.defs).clone();
    d[BEAR].types.creature = false;
    d[BEAR].types.artifact = true;
    d[ZAP].spell.as_mut().expect("a spell").targets[0].any_permanent = true;
    g.defs = Arc::new(d);
    play(&mut g, ZAP, &[bear]);
    assert!(alive(&g, bear));
    assert_eq!(g.obj(bear).controller, 0);
    assert_eq!(g.w4c_delay_waiting(), 0);
}

#[test]
fn a_card_that_left_the_graveyard_isnt_found() {
    let mut g = game(2);
    let bear = put(&mut g, 1, BEAR);
    play(&mut g, AVENGE, &[bear]);
    cast(&mut g, ZAP, &[bear]);
    resolve_one(&mut g);
    assert_eq!(g.items.len(), 1, "the delayed trigger");
    // In response: back, and dead again, so it's another object in the graveyard.
    play_over(&mut g, RAISE, bear);
    play_over(&mut g, ZAP, bear);
    assert_eq!(g.items.len(), 1);
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

/// The active player casts `def` at `t` with something on the stack, and only it resolves.
fn play_over(g: &mut Game, def: usize, t: ObjId) {
    let n = g.items.len();
    cast(g, def, &[t]);
    until(g, |g| g.items.len() == n);
}

#[test]
fn a_token_never_comes_back() {
    let mut g = game(2);
    play(&mut g, MAKER, &[]);
    let token = *g.battlefield.iter().find(|&&x| g.is_token(x)).expect("a token");
    play(&mut g, AVENGE, &[token]);
    play(&mut g, ZAP, &[token]);
    assert!(!alive(&g, token));
    assert_eq!(g.battlefield.iter().filter(|&&x| g.is_token(x)).count(), 1);
}

#[test]
fn creatures_dying_together_each_come_back() {
    let mut g = game(2);
    let (a, b) = (put(&mut g, 1, BEAR), put(&mut g, 0, BEAR));
    play(&mut g, AVENGE, &[a]);
    play(&mut g, AVENGE, &[b]);
    play(&mut g, WIPE, &[]);
    assert!(alive(&g, a) && alive(&g, b));
}

#[test]
fn this_turn_ends_with_the_turn() {
    let mut g = game(2);
    let bear = put(&mut g, 1, BEAR);
    play(&mut g, AVENGE, &[bear]);
    main_of(&mut g, 4);
    play(&mut g, ZAP, &[bear]);
    assert!(!alive(&g, bear));
}

// ---- The next end step ----

#[test]
fn the_next_end_step_and_its_owner() {
    for n in [2, 4] {
        let mut g = game(n);
        let q = n / 2;
        let dead = g.add_card(q, BEAR, Zone::Graveyard);
        play(&mut g, LATER, &[dead]);
        until(&mut g, |g| g.step == Step::End);
        assert_eq!(g.items.len(), 1, "on the stack at the end step (CR 603.7)");
        // Set up during an end step: the next one.
        let second = g.add_card(q, BEAR, Zone::Graveyard);
        play(&mut g, LATER, &[second]);
        assert_eq!(g.obj(dead).controller, q);
        assert!(alive(&g, dead) && !alive(&g, second));
        until(&mut g, |g| g.turn == 4 && g.step == Step::End);
        settle(&mut g);
        assert!(alive(&g, second));
    }
}

#[test]
fn the_next_end_step_doesnt_find_a_card_that_left() {
    let mut g = game(2);
    let bear = g.add_card(0, BEAR, Zone::Graveyard);
    play(&mut g, LATER, &[bear]);
    play(&mut g, RAISE, &[bear]);
    play(&mut g, ZAP, &[bear]);
    until(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

// ---- Combat damage ----

#[test]
fn what_hits_you_is_destroyed_this_turn() {
    let mut g = game(4);
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, BEAR)).collect();
    main_of(&mut g, 5);
    until(&mut g, |g| g.pending == Pending::Priority(0));
    play(&mut g, THORNS, &[]);
    fight(&mut g, &[(bears[0], 0), (bears[1], 0), (bears[2], 3)]);
    assert_eq!(life(&g), [36, 40, 40, 38]);
    assert!(!alive(&g, bears[0]) && !alive(&g, bears[1]) && alive(&g, bears[2]));
    // The next turn: over.
    let last = put(&mut g, 3, BEAR);
    main_of(&mut g, 6);
    fight(&mut g, &[(last, 0)]);
    assert!(alive(&g, last));
}

#[test]
fn until_your_next_turn_ends_as_it_begins() {
    let mut g = game(4);
    let (one, two, three) = (put(&mut g, 2, BEAR), put(&mut g, 3, BEAR), put(&mut g, 2, BEAR));
    play(&mut g, VIGIL, &[]);
    main_of(&mut g, 5);
    fight(&mut g, &[(one, 0), (three, 1)]);
    assert!(!alive(&g, one) && alive(&g, three));
    main_of(&mut g, 6);
    assert_eq!(g.w4c_delay_waiting(), 1);
    fight(&mut g, &[(two, 0)]);
    assert!(!alive(&g, two), "still before seat 0's next turn");
    until(&mut g, |g| g.turn == 7);
    assert!(g.w4c_delay_waiting() == 0, "before anything else of that turn");
    main_of(&mut g, 9);
    fight(&mut g, &[(three, 0)]);
    assert!(alive(&g, three));
}

#[test]
fn a_player_who_left_has_no_delayed_triggers() {
    let mut g = game(4);
    let bear = put(&mut g, 2, BEAR);
    play(&mut g, VIGIL, &[]);
    g.players[0].life = 0;
    main_of(&mut g, 5);
    assert!(g.has_left(0));
    assert!(g.w4c_delay_waiting() == 0, "CR 800.4a");
    fight(&mut g, &[(bear, 1)]);
    assert!(alive(&g, bear));
}

#[test]
fn each_time_it_is_set_up_is_one_more_trigger() {
    for n in [2, 4] {
        for times in [1, 2] {
            let mut g = game(n);
            let q = n / 2;
            let brand = put(&mut g, 0, BRAND);
            for _ in 0..times {
                act(&mut g, Action::Activate(brand, 0));
                settle(&mut g);
            }
            let hand = g.players[0].hand.len();
            fight(&mut g, &[(brand, q)]);
            assert_eq!(g.players[0].hand.len() - hand, times);
        }
    }
}

#[test]
fn this_is_the_same_object_only() {
    let mut g = game(2);
    let brand = put(&mut g, 0, BRAND);
    act(&mut g, Action::Activate(brand, 0));
    settle(&mut g);
    play(&mut g, BLINK, &[brand]);
    g.objects[brand.0 as usize].since_turn = 0;
    let hand = g.players[0].hand.len();
    fight(&mut g, &[(brand, 1)]);
    assert_eq!(life(&g), [40, 38]);
    assert_eq!(g.players[0].hand.len(), hand);
}

#[test]
fn a_salamander_deals_that_much_to_a_creature_of_the_player_it_hit() {
    let mut g = game(4);
    let (frog, bear) = (put(&mut g, 0, FROG), put(&mut g, 0, BEAR));
    g.objects[frog.0 as usize].counters = 2; // 3/3
    let theirs = put(&mut g, 2, BEAR);
    let others = put(&mut g, 1, BEAR);
    play(&mut g, ECHO, &[]);
    attack(&mut g, &[(frog, 2), (bear, 1)]);
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(g.legal_actions(), [Action::Target(Target::Object(theirs))]);
    act(&mut g, Action::Target(Target::Object(theirs)));
    assert_eq!(g.items.last().map(|i| (i.amount, i.about)), Some((3, Some(2))));
    // It has left by the time the ability resolves, and still deals the damage (CR 608.2h).
    play_over(&mut g, ZAP, frog);
    let e = act(&mut g, Action::PassPriority);
    let mut events = e;
    while !g.items.is_empty() {
        events.extend(act(&mut g, Action::PassPriority));
    }
    let hit = events.iter().any(|e| {
        matches!(*e, Event::Damage { source, target: Target::Object(x), amount: 3 }
            if source == frog && x == theirs)
    });
    assert!(hit);
    assert!(!alive(&g, theirs) && alive(&g, others));
}

#[test]
fn the_creatures_you_control_then_exile_from_whoever_they_hit() {
    let mut g = game(4);
    let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
    let tops: Vec<ObjId> = (0..4).map(|q| g.add_card(q, BEAR, Zone::Library)).collect();
    play(&mut g, LOOT, &[]);
    let late = put(&mut g, 0, BEAR);
    fight(&mut g, &[(a, 2), (b, 1), (late, 3)]);
    let exiled: Vec<bool> = tops.iter().map(|&c| g.obj(c).zone == Zone::Exile).collect();
    assert_eq!(exiled, [false, true, true, false]);
    for q in [1, 2] {
        assert!(g.exiled_face_down(tops[q]));
        assert_eq!(g.obj(tops[q]).playable, Some((0, u32::MAX)));
        assert!(g.obj(tops[q]).any_color_mana);
        assert!(g.legal_actions().contains(&Action::Cast(tops[q])));
    }
}

// ---- Attacking the monarch ----

#[test]
fn that_creature_attacks_the_monarch_not_their_planeswalker() {
    for (monarch, at_walker, want) in [(2, false, true), (1, false, false), (2, true, false)] {
        let mut g = game(4);
        let (bear, other) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
        let walker = put(&mut g, 2, WALKER);
        g.objects[walker.0 as usize].loyalty = 5;
        g.monarch = Some((monarch, bear));
        play(&mut g, RUSH, &[bear]);
        until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let a = if at_walker {
            Action::AttackPlaneswalker(bear, walker)
        } else {
            Action::AttackPlayer(bear, 2)
        };
        act(&mut g, a);
        act(&mut g, Action::AttackPlayer(other, 2));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.keywords(bear).has(Keywords::FLYING), want);
        assert!(!g.keywords(other).has(Keywords::FLYING));
    }
}

#[test]
fn attacking_the_monarch_with_two_players() {
    let mut g = game(2);
    let bear = put(&mut g, 0, BEAR);
    g.monarch = Some((1, bear));
    play(&mut g, RUSH, &[bear]);
    play(&mut g, RUSH, &[bear]);
    attack(&mut g, &[(bear, 1)]);
    assert_eq!(g.items.len(), 2, "both");
    settle(&mut g);
    assert!(g.keywords(bear).has(Keywords::FLYING));
}

// ---- The next spell ----

#[test]
fn the_next_spell_has_flash_and_gives_its_mana_value() {
    let mut g = game(4);
    let bear = put(&mut g, 0, BEAR);
    main_of(&mut g, 5);
    until(&mut g, |g| g.pending == Pending::Priority(0));
    let (big, second) = (g.add_card(0, BIG, Zone::Hand), g.add_card(0, BIG, Zone::Hand));
    assert!(!g.legal_actions().contains(&Action::Cast(big)));
    play(&mut g, HASTEN, &[]);
    until(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(g.legal_actions().contains(&Action::Cast(big)));
    act(&mut g, Action::Cast(big));
    // Up to one target.
    let l = g.legal_actions();
    assert!(l.contains(&Action::No) && l.contains(&Action::Target(Target::Object(bear))));
    act(&mut g, Action::Target(Target::Object(bear)));
    assert_eq!(g.obj(big).zone, Zone::Stack);
    settle(&mut g);
    assert_eq!(g.obj(bear).counters, 5);
    until(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(!g.legal_actions().contains(&Action::Cast(second)), "used up");
}

#[test]
fn the_next_spells_x_counts_and_an_opponents_spell_doesnt() {
    let mut g = game(2);
    let bear = put(&mut g, 0, BEAR);
    play(&mut g, HASTEN, &[]);
    until(&mut g, |g| g.pending == Pending::Priority(1));
    let victim = put(&mut g, 1, BEAR);
    play(&mut g, ZAP, &[victim]);
    assert_eq!(g.obj(bear).counters, 0);
    until(&mut g, |g| g.pending == Pending::Priority(0));
    let blast = g.add_card(0, BLAST, Zone::Hand);
    act(&mut g, Action::CastX(blast, 3));
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert_eq!(g.obj(bear).counters, 4, "{{X}}{{R}} with X 3 (CR 202.3e)");
}

#[test]
fn an_unused_next_spell_ends_with_the_turn() {
    let mut g = game(2);
    let bear = put(&mut g, 0, BEAR);
    play(&mut g, HASTEN, &[]);
    main_of(&mut g, 4);
    until(&mut g, |g| g.pending == Pending::Priority(0));
    let big = g.add_card(0, BIG, Zone::Hand);
    assert!(!g.legal_actions().contains(&Action::Cast(big)));
    main_of(&mut g, 5);
    act(&mut g, Action::Cast(big));
    settle(&mut g);
    assert_eq!(g.obj(bear).counters, 0);
}

// ---- Games with older cards only ----

#[test]
fn only_a_lane_card_turns_the_hooks_on() {
    for def in 0..COUNT {
        let mut g = game(2);
        assert!(!g.w4c_delay.on);
        g.add_card(1, def, Zone::Library);
        assert_eq!(g.w4c_delay.on, def >= OLD, "{}", g.defs[def].name);
    }
}

/// Every hook in game.rs and `Game::flash_all`, with older cards at each: the same random games with
/// the hooks off and on, comparing every offer (content and order), event, step and board. The hooks:
/// dying (equipped too), attacking (the monarch too), combat damage, casting, the end step, a new
/// turn, and what can be cast.
#[test]
fn older_cards_play_the_same_at_every_hook() {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for seed in 0..40u64 {
        let n = if seed % 2 == 0 { 2 } else { 4 };
        let mut a = game_of(old_defs(), n, 8, seed);
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut roll = |k: usize| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 11) as usize % k
        };
        for p in 0..n {
            for def in [BEAR, FROG, BEAR] {
                put(&mut a, p, def);
            }
            let (host, gear) = (put(&mut a, p, BEAR), put(&mut a, p, GEAR));
            a.objects[gear.0 as usize].attached_to = Some((host, a.obj(host).zcc));
            for _ in 0..9 {
                let def = BEAR + roll(BLAST - BEAR + 1);
                a.add_card(p, def, Zone::Hand);
            }
        }
        let crown = put(&mut a, 1, BEAR);
        a.monarch = Some((1, crown));
        let mut b = a.clone();
        b.w4c_delay.on = true;
        for step in 0..600 {
            if a.is_over() {
                break;
            }
            let legal = a.legal_actions();
            assert_eq!(legal, b.legal_actions(), "seed {seed}");
            // Half the time on with the turn, so games get past the first one.
            let next = [Action::FinishAttacks, Action::FinishBlocks, Action::PassPriority]
                .into_iter()
                .find(|x| legal.contains(x))
                .filter(|_| roll(2) == 0);
            let chosen = next.unwrap_or_else(|| legal[roll(legal.len())]);
            let (ea, eb) = (act(&mut a, chosen), act(&mut b, chosen));
            assert_eq!(format!("{ea:?}"), format!("{eb:?}"), "seed {seed}");
            assert_eq!(
                (a.turn, a.step, &a.battlefield, &a.items),
                (b.turn, b.step, &b.battlefield, &b.items),
                "seed {seed}"
            );
            if step % 20 == 0 {
                assert_eq!(
                    format!("{:?}", a.objects),
                    format!("{:?}", b.objects),
                    "seed {seed}"
                );
            }
            if chosen == Action::FinishAttacks && a.combat.as_ref().is_some_and(|c| !c.attackers.is_empty()) {
                seen.insert("attacked");
            }
            if a.step == Step::End {
                seen.insert("end step");
            }
            for e in &ea {
                match e {
                    Event::Moved { card, from, to, .. } if *from == Zone::Battlefield => {
                        if *to == Zone::Graveyard && a.obj(*card).def == BEAR {
                            seen.insert("died");
                        }
                    }
                    Event::Damage {
                        target: Target::Player(_),
                        ..
                    } => {
                        seen.insert("combat damage");
                    }
                    Event::TurnBegan { .. } => {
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
        "attacked",
        "cast",
        "combat damage",
        "died",
        "end step",
        "new turn",
    ];
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), want);
}
