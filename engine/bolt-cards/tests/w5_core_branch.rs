//! Push 5 core, lane branch: tracking, conditions, branches, optional sacrifices and the library
//! and graveyard effects (bolt-core game/w5c_branch.rs), each tested on a made-up card that opts
//! in. The real cards are in tests/w5_branch.rs. Helpers copied from tests/w5_core_cond.rs.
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
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, W5cBranchEffect, W5cBranchIf, W5cBranchKinds, W5cBranchSlot, W5cBranchTest, W5cBranchTo, Zone,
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

/// A made-up sorcery for {0} that opts into the lane.
fn sorcery(g: &mut Game, targets: Vec<Filter>, effects: Vec<Effect>) -> ObjId {
    let mut d = CardDef::spell("Test Branch", "{0}", false, Ability::new(targets, effects));
    d.lp_pb.w5c_branch.on = true;
    let def = made_up(g, d);
    g.add_card(0, def, Zone::Hand)
}

fn lane(e: W5cBranchEffect) -> Effect {
    Effect::LaneW5cBranch(e)
}

fn branch(test: W5cBranchTest, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    lane(W5cBranchEffect::If {
        test: Box::leak(Box::new(test)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// Casts a made-up {0} sorcery whose only effect gains 1 life if `c` holds; whether it did.
fn check(g: &mut Game, c: W5cBranchIf) -> bool {
    let life = g.players[0].life;
    let s = sorcery(
        g,
        vec![],
        vec![branch(W5cBranchTest::Is(c), vec![gain(1)], vec![])],
    );
    act(g, Action::Cast(s));
    run(g, first);
    g.players[0].life > life
}

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5cbr.on);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5cbr.on);
    assert!(g.w5cbr.entered.is_empty());
    g.add_card(0, cid("Targ Wrangler"), Zone::Hand);
    assert!(g.w5cbr.on);
}

// ---- branches on a target ----

/// The check runs before the destroy, so "its mana value was" sees the permanent.
#[test]
fn a_slot_check_reads_the_target_before_it_moves() {
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    let e = branch(
        W5cBranchTest::Slot(0, W5cBranchSlot::ManaValueAtMost(2)),
        vec![Effect::Destroy(0), gain(5)],
        vec![Effect::Destroy(0)],
    );
    let s = sorcery(&mut g, vec![Filter::CREATURE], vec![e]);
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        if g.legal_actions().contains(&Action::Target(Target::Object(bear))) {
            Action::Target(Target::Object(bear))
        } else {
            first(g)
        }
    });
    assert_eq!(g.objects[bear.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 45);
    let e = branch(
        W5cBranchTest::Not(&W5cBranchTest::Slot(0, W5cBranchSlot::ManaValueAtMost(2))),
        vec![gain(1)],
        vec![],
    );
    let s = sorcery(&mut g, vec![Filter::CREATURE], vec![e]);
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        if g.legal_actions().contains(&Action::Target(Target::Object(maw))) {
            Action::Target(Target::Object(maw))
        } else {
            first(g)
        }
    });
    assert_eq!(g.players[0].life, 46, "the negation");
}

// ---- sacrifices ----

/// "Sacrifice a nonland permanent": the player picks among their nonland permanents only.
#[test]
fn sacrifice_one_offers_only_matching_permanents() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Mind Stone");
    let nonland = W5cBranchKinds {
        nonland: true,
        ..W5cBranchKinds::ANY
    };
    let s = sorcery(&mut g, vec![], vec![lane(W5cBranchEffect::SacrificeOne(nonland))]);
    act(&mut g, Action::Cast(s));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if let Some(Decision::SacrificeOneOf { cards }) = &g.decision {
            offered = cards.clone();
            return Action::Pick(ring);
        }
        first(g)
    });
    offered.sort();
    let mut want = vec![bear, ring];
    want.sort();
    assert_eq!(offered, want);
    assert_eq!(g.objects[ring.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.w5cbr.sacrificed, Some(ring));
    assert!(check(&mut g, W5cBranchIf::CanSacrifice(nonland)));
    let token_or_land = W5cBranchKinds {
        token: true,
        land: true,
        ..W5cBranchKinds::ANY
    };
    let artifact_other = W5cBranchKinds {
        artifact: true,
        other: true,
        ..W5cBranchKinds::ANY
    };
    assert!(check(&mut g, W5cBranchIf::CanSacrifice(token_or_land)));
    assert!(!check(&mut g, W5cBranchIf::CanSacrifice(artifact_other)));
}

// ---- library and graveyard ----

#[test]
fn return_card_else_picks_from_the_graveyard_or_runs_otherwise() {
    let mut g = game_with(2, 1);
    let forest = g.add_card(0, cid("Forest"), Zone::Graveyard);
    let land = W5cBranchKinds {
        land: true,
        ..W5cBranchKinds::ANY
    };
    let back = lane(W5cBranchEffect::ReturnCardElse {
        kinds: land,
        otherwise: vec![gain(3)].leak(),
    });
    let s = sorcery(&mut g, vec![], vec![back]);
    act(&mut g, Action::Cast(s));
    run(&mut g, first);
    assert_eq!(g.objects[forest.0 as usize].zone, Zone::Hand);
    assert_eq!(g.players[0].life, 40);
    let s = sorcery(&mut g, vec![], vec![back]);
    act(&mut g, Action::Cast(s));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 43, "no land card: otherwise");
}

