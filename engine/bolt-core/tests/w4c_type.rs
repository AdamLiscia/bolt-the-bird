//! Push 4 core, lane type: type, color and base power/toughness changes, and losing abilities
//! (src/game/w4c_type.rs; CR 611.2, 613).

use std::sync::Arc;

use bolt_core::game::TypeChange;
use bolt_core::{
    Ability, Action, CardDef, Color, Effect, Filter, Game, Keywords, ObjId, Pending, Scope, Static, Step,
    Target, Trigger, W4cBecome, W4cPt, W4cTypeEffect, W4cTypeWho, When, Zone,
};

const FOREST: usize = 0;
const BEAR: usize = 1; // 2/2 green Bear
const WISP: usize = 2; // target creature becomes the `W4cBecome` under test until end of turn
const FOREVER: usize = 3; // the same, for good
const FLIER: usize = 4; // "Creatures you control have flying."
const RETURN: usize = 5; // return target creature card as the `W4cBecome` under test
const WATCHER: usize = 6; // counts Zombies entering
const RING: usize = 7; // artifact
const DEFS: usize = 8;

const NOTHING: W4cBecome = W4cBecome {
    creature: false,
    artifact: false,
    subtypes: &[],
    only_creature_type: None,
    all_creature_types: false,
    no_creature_types: false,
    colors: None,
    add_colors: [false; 5],
    base_pt: None,
    keywords: Keywords::NONE,
    lose_abilities: false,
    while_counter: 0,
};

const FROG: W4cBecome = W4cBecome {
    only_creature_type: Some("Frog"),
    colors: Some([false, true, false, false, false]),
    base_pt: Some(W4cPt::Fixed(1, 1)),
    lose_abilities: true,
    ..NOTHING
};

fn effect(how: W4cBecome, for_good: bool) -> Effect {
    Effect::LaneW4cType(W4cTypeEffect::Become {
        who: W4cTypeWho::Slot(0),
        how,
        for_good,
    })
}

fn flying_static() -> Static {
    Static {
        scope: Scope::YourCreatures,
        your_turn_only: false,
        condition: None,
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::FLYING,
        set_colors: None,
        becomes_land: false,
    }
}

fn defs(how: W4cBecome) -> Vec<CardDef> {
    let k = Keywords::NONE;
    let one = |e: Effect| Ability::new(vec![Filter::CREATURE], vec![e]);
    let mut bear = CardDef::creature("Bear", "{G}", 2, 2, k);
    bear.subtypes = vec!["Bear".into()];
    bear.colors = [false, false, false, false, true];
    let mut flier = CardDef::creature("Flier", "{G}", 1, 1, k);
    flier.statics.push(flying_static());
    let dead = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(true),
        ..Filter::ANY
    };
    let back = Effect::LaneW4cType(W4cTypeEffect::ReturnAs { slot: 0, how });
    let mut watcher = CardDef::creature("Watcher", "{G}", 1, 1, k);
    watcher.triggers.push(Trigger {
        when: When::AnotherYouControlEntersWithAnySubtype(&["Zombie"]),
        ability: Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
    });
    let mut ring = CardDef::creature("Ring", "{G}", 0, 0, k);
    ring.types.creature = false;
    ring.types.artifact = true;
    let v = vec![
        CardDef::basic_land("Forest", Color::Green),
        bear,
        CardDef::spell("Wisp", "{G}", true, one(effect(how, false))),
        CardDef::spell("Forever", "{G}", true, one(effect(how, true))),
        flier,
        CardDef::spell("Return", "{G}", false, Ability::new(vec![dead], vec![back])),
        watcher,
        ring,
    ];
    assert_eq!(v.len(), DEFS);
    v
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

/// Player 0's main phase on turn 3, ten Forests each.
fn game(how: W4cBecome) -> Game {
    let mut g = Game::empty(Arc::new(defs(how)), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..20 {
            g.add_card(p, FOREST, Zone::Library);
        }
        for _ in 0..10 {
            g.add_card(p, FOREST, Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Battlefield)
}

/// Player 0 casts `def` at `target` and it resolves.
fn cast(g: &mut Game, def: usize, target: ObjId) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Object(target)));
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

