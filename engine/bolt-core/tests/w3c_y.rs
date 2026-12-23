//! Push 3 core, lane Y (src/game/w3c_y.rs): "Whenever another artifact you control enters", with an
//! optional "This ability triggers only once each turn."

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Effect, Game, Keywords, ObjId, StackKind, Step, Trigger, When, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1;
const TRINKET: usize = 2; // a noncreature artifact
const GOLEM: usize = 3; // an artifact creature
const WATCHER: usize = 4; // artifact creature: gain 1 for each
const ONCE: usize = 5; // artifact creature: gain 10, once each turn
const OLD: usize = 6; // artifact creature: When::ArtifactYouControlEnters, gain 100
const FIRST_SPELL: usize = 7; // the spells below, in order

fn watcher(name: &str, when: When, n: i32) -> CardDef {
    let mut d = CardDef::creature(name, "{R}", 1, 1, Keywords::NONE);
    d.types.artifact = true;
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(vec![], vec![gain(n)]),
    });
    d
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// A game whose spells have these effects, at player 0's main phase with six Mountains each.
fn base(spells: Vec<Vec<Effect>>) -> Game {
    let another = |once_each_turn| When::W3cYAnotherArtifactYouControlEnters { once_each_turn };
    let mut trinket = CardDef::creature("Trinket", "{R}", 0, 0, Keywords::NONE);
    trinket.types.creature = false;
    trinket.types.artifact = true;
    let mut golem = CardDef::creature("Golem", "{R}", 3, 3, Keywords::NONE);
    golem.types.artifact = true;
    let mut defs = vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{R}", 2, 2, Keywords::NONE),
        trinket,
        golem,
        watcher("Watcher", another(false), 1),
        watcher("Once", another(true), 10),
        watcher("Old", When::ArtifactYouControlEnters, 100),
    ];
    for effects in spells {
        defs.push(CardDef::spell(
            "Spell",
            "{R}",
            true,
            Ability::new(vec![], effects),
        ));
    }
    let mut g = Game::empty(Arc::new(defs), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..20 {
            g.add_card(p, MOUNTAIN, Zone::Library);
        }
        for _ in 0..6 {
            g.add_card(p, MOUNTAIN, Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    to_main(&mut g);
    g
}

/// `base`, with a Watcher somewhere in the game (a token of one is always a copy of a card there).
fn game(spells: Vec<Vec<Effect>>) -> Game {
    let mut g = base(spells);
    g.add_card(1, WATCHER, Zone::Exile);
    g
}

fn to_main(g: &mut Game) {
    while g.step != Step::Main1 {
        act(g, Action::PassPriority);
    }
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

/// `p` casts `def` and everything resolves; the life player 0 gained.
fn cast_by(g: &mut Game, p: usize, def: usize) -> i32 {
    let before = g.players[0].life;
    let c = g.add_card(p, def, Zone::Hand);
    if p == 1 {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(c));
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
    g.players[0].life - before
}

fn cast(g: &mut Game, def: usize) -> i32 {
    cast_by(g, 0, def)
}

#[test]
fn counts_other_artifacts_of_yours_and_never_itself() {
    let mut g = game(vec![vec![make(TRINKET, 1)], vec![make(GOLEM, 1)]]);
    assert_eq!(cast(&mut g, WATCHER), 0, "not itself");
    assert_eq!(cast(&mut g, TRINKET), 1);
    assert_eq!(cast(&mut g, GOLEM), 1, "an artifact creature");
    assert_eq!(cast(&mut g, BEAR), 0, "not an artifact");
    assert_eq!(cast(&mut g, FIRST_SPELL), 1, "an artifact token");
    assert_eq!(cast_by(&mut g, 1, FIRST_SPELL + 1), 0, "an opponent's");
}

#[test]
fn several_at_once_trigger_once_each_unless_limited() {
    let mut g = game(vec![vec![make(TRINKET, 3)]]);
    g.add_card(0, WATCHER, Zone::Battlefield);
    assert_eq!(cast(&mut g, FIRST_SPELL), 3);
    g.add_card(0, ONCE, Zone::Battlefield);
    assert_eq!(cast(&mut g, FIRST_SPELL), 3 + 10);
}

#[test]
fn sees_what_enters_at_the_same_time_on_either_side_of_it() {
    let mut g = game(vec![
        vec![make(WATCHER, 2)],
        vec![make(TRINKET, 1), make(WATCHER, 1), make(TRINKET, 1)],
        vec![make(TRINKET, 1), gain(0), make(WATCHER, 1)],
        vec![make(TRINKET, 2), make(ONCE, 1)],
    ]);
    let mut h = g.clone();
    assert_eq!(cast(&mut h, FIRST_SPELL), 2, "two sources see each other");
    let mut h = g.clone();
    assert_eq!(cast(&mut h, FIRST_SPELL + 1), 2, "one made before it, one after");
    let mut h = g.clone();
    assert_eq!(cast(&mut h, FIRST_SPELL + 2), 0, "made earlier in the resolution");
    let mut h = g.clone();
    assert_eq!(cast(&mut h, FIRST_SPELL + 3), 10, "once, for two");
    assert_eq!(cast(&mut h, TRINKET), 0, "and that was its one this turn");
    // Not what the spell before it made.
    assert_eq!(cast(&mut g, TRINKET), 0);
    assert_eq!(cast(&mut g, WATCHER), 0);
}

#[test]
fn once_each_turn_is_per_object_and_resets_each_turn() {
    let mut g = game(vec![]);
    let a = g.add_card(0, ONCE, Zone::Battlefield);
    assert_eq!(cast(&mut g, TRINKET), 10);
    assert_eq!(cast(&mut g, TRINKET), 0);
    g.add_card(0, ONCE, Zone::Battlefield);
    assert_eq!(cast(&mut g, TRINKET), 10, "the new one only");
    assert_eq!(cast(&mut g, TRINKET), 0);
    g.move_card(a, Zone::Exile);
    g.move_card(a, Zone::Battlefield); // a new object, seen by neither (both used up)
    assert_eq!(cast(&mut g, TRINKET), 10, "a new object");
    g.start_turn(5, 0);
    to_main(&mut g);
    assert_eq!(cast(&mut g, TRINKET), 20, "both, on a new turn");
}

#[test]
fn the_limit_applies_as_it_triggers() {
    let mut g = game(vec![]);
    let x = g.add_card(0, ONCE, Zone::Battlefield);
    let waiting = |g: &Game| {
        let of_x = |i: &&bolt_core::StackItem| i.source == x && matches!(i.kind, StackKind::Trigger(_));
        g.items.iter().filter(of_x).count()
    };
    let cast_to_battlefield = |g: &mut Game| -> ObjId {
        let c = g.add_card(0, TRINKET, Zone::Hand);
        act(g, Action::Cast(c));
        while g.obj(c).zone != Zone::Battlefield {
            act(g, Action::PassPriority);
        }
        c
    };
    let c = cast_to_battlefield(&mut g);
    assert_eq!(waiting(&g), 1);
    g.items.clear(); // as if countered
    cast_to_battlefield(&mut g);
    assert_eq!(
        waiting(&g),
        0,
        "it has triggered this turn, though it never resolved"
    );
    // It resolves without the artifact that caused it.
    g.start_turn(5, 0);
    to_main(&mut g);
    let life = g.players[0].life;
    let d = cast_to_battlefield(&mut g);
    g.move_card(d, Zone::Exile);
    g.move_card(c, Zone::Exile);
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.players[0].life, life + 10);
}

#[test]
fn games_without_the_trigger_are_untouched() {
    let mut g = base(vec![vec![make(TRINKET, 2)]]);
    assert_eq!(cast(&mut g, OLD), 100, "the older trigger counts its source");
    assert_eq!(cast(&mut g, FIRST_SPELL), 200);
    assert!(!g.w3cy.on && g.w3cy.entered.is_empty() && g.w3cy.effect.is_none());
}
