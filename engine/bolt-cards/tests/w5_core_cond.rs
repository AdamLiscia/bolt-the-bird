//! Push 5 core, lane cond: target checks, cost conditions, intervening conditions and their
//! negation, last-known X and "unless they're mana abilities" (bolt-core game/w5c_cond.rs), each
//! tested on a made-up card that opts in. The real cards are in tests/w5_cond.rs. Helpers copied
//! from tests/w5_core_std1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Condition, Filter, Trigger, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Effect, Game, Keywords, ManaSource, ObjId, Pending, Step,
    Target, W3cDAmount, W3cDCond, W3cDSpellCost, W3cDSpells, W5cCondCheck, W5cCondCost, W5cCondEffect,
    W5cCondIf, Zone,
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

/// No card here has a `W5cCondExt` piece, so the lane's hooks stay off; one that does turns them on.
#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5ccond.on);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Valorous Stance"); // uses only checks and conditions, no ext
    assert!(!g.w5ccond.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Defenders of Humanity"), Zone::Hand);
    assert!(g.w5ccond.on);
}

// ---- target checks ----

#[test]
fn a_toughness_check_limits_targets() {
    let mut g = game_with(2, 1);
    let small = put(&mut g, 1, "Grizzly Bears");
    let wall = put(&mut g, 1, "Wall of Omens");
    let f = Filter {
        w5c_cond: W5cCondCheck::ToughnessAtLeast(3),
        ..Filter::CREATURE
    };
    let def = made_up(
        &mut g,
        sorcery("Test Smite", "{0}", vec![f], vec![Effect::Destroy(0)]),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![wall]);
    run(&mut g, first);
    assert_eq!(g.objects[wall.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[small.0 as usize].zone, Zone::Battlefield);
}

// ---- conditions ----

/// An intervening "if" built from the negation: "if you aren't the monarch".
#[test]
fn a_negated_condition_triggers_only_when_the_inner_one_is_false() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Pretender", "{0}", 1, 1, Keywords::NONE);
    let mut a = Ability::new(vec![], vec![gain(1)]);
    a.condition = Some(Condition::W5cCondNot(Box::new(Condition::W5cCond(
        W5cCondIf::YouAreMonarch,
    ))));
    d.triggers.push(Trigger {
        when: When::EndStep { your_turn_only: true },
        ability: a,
    });
    let pretender = d.clone();
    let def = made_up(&mut g, d);
    let src = put_def(&mut g, 0, def);
    let done = |g: &mut Game| {
        let mut guard = 0;
        while !(g.step == Step::Cleanup || (g.turn > 3)) {
            guard += 1;
            assert!(guard < 200);
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(g),
            };
            act(g, a);
        }
    };
    done(&mut g);
    assert_eq!(g.players[0].life, 41, "not the monarch");
    let mut g = game_with(2, 1);
    let def = made_up(&mut g, pretender.clone());
    let src2 = put_def(&mut g, 0, def);
    g.monarch = Some((0, src2));
    done(&mut g);
    assert_eq!(g.players[0].life, 40, "the monarch");
    let _ = src;
}

/// The comparisons look at each opponent still in the game.
#[test]
fn life_and_creature_comparisons_need_one_opponent_to_differ() {
    let mut g = game_with(4, 0);
    let mut d = CardDef::creature("Test Envoy", "{0}", 1, 1, Keywords::NONE);
    let mut a = Ability::new(vec![], vec![gain(3)]);
    a.condition = Some(Condition::W5cCond(W5cCondIf::OpponentControlsMoreCreatures));
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: a,
    });
    let def = made_up(&mut g, d);
    put(&mut g, 2, "Grizzly Bears");
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 40, "one each (its own creature counts)");
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 43, "seat 2 has three, seat 0 two");
}

// ---- costs ----

#[test]
fn a_cost_condition_reduces_only_while_it_holds() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let mut d = sorcery("Test Study", "{2}{W}", vec![], vec![gain(1)]);
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(
        W3cDCond::W5cCond(W5cCondCost::YouDrewAtLeast(1)),
        2,
    ));
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    // Turn 3 began with a draw for player 0? The test game starts at main 1 with the count reset.
    g.draws_this_turn[0] = 0;
    assert!(!can(&g, Action::Cast(c)));
    g.draws_this_turn[0] = 1;
    assert!(can(&g, Action::Cast(c)));
}

/// A target-dependent reduction offers only the targets that leave the spell payable.
#[test]
fn a_target_check_reduction_prices_by_target() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    let tapped = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let untapped = put(&mut g, 1, "Grizzly Bears");
    let mut d = sorcery(
        "Test Snipe",
        "{1}{B}",
        vec![Filter::CREATURE],
        vec![Effect::Destroy(0)],
    );
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(
        W3cDCond::W5cCond(W5cCondCost::Targets(W5cCondCheck::TappedPermanent)),
        1,
    ));
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![tapped]);
    run(&mut g, first);
    assert_eq!(g.objects[tapped.0 as usize].zone, Zone::Graveyard);
    let _ = untapped;
}

