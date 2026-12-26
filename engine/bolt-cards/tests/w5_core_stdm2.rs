//! Push 5 core, round 2 lane stdm2: turn-long "damage can't be prevented" and "players can't gain
//! life", static conditions, enters tapped off turn, healing damage and the lane's effects
//! (bolt-core game/w5c_stdm2.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_stdm2.rs. Helpers copied from tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{
    Condition, Filter, Recipient, Scope, SearchFor, SearchTo, Static, StaticCondition, Trigger, When, Who,
};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Effect, Game, Keywords, ManaCost, ObjId, Pending,
    Step, Target, W5cSmallKinds, W5cStdm2Effect, W5cStdm2If, W5cStdm2Only, W5cStdm2Static, W5cStdm2When,
    Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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

/// Resolves everything on the stack, answering targets and decisions with `f`.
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

fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

// ---- the gate ----

fn lane(e: W5cStdm2Effect) -> Effect {
    Effect::LaneW5cStdm2(e)
}

fn deal(n: i32) -> Effect {
    Effect::Damage {
        amount: n,
        kicked: None,
        to: Recipient::Target(0),
    }
}

/// A `{0}` ability of a made-up permanent.
fn ability(targets: Vec<Filter>, effects: Vec<Effect>) -> Activated {
    Activated {
        mana: ManaCost::parse("{0}").expect("cost"),
        ability: Ability::new(targets, effects),
        ..Activated::default()
    }
}

/// "This creature has [keywords] as long as [c]."
fn while_static(keywords: Keywords, c: W5cStdm2Static) -> Static {
    Static {
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(StaticCondition::W5cStdm2(c)),
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 0,
        toughness: 0,
        keywords,
        set_colors: None,
        becomes_land: false,
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

/// Passes until seat `q` has priority in its first main phase of turn `turn`.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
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

// ---- the gate ----

/// Only a card with a `W5cStdm2Ext` piece turns the lane's hooks on; the turn-long rules are off
/// until such a spell resolves.
#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5csm2.on);
    g.add_card(0, cid("Impractical Joke"), Zone::Hand); // effects only, no ext
    assert!(!g.w5csm2.on);
    assert_eq!(
        (g.w5csm2.unpreventable_turn, g.w5csm2.no_life_gain_turn),
        (None, None)
    );
    g.add_card(0, cid("Eddymurk Crab"), Zone::Hand);
    assert!(g.w5csm2.on);
}

// ---- turn-long rules ----

#[test]
fn damage_cant_be_prevented_this_turn_beats_a_shield_only_this_turn() {
    let mut g = game_with(2, 1);
    let turn = g.turn;
    g.damage_to_player_prevented_turn[1] = Some(turn);
    let ping = made_up(
        &mut g,
        sorcery("Test Ping", "{0}", vec![Filter::PLAYER], vec![deal(2)]),
    );
    let c = g.add_card(0, ping, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |_| Action::Target(Target::Player(1)));
    assert_eq!(g.players[1].life, 40, "prevented");
    let joke = made_up(
        &mut g,
        sorcery(
            "Test Joke",
            "{0}",
            vec![Filter::PLAYER],
            vec![lane(W5cStdm2Effect::DamageCantBePreventedThisTurn), deal(2)],
        ),
    );
    let c = g.add_card(0, joke, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |_| Action::Target(Target::Player(1)));
    assert_eq!(g.players[1].life, 38);
    let c = g.add_card(0, ping, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |_| Action::Target(Target::Player(1)));
    assert_eq!(g.players[1].life, 36, "the rest of the turn too");
    turn_of(&mut g, 4, 1);
    let turn = g.turn;
    g.damage_to_player_prevented_turn[0] = Some(turn);
    let c = g.add_card(1, ping, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |_| Action::Target(Target::Player(0)));
    assert_eq!(g.players[0].life, 40, "a new turn: prevented again");
}

#[test]
fn players_cant_gain_life_this_turn() {
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        sorcery(
            "Test Drought",
            "{0}",
            vec![],
            vec![lane(W5cStdm2Effect::PlayersCantGainLifeThisTurn), gain(3)],
        ),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 40);
    turn_of(&mut g, 4, 1);
    let tonic = made_up(&mut g, sorcery("Test Tonic", "{0}", vec![], vec![gain(3)]));
    let c = g.add_card(1, tonic, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[1].life, 43);
}

// ---- static conditions ----

