//! Push 4 core, lane replace (game/w4c_replace.rs): the "instead" effects on a small pool. The cards'
//! own tests are bolt-cards/tests/w4_c_replace.rs.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Effect, Game, Keywords, LpPbWhy, ObjId, Pending, Step, W4cReplaceAsk,
    W4cReplaceDies, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1;
const GOBLIN: usize = 2; // 1/1 token
const ILLUSION: usize = 3; // 3/3 artifact creature token
const ANGEL: usize = 4; // 4/4 token
const GOBLINS: usize = 5; // sorcery: two Goblins, then a Trinket
const TRINKET: usize = 6; // artifact token
const ENGINEER: usize = 7; // tokens are Illusions instead
const VISITATION: usize = 8; // creature tokens are Angels instead
const REAPER: usize = 9; // opponents' creatures that would die: exiled, you gain 1 life
const DOOM: usize = 10; // sorcery: destroy all creatures

fn token(name: &str, power: i32, toughness: i32) -> CardDef {
    let mut d = CardDef::creature(name, "", power, toughness, Keywords::NONE);
    d.token = true;
    d
}

fn defs() -> Arc<Vec<CardDef>> {
    let make = |def, n| Effect::CreateToken {
        who: Who::You,
        def,
        n,
    };
    let mut illusion = token("Illusion", 3, 3);
    illusion.types.artifact = true;
    let mut trinket = token("Trinket", 0, 0);
    trinket.types.creature = false;
    trinket.types.artifact = true;
    let mut engineer = CardDef::creature("Engineer", "{R}", 3, 3, Keywords::NONE);
    engineer.lp_pb.w4c_replace.on = true;
    engineer.lp_pb.w4c_replace.tokens_instead = Some(ILLUSION);
    let mut visitation = CardDef::creature("Visitation", "{R}", 1, 1, Keywords::NONE);
    visitation.lp_pb.w4c_replace.on = true;
    visitation.lp_pb.w4c_replace.creature_tokens_instead = Some(ANGEL);
    let mut reaper = CardDef::creature("Reaper", "{R}", 1, 1, Keywords::NONE);
    reaper.lp_pb.w4c_replace.on = true;
    reaper.lp_pb.w4c_replace.opponents_nontoken_creatures_exiled =
        Some(W4cReplaceDies { token: None, life: 1 });
    Arc::new(vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{1}{R}", 2, 2, Keywords::NONE),
        token("Goblin", 1, 1),
        illusion,
        token("Angel", 4, 4),
        CardDef::spell(
            "Goblins",
            "{R}",
            false,
            Ability::new(vec![], vec![make(GOBLIN, 2), make(TRINKET, 1)]),
        ),
        trinket,
        engineer,
        visitation,
        reaper,
        CardDef::spell(
            "Doom",
            "{R}",
            false,
            Ability::new(vec![], vec![Effect::DestroyAllCreatures]),
        ),
    ])
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn game() -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, BEAR, Zone::Library);
        }
        for _ in 0..4 {
            g.add_card(p, MOUNTAIN, Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Casts `def` and resolves it, up to its first question.
fn cast(g: &mut Game, def: usize) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

fn count(g: &Game, def: usize) -> usize {
    g.permanents(0).filter(|&x| g.obj(x).def == def).count()
}

fn asks(g: &Game) -> Option<W4cReplaceAsk> {
    match g.decision {
        Some(bolt_core::Decision::LpPbAsk {
            why: LpPbWhy::W4cReplacePick(k),
            ..
        }) => Some(k),
        _ => None,
    }
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Battlefield)
}

#[test]
fn off_without_a_card_of_the_lane() {
    let mut g = game();
    cast(&mut g, GOBLINS);
    assert!(!g.w4r.on);
    assert_eq!((count(&g, GOBLIN), count(&g, TRINKET)), (2, 1));
    put(&mut g, 0, VISITATION);
    assert!(g.w4r.on);
}

#[test]
fn every_token_is_an_illusion_instead() {
    let mut g = game();
    put(&mut g, 0, ENGINEER);
    cast(&mut g, GOBLINS);
    assert_eq!(asks(&g), None);
    assert!(g.items.is_empty());
    assert_eq!(
        (count(&g, ILLUSION), count(&g, GOBLIN), count(&g, TRINKET)),
        (3, 0, 0)
    );
    let x = g.permanents(0).find(|&x| g.obj(x).def == ILLUSION).unwrap();
    assert!(g.types_of(x).artifact && g.types_of(x).creature);
}

#[test]
fn illusions_and_angels_in_the_order_picked() {
    // Illusions first: they're creatures, so they become Angels. Angels first: then all Illusions.
    for engineer_first in [true, false] {
        let mut g = game();
        let engineer = put(&mut g, 0, ENGINEER);
        let visitation = put(&mut g, 0, VISITATION);
        cast(&mut g, GOBLINS);
        assert_eq!(asks(&g), Some(W4cReplaceAsk::TokenOrder));
        assert_eq!(
            g.legal_actions(),
            vec![Action::Pick(engineer), Action::Pick(visitation)]
        );
        act(
            &mut g,
            Action::Pick(if engineer_first { engineer } else { visitation }),
        );
        assert_eq!(asks(&g), None);
        let want = if engineer_first { (0, 3) } else { (3, 0) };
        assert_eq!((count(&g, ILLUSION), count(&g, ANGEL)), want);
    }
}

#[test]
fn creatures_that_would_die_are_exiled_with_what_comes_with_it() {
    let mut g = game();
    let life = g.players[0].life;
    let reaper = put(&mut g, 0, REAPER);
    let mine = put(&mut g, 0, BEAR);
    let (a, b) = (put(&mut g, 1, BEAR), put(&mut g, 1, BEAR));
    cast(&mut g, DOOM);
    assert_eq!(asks(&g), None);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(
        (g.obj(mine).zone, g.obj(reaper).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.players[0].life, life + 2);
}
