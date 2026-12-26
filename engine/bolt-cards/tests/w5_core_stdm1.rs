//! Push 5 core, lane stdm1: each piece of bolt-core game/w5c_stdm1.rs tested on a made-up card
//! that opts in. The real cards are in tests/w5_stdm1.rs. Helpers copied from
//! tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Condition, Filter, Scope, Static, StaticCondition, Trigger, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, W5cStdm1Check, W5cStdm1Effect, W5cStdm1Ext, W5cStdm1StaticCond, W5cStdm1When, Zone,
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

/// Passes priority until `done` (no attacks or blocks; the first legal answer to anything else).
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

// ---- the gate ----

/// No card here has lane text a hook reads, so the hooks stay off; one that does turns them on.
#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5csm.on);
    put(&mut g, 0, "Grizzly Bears");
    g.add_card(0, cid("Practiced Offense"), Zone::Hand); // an effect only: no hook
    assert!(!g.w5csm.on);
    g.add_card(0, cid("Georgiou, Terran Emperor"), Zone::Hand);
    assert!(g.w5csm.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Liliana the Faultless"), Zone::Library);
    assert!(g.w5csm.on, "a lane trigger turns the hooks on");
}

// ---- no loss for life ----

#[test]
fn no_loss_for_life_keeps_its_controller_in_at_zero_life_only_while_it_is_there() {
    for with_it in [true, false] {
        let mut g = game_with(2, 1);
        let mut d = CardDef::creature("Test Survivor", "{0}", 1, 1, Keywords::NONE);
        d.lp_pb.w5c_stdm1.no_loss_for_life = with_it;
        let def = made_up(&mut g, d);
        put_def(&mut g, 0, def);
        let drain = made_up(
            &mut g,
            sorcery(
                "Test Drain",
                "{0}",
                vec![],
                vec![Effect::LoseLife { who: Who::You, n: 45 }],
            ),
        );
        let c = g.add_card(0, drain, Zone::Hand);
        act(&mut g, Action::Cast(c));
        run(&mut g, first);
        assert_eq!(g.players[0].life, -5);
        assert_eq!(g.players[0].lost, !with_it);
    }
}

/// Poison still loses with the piece on the battlefield.
#[test]
fn no_loss_for_life_leaves_the_other_ways_to_lose() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Survivor", "{0}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_stdm1.no_loss_for_life = true;
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    g.players[0].life = -2;
    g.players[0].poison = 10;
    let drain = made_up(
        &mut g,
        sorcery(
            "Test Drain",
            "{0}",
            vec![],
            vec![Effect::LoseLife { who: Who::You, n: 1 }],
        ),
    );
    let c = g.add_card(0, drain, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(g.players[0].lost);
}

// ---- shields and hexproof ----

#[test]
fn a_shielded_permanent_gives_you_and_other_heroes_hexproof_until_the_counter_is_gone() {
    let mut g = game_with(4, 1);
    let mut d = CardDef::creature("Test Captain", "{0}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_stdm1.you_hexproof_while_shielded = true;
    d.statics.push(Static {
        scope: Scope::OtherYourSubtype("Hero"),
        your_turn_only: false,
        condition: Some(StaticCondition::W5cStdm1(W5cStdm1StaticCond::ShieldCounterOnThis)),
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::HEXPROOF,
        set_colors: None,
        becomes_land: false,
    });
    let def = made_up(&mut g, d);
    let cap = put_def(&mut g, 2, def);
    g.objects[cap.0 as usize].shield_counters = 1;
    let mut hero = CardDef::creature("Test Hero", "{0}", 1, 1, Keywords::NONE);
    hero.subtypes = vec!["Hero".to_string()];
    let hero = made_up(&mut g, hero);
    let h = put_def(&mut g, 2, hero);
    assert!(g.keywords(h).has(Keywords::HEXPROOF));
    assert!(!g.keywords(cap).has(Keywords::HEXPROOF), "other Heroes only");
    // Seat 0 can't target seat 2 or its Hero; seat 1 is still a target.
    let ping = made_up(
        &mut g,
        sorcery(
            "Test Ping",
            "{0}",
            vec![Filter::ANY],
            vec![Effect::LoseLife {
                who: Who::TargetPlayer(0),
                n: 1,
            }],
        ),
    );
    let c = g.add_card(0, ping, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(Target::Player(2))));
    assert!(!l.contains(&Action::Target(Target::Object(h))));
    assert!(l.contains(&Action::Target(Target::Player(1))));
    assert!(l.contains(&Action::Target(Target::Object(cap))));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, first);
    g.objects[cap.0 as usize].shield_counters = 0;
    assert!(!g.keywords(h).has(Keywords::HEXPROOF));
    let c = g.add_card(0, ping, Zone::Hand);
    act(&mut g, Action::Cast(c));
    assert!(g.legal_actions().contains(&Action::Target(Target::Player(2))));
}

