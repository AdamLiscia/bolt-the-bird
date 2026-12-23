//! Cards push 3, core lane F: keyword triggers (game/w3c_f.rs), on small made-up cards.

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Effect, Filter, Game, Keywords, ManaCost, ObjId, Pending, Step, Target,
    Trigger, W3cFEffect, When, Zone,
};
use common::act;

const PLAINS: usize = 0;
const FILLER: usize = 1;
const SQUADDIE: usize = 2;
const COPIER: usize = 3;

fn w(e: W3cFEffect) -> Effect {
    Effect::LaneW3cF(e)
}

fn on(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(targets, effects),
    });
}

fn defs() -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let mut squaddie = CardDef::creature("Squaddie", "{W}", 1, 1, k);
    squaddie.mana_ext.multikicker = ManaCost::parse("{2}");
    squaddie.mana_ext.w3c_f.squad = true;
    on(
        &mut squaddie,
        When::W3cFSquadEnters,
        vec![],
        vec![w(W3cFEffect::SquadCopies)],
    );
    let spell = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        spells: true,
        ..Filter::ANY
    };
    let copier = CardDef::spell(
        "Copier",
        "{W}",
        true,
        Ability::new(vec![spell], vec![Effect::CopyTargetSpell(0)]),
    );
    Arc::new(vec![
        CardDef::basic_land("Plains", Color::White),
        CardDef::creature("Filler", "{9}{W}", 5, 5, k),
        squaddie,
        copier,
    ])
}

/// `n` seats at player 0's first main phase on turn 3, `lands` Plains each.
fn game(n: usize, lands: usize) -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.n_players = n as u8;
    g.multi_combat = n > 2;
    g.auto_pass = false;
    for p in 0..n {
        for _ in 0..10 {
            g.add_card(p, FILLER, Zone::Library);
        }
        for _ in 0..lands {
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

fn count(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
}

/// Resolves everything, answering choices with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

// ---- Squad (CR 702.157) ----

#[test]
fn squad_makes_one_copy_per_payment() {
    let mut g = game(2, 5);
    let c = g.add_card(0, SQUADDIE, Zone::Hand);
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(c, 2)) && !l.contains(&Action::CastX(c, 3)));
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, first);
    assert_eq!(count(&g, 0, "Squaddie"), 3);
    // The copies had nothing paid: they bring none of their own (CR 702.157a).
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 2);
}

#[test]
fn a_copied_squad_spell_keeps_its_payments() {
    // CR 707.10: a copy of a spell copies the costs paid for it.
    let mut g = game(2, 6);
    let c = g.add_card(0, SQUADDIE, Zone::Hand);
    let copy = g.add_card(0, COPIER, Zone::Hand);
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Cast(copy));
    run(&mut g, |g| {
        let t = Action::Target(Target::Object(c));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(count(&g, 0, "Squaddie"), 6);
}

#[test]
fn squad_can_be_paid_for_a_spell_cast_free() {
    // CR 118.9d: additional costs are still paid when the mana cost isn't.
    let mut g = game(2, 4);
    let c = g.add_card(0, SQUADDIE, Zone::Hand);
    g.objects[c.0 as usize].cast_free = true;
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(c, 2)) && !l.contains(&Action::CastX(c, 3)));
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, first);
    assert_eq!(count(&g, 0, "Squaddie"), 3);
}
