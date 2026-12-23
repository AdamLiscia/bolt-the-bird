//! Cards push 3, core lane O: saddle (game/w3c_o.rs), on small made-up cards.

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Effect, Filter, Game, Keywords, ObjId, Pending, Step, Target,
    Trigger, W3cOEffect, When, Zone,
};
use common::act;

const PLAINS: usize = 0;
const MOUNT: usize = 1;
const RIDER: usize = 2;
const CART: usize = 3;
const STABLE: usize = 4;
const STEWARD: usize = 5;

fn w(e: W3cOEffect) -> Effect {
    Effect::LaneW3cO(e)
}

fn on(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(targets, effects),
    });
}

/// Any permanent, as a target or (`triggering`) the one a trigger is about.
fn permanent(triggering: bool) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        any_permanent: true,
        triggering,
        ..Filter::ANY
    }
}

fn defs() -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let counter = Effect::Counters { slot: 0, n: 1 };
    let mut mount = CardDef::creature("Mount", "{W}", 2, 2, k);
    mount.subtypes = vec!["Mount".into()];
    on(
        &mut mount,
        When::W3cOAttacksWhileSaddled,
        vec![],
        vec![Effect::CountersSelf { n: 1 }],
    );
    mount.activated.push(Activated {
        saddle: 2,
        sorcery: true,
        victim_in_extra: true,
        ability: Ability::new(vec![], vec![Effect::BecomeSaddled]),
        ..Activated::default()
    });
    let mut rider = CardDef::creature("Rider", "{W}", 0, 3, k);
    rider.mana_ext.w3c_o.rides_with_toughness = true;
    on(
        &mut rider,
        When::W3cORidesInMainPhase,
        vec![permanent(true)],
        vec![counter],
    );
    let mut cart = CardDef::creature("Cart", "{W}", 4, 5, k);
    cart.types.creature = false;
    cart.types.artifact = true;
    cart.subtypes = vec!["Vehicle".into()];
    // {0}: the target becomes saddled if it's a Mount, an artifact creature if it's a Vehicle.
    let mut stable = CardDef::creature("Stable", "{W}", 1, 1, k);
    stable.activated.push(Activated {
        ability: Ability::new(
            vec![permanent(false)],
            vec![
                w(W3cOEffect::SlotBecomesSaddled {
                    slot: 0,
                    if_mount: true,
                }),
                w(W3cOEffect::SlotBecomesArtifactCreature {
                    slot: 0,
                    if_vehicle: true,
                }),
            ],
        ),
        ..Activated::default()
    });
    let mut steward = CardDef::creature("Steward", "{W}", 1, 1, k);
    on(
        &mut steward,
        When::W3cOSubtypeYouControlEnters("Vehicle"),
        vec![permanent(true)],
        vec![counter],
    );
    Arc::new(vec![
        CardDef::basic_land("Plains", Color::White),
        mount,
        rider,
        cart,
        stable,
        steward,
    ])
}

/// Two seats at player 0's first main phase on turn 3, five Plains each.
fn game() -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, PLAINS, Zone::Library);
        }
        for _ in 0..5 {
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

fn resolve(g: &mut Game) {
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

fn attack(g: &mut Game, c: ObjId) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Attack(c));
    act(g, Action::FinishAttacks);
    resolve(g);
}

#[test]
fn attacking_while_saddled_is_checked_as_its_declared() {
    for saddled in [false, true] {
        let mut g = game();
        let (m, r) = (put(&mut g, 0, MOUNT), put(&mut g, 0, STABLE));
        let r2 = put(&mut g, 0, STABLE);
        if saddled {
            act(&mut g, Action::ActivateWith(m, 0, r));
            act(&mut g, Action::Pick(r2));
            act(&mut g, Action::Yes);
            assert!(!g.is_saddled(m), "still on the stack");
            resolve(&mut g);
        }
        assert_eq!(g.is_saddled(m), saddled);
        attack(&mut g, m);
        assert_eq!(g.obj(m).counters, saddled as i32);
    }
}

#[test]
fn riding_with_toughness_triggers_on_the_mount_before_its_saddled() {
    let mut g = game();
    let (m, r) = (put(&mut g, 0, MOUNT), put(&mut g, 0, RIDER));
    act(&mut g, Action::ActivateWith(m, 0, r)); // 0/3 saddles as 3
    assert_eq!(g.items.len(), 2);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!((g.obj(m).counters, g.is_saddled(m)), (1, false));
    resolve(&mut g);
    assert!(g.is_saddled(m));
}

#[test]
fn effects_saddle_mounts_and_animate_vehicles_until_end_of_turn() {
    let mut g = game();
    let (m, v) = (put(&mut g, 0, MOUNT), put(&mut g, 0, CART));
    let s = put(&mut g, 0, STABLE);
    for x in [m, v, s] {
        act(&mut g, Action::Activate(s, 0));
        act(&mut g, Action::Target(Target::Object(x)));
        resolve(&mut g);
    }
    assert_eq!([m, v, s].map(|x| g.is_saddled(x)), [true, false, false]);
    assert!(g.types_of(v).creature && g.types_of(v).artifact && !g.types_of(m).artifact);
    assert_eq!((g.power(v), g.toughness(v)), (4, 5));
    assert!(g.saddled.is_empty(), "no riders");
    attack(&mut g, m);
    assert_eq!(g.obj(m).counters, 1);
    let turn = g.turn;
    while g.turn == turn {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(&mut g, a);
    }
    assert!(!g.is_saddled(m) && !g.types_of(v).creature);
}

#[test]
fn a_noncreature_vehicle_entering_is_seen() {
    let mut g = game();
    put(&mut g, 0, STEWARD);
    let v = g.add_card(0, CART, Zone::Hand);
    let m = g.add_card(0, MOUNT, Zone::Hand);
    for c in [v, m] {
        act(&mut g, Action::Cast(c));
        resolve(&mut g);
    }
    assert_eq!((g.obj(v).counters, g.obj(m).counters), (1, 0));
}

#[test]
fn a_game_without_these_cards_leaves_the_gate_shut() {
    let mut g = game();
    put(&mut g, 0, CART);
    put(&mut g, 0, STABLE);
    assert!(!g.w3co.on);
    put(&mut g, 0, MOUNT);
    assert!(g.w3co.on);
}