#[test]
fn static_conditions_read_the_controllers_turn_so_far() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Shy", "{0}", 1, 1, Keywords::NONE);
    d.statics.push(while_static(
        Keywords::HEXPROOF,
        W5cStdm2Static::NoSpellCastThisTurn,
    ));
    d.statics
        .push(while_static(Keywords::FLYING, W5cStdm2Static::LostLifeThisTurn));
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    assert!(g.keywords(x).has(Keywords::HEXPROOF));
    assert!(!g.keywords(x).has(Keywords::FLYING));
    let ow = made_up(
        &mut g,
        sorcery(
            "Test Ow",
            "{0}",
            vec![],
            vec![Effect::LoseLife { who: Who::You, n: 1 }],
        ),
    );
    let c = g.add_card(0, ow, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(!g.keywords(x).has(Keywords::HEXPROOF), "a spell was cast");
    assert!(g.keywords(x).has(Keywords::FLYING), "life was lost");
}

// ---- enters tapped if it's not your turn ----

#[test]
fn enters_tapped_only_off_turn() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Lurker", "{0}", 1, 1, Keywords::FLASH);
    d.lp_pb.w5c_stdm2.enters_tapped_unless_your_turn = true;
    let def = made_up(&mut g, d);
    let a = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(a));
    run(&mut g, first);
    assert!(!g.objects[a.0 as usize].tapped);
    let b = g.add_card(0, def, Zone::Hand);
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Cast(b));
    run(&mut g, first);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert!(g.objects[b.0 as usize].tapped);
}

// ---- healing damage ----

#[test]
fn new_damage_heals_the_old_only_with_the_flag() {
    for (heals, want) in [(true, 4), (false, 8)] {
        let mut g = game_with(2, 1);
        let mut d = CardDef::creature("Test Healer", "{0}", 1, 10, Keywords::NONE);
        d.lp_pb.w5c_stdm2.damage_heals_other_damage = heals;
        let def = made_up(&mut g, d);
        let x = put_def(&mut g, 1, def);
        let zap = made_up(
            &mut g,
            sorcery("Test Zap", "{0}", vec![Filter::CREATURE], vec![deal(4)]),
        );
        for _ in 0..2 {
            let c = g.add_card(0, zap, Zone::Hand);
            act(&mut g, Action::Cast(c));
            run(&mut g, |_| Action::Target(Target::Object(x)));
        }
        assert_eq!(g.objects[x.0 as usize].damage, want, "heals: {heals}");
    }
}

// ---- effects ----

#[test]
fn return_from_the_graveyard_with_a_finality_counter() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Revenant", "{0}", 2, 2, Keywords::NONE);
    let mut a = ability(
        vec![],
        vec![lane(W5cStdm2Effect::ReturnSelfFromGraveyardFinality)],
    );
    a.from_graveyard = true;
    d.activated.push(a);
    let def = made_up(&mut g, d);
    let x = g.add_card(0, def, Zone::Graveyard);
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, x), Zone::Battlefield);
    assert!(g.objects[x.0 as usize].finality);
    let kill = made_up(
        &mut g,
        sorcery(
            "Test Kill",
            "{0}",
            vec![Filter::CREATURE],
            vec![Effect::Destroy(0)],
        ),
    );
    let c = g.add_card(0, kill, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |_| Action::Target(Target::Object(x)));
    assert_eq!(zone(&g, x), Zone::Exile);
}

#[test]
fn destroy_the_others_only_at_exactly_that_power() {
    for (power, wiped) in [(20, true), (19, false), (21, false)] {
        let mut g = game_with(2, 1);
        let mut d = CardDef::creature("Test Judge", "{0}", power, 20, Keywords::NONE);
        d.activated.push(ability(
            vec![],
            vec![lane(W5cStdm2Effect::DestroyOtherCreaturesIfSourcePowerIs(20))],
        ));
        let def = made_up(&mut g, d);
        let x = put_def(&mut g, 0, def);
        let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
        act(&mut g, Action::Activate(x, 0));
        run(&mut g, first);
        assert_eq!(zone(&g, x), Zone::Battlefield);
        assert_eq!(zone(&g, mine) == Zone::Graveyard, wiped, "power {power}");
        assert_eq!(zone(&g, theirs) == Zone::Graveyard, wiped, "power {power}");
    }
}

#[test]
fn shuffle_the_source_and_the_target_into_their_owners_libraries() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Tide", "{0}", 1, 1, Keywords::NONE);
    d.activated.push(ability(
        vec![Filter::CREATURE],
        vec![lane(W5cStdm2Effect::ShuffleSourceAndSlotIntoLibraries(0))],
    ));
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, |_| Action::Target(Target::Object(bears)));
    assert!(g.players[0].library.contains(&x));
    assert!(g.players[1].library.contains(&bears));
}

