//! Cards push 4, core lane P910: event and attack triggers (game/w4c_p910.rs) whose cards wait for a token,
//! and the lane staying off without its cards, on small made-up cards.

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Effect, Game, Keywords, ObjId, Pending, Step, Trigger,
    W4cP910What, W4cP910When, When, Who, Zone,
};
use common::act;

const PLAINS: usize = 0;
const CRAWLER: usize = 1; // the first land cards into your graveyard each turn: a counter
const SNITCH: usize = 2; // an opponent activates a nonmana ability, once each turn: a counter
const MILLER: usize = 3; // {0}: mill two cards
const SHRINE: usize = 4; // an enchantment with the same ability
const BEAR: usize = 5;
const CAPTAIN: usize = 6; // a flier of yours attacks: a counter

fn defs() -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let watch = |name: &str, when: W4cP910When| {
        let mut d = CardDef::creature(name, "{W}", 1, 1, k);
        d.triggers.push(Trigger {
            when: When::W4cP910(when),
            ability: Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
        });
        d
    };
    let mill = || Activated {
        ability: Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 2 }]),
        ..Activated::default()
    };
    let mut miller = CardDef::creature("Miller", "{W}", 1, 1, k);
    miller.activated.push(mill());
    let mut shrine = CardDef::creature("Shrine", "{W}", 0, 0, k);
    shrine.types.creature = false;
    shrine.types.enchantment = true;
    shrine.activated.push(mill());
    Arc::new(vec![
        CardDef::basic_land("Plains", Color::White),
        watch("Crawler", W4cP910When::FirstLandsToYourGraveyardEachTurn),
        watch(
            "Snitch",
            W4cP910When::OpponentActivates {
                any_permanent: true,
                once_each_turn: true,
            },
        ),
        miller,
        shrine,
        CardDef::creature("Bear", "{W}", 2, 2, k),
        watch(
            "Captain",
            W4cP910When::Attacks {
                yours: true,
                at: bolt_core::W4cP910At::Anything,
                what: W4cP910What::Flying,
                another: false,
            },
        ),
    ])
}

/// Two seats at player 0's first main phase on turn 3, twenty `library` cards each.
fn game(library: usize) -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..20 {
            g.add_card(p, library, Zone::Library);
        }
    }
    g.start_turn(3, 0);
    to_main(&mut g);
    g
}

fn to_main(g: &mut Game) {
    while g.step != Step::Main1 {
        act(g, Action::PassPriority);
    }
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn activate(g: &mut Game, p: usize, x: ObjId) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Activate(x, 0));
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

#[test]
fn first_lands_into_your_graveyard_each_turn() {
    let mut g = game(PLAINS);
    let c = put(&mut g, 0, CRAWLER);
    let (mine, theirs) = (put(&mut g, 0, MILLER), put(&mut g, 1, MILLER));
    activate(&mut g, 1, theirs);
    assert_eq!(g.obj(c).counters, 0, "an opponent's graveyard");
    activate(&mut g, 0, mine);
    assert_eq!(g.players[0].graveyard.len(), 2);
    assert_eq!(g.obj(c).counters, 1, "one or more: once for both");
    activate(&mut g, 0, mine);
    assert_eq!(g.obj(c).counters, 1, "the first time each turn");
    let mut g = game(BEAR);
    let c = put(&mut g, 0, CRAWLER);
    let mine = put(&mut g, 0, MILLER);
    activate(&mut g, 0, mine);
    assert_eq!(g.obj(c).counters, 0, "no land cards");
}

#[test]
fn an_opponent_activates_an_ability_of_any_permanent_once_each_turn() {
    for def in [MILLER, SHRINE] {
        let mut g = game(PLAINS);
        let s = put(&mut g, 0, SNITCH);
        let (mine, theirs) = (put(&mut g, 0, def), put(&mut g, 1, def));
        activate(&mut g, 0, mine);
        assert_eq!(g.obj(s).counters, 0, "your own");
        activate(&mut g, 1, theirs);
        activate(&mut g, 1, theirs);
        assert_eq!(g.obj(s).counters, 1, "only once each turn");
    }
}

#[test]
fn the_lane_is_off_without_its_cards() {
    let mut g = game(PLAINS);
    let m = put(&mut g, 0, MILLER);
    let bear = put(&mut g, 0, BEAR);
    activate(&mut g, 0, m);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    assert!(!g.w4cp910.on && g.items.is_empty());
    let untouched = format!("{:?}", Game::empty(defs(), 1, 0).w4cp910);
    assert_eq!(format!("{:?}", g.w4cp910), untouched, "no record is kept");
    put(&mut g, 1, CAPTAIN);
    assert!(g.w4cp910.on);
}