/// Plays on to the next turn's main phase, cleanup step included.
fn next_turn(g: &mut Game) {
    let now = g.turn;
    while g.turn == now || g.step != Step::Main1 {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

#[test]
fn nothing_runs_before_the_first_effect() {
    let mut g = game(FROG);
    let bear = put(&mut g, 0, BEAR);
    assert!(!g.w4ty.on);
    cast(&mut g, WISP, bear);
    assert!(g.w4ty.on);
}

#[test]
fn an_empty_change_changes_nothing() {
    let mut g = game(NOTHING);
    let bear = put(&mut g, 0, BEAR);
    put(&mut g, 0, FLIER);
    let before = (
        g.types_of(bear),
        g.colors_of(bear),
        g.keywords(bear),
        pt(&g, bear),
    );
    cast(&mut g, WISP, bear);
    let after = (
        g.types_of(bear),
        g.colors_of(bear),
        g.keywords(bear),
        pt(&g, bear),
    );
    assert_eq!(before, after);
    assert!(g.has_subtype(bear, "Bear") && !g.has_subtype(bear, "Frog"));
}

#[test]
fn until_end_of_turn_and_for_good() {
    let mut g = game(FROG);
    let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
    cast(&mut g, WISP, a);
    cast(&mut g, FOREVER, b);
    for x in [a, b] {
        assert_eq!(pt(&g, x), (1, 1));
        assert!(g.has_subtype(x, "Frog") && !g.has_subtype(x, "Bear"));
        assert_eq!(g.colors_of(x), [false, true, false, false, false]);
    }
    next_turn(&mut g);
    assert_eq!((pt(&g, a), pt(&g, b)), ((2, 2), (1, 1)));
    assert!(g.has_subtype(a, "Bear") && g.has_subtype(b, "Frog"));
}

#[test]
fn a_static_newer_than_the_loss_still_gives_its_keyword() {
    // CR 613.7: Flier entering after gives flying; the one there before doesn't.
    let mut g = game(FROG);
    let bear = put(&mut g, 0, BEAR);
    let old = put(&mut g, 0, FLIER);
    assert!(g.keywords(bear).has(Keywords::FLYING));
    cast(&mut g, WISP, bear);
    assert!(!g.keywords(bear).has(Keywords::FLYING));
    assert!(g.keywords(old).has(Keywords::FLYING), "only the target");
    put(&mut g, 0, FLIER);
    assert!(g.keywords(bear).has(Keywords::FLYING));
    next_turn(&mut g);
    assert!(g.keywords(bear).has(Keywords::FLYING));
}

#[test]
fn a_newer_native_change_wins_and_an_older_one_loses() {
    // CR 613.7 against the engine's own type changes, both ways round.
    let native = |g: &Game| TypeChange {
        zcc: 0,
        turn: g.turn,
        base_pt: Some((7, 7)),
        colors: Some([true, false, false, false, false]),
        ..TypeChange::default()
    };
    for mine_last in [false, true] {
        let mut g = game(FROG);
        let bear = put(&mut g, 0, BEAR);
        let change = TypeChange {
            zcc: g.obj(bear).zcc,
            ..native(&g)
        };
        if mine_last {
            g.objects[bear.0 as usize].type_changes.push(change);
            cast(&mut g, WISP, bear);
        } else {
            cast(&mut g, WISP, bear);
            g.objects[bear.0 as usize].type_changes.push(change);
        }
        let (size, color) = if mine_last { ((1, 1), 1) } else { ((7, 7), 0) };
        assert_eq!(pt(&g, bear), size, "mine last: {mine_last}");
        assert!(g.colors_of(bear)[color]);
        assert!(g.has_subtype(bear, "Frog"));
    }
}

#[test]
fn colors_add_and_set_in_order() {
    let red = W4cBecome {
        add_colors: [false, false, false, true, false],
        ..NOTHING
    };
    let mut g = game(red);
    let bear = put(&mut g, 0, BEAR);
    cast(&mut g, WISP, bear);
    assert_eq!(g.colors_of(bear), [false, false, false, true, true]);
}

#[test]
fn an_artifact_can_become_a_counted_creature() {
    let how = W4cBecome {
        creature: true,
        subtypes: &["Bear"],
        base_pt: Some(W4cPt::LandsYouControl),
        ..NOTHING
    };
    let mut g = game(how);
    let ring = put(&mut g, 0, RING);
    let zcc = g.obj(ring).zcc;
    // The target filter wants a creature, so it's one to begin with.
    g.objects[ring.0 as usize].type_changes.push(TypeChange {
        zcc,
        turn: u32::MAX,
        creature: true,
        base_pt: Some((3, 3)),
        ..TypeChange::default()
    });
    cast(&mut g, FOREVER, ring);
    let t = g.types_of(ring);
    assert!(t.creature && t.artifact);
    assert_eq!(pt(&g, ring), (10, 10));
    put(&mut g, 0, FOREST);
    assert_eq!(pt(&g, ring), (11, 11));
    // A later loss of abilities takes the ability that counts: what's left is the older 3/3.
    g.objects[ring.0 as usize].type_changes.push(TypeChange {
        zcc,
        turn: u32::MAX,
        lose_abilities: true,
        ..TypeChange::default()
    });
    assert_eq!(pt(&g, ring), (3, 3));
}

#[test]
fn a_returned_card_enters_already_changed() {
    // CR 611.2e.
    let zombie = W4cBecome {
        subtypes: &["Zombie"],
        add_colors: [false, false, true, false, false],
        ..NOTHING
    };
    let mut g = game(zombie);
    let watcher = put(&mut g, 0, WATCHER);
    let bear = g.add_card(0, BEAR, Zone::Graveyard);
    cast(&mut g, RETURN, bear);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert!(g.has_subtype(bear, "Zombie") && g.has_subtype(bear, "Bear"));
    assert_eq!(g.colors_of(bear), [false, false, true, false, true]);
    assert_eq!(g.obj(watcher).counters, 1);
}

#[test]
fn a_change_ends_with_the_object() {
    // CR 400.7.
    let mut g = game(FROG);
    let bear = put(&mut g, 0, BEAR);
    cast(&mut g, FOREVER, bear);
    g.objects[bear.0 as usize].damage = 5;
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert!(g.has_subtype(bear, "Bear") && !g.has_subtype(bear, "Frog"));
    assert_eq!(g.colors_of(bear), [false, false, false, false, true]);
}