// ---- triggers ----

#[test]
fn another_creature_or_planeswalker_entering_triggers_once() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Watcher", "{0}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::LaneW5cStdm1(W5cStdm1When::AnotherCreatureOrPlaneswalkerYouControlEnters),
        ability: Ability::new(vec![], vec![gain(1)]),
    });
    let def = made_up(&mut g, d);
    let w = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(w));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 40, "not itself");
    for name in ["Grizzly Bears", "Ajani Goldmane"] {
        let c = g.add_card(0, cid(name), Zone::Hand);
        act(&mut g, Action::Cast(c));
        run(&mut g, first);
    }
    assert_eq!(g.players[0].life, 42, "a creature, then a planeswalker");
    let c = g.add_card(1, cid("Grizzly Bears"), Zone::Battlefield);
    let _ = c;
    run(&mut g, first);
    assert_eq!(g.players[0].life, 42, "not an opponent's");
    let l = g.add_card(0, cid("Island"), Zone::Hand);
    act(&mut g, Action::PlayLand(l));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 42, "not a land");
}

// ---- target checks ----

#[test]
fn a_creature_or_planeswalker_card_check_limits_graveyard_targets() {
    let mut g = game_with(2, 1);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let ajani = g.add_card(0, cid("Ajani Goldmane"), Zone::Graveyard);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    let f = Filter {
        graveyard: Some(false),
        players: false,
        creatures: false,
        planeswalkers: false,
        controller: bolt_core::effect::Controller::You,
        lp_pd_check: bolt_core::LpPdCheck::W5cStdm1(W5cStdm1Check::CreatureOrPlaneswalkerCard),
        ..Filter::ANY
    };
    let def = made_up(
        &mut g,
        sorcery("Test Raise", "{0}", vec![f], vec![Effect::Reanimate(0)]),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let mut t = object_targets(&g);
    t.sort();
    let mut want = vec![bears, ajani];
    want.sort();
    assert_eq!(t, want);
    assert!(!t.contains(&bolt));
    act(&mut g, Action::Target(Target::Object(ajani)));
    run(&mut g, first);
    assert_eq!(g.objects[ajani.0 as usize].zone, Zone::Battlefield);
}

// ---- effects ----

#[test]
fn tokens_come_only_if_life_is_zero_or_less() {
    let mut g = game_with(2, 1);
    let tok = cid("Grizzly Bears");
    let fx = vec![
        Effect::LoseLife { who: Who::You, n: 39 },
        Effect::LaneW5cStdm1(W5cStdm1Effect::TokensIfNoLife { def: tok, n: 2 }),
    ];
    let def = made_up(&mut g, sorcery("Test Gamble", "{0}", vec![], fx.clone()));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Grizzly Bears")
            .count(),
        0,
        "1 life"
    );
    let mut d = CardDef::creature("Test Survivor", "{0}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_stdm1.no_loss_for_life = true;
    let s = made_up(&mut g, d);
    put_def(&mut g, 0, s);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Grizzly Bears")
            .count(),
        2
    );
}

