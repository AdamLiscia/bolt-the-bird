//! Shared helpers for card tests: a table with lands, casting, and resolving with scripted answers.
#![allow(dead_code)]

use bolt_cards::{fdn, index_of};
use bolt_core::{Action, Event, Game, ObjId, Pending, Step, Target, Zone};

pub fn id(name: &str) -> usize {
    index_of(name).unwrap_or_else(|| panic!("{name}"))
}

/// Player 0's first main phase on turn 3. Each player has 5 of each basic land, and libraries of
/// Aegis Turtles. Every priority stop is visible (no auto-pass).
pub fn table() -> Game {
    let mut g = Game::empty(fdn(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, id("Aegis Turtle"), Zone::Library);
        }
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                g.add_card(p, id(land), Zone::Battlefield);
            }
        }
    }
    g
}

pub fn begin(g: &mut Game) {
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(g, Action::PassPriority);
    }
}

pub fn act(g: &mut Game, a: Action) -> Vec<Event> {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()))
}

pub fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, id(name), Zone::Battlefield)
}

pub fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, id(name), Zone::Hand)
}

/// Casts a card with the given targets, then passes until the stack is empty. Targets for
/// triggers that come up are taken from `then`.
pub fn cast(g: &mut Game, card: ObjId, targets: &[Target], then: &[Target]) -> Vec<Event> {
    let mut ev = act(g, Action::Cast(card));
    for &t in targets {
        ev.extend(act(g, Action::Target(t)));
    }
    let mut then = then.iter();
    while !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_)) {
        if let Pending::ChooseTarget(_) = g.pending {
            ev.extend(act(
                g,
                Action::Target(*then.next().expect("a target for the trigger")),
            ));
        } else {
            ev.extend(act(g, Action::PassPriority));
        }
    }
    ev
}

pub fn obj(id: ObjId) -> Target {
    Target::Object(id)
}

pub fn tokens_named(g: &Game, p: usize, name: &str) -> usize {
    g.creatures(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .count()
}

/// Casts `card` (kicked or not) with `targets`, then passes until the stack is empty, answering
/// trigger targets and resolution decisions from `answers` in order.
pub fn play(g: &mut Game, card: ObjId, kicked: bool, targets: &[Target], answers: &[Action]) {
    act(
        g,
        if kicked {
            Action::CastKicked(card)
        } else {
            Action::Cast(card)
        },
    );
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
}

pub fn resolve_all(g: &mut Game, answers: &[Action]) {
    let mut answers = answers.iter().peekable();
    while !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        let a = match g.pending {
            // Surveil's kept cards go back in the player's order (lane K, CR 701.25a). A test that
            // doesn't answer that question keeps them as they were: the top card stays on top.
            Pending::Decide(_)
                if kept_order(g).is_some()
                    && !answers.peek().is_some_and(|a| g.legal_actions().contains(a)) =>
            {
                kept_order(g).unwrap()
            }
            // {2/W} (CR 107.4e): a test that doesn't answer pays the most of them with their color.
            Pending::Decide(_)
                if two_or_color(g) && !answers.peek().is_some_and(|a| g.legal_actions().contains(a)) =>
            {
                g.legal_actions()[0]
            }
            Pending::ChooseTarget(_) | Pending::Decide(_) => *answers
                .next()
                .unwrap_or_else(|| panic!("no answer for {:?}", g.legal_actions())),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert!(answers.next().is_none(), "unused answers");
}

/// Whether a player is choosing how a spell's {2/W}-type symbols are paid.
fn two_or_color(g: &Game) -> bool {
    matches!(g.decision, Some(bolt_core::Decision::W4PayChoice { .. }))
}

/// Pays the {2/W}-type symbols of the spell being cast, as many as can be with their color.
pub fn pay_with_colors(g: &mut Game) {
    while two_or_color(g) {
        let most = g.legal_actions()[0];
        act(g, most);
    }
}

/// At a surveil's order question (`Decision::ScryOrder`), the kept card highest in its library.
fn kept_order(g: &Game) -> Option<Action> {
    let Some(bolt_core::Decision::ScryOrder { kept, .. }) = &g.decision else {
        return None;
    };
    kept.iter()
        .copied()
        .max_by_key(|&c| {
            g.players
                .iter()
                .filter_map(|p| p.library.iter().position(|&x| x == c))
                .max()
        })
        .map(Action::Pick)
}

/// Adds a card to the bottom of a library, so the draw step doesn't draw it.
pub fn library_card(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, id(name), Zone::Library);
    g.players[p].library.rotate_right(1);
    c
}

pub fn token_of(g: &Game, p: usize, name: &str) -> ObjId {
    g.permanents(p)
        .find(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .expect("the token")
}

/// A table where player 0 has exactly the lands named.
pub fn lands(names: &[&str]) -> Game {
    let mut g = Game::empty(fdn(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, id("Aegis Turtle"), Zone::Library);
        }
    }
    for n in names {
        put(&mut g, 0, n);
    }
    g
}
