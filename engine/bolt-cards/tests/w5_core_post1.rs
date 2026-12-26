//! Push 5 core, lane post1: speed, "can't attack or block unless", attacking despite defender, a
//! base P/T static with a condition, and cost reductions from any count (bolt-core
//! game/w5c_post1.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_post1.rs. Helpers copied from tests/w5_core_std1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCond, W3cDCount};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Condition, Decision, Effect, Game, Keywords,
    ManaCost, ManaSource, ObjId, Pending, Scope, Static, StaticCondition, Step, Target, Trigger,
    W5cPost1Cond, W5cPost1Count, W5cSmallCond, When, Who, Zone,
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
    if n > 2 {
        g.multi_combat = true;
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

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Answers targets with the first offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Player 0 casts Lightning Bolt at `t` and resolves it (and any triggers).
fn bolt(g: &mut Game, t: Target) {
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(g, Action::Cast(b));
    run(g, pick(vec![t]));
}

static SPEED: W3cACount = W3cACount::W5cPost1(W5cPost1Count::Speed);
const MAX: Condition = Condition::W5cPost1(W5cPost1Cond::MaxSpeed);

/// A vanilla 2/2 with "Start your engines!".
fn racer(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Racer", "{1}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_post1.start_engines = true;
    made_up(g, d)
}

fn bear(g: &mut Game) -> usize {
    made_up(g, CardDef::creature("Test Bear", "{1}", 2, 2, Keywords::NONE))
}

// ---- speed ----

#[test]
fn the_gate_stays_off_without_lane_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5cp1.on);
    let r = racer(&mut g);
    put_def(&mut g, 0, r);
    assert!(g.w5cp1.on);
}

#[test]
fn start_your_engines_gives_speed_one_and_control_changes_keep_it() {
    let mut g = game_with(4, 5);
    let r = racer(&mut g);
    let x = put_def(&mut g, 0, r);
    bolt(&mut g, Target::Player(0)); // state-based actions run as play goes on; your own loss: no trigger
    assert_eq!((0..4).map(|p| g.speed(p)).collect::<Vec<_>>(), vec![1, 0, 0, 0]);
    // Seat 2 gains control of it: speed 1 for seat 2; seat 0 keeps theirs.
    g.objects[x.0 as usize].controller = 2;
    bolt(&mut g, Target::Player(0));
    assert_eq!((g.speed(0), g.speed(2)), (1, 1));
}

#[test]
fn speed_rises_once_a_turn_when_an_opponent_loses_life_on_your_turn() {
    let mut g = game_with(4, 5);
    let r = racer(&mut g);
    put_def(&mut g, 0, r);
    bolt(&mut g, Target::Player(0)); // your own life loss: nothing
    assert_eq!(g.speed(0), 1);
    // Seat 2 loses life on seat 0's turn: the trigger goes on the stack and can be answered.
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(2)));
    let mut seen = false;
    for _ in 0..20 {
        if g.items
            .iter()
            .any(|i| i.kind == bolt_core::game::StackKind::W5cPost1Speed)
        {
            seen = true;
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    assert!(seen, "the speed trigger uses the stack");
    assert_eq!(g.speed(0), 1, "not yet: it hasn't resolved");
    settle(&mut g);
    assert_eq!(g.speed(0), 2);
    bolt(&mut g, Target::Player(1));
    assert_eq!(g.speed(0), 2, "only once each turn");
    // Max speed is 4.
    g.w5cp1.speed[0] = 4;
    g.w5cp1.triggered_turn[0] = 0;
    bolt(&mut g, Target::Player(3));
    assert_eq!(g.speed(0), 4);
}

#[test]
fn speed_doesnt_rise_on_an_opponents_turn_or_without_speed() {
    let mut g = game_with(2, 3);
    let r = racer(&mut g);
    put_def(&mut g, 0, r);
    settle(&mut g);
    // Seat 1's turn: seat 0's Bolt at seat 1 (an instant) doesn't raise seat 0's speed.
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.items.is_empty()
    });
    // Seat 1 bolts seat 0 on seat 1's turn: seat 0's speed doesn't rise (not their turn), and
    // seat 1 has none to raise.
    let b1 = g.add_card(1, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(b1));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!((g.speed(0), g.speed(1)), (1, 0), "seat 1 has no speed to raise");
}