#[test]
fn the_choice_of_double_strike_or_lifelink_is_asked_as_it_resolves() {
    for (answer, want) in [(0u8, Keywords::DOUBLE_STRIKE), (1, Keywords::LIFELINK)] {
        let mut g = game_with(2, 1);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let fx = vec![Effect::LaneW5cStdm1(W5cStdm1Effect::DoubleStrikeOrLifelink(0))];
        let def = made_up(&mut g, sorcery("Test Drill", "{0}", vec![Filter::CREATURE], fx));
        let c = g.add_card(0, def, Zone::Hand);
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Object(bear)));
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
                assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
                Action::Mode(answer)
            } else {
                first(g)
            }
        });
        assert!(g.keywords(bear).has(want));
        let other = if answer == 0 {
            Keywords::LIFELINK
        } else {
            Keywords::DOUBLE_STRIKE
        };
        assert!(!g.keywords(bear).has(other));
    }
}

// ---- branches, land plays, target checks ----

/// 4 seats: the branch reads the targeted player (seat 2), not the caster or the next seat.
#[test]
fn the_lost_life_branch_reads_the_target_player() {
    let mut g = game_with(4, 1);
    let fx = vec![Effect::LaneW5cStdm1(W5cStdm1Effect::IfTargetLostLife {
        slot: 0,
        then: &[Effect::GainLife { who: Who::You, n: 5 }],
        otherwise: &[Effect::GainLife { who: Who::You, n: 1 }],
    })];
    let def = made_up(&mut g, sorcery("Test Probe", "{0}", vec![Filter::PLAYER], fx));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert_eq!(life(&g), vec![41, 40, 40, 40]);
    g.players[1].life = 39;
    g.life_lost_this_turn[1] = true;
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert_eq!(life(&g)[0], 42, "seat 1 lost life, not seat 2");
    g.life_lost_this_turn[2] = true;
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert_eq!(life(&g)[0], 47);
}

#[test]
fn an_additional_land_only_while_you_control_another_of_the_subtype() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Scout", "{0}", 1, 1, Keywords::NONE);
    d.subtypes = vec!["Elf".to_string()];
    d.lp_pb.w5c_stdm1.extra_land_with_another = Some("Elf");
    let scout = made_up(&mut g, d);
    put_def(&mut g, 0, scout);
    let lands: Vec<ObjId> = (0..3).map(|_| g.add_card(0, cid("Forest"), Zone::Hand)).collect();
    act(&mut g, Action::PlayLand(lands[0]));
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(lands[1])),
        "itself doesn't count"
    );
    put(&mut g, 1, "Llanowar Elves");
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(lands[1])),
        "an opponent's Elf doesn't"
    );
    put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::PlayLand(lands[1]));
    assert!(!g.legal_actions().contains(&Action::PlayLand(lands[2])));
}

#[test]
fn any_other_target_excludes_the_first_target() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = Filter {
        lp_pd_check: bolt_core::effect::LpPdCheck::W5cStdm1(W5cStdm1Check::NotFirstTarget),
        ..Filter::ANY
    };
    let fx = vec![Effect::DamageEqualSlotPower { from: 0, to: 1 }];
    let def = made_up(
        &mut g,
        sorcery("Test Fling", "{0}", vec![Filter::CREATURE, other], fx),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bear)));
    assert!(!object_targets(&g).contains(&bear));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, first);
    assert_eq!(life(&g), vec![40, 38]);
}

/// The last mode ("both") is offered only after a permanent card went to its caster's graveyard
/// this turn.
#[test]
fn the_both_mode_needs_a_descent_this_turn() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::spell("Test Fork", "{0}", false, Ability::new(vec![], vec![gain(1)]));
    d.modes = vec![
        Ability::new(vec![], vec![gain(1)]),
        Ability::new(vec![], vec![gain(2)]),
        Ability::new(vec![], vec![gain(1), gain(2)]),
    ];
    d.lp_pb.w5c_stdm1.last_mode_needs_descended = true;
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let offered = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::CastModal(x, _) if *x == c))
            .count()
    };
    let before = offered(&g);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Object(bear)));
    run(&mut g, first);
    assert_eq!(offered(&g), before + 1, "descended: both offered");
}