#[test]
fn a_dying_creature_puts_its_counters_on_the_target() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Donor", "{0}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::Dies,
        ability: Ability::new(
            vec![Filter::CREATURE],
            vec![lane(W5cStdm2Effect::PutSourceLastCountersOn(0))],
        ),
    });
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    g.objects[x.0 as usize].counters = 3;
    g.objects[x.0 as usize].stun = 1;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let kill = made_up(
        &mut g,
        sorcery(
            "Test Kill",
            "{0}",
            vec![Filter::CREATURE],
            vec![Effect::Destroy(0)],
        ),
    );
    let c = g.add_card(0, kill, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [x, bears]
            .iter()
            .map(|&t| Action::Target(Target::Object(t)))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, x), Zone::Graveyard);
    assert_eq!(g.objects[bears.0 as usize].counters, 3);
    assert_eq!(g.objects[bears.0 as usize].stun, 1);
}

// ---- round 2: more pieces ----

/// A made-up `{0}` sorcery for seat 0, cast and resolved, answering targets with `t`.
fn cast_made_up(g: &mut Game, d: CardDef, t: Vec<Target>) -> ObjId {
    let def = made_up(g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    let mut t = t.into_iter();
    run(g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if let Some(x) = t.next() {
                return Action::Target(x);
            }
        }
        first(g)
    });
    c
}

#[test]
fn stagger_doubles_damage_to_that_player_and_their_permanents_until_your_next_turn() {
    let mut g = game_with(2, 1);
    cast_made_up(
        &mut g,
        sorcery(
            "Test Stagger",
            "{0}",
            vec![],
            vec![lane(W5cStdm2Effect::StaggerThatPlayer)],
        ),
        vec![],
    );
    assert!(g.w5csm2.on);
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast_made_up(
        &mut g,
        sorcery("Test Ping", "{0}", vec![Filter::ANY], vec![deal(2)]),
        vec![Target::Player(1)],
    );
    assert_eq!(g.players[1].life, 36);
    cast_made_up(
        &mut g,
        sorcery("Test Ping", "{0}", vec![Filter::ANY], vec![deal(1)]),
        vec![Target::Object(bears)],
    );
    assert_eq!(zone(&g, bears), Zone::Graveyard, "1 doubled to 2");
    cast_made_up(
        &mut g,
        sorcery("Test Ping", "{0}", vec![Filter::ANY], vec![deal(2)]),
        vec![Target::Player(0)],
    );
    assert_eq!(g.players[0].life, 38, "not to you");
    turn_of(&mut g, 5, 0);
    cast_made_up(
        &mut g,
        sorcery("Test Ping", "{0}", vec![Filter::ANY], vec![deal(2)]),
        vec![Target::Player(1)],
    );
    assert_eq!(g.players[1].life, 34, "over");
}

#[test]
fn grant_if_warped_reads_how_it_was_cast() {
    for warped in [false, true] {
        let mut g = game_with(2, 1);
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[bears.0 as usize].warped = warped;
        let e = lane(W5cStdm2Effect::GrantIfWarped {
            slot: 0,
            keywords: Keywords::HASTE,
        });
        cast_made_up(
            &mut g,
            sorcery("Test Bore", "{0}", vec![Filter::CREATURE], vec![e]),
            vec![Target::Object(bears)],
        );
        assert_eq!(g.keywords(bears).has(Keywords::HASTE), warped);
    }
}

#[test]
fn become_a_type_replaces_creature_types_until_end_of_turn() {
    let mut g = game_with(2, 1);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let e = lane(W5cStdm2Effect::BecomeTypeBaseEot {
        slot: 0,
        subtype: "Citizen",
        power: 2,
        toughness: 5,
    });
    cast_made_up(
        &mut g,
        sorcery("Test Mask", "{0}", vec![Filter::CREATURE], vec![e]),
        vec![Target::Object(elves)],
    );
    assert_eq!((g.power(elves), g.toughness(elves)), (2, 5));
    assert!(g.has_subtype(elves, "Citizen") && !g.has_subtype(elves, "Elf"));
    assert!(g.types_of(elves).creature && g.colors_of(elves)[4]);
    turn_of(&mut g, 4, 1);
    assert!(!g.has_subtype(elves, "Citizen") && g.has_subtype(elves, "Elf"));
}

