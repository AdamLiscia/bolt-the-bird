//! Push 5 core, round 2 lane kwt1: dilemmas, an enduring story and the new trigger shapes
//! (bolt-core game/w5c_kwt1.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_kwt1.rs. Helpers copied from tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Condition, Filter, StaticCondition, Trigger, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Effect, Game, Keywords, ObjId, Pending, Step, Target,
    W5cKwt1Cond, W5cKwt1Enters, W5cKwt1When, Zone,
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

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn settle(g: &mut Game) {
    run(g, first);
}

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

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// A 1/1 with this trigger (gain `n` life).
fn watcher(g: &mut Game, when: When, n: i32) -> usize {
    let mut d = CardDef::creature("Test Watcher", "{0}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(vec![], vec![gain(n)]),
    });
    made_up(g, d)
}

const ENTERS: W5cKwt1Enters = W5cKwt1Enters {
    creature: false,
    planeswalker: false,
    artifact: false,
    land: false,
    subtype: None,
    keywords: None,
    nontoken: false,
    other: false,
    opponents: false,
    pt: None,
};

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5ckw.on);
    put(&mut g, 0, "Grizzly Bears");
    g.add_card(0, cid("Surgical Precision"), Zone::Hand);
    assert!(!g.w5ckw.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Seven of Nine"), Zone::Hand);
    assert!(g.w5ckw.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Ori, Keeper of Songs"), Zone::Library);
    assert!(g.w5ckw.on, "a storied card");
    let mut g = game_with(2, 1);
    g.add_card(0, cid("The Caretaker"), Zone::Hand);
    assert!(g.w5ckw.on, "only a lane condition");
}

/// Without the lane's cards nothing is counted or recorded.
#[test]
fn nothing_is_recorded_while_the_gate_is_off() {
    let mut g = game_with(2, 2);
    let c = g.add_card(0, cid("Surgical Precision"), Zone::Hand);
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(g.w5ckw.dilemmas[0], (0, 0));
}

// ---- dilemmas ----

/// A modal triggered ability's mode choice is a dilemma for its controller; a modal spell's too,
/// counted per turn.
#[test]
fn modal_triggers_and_modal_spells_are_dilemmas() {
    let mut g = game_with(2, 2);
    let w = watcher(&mut g, When::LaneW5cKwt1(W5cKwt1When::FaceDilemma), 1);
    put_def(&mut g, 0, w);
    let mut d = CardDef::creature("Test Charmer", "{0}", 1, 1, Keywords::NONE);
    let mut a = Ability::new(vec![], vec![]);
    a.modes = vec![
        Ability::new(vec![], vec![gain(10)]),
        Ability::new(vec![], vec![gain(20)]),
    ];
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: a,
    });
    let charmer = made_up(&mut g, d);
    let c = g.add_card(0, charmer, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].life, 51, "mode 0 (10) and the dilemma (1)");
    assert_eq!(g.w5ckw.dilemmas[0], (3, 1));
    let s = g.add_card(0, cid("Surgical Precision"), Zone::Hand);
    act(&mut g, Action::CastModal(s, 1));
    settle(&mut g);
    assert_eq!(g.players[0].life, 54);
    assert_eq!(g.w5ckw.dilemmas[0], (3, 2));
    // An opponent's modal spell isn't your dilemma.
    advance(&mut g, |g| {
        g.turn == 4 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    let s = g.add_card(1, cid("Surgical Precision"), Zone::Hand);
    act(&mut g, Action::CastModal(s, 1));
    settle(&mut g);
    assert_eq!(g.players[0].life, 54);
    assert_eq!(g.w5ckw.dilemmas[1], (4, 1));
}

/// "If you faced a dilemma this turn" is checked on resolution too.
#[test]
fn faced_a_dilemma_this_turn_is_per_turn() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Tally", "{0}", 1, 1, Keywords::NONE);
    let mut a = Ability::new(vec![], vec![gain(5)]);
    a.condition = Some(Condition::W5cKwt1(W5cKwt1Cond::FacedDilemmaThisTurn));
    d.triggers.push(Trigger {
        when: When::EndStep {
            your_turn_only: false,
        },
        ability: a,
    });
    let t = made_up(&mut g, d);
    put_def(&mut g, 0, t);
    let s = g.add_card(0, cid("Surgical Precision"), Zone::Hand);
    act(&mut g, Action::CastModal(s, 1));
    settle(&mut g);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(g.players[0].life, 47, "2 from the spell, 5 at turn 3's end step");
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert_eq!(g.players[0].life, 47, "no dilemma on turn 4");
}

// ---- an enduring story ----

#[test]
fn an_enduring_story_needs_a_storied_permanent_and_three_historic_ones() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Teller", "{0}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_kwt1.storied = true;
    let teller = made_up(&mut g, d);
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Steel Overseer");
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert!(!g.w5ckw.enduring[0], "no storied permanent");
    put_def(&mut g, 0, teller);
    let theirs = put_def(&mut g, 1, teller);
    let _ = theirs;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert!(g.w5ckw.enduring[0]);
    assert!(!g.w5ckw.enduring[1], "seat 1 has no historic permanents");
}

#[test]
fn a_story_static_applies_only_with_the_story() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Bard", "{0}", 1, 1, Keywords::NONE);
    d.statics.push(bolt_core::effect::Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: bolt_core::effect::Scope::This,
        your_turn_only: false,
        condition: Some(StaticCondition::W5cKwt1EnduringStory),
        power: 2,
        toughness: 0,
        keywords: Keywords::FLYING,
        set_colors: None,
        becomes_land: false,
    });
    let bard = made_up(&mut g, d);
    let b = put_def(&mut g, 0, bard);
    assert_eq!(g.power(b), 1);
    g.w5ckw.enduring[0] = true;
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::FLYING));
}