#[test]
fn max_speed_triggers_are_checked_as_they_trigger_only() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Watcher", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_post1.start_engines = true;
    d.triggers.push(Trigger {
        when: When::YouDraw,
        ability: Ability {
            condition: Some(MAX),
            ..Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }])
        },
    });
    d.activated.push(Activated {
        mana: ManaCost::parse("{1}").unwrap(),
        ability: Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
        ..Activated::default()
    });
    let def = made_up(&mut g, d);
    let w = put_def(&mut g, 0, def);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.players[0].life, 40, "not at max speed: it doesn't trigger");
    g.w5cp1.speed[0] = 4;
    act(&mut g, Action::Activate(w, 0));
    let mut guard = 0;
    while !g
        .items
        .iter()
        .any(|i| i.source == w && matches!(i.kind, bolt_core::game::StackKind::Trigger(_)))
    {
        guard += 1;
        assert!(guard < 20);
        act(&mut g, Action::PassPriority);
    }
    g.w5cp1.speed[0] = 3; // max speed lost before it resolves: it still resolves
    settle(&mut g);
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn max_speed_activated_and_static_abilities() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Pit Crew", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_post1.start_engines = true;
    d.activated.push(Activated {
        mana: ManaCost::parse("{1}").unwrap(),
        lpa_only_if: Some(MAX),
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]),
        ..Activated::default()
    });
    d.statics.push(Static {
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(StaticCondition::W5cSmallCountAtLeast(&SPEED, 4)),
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 2,
        toughness: 0,
        keywords: Keywords::FLYING,
        set_colors: None,
        becomes_land: false,
    });
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    assert!(!legal(&g, Action::Activate(x, 0)));
    assert_eq!(g.power(x), 1);
    g.w5cp1.speed[0] = 4;
    assert!(legal(&g, Action::Activate(x, 0)));
    assert_eq!(g.power(x), 3);
    assert!(g.keywords(x).has(Keywords::FLYING));
}

#[test]
fn max_speed_mana_damage_draws_and_graveyard_cast() {
    // Mana: two at max speed; none unless at max speed.
    let mut g = game_with(2, 0);
    let mut two = CardDef::creature("Test Two", "{1}", 1, 1, Keywords::NONE);
    two.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
    two.lp_pb.w5c_post1.mana_two_at_max_speed = true;
    let def = made_up(&mut g, two);
    put_def(&mut g, 0, def);
    let stone = g.add_card(0, cid("Mind Stone"), Zone::Hand);
    assert!(!legal(&g, Action::Cast(stone)));
    g.w5cp1.speed[0] = 4;
    assert!(legal(&g, Action::Cast(stone)));

    // Damage: plus 1 to opponents and their permanents only.
    let mut g = game_with(4, 2);
    let mut plus = CardDef::creature("Test Booster", "{1}", 1, 1, Keywords::NONE);
    plus.lp_pb.w5c_post1.damage_plus_one_at_max_speed = true;
    let def = made_up(&mut g, plus);
    put_def(&mut g, 0, def);
    g.w5cp1.speed[0] = 4;
    bolt(&mut g, Target::Player(2));
    bolt(&mut g, Target::Player(0));
    assert_eq!((g.players[0].life, g.players[2].life), (37, 36));

    // Draws: each effect doubles once (two of them: four cards per draw).
    let mut g = game_with(2, 2);
    let mut dd = CardDef::creature("Test Reader", "{1}", 1, 1, Keywords::NONE);
    dd.lp_pb.w5c_post1.draws_two_at_max_speed = true;
    let def = made_up(&mut g, dd);
    put_def(&mut g, 0, def);
    put_def(&mut g, 0, def);
    g.w5cp1.speed[0] = 4;
    let lib = g.players[0].library.len();
    let opt = g.add_card(0, cid("Opt"), Zone::Hand);
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert_eq!(g.players[0].library.len(), lib - 4, "the draw becomes four");

    // Graveyard cast: its owner, at max speed.
    let mut g = game_with(2, 2);
    let mut gy = CardDef::creature("Test Returner", "{1}", 1, 1, Keywords::NONE);
    gy.lp_pb.w5c_post1.graveyard_cast_at_max_speed = true;
    let def = made_up(&mut g, gy);
    let c = g.add_card(0, def, Zone::Graveyard);
    let castable = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(*a, Action::Cast(x) | Action::CastFromGraveyard(x) if x == c))
    };
    assert!(!castable(&g));
    g.w5cp1.speed[1] = 4;
    assert!(!castable(&g), "another player's speed doesn't count");
    g.w5cp1.speed[0] = 4;
    assert!(castable(&g));
}

