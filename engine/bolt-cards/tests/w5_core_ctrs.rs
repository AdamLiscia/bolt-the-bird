//! Push 5 core, round 2, lane ctrs: counter pieces (bolt-core game/w5c_ctrs.rs), each tested on a
//! made-up card that opts in. The real cards are in tests/w5_ctrs.rs. Helpers copied from
//! tests/w5_core_post1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{W3cHKinds, W3cHWhen};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Condition, Controller, Decision, Effect, Filter,
    Game, Keywords, ManaCost, ObjId, Pending, Scope, Static, StaticCondition, Step, Target, Trigger,
    W5cCtrsCond, W5cCtrsEffect, W5cCtrsOf, W5cCtrsScope, W5cCtrsStatic, W5cCtrsWhen, When, Who, Zone,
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

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn o(g: &Game, x: ObjId) -> &bolt_core::game::Object {
    &g.objects[x.0 as usize]
}

fn om(g: &mut Game, x: ObjId) -> &mut bolt_core::game::Object {
    &mut g.objects[x.0 as usize]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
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

fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

fn cast_at(g: &mut Game, spell: &str, t: Target) {
    let b = g.add_card(0, cid(spell), Zone::Hand);
    act(g, Action::Cast(b));
    run(g, pick(vec![t]));
}

fn lane(e: W5cCtrsEffect) -> Effect {
    Effect::LaneW5cCtrs(e)
}

fn creature(name: &str) -> CardDef {
    CardDef::creature(name, "{1}", 2, 2, Keywords::NONE)
}

/// A creature with this trigger.
fn with_trigger(g: &mut Game, when: When, targets: Vec<Filter>, effects: Vec<Effect>) -> usize {
    let mut d = creature("Test Watcher");
    d.lp_pb.w3c_h.on = true;
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(targets, effects),
    });
    made_up(g, d)
}

#[test]
fn the_gate_stays_off_without_lane_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5cctrs.on);
    let w = with_trigger(
        &mut g,
        When::LaneW5cCtrs(W5cCtrsWhen::ThisDiesWithCounters),
        vec![],
        vec![],
    );
    put_def(&mut g, 0, w);
    assert!(g.w5cctrs.on);
}

#[test]
fn another_creature_dies_with_counters_puts_every_kind_on_the_watcher() {
    let mut g = game_with(4, 8);
    let put_on_source = lane(W5cCtrsEffect::PutCountersOf {
        of: W5cCtrsOf::Event,
        on: W5cCtrsOf::Source,
    });
    let w = with_trigger(
        &mut g,
        When::LaneW5cCtrs(W5cCtrsWhen::AnotherCreatureYouControlDiesWithCounters),
        vec![],
        vec![put_on_source],
    );
    let watcher = put_def(&mut g, 0, w);
    let bear = put(&mut g, 0, "Grizzly Bears");
    om(&mut g, bear).counters = 1;
    om(&mut g, bear).stun = 1;
    om(&mut g, bear).finality = false;
    om(&mut g, bear).keyword_counters = Keywords::TRAMPLE;
    cast_at(&mut g, "Murder", Target::Object(bear));
    assert_eq!((o(&g, watcher).counters, o(&g, watcher).stun), (1, 1));
    assert!(o(&g, watcher).keyword_counters.has(Keywords::TRAMPLE));
    // An opponent's creature, or one without counters: nothing.
    let theirs = put(&mut g, 2, "Grizzly Bears");
    om(&mut g, theirs).counters = 4;
    cast_at(&mut g, "Murder", Target::Object(theirs));
    let plain = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, "Murder", Target::Object(plain));
    assert_eq!(o(&g, watcher).counters, 1);
    // The watcher itself dying doesn't trigger its "another".
    om(&mut g, watcher).counters = 2;
    cast_at(&mut g, "Murder", Target::Object(watcher));
    assert!(g.items.is_empty());
}

#[test]
fn this_dies_with_counters_counts_them_and_makes_tapped_tokens() {
    let mut g = game_with(2, 2);
    let inkling = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Inkling")
        .expect("inkling");
    let w = with_trigger(
        &mut g,
        When::LaneW5cCtrs(W5cCtrsWhen::ThisDiesWithCounters),
        vec![],
        vec![lane(W5cCtrsEffect::TappedTokensPerAmount { def: inkling })],
    );
    let watcher = put_def(&mut g, 0, w);
    om(&mut g, watcher).counters = 2;
    om(&mut g, watcher).shield_counters = 0;
    om(&mut g, watcher).stun = 1;
    cast_at(&mut g, "Murder", Target::Object(watcher));
    let made: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Inkling")
        .collect();
    assert_eq!(made.len(), 3);
    assert!(made.iter().all(|&x| o(&g, x).tapped));
}