// ---- entering permanents ----

/// "A creature an opponent controls enters": seat 2's creature, from a seat 0 watcher, with seat 2
/// as `about`; your own doesn't count.
#[test]
fn an_opponents_creature_entering_names_that_player_four_seats() {
    let mut g = game_with(4, 2);
    let f = W5cKwt1Enters {
        creature: true,
        opponents: true,
        ..ENTERS
    };
    let w = watcher(&mut g, When::LaneW5cKwt1(W5cKwt1When::Enters(f)), 1);
    put_def(&mut g, 0, w);
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(g.players[0].life, 40, "your own creature");
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(2)
    });
    let b = g.add_card(2, cid("Grizzly Bears"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(g.players[0].life, 41);
}

/// "Another" excludes the source; a nontoken filter skips tokens; a subtype filter needs it.
#[test]
fn the_enters_filter_reads_other_nontoken_and_subtype() {
    let mut g = game_with(2, 2);
    let f = W5cKwt1Enters {
        subtype: Some("Bear"),
        nontoken: true,
        other: true,
        ..ENTERS
    };
    let w = watcher(&mut g, When::LaneW5cKwt1(W5cKwt1When::Enters(f)), 1);
    let c = g.add_card(0, w, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].life, 40, "not itself");
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(g.players[0].life, 41, "a Bear");
    let e = g.add_card(0, cid("Llanowar Elves"), Zone::Hand);
    act(&mut g, Action::Cast(e));
    settle(&mut g);
    assert_eq!(g.players[0].life, 41, "not a Bear");
}

// ---- combat damage, unblocked attackers ----

/// "Attacks and isn't blocked" fires attacking a planeswalker too, `about` its controller.
#[test]
fn attacks_and_isnt_blocked_counts_a_planeswalker_attack() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Raider", "{0}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::LaneW5cKwt1(W5cKwt1When::AttacksAndIsntBlockedAny),
        ability: Ability::new(vec![], vec![gain(3)]),
    });
    let r = made_up(&mut g, d);
    let raider = put_def(&mut g, 0, r);
    let pw = put(&mut g, 1, "Elspeth Tirel");
    g.objects[pw.0 as usize].loyalty = 4;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(raider, pw));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].life, 43);
}

/// "One or more non-[subtype] creatures you control deal combat damage to a player": once for each
/// player hit.
#[test]
fn a_group_hit_fires_once_per_player_four_seats() {
    let mut g = game_with(4, 1);
    let w = watcher(
        &mut g,
        When::LaneW5cKwt1(W5cKwt1When::YoursWithoutSubtypeHitPlayer("Human")),
        1,
    );
    put_def(&mut g, 0, w);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(a, 1));
    act(&mut g, Action::AttackPlayer(b, 2));
    act(&mut g, Action::AttackPlayer(c, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].life, 42, "seats 1 and 2, once each");
}

// ---- loyalty ----

#[test]
fn loyalty_triggers_read_who_activated_and_what_was_removed() {
    let mut g = game_with(2, 1);
    let opp = watcher(
        &mut g,
        When::LaneW5cKwt1(W5cKwt1When::OpponentActivatesLoyalty),
        1,
    );
    let big = watcher(
        &mut g,
        When::LaneW5cKwt1(W5cKwt1When::YouActivateLoyaltyRemovingAtLeast(2)),
        10,
    );
    put_def(&mut g, 0, opp);
    put_def(&mut g, 0, big);
    let e = put(&mut g, 0, "Elspeth Tirel");
    g.objects[e.0 as usize].loyalty = 4;
    act(&mut g, Action::Loyalty(e, 0)); // +2
    settle(&mut g);
    assert_eq!(
        g.players[0].life,
        40 + 2,
        "+2: Elspeth's life only (two creatures)"
    );
    let mut g = game_with(2, 1);
    let opp = watcher(
        &mut g,
        When::LaneW5cKwt1(W5cKwt1When::OpponentActivatesLoyalty),
        1,
    );
    let big = watcher(
        &mut g,
        When::LaneW5cKwt1(W5cKwt1When::YouActivateLoyaltyRemovingAtLeast(2)),
        10,
    );
    put_def(&mut g, 0, opp);
    put_def(&mut g, 0, big);
    let e = put(&mut g, 0, "Elspeth Tirel");
    g.objects[e.0 as usize].loyalty = 4;
    act(&mut g, Action::Loyalty(e, 1)); // −2
    settle(&mut g);
    assert_eq!(
        g.players[0].life, 50,
        "removed two: 10; your own: not an opponent's"
    );
}

// ---- casts ----

#[test]
fn cast_triggers_read_mana_value_and_targets() {
    let mut g = game_with(2, 2);
    let w = watcher(
        &mut g,
        When::LaneW5cKwt1(W5cKwt1When::YouCastTargetingYourCreature),
        1,
    );
    let mine = put_def(&mut g, 0, w);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let gg = g.add_card(0, cid("Giant Growth"), Zone::Hand);
    act(&mut g, Action::Cast(gg));
    run(&mut g, |g: &Game| {
        let t = Action::Target(Target::Object(theirs));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(g.players[0].life, 40);
    let gg = g.add_card(0, cid("Giant Growth"), Zone::Hand);
    act(&mut g, Action::Cast(gg));
    run(&mut g, |g: &Game| {
        let t = Action::Target(Target::Object(mine));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(g.players[0].life, 41);
}