/// A permanent's "spells you cast that target [check] cost {N} less".
#[test]
fn a_static_discount_for_spells_that_target_a_check() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    let mut host = CardDef::creature("Test Duelist", "{0}", 1, 1, Keywords::NONE);
    host.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(
        W3cDSpells::W5cTargets(W5cCondCheck::Creature),
        W3cDAmount::Flat(1),
    ));
    let host = made_up(&mut g, host);
    let host = put_def(&mut g, 0, host);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let hit = made_up(
        &mut g,
        sorcery("Test Hit", "{1}{B}", vec![Filter::ANY], vec![Effect::Destroy(0)]),
    );
    let c = g.add_card(0, hit, Zone::Hand);
    act(&mut g, Action::Cast(c));
    assert_eq!(
        object_targets(&g),
        vec![host, bear],
        "creatures only: a player target would cost the full {{1}}{{B}}"
    );
    assert!(!can(&g, Action::Target(Target::Player(1))));
}

// ---- last-known X ----

fn x_host(g: &mut Game, remembers: bool) -> usize {
    let token = {
        let mut t = CardDef::creature("Test Soldier", "", 1, 1, Keywords::NONE);
        t.token = true;
        made_up(g, t)
    };
    let mut d = CardDef::creature("Test Recruiter", "{X}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_cond.enters_x_last_known = remembers;
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(
            vec![],
            vec![Effect::LaneW5cCond(W5cCondEffect::CreateTokensTriggerX(token))],
        ),
    });
    made_up(g, d)
}

fn soldiers(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&x| g.def_of(x).name == "Test Soldier")
        .count()
}

/// The trigger keeps the X the permanent was cast with, even once it has left; without the flag
/// the trigger's X is 0, as every other card's.
#[test]
fn an_enters_trigger_remembers_x_only_with_the_flag() {
    for (remembers, want) in [(true, 3), (false, 0)] {
        let mut g = game_with(2, 1);
        let def = x_host(&mut g, remembers);
        let c = g.add_card(0, def, Zone::Hand);
        act(&mut g, Action::CastX(c, 3));
        let mut guard = 0;
        while g.objects[c.0 as usize].zone != Zone::Battlefield {
            guard += 1;
            assert!(guard < 20);
            act(&mut g, Action::PassPriority);
        }
        g.move_card(c, Zone::Exile);
        run(&mut g, first);
        assert_eq!(soldiers(&g), want, "remembers: {remembers}");
    }
}

// ---- unless they're mana abilities ----

#[test]
fn the_aura_stops_nonmana_activated_abilities_and_keeps_mana_ones() {
    let mut g = game_with(2, 0);
    let mut c = CardDef::creature("Test Engine", "{0}", 1, 1, Keywords::NONE);
    c.activated.push(bolt_core::Activated {
        tap: true,
        ability: Ability::new(vec![], vec![Effect::AddManaAnyColor]),
        ..Default::default()
    });
    c.activated.push(bolt_core::Activated {
        tap: true,
        ability: Ability::new(vec![], vec![gain(1)]),
        ..Default::default()
    });
    let engine = made_up(&mut g, c);
    let x = put_def(&mut g, 0, engine);
    assert!(can(&g, Action::Activate(x, 1)));
    let grasp = put(&mut g, 1, "Realmbreaker's Grasp");
    let z = g.objects[x.0 as usize].zcc;
    g.objects[grasp.0 as usize].attached_to = Some((x, z));
    assert!(!can(&g, Action::Activate(x, 1)), "not a mana ability");
    assert!(can(&g, Action::Activate(x, 0)), "a mana ability");
}

/// The loyalty list is stopped too (a permanent with loyalty abilities, enchanted).
#[test]
fn the_aura_stops_loyalty_abilities() {
    let mut g = game_with(2, 0);
    let jace = put(&mut g, 0, "Jace Beleren");
    let loyal = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Loyalty(x, _) if *x == jace))
    };
    assert!(loyal(&g));
    let grasp = put(&mut g, 1, "Realmbreaker's Grasp");
    let z = g.objects[jace.0 as usize].zcc;
    g.objects[grasp.0 as usize].attached_to = Some((jace, z));
    assert!(!loyal(&g));
}

/// An ability another Aura grants the enchanted creature is stopped unless it's a mana ability.
#[test]
fn the_aura_stops_granted_nonmana_abilities() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let study = put(&mut g, 0, "Hermetic Study");
    let z = g.objects[bear.0 as usize].zcc;
    g.objects[study.0 as usize].attached_to = Some((bear, z));
    let granted = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == study))
    };
    assert!(granted(&g), "{{T}}: 1 damage to any target, granted");
    let grasp = put(&mut g, 1, "Realmbreaker's Grasp");
    g.objects[grasp.0 as usize].attached_to = Some((bear, z));
    assert!(!granted(&g));
}
