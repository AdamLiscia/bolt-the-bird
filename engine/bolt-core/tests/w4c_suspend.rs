//! Push 4, lane suspend: the engine pieces (game/w4c_suspend.rs) on cards made here. The real cards'
//! tests are in bolt-cards' tests/w4_c_suspend.rs.

use std::sync::Arc;

use bolt_core::game::LpPbWhy;
use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Decision, Effect, Game, Keywords, ManaCost, ObjId, Pending,
    Step, W4cSuspendAsk, W4cSuspendEffect, Zone,
};

const FOREST: usize = 0;
const OLD: usize = 1; // suspend 2, the older way
const NEW: usize = 2; // suspend 2, on the stack
const TRAVEL: usize = 3; // an instant: time travel

fn suspend(name: &str) -> CardDef {
    let mut d = CardDef::creature(name, "{4}{G}", 2, 2, Keywords::NONE);
    d.activated.push(Activated {
        mana: ManaCost::parse("{G}").expect("cost"),
        plot: true,
        sorcery: true,
        ability: Ability::new(vec![], vec![Effect::SuspendSource(2)]),
        ..Activated::default()
    });
    d
}

fn game(cards: &[usize]) -> (Game, Vec<ObjId>) {
    let mut new = suspend("New");
    new.mana_ext.w4c_suspend.card = true;
    let effect = Effect::LaneW4cSuspend(W4cSuspendEffect::TimeTravel(1));
    let mut travel = CardDef::spell("Travel", "{G}", true, Ability::new(vec![], vec![effect]));
    travel.mana_ext.w4c_suspend.card = true;
    let defs = vec![
        CardDef::basic_land("Forest", Color::Green),
        suspend("Old"),
        new,
        travel,
    ];
    let mut g = Game::empty(Arc::new(defs), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..12 {
            g.add_card(p, FOREST, Zone::Library);
            g.add_card(p, FOREST, Zone::Battlefield);
        }
    }
    let ids = cards.iter().map(|&c| g.add_card(0, c, Zone::Hand)).collect();
    g.start_turn(3, 0);
    to(&mut g, |g| g.step == Step::Main1);
    (g, ids)
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn to(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..500 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
    panic!("stuck at {:?}", g.pending);
}

fn upkeep(g: &mut Game) {
    to(g, |g| g.step != Step::Upkeep);
    to(g, |g| g.active == 0 && g.step == Step::Upkeep);
}

fn asks_travel(g: &Game) -> bool {
    matches!(
        g.decision,
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cSuspend(W4cSuspendAsk::Travel),
            ..
        })
    )
}

#[test]
fn a_game_without_the_lanes_cards_never_turns_it_on() {
    let (mut g, ids) = game(&[OLD]);
    assert!(!g.w4csuspend.on);
    act(&mut g, Action::Activate(ids[0], 0));
    assert_eq!(g.items.len(), 1, "suspending goes on the stack, as before");
    to(&mut g, |g| g.items.is_empty());
    assert_eq!(g.w4c_suspend_time_counters(), vec![(ids[0], 2)]);
    upkeep(&mut g);
    assert!(g.items.is_empty());
    assert_eq!(g.w4c_suspend_time_counters(), vec![(ids[0], 1)]);
    upkeep(&mut g);
    assert_eq!(g.pending, Pending::FreeCast(0), "at once");
    assert!(!g.w4csuspend.on && g.w4csuspend.stacked.is_empty() && g.w4csuspend.window.is_empty());
}

#[test]
fn a_lane_card_suspends_at_once_and_counts_down_on_the_stack_beside_an_older_one() {
    let (mut g, ids) = game(&[OLD, NEW]);
    act(&mut g, Action::Activate(ids[1], 0));
    assert!(g.items.is_empty());
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Activate(ids[0], 0));
    assert_eq!(g.items.len(), 1);
    to(&mut g, |g| g.items.is_empty());
    upkeep(&mut g);
    assert_eq!(g.items.len(), 1, "only the lane's card");
    assert_eq!((g.obj(ids[0]).time_counters, g.obj(ids[1]).time_counters), (1, 2));
    to(&mut g, |g| g.items.is_empty());
    assert_eq!(g.obj(ids[1]).time_counters, 1);
}

#[test]
fn each_time_travel_answer_can_be_given() {
    for (mode, want) in [(0, 2), (1, 3), (2, 1)] {
        let (mut g, ids) = game(&[OLD, TRAVEL]);
        act(&mut g, Action::Activate(ids[0], 0));
        to(&mut g, |g| g.items.is_empty());
        act(&mut g, Action::Cast(ids[1]));
        to(&mut g, asks_travel);
        assert_eq!(g.legal_actions(), (0..3).map(Action::Mode).collect::<Vec<_>>());
        act(&mut g, Action::Mode(mode));
        assert!(!asks_travel(&g));
        assert_eq!(g.obj(ids[0]).time_counters, want);
    }
}