#[test]
fn search_any_of_kinds_with_a_mana_value_cap() {
    let mut g = game_with(2, 1);
    let kinds = W5cSmallKinds {
        artifact: true,
        ..W5cSmallKinds::default()
    };
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let stone = g.add_card(0, cid("Mind Stone"), Zone::Library);
    let find = Effect::Search {
        what: SearchFor::W5cStdm2AnyOfMvAtMost(kinds, 1),
        to: SearchTo::Hand,
        n: 2,
        kicked_n: None,
    };
    let mut saw_stone = false;
    let def = made_up(&mut g, sorcery("Test Find", "{0}", vec![], vec![find]));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        saw_stone |= l.contains(&Action::Pick(stone));
        if l.contains(&Action::Pick(ring)) {
            return Action::Pick(ring);
        }
        l[0]
    });
    assert!(!saw_stone, "mana value 2");
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn a_filter_for_equipment_instants_and_sorceries() {
    let mut g = game_with(2, 1);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let card = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        w5c_stdm2: W5cStdm2Only::EquipmentInstantOrSorcery,
        ..Filter::ANY
    };
    let def = made_up(
        &mut g,
        sorcery("Test Dig", "{0}", vec![card], vec![Effect::Bounce(0)]),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    assert!(can(&g, Action::Target(Target::Object(bolt))));
    assert!(!can(&g, Action::Target(Target::Object(bears))));
}

#[test]
fn a_trigger_condition_checked_only_as_it_triggers() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Howler", "{0}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_stdm2.trigger_time_checks = true;
    let mut a = Ability::new(vec![], vec![gain(5)]);
    a.condition = Some(Condition::W5cStdm2(W5cStdm2If::YouHaveMostLife));
    d.triggers.push(Trigger {
        when: When::Attacks,
        ability: a,
    });
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    turn_of(&mut g, 3, 0);
    while !matches!(g.pending, Pending::DeclareAttackers(0)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(x));
    act(&mut g, Action::FinishAttacks);
    g.players[1].life = 50; // after it triggered
    run(&mut g, first);
    assert_eq!(g.players[0].life, 45);
}

#[test]
fn note_the_hand_then_a_reflexive_trigger_per_nonland_discard() {
    let mut g = game_with(2, 1);
    g.players[0].hand.clear();
    let mut d = sorcery(
        "Test Loot",
        "{0}",
        vec![],
        vec![
            lane(W5cStdm2Effect::NoteHand),
            Effect::Discard { who: Who::You, n: 2 },
            lane(W5cStdm2Effect::ReflexiveNonlandDiscarded(0)),
        ],
    );
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![Effect::DrawAmount]),
    });
    g.add_card(0, cid("Opt"), Zone::Hand);
    g.add_card(0, cid("Plains"), Zone::Hand);
    let n = g.players[0].library.len();
    cast_made_up(&mut g, d, vec![]);
    assert_eq!(g.players[0].hand.len(), 1, "one nonland card discarded: draw one");
    assert_eq!(g.players[0].library.len(), n - 1);
}

#[test]
fn a_batch_of_permanent_cards_to_your_graveyard_triggers_once() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Shade", "{0}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::LaneW5cStdm2(W5cStdm2When::PermanentCardsToYourGraveyard),
        ability: Ability::new(vec![], vec![gain(1)]),
    });
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    assert!(g.w5csm2.on);
    let mill2 = sorcery(
        "Test Mill",
        "{0}",
        vec![],
        vec![Effect::Mill { who: Who::You, n: 2 }],
    );
    cast_made_up(&mut g, mill2, vec![]);
    assert_eq!(g.players[0].life, 41, "two Plains, one trigger");
    let opt = sorcery("Test Cantrip", "{0}", vec![], vec![]);
    cast_made_up(&mut g, opt, vec![]);
    assert_eq!(g.players[0].life, 41, "a sorcery card isn't a permanent card");
}

#[test]
fn tap_all_targets_stun_only_the_others() {
    let mut g = game_with(2, 1);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let e = vec![
        lane(W5cStdm2Effect::TapStunUnlessYours(0)),
        lane(W5cStdm2Effect::TapStunUnlessYours(1)),
    ];
    let both = sorcery("Test Freeze", "{0}", vec![Filter::CREATURE, Filter::CREATURE], e);
    cast_made_up(&mut g, both, vec![Target::Object(mine), Target::Object(theirs)]);
    assert!(g.objects[mine.0 as usize].tapped && g.objects[theirs.0 as usize].tapped);
    assert_eq!(
        (g.objects[mine.0 as usize].stun, g.objects[theirs.0 as usize].stun),
        (0, 1)
    );
}

#[test]
fn discard_a_legendary_card_as_a_cost() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Cell", "{0}", 1, 1, Keywords::NONE);
    let mut a = ability(vec![], vec![gain(2)]);
    a.w5csm2_discard_legendary = true;
    d.activated.push(a);
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    let plain = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    let legend = g.add_card(0, cid("Lightning, Army of One"), Zone::Hand);
    assert!(!can(&g, Action::ActivateWith(x, 0, plain)));
    assert!(!can(&g, Action::Activate(x, 0)));
    act(&mut g, Action::ActivateWith(x, 0, legend));
    run(&mut g, first);
    assert_eq!(zone(&g, legend), Zone::Graveyard);
    assert_eq!(g.players[0].life, 42);
}
