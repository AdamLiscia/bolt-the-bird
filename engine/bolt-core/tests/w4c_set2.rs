//! Push 4 core, lane set2 (game/w4c_set2.rs): the effect whose card, Transmogrifying Wand, waits for a token,
//! on small made-up cards.

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Effect, Filter, Game, Keywords, ObjId, Pending, Step, Target,
    W4cSet2Effect, Zone,
};
use common::act;

const PLAINS: usize = 0;
const WAND: usize = 1; // {0}: destroy target creature; its controller creates an Ox
const BEAR: usize = 2;
const STATUE: usize = 3; // indestructible
const OX: usize = 4;
const CROWN: usize = 5; // Mirrormind Crown

fn defs() -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let mut wand = CardDef::creature("Wand", "{W}", 0, 9, k);
    let e = Effect::LaneW4cSet2(W4cSet2Effect::DestroyItsControllerCreates { slot: 0, def: OX });
    wand.activated.push(Activated {
        ability: Ability::new(vec![Filter::CREATURE], vec![e]),
        ..Activated::default()
    });
    let mut crown = CardDef::creature("Crown", "{W}", 0, 9, k);
    crown.first_tokens_copy_equipped = true;
    Arc::new(vec![
        CardDef::basic_land("Plains", Color::White),
        wand,
        CardDef::creature("Bear", "{W}", 2, 2, k),
        CardDef::creature("Statue", "{W}", 1, 1, Keywords::INDESTRUCTIBLE),
        CardDef::creature("Ox", "{W}", 2, 4, k),
        crown,
    ])
}

/// Two seats at player 0's first main phase on turn 3; player 0 has the Wand.
fn game() -> (Game, ObjId) {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..20 {
            g.add_card(p, PLAINS, Zone::Library);
        }
    }
    let w = g.add_card(0, WAND, Zone::Battlefield);
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    (g, w)
}

fn zap(g: &mut Game, w: ObjId, x: ObjId) {
    act(g, Action::Activate(w, 0));
    assert!(matches!(g.pending, Pending::ChooseTarget(_)), "{:?}", g.pending);
    act(g, Action::Target(Target::Object(x)));
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

fn oxen(g: &Game) -> [usize; 2] {
    [0, 1].map(|p| g.permanents(p).filter(|&x| g.def_of(x).name == "Ox").count())
}

#[test]
fn the_last_controller_gets_the_token() {
    let (mut g, w) = game();
    let bear = g.add_card(1, BEAR, Zone::Battlefield);
    zap(&mut g, w, bear);
    assert_eq!((g.obj(bear).zone, oxen(&g)), (Zone::Graveyard, [0, 1]));
    // One player 0 owns and player 1 controls.
    let (mut g, w) = game();
    let bear = g.add_card(0, BEAR, Zone::Battlefield);
    g.objects[bear.0 as usize].controller = 1;
    zap(&mut g, w, bear);
    assert_eq!((g.obj(bear).zone, oxen(&g)), (Zone::Graveyard, [0, 1]));
}

#[test]
fn an_indestructible_creatures_controller_gets_the_token_too() {
    let (mut g, w) = game();
    let s = g.add_card(1, STATUE, Zone::Battlefield);
    zap(&mut g, w, s);
    assert_eq!((g.obj(s).zone, oxen(&g)), (Zone::Battlefield, [0, 1]));
}

#[test]
fn its_controller_is_asked_about_their_mirrormind_crown() {
    for (answer, statues, ox) in [(Action::Yes, 2, 0), (Action::No, 1, 1)] {
        let (mut g, w) = game();
        let bear = g.add_card(1, BEAR, Zone::Battlefield);
        let statue = g.add_card(1, STATUE, Zone::Battlefield);
        let crown = g.add_card(1, CROWN, Zone::Battlefield);
        let z = g.obj(statue).zcc;
        g.objects[crown.0 as usize].attached_to = Some((statue, z));
        act(&mut g, Action::Activate(w, 0));
        act(&mut g, Action::Target(Target::Object(bear)));
        while g.pending != Pending::Decide(1) {
            assert!(!g.items.is_empty(), "never asked");
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        act(&mut g, answer);
        let n = g.permanents(1).filter(|&x| g.def_of(x).name == "Statue").count();
        assert_eq!((n, oxen(&g)), (statues, [0, ox]));
    }
}