#[test]
fn return_with_finality_attacking_lets_the_controller_pick_the_player() {
    let mut g = game_with(4, 2);
    let back = lane(W5cCtrsEffect::ReturnFinality {
        card: W5cCtrsOf::Slot(0),
        tapped: true,
        attacking: true,
        haste_eot: false,
    });
    let gy = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(true),
        controller: Controller::You,
        ..Filter::ANY
    };
    let w = with_trigger(&mut g, When::Attacks, vec![gy], vec![back]);
    let a = put_def(&mut g, 0, w);
    let dead = g.add_card(0, cid("Colossal Dreadmaw"), Zone::Graveyard);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200);
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(a, 3));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for want in [Action::Target(Target::Object(dead)), Action::ChoosePlayer(2)] {
            if l.contains(&want) {
                return want;
            }
        }
        l[0]
    });
    assert_eq!(o(&g, dead).zone, Zone::Battlefield);
    assert!(o(&g, dead).finality && o(&g, dead).tapped);
    assert!(g.combat.as_ref().is_some_and(|c| c.attackers.contains(&dead)));
    // It wasn't declared: no attack triggers of its own (it has none), and it dies to exile.
    cast_at(&mut g, "Murder", Target::Object(dead));
    assert_eq!(o(&g, dead).zone, Zone::Exile);
}

#[test]
fn monstrosity_n_once_and_becomes_monstrous_amount() {
    let mut g = game_with(2, 0);
    let mut d = creature("Test Monster");
    d.activated.push(Activated {
        mana: ManaCost::default(),
        ability: Ability::new(vec![], vec![lane(W5cCtrsEffect::Monstrosity(2))]),
        ..Activated::default()
    });
    d.triggers.push(Trigger {
        when: When::LpHBecomesMonstrous,
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]),
    });
    let def = made_up(&mut g, d);
    let m = put_def(&mut g, 0, def);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, yes_or_first);
    assert_eq!(o(&g, m).counters, 2);
    assert_eq!(g.players[0].life, 43);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, yes_or_first);
    assert_eq!(o(&g, m).counters, 2);
    assert_eq!(g.players[0].life, 43, "it doesn't become monstrous again");
}

#[test]
fn another_of_each_kind_on_a_player_covers_experience_and_rad() {
    let mut g = game_with(4, 0);
    let mut d = creature("Test Broker");
    d.activated.push(Activated {
        mana: ManaCost::default(),
        ability: Ability::new(
            vec![Filter::PLAYER],
            vec![lane(W5cCtrsEffect::AnotherOfEachKind(0))],
        ),
        ..Activated::default()
    });
    let def = made_up(&mut g, d);
    let b = put_def(&mut g, 0, def);
    g.grpd.experience[2] = 2;
    g.t8.rad[2].0 = 1;
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!((g.grpd.experience[2], g.t8.rad[2].0), (3, 2));
    assert_eq!(g.players[2].poison, 0, "a kind they don't have stays at none");
}

#[test]
fn static_scopes_and_conditions() {
    let mut g = game_with(2, 0);
    let mut d = creature("Test Banner");
    d.lp_pb.w5c_ctrs.player_hexproof_if = Some(W5cCtrsStatic::HasCounter(2)); // a stun counter
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::W5cCtrs(W5cCtrsScope::YourBlockingCreatures),
        your_turn_only: false,
        condition: Some(StaticCondition::W5cCtrs(W5cCtrsStatic::HasCounter(2))),
        power: 5,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
    let def = made_up(&mut g, d);
    let banner = put_def(&mut g, 1, def);
    assert!(g.target_ok(&Filter::PLAYER, 0, Target::Player(1)));
    om(&mut g, banner).stun = 1;
    assert!(
        !g.target_ok(&Filter::PLAYER, 0, Target::Player(1)),
        "hexproof with the counter"
    );
    let attacker = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(attacker));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.power(blocker), 2, "not blocking yet");
    act(&mut g, Action::Block { blocker, attacker });
    act(&mut g, Action::FinishBlocks);
    assert_eq!(g.power(blocker), 7);
    assert_eq!(g.power(attacker), 2);
}

#[test]
fn no_creatures_attacked_condition() {
    let mut g = game_with(2, 0);
    let mut d = creature("Test Quiet");
    let mut a = Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
    a.condition = Some(Condition::W5cCtrs(W5cCtrsCond::NoCreaturesAttackedThisTurn));
    d.triggers.push(Trigger {
        when: When::EndStep { your_turn_only: true },
        ability: a,
    });
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    while g.active == 0 {
        let a = if matches!(g.pending, Pending::DeclareAttackers(_)) {
            Action::FinishAttacks
        } else {
            yes_or_first(&g)
        };
        act(&mut g, a);
    }
    assert_eq!(g.players[0].life, 41);
}
