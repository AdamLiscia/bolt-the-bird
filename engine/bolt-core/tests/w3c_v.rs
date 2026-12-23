//! Cards push 3, core lane V: differently named lands (game/w3c_v.rs), on small made-up cards.

mod common;

use std::sync::Arc;

use bolt_core::game::w3c_v::W3cVEffect;
use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Condition, Decision, Effect, Game, Keywords, ManaCost, ObjId,
    Reduction, Step, Zone,
};
use common::act;

const PLAINS: usize = 0;
const ISLAND: usize = 1;
const FILLER: usize = 2;
const CHEAP: usize = 3;
const PLAIN: usize = 4;
const TINKER: usize = 5;
const GATED: usize = 6;
const LANDS: usize = 7;

fn sorcery(name: &str, cost: &str, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(vec![], effects))
}

fn ability(cost: &str) -> Activated {
    Activated {
        mana: ManaCost::parse(cost).expect("a cost"),
        ability: Ability::new(
            vec![],
            vec![Effect::PumpSelf {
                power: 1,
                toughness: 1,
            }],
        ),
        ..Activated::default()
    }
}

fn defs() -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let mut cheap = sorcery("Cheap", "{4}{W}", vec![]);
    cheap.reduction = Some(Reduction::W3cVPerLandName);
    let mut tinker = CardDef::creature("Tinker", "{W}", 1, 1, k);
    tinker.activated.push(Activated {
        w3cv_less_per_land_name: true,
        ..ability("{3}")
    });
    tinker.activated.push(ability("{3}"));
    let mut gated = CardDef::creature("Gated", "{W}", 1, 1, k);
    gated.activated.push(Activated {
        lpa_only_if: Some(Condition::W3cVLandNamesAtLeast(2)),
        ..ability("{1}")
    });
    Arc::new(vec![
        CardDef::basic_land("Plains", Color::White),
        CardDef::basic_land("Island", Color::Blue),
        CardDef::creature("Filler", "{9}{W}", 5, 5, k),
        cheap,
        sorcery("Plain", "{4}{W}", vec![]),
        tinker,
        gated,
        sorcery(
            "Lands",
            "{W}",
            vec![Effect::LaneW3cV(W3cVEffect::LandsFromHandTapped(2))],
        ),
    ])
}

/// Two seats at player 0's first main phase on turn 3, eight Plains each.
fn game() -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, FILLER, Zone::Library);
        }
        for _ in 0..8 {
            put(&mut g, p, PLAINS);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// How many more lands of player 0's are tapped after `a`.
fn paid(g: &mut Game, a: Action) -> usize {
    let tapped = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    let before = tapped(g);
    act(g, a);
    tapped(g) - before
}

#[test]
fn the_count_is_of_names() {
    let mut g = game();
    assert_eq!((g.w3cv_land_names(0), g.w3cv_land_names(1)), (1, 1));
    put(&mut g, 0, ISLAND);
    assert_eq!((g.w3cv_land_names(0), g.w3cv_land_names(1)), (2, 1));
    let bare = Game::empty(defs(), 1, 0);
    assert_eq!(bare.w3cv_land_names(0), 0, "no permanents at all");
}

#[test]
fn a_spell_costs_less_per_name_and_another_doesnt() {
    let mut g = game();
    put(&mut g, 0, ISLAND);
    let (cheap, plain) = (g.add_card(0, CHEAP, Zone::Hand), g.add_card(0, PLAIN, Zone::Hand));
    assert_eq!(paid(&mut g, Action::Cast(cheap)), 3);
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(paid(&mut g, Action::Cast(plain)), 5);
}

#[test]
fn an_ability_costs_less_per_name_and_its_neighbour_doesnt() {
    let mut g = game();
    put(&mut g, 0, ISLAND);
    let t = put(&mut g, 0, TINKER);
    assert_eq!(paid(&mut g, Action::Activate(t, 0)), 1);
    assert_eq!(paid(&mut g, Action::Activate(t, 1)), 3);
}

#[test]
fn the_condition_wants_two_names() {
    let mut g = game();
    let t = put(&mut g, 0, GATED);
    assert!(!g.legal_actions().contains(&Action::Activate(t, 0)));
    put(&mut g, 0, ISLAND);
    assert!(g.legal_actions().contains(&Action::Activate(t, 0)));
}

#[test]
fn lands_from_hand_are_asked_through_legal_actions() {
    let mut g = game();
    let hand: Vec<ObjId> = (0..3).map(|_| g.add_card(0, ISLAND, Zone::Hand)).collect();
    let c = g.add_card(0, LANDS, Zone::Hand);
    act(&mut g, Action::Cast(c));
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    for left in [2, 1] {
        assert!(matches!(g.decision, Some(Decision::PutFromAmong { left: n, .. }) if n == left));
        let a = g.legal_actions()[0];
        act(&mut g, a);
    }
    assert!(g.decision.is_none());
    let entered = hand.iter().filter(|&&x| g.obj(x).zone == Zone::Battlefield);
    assert_eq!(entered.clone().count(), 2);
    assert!(entered.into_iter().all(|&x| g.obj(x).tapped));
}
