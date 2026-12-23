//! Push 4, lane casting: the engine pieces (game/w4c_casting.rs) on cards made here. The real cards'
//! tests are in bolt-cards' tests/w4_c_casting.rs.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Effect, Game, Keywords, ObjId, Pending, Step, W4cCastingEffect,
    W4cCastingFlash, W4cCastingSpells, Zone,
};

const FOREST: usize = 0;
const BEAR: usize = 1;
const HERALD: usize = 2; // you may cast creature spells as though they had flash
const ECHO: usize = 3; // a sorcery that exiles itself with two time counters

fn defs() -> Arc<Vec<CardDef>> {
    let mut herald = CardDef::creature("Herald", "{G}", 1, 1, Keywords::NONE);
    herald
        .mana_ext
        .w4c_casting
        .flash
        .push(W4cCastingFlash::yours(W4cCastingSpells::Creature));
    let exile = Effect::LaneW4cCasting(W4cCastingEffect::ExileThisSpellWithTimeCounters(2));
    Arc::new(vec![
        CardDef::basic_land("Forest", Color::Green),
        CardDef::creature("Bear", "{G}", 2, 2, Keywords::NONE),
        herald,
        CardDef::spell("Echo", "{G}", false, Ability::new(vec![], vec![exile])),
    ])
}

fn game() -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..8 {
            g.add_card(p, FOREST, Zone::Library);
            g.add_card(p, FOREST, Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    to(&mut g, |g| g.step == Step::Main1);
    g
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

fn cast_in_their_main(g: &mut Game, c: ObjId) -> bool {
    to(g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    g.legal_actions().contains(&Action::Cast(c))
}

#[test]
fn a_flash_permission_opens_only_what_it_names_and_only_while_its_there() {
    let mut g = game();
    let bear = g.add_card(0, BEAR, Zone::Hand);
    assert!(!g.w4casting.on, "nothing of this lane's in the game");
    assert!(!cast_in_their_main(&mut g, bear));

    let mut g = game();
    let bear = g.add_card(0, BEAR, Zone::Hand);
    let echo = g.add_card(0, ECHO, Zone::Hand);
    g.add_card(0, HERALD, Zone::Hand);
    assert!(g.w4casting.on);
    assert!(!cast_in_their_main(&mut g, bear), "in hand it does nothing");
    g.add_card(0, HERALD, Zone::Battlefield);
    assert!(cast_in_their_main(&mut g, bear) && !cast_in_their_main(&mut g, echo));
}

#[test]
fn a_spell_exiles_itself_with_time_counters_and_may_be_cast_again() {
    let mut g = game();
    let echo = g.add_card(0, ECHO, Zone::Hand);
    act(&mut g, Action::Cast(echo));
    to(&mut g, |g| g.items.is_empty());
    assert_eq!((g.obj(echo).zone, g.obj(echo).time_counters), (Zone::Exile, 2));
    to(&mut g, |g| g.pending == Pending::FreeCast(0));
    assert_eq!(
        (g.turn, g.obj(echo).time_counters),
        (7, 0),
        "its owner's second upkeep"
    );
    act(&mut g, Action::Cast(echo));
    to(&mut g, |g| g.items.is_empty());
    assert_eq!((g.obj(echo).zone, g.obj(echo).time_counters), (Zone::Exile, 2));
}