#[test]
fn the_top_card_moves_and_is_checked() {
    let mut g = game_with(2, 1);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let small = W5cBranchKinds {
        permanent: true,
        mv_at_most: Some(1),
        ..W5cBranchKinds::ANY
    };
    let tiny = W5cBranchKinds {
        permanent: true,
        mv_at_most: Some(0),
        ..W5cBranchKinds::ANY
    };
    assert!(check(&mut g, W5cBranchIf::TopOfLibrary(small)));
    assert!(!check(&mut g, W5cBranchIf::TopOfLibrary(tiny)));
    let s = sorcery(
        &mut g,
        vec![],
        vec![lane(W5cBranchEffect::TopTo(W5cBranchTo::BattlefieldTapped))],
    );
    act(&mut g, Action::Cast(s));
    run(&mut g, first);
    assert_eq!(g.objects[ring.0 as usize].zone, Zone::Battlefield);
    assert!(g.objects[ring.0 as usize].tapped);
}

// ---- tracking ----

#[test]
fn returned_and_exiled_this_turn_end_with_the_turn() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!check(&mut g, W5cBranchIf::ReturnedToYourHandThisTurn));
    let s = sorcery(&mut g, vec![Filter::CREATURE], vec![Effect::Bounce(0)]);
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        if g.legal_actions()
            .contains(&Action::Target(Target::Object(theirs)))
        {
            Action::Target(Target::Object(theirs))
        } else {
            first(g)
        }
    });
    assert!(
        !check(&mut g, W5cBranchIf::ReturnedToYourHandThisTurn),
        "to its owner's hand"
    );
    let s = sorcery(&mut g, vec![Filter::CREATURE], vec![Effect::Bounce(0)]);
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        if g.legal_actions().contains(&Action::Target(Target::Object(bear))) {
            Action::Target(Target::Object(bear))
        } else {
            first(g)
        }
    });
    assert!(check(&mut g, W5cBranchIf::ReturnedToYourHandThisTurn));
    assert!(!check(&mut g, W5cBranchIf::CardsExiledThisTurn));
    put(&mut g, 1, "Grizzly Bears"); // both bears went back: something to exile
    let s = sorcery(&mut g, vec![Filter::CREATURE], vec![Effect::Exile(0)]);
    act(&mut g, Action::Cast(s));
    run(&mut g, first);
    assert!(check(&mut g, W5cBranchIf::CardsExiledThisTurn));
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(!g.w5cbr_holds(W5cBranchIf::ReturnedToYourHandThisTurn, 0));
}

#[test]
fn noncombat_damage_last_turn_is_the_turn_before() {
    let mut g = game_with(2, 1);
    let s = sorcery(
        &mut g,
        vec![],
        vec![Effect::Damage {
            amount: 2,
            kicked: None,
            to: bolt_core::effect::Recipient::EachOpponent,
        }],
    );
    act(&mut g, Action::Cast(s));
    run(&mut g, first);
    assert!(check(&mut g, W5cBranchIf::OpponentDealtNoncombatThisTurn));
    assert!(!check(&mut g, W5cBranchIf::OpponentDealtNoncombatLastTurn));
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(g.w5cbr_holds(W5cBranchIf::OpponentDealtNoncombatLastTurn, 0));
    assert!(!g.w5cbr_holds(W5cBranchIf::OpponentDealtNoncombatThisTurn, 0));
    assert!(
        !g.w5cbr_holds(W5cBranchIf::OpponentDealtNoncombatLastTurn, 1),
        "only to opponents"
    );
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert!(!g.w5cbr_holds(W5cBranchIf::OpponentDealtNoncombatLastTurn, 0));
}

/// An artifact token entering under you counts; one entering under an opponent doesn't.
#[test]
fn entered_this_turn_counts_tokens_by_controller() {
    let mut g = game_with(2, 1);
    let art = W5cBranchKinds {
        artifact: true,
        ..W5cBranchKinds::ANY
    };
    let treasure = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .unwrap();
    let s = sorcery(
        &mut g,
        vec![],
        vec![Effect::CreateToken {
            who: Who::EachOpponent,
            def: treasure,
            n: 1,
        }],
    );
    act(&mut g, Action::Cast(s));
    run(&mut g, first);
    assert!(!check(&mut g, W5cBranchIf::EnteredUnderYouThisTurn(art)));
    let treasure = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .unwrap();
    let s = sorcery(
        &mut g,
        vec![],
        vec![Effect::CreateToken {
            who: Who::You,
            def: treasure,
            n: 1,
        }],
    );
    act(&mut g, Action::Cast(s));
    run(&mut g, first);
    assert!(check(&mut g, W5cBranchIf::EnteredUnderYouThisTurn(art)));
}