// ---- attacking and blocking ----

#[test]
fn cant_attack_or_block_unless_and_cant_attack_unless() {
    let mut g = game_with(2, 1);
    let mut both = CardDef::creature("Test Gated", "{1}", 3, 3, Keywords::NONE);
    both.lp_pb.w5c_post1.fights_only_if = Some(MAX);
    let both = made_up(&mut g, both);
    let mut atk = CardDef::creature("Test Shy", "{1}", 3, 3, Keywords::NONE);
    static TWO_OTHERS: W3cACount = W3cACount::Permanents(
        W3cAWho::You,
        W3cAWhat {
            creature: true,
            other: true,
            ..W3cAWhat::ANY
        },
    );
    atk.lp_pb.w5c_post1.attacks_only_if =
        Some(Condition::W5cSmall(W5cSmallCond::CountAtLeast(&TWO_OTHERS, 2)));
    let atk = made_up(&mut g, atk);
    let a = put_def(&mut g, 0, both);
    let s = put_def(&mut g, 0, atk);
    let mut h = g.clone();
    to_attacks(&mut g);
    assert!(!may_attack(&g, a));
    assert!(!may_attack(&g, s), "one other creature");
    let b = bear(&mut h);
    put_def(&mut h, 0, b);
    to_attacks(&mut h);
    assert!(may_attack(&h, s), "two other creatures");

    // Blocking: Test Gated can't block; the "can't attack unless" one can.
    let mut g = game_with(2, 1);
    let both = made_up(&mut g, {
        let mut d = CardDef::creature("Test Gated", "{1}", 3, 3, Keywords::NONE);
        d.lp_pb.w5c_post1.fights_only_if = Some(MAX);
        d
    });
    let shy = made_up(&mut g, {
        let mut d = CardDef::creature("Test Shy", "{1}", 3, 3, Keywords::NONE);
        d.lp_pb.w5c_post1.attacks_only_if = Some(MAX);
        d
    });
    let b = bear(&mut g);
    let gated = put_def(&mut g, 1, both);
    let shy = put_def(&mut g, 1, shy);
    let attacker = put_def(&mut g, 0, b);
    to_attacks(&mut g);
    act(&mut g, Action::Attack(attacker));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(!legal(
        &g,
        Action::Block {
            blocker: gated,
            attacker
        }
    ));
    assert!(legal(
        &g,
        Action::Block {
            blocker: shy,
            attacker
        }
    ));
    g.w5cp1.speed[1] = 4;
    assert!(legal(
        &g,
        Action::Block {
            blocker: gated,
            attacker
        }
    ));
}

#[test]
fn attacks_despite_defender_while_its_condition_holds() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Wall", "{1}", 0, 4, Keywords::DEFENDER);
    d.lp_pb.w5c_post1.attacks_despite_defender_if = Some(MAX);
    let def = made_up(&mut g, d);
    let w = put_def(&mut g, 0, def);
    let mut h = g.clone();
    to_attacks(&mut g);
    assert!(!may_attack(&g, w));
    let _ = Keywords::DEFENDER;
    h.w5cp1.speed[0] = 4;
    to_attacks(&mut h);
    assert!(may_attack(&h, w));
}

// ---- a base P/T static with a condition ----

#[test]
fn base_pt_static_reads_its_condition_only_when_asked() {
    static IN_GRAVEYARD: W3cACount = W3cACount::Cards(W3cAWho::You, W3cAWhat::ANY);
    let make = |flag: bool| {
        let mut d = CardDef::creature("Test Shifter", "{1}", 1, 1, Keywords::NONE);
        d.statics.push(Static {
            scope: Scope::This,
            your_turn_only: false,
            condition: Some(StaticCondition::W5cSmallCountAtLeast(&IN_GRAVEYARD, 2)),
            subtype: None,
            lose_abilities: false,
            base_pt: Some((5, 5)),
            protection: [false; 5],
            scale: None,
            power: 0,
            toughness: 0,
            keywords: Keywords::NONE,
            set_colors: None,
            becomes_land: false,
        });
        d.lp_pb.w5c_post1.base_pt_while_condition = flag;
        d
    };
    let mut g = game_with(2, 0);
    let old = made_up(&mut g, make(false));
    let new = made_up(&mut g, make(true));
    let o = put_def(&mut g, 0, old);
    let n = put_def(&mut g, 0, new);
    assert_eq!(g.power(o), 5, "unflagged: as before, the condition isn't read");
    assert_eq!(g.power(n), 1);
    g.add_card(0, cid("Plains"), Zone::Graveyard);
    g.add_card(0, cid("Plains"), Zone::Graveyard);
    assert_eq!((g.power(n), g.toughness(n)), (5, 5));
}

// ---- cost reductions ----

#[test]
fn cost_reductions_from_a_count_and_a_lane_small_condition() {
    static SWAMPS: W3cACount = W3cACount::Cards(W3cAWho::You, W3cAWhat::ANY);
    let mut g = game_with(2, 0);
    let mut per = CardDef::creature("Test Per", "{4}", 1, 1, Keywords::NONE);
    per.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&SWAMPS), 1));
    let per = made_up(&mut g, per);
    let mut cond = CardDef::creature("Test If", "{3}", 1, 1, Keywords::NONE);
    cond.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(
        W3cDCond::W5cPost1(W5cSmallCond::CountAtLeast(&SPEED, 4)),
        3,
    ));
    let cond = made_up(&mut g, cond);
    let p = g.add_card(0, per, Zone::Hand);
    let c = g.add_card(0, cond, Zone::Hand);
    for _ in 0..3 {
        g.add_card(0, cid("Plains"), Zone::Graveyard);
    }
    assert!(!legal(&g, Action::Cast(p)));
    assert!(!legal(&g, Action::Cast(c)));
    g.add_card(0, cid("Plains"), Zone::Graveyard);
    g.w5cp1.speed[0] = 4;
    assert!(legal(&g, Action::Cast(p)));
    assert!(legal(&g, Action::Cast(c)));
}

#[test]
fn the_speed_trigger_resolves_after_its_source_has_left() {
    let mut g = game_with(4, 5);
    let r = racer(&mut g);
    let x = put_def(&mut g, 0, r);
    bolt(&mut g, Target::Player(0)); // speed 1, no trigger
    assert_eq!(g.speed(0), 1);
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(2)));
    let mut guard = 0;
    while !g
        .items
        .iter()
        .any(|i| i.kind == bolt_core::game::StackKind::W5cPost1Speed)
    {
        guard += 1;
        assert!(guard < 20);
        act(&mut g, Action::PassPriority);
    }
    // In response, its source dies: the trigger isn't associated with it and still resolves.
    let kill = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(kill));
    run(&mut g, pick(vec![Target::Object(x)]));
    assert_eq!(g.objects[x.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.speed(0), 2);
}
