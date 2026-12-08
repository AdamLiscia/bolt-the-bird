//! Lane PD: a spell taxed for what it targets (Jubilant Skybonder: "Spells your opponents cast that
//! target a creature you control with flying cost {2} more to cast.") is castable only with a
//! target it can pay for, and only those targets are offered (CR 601.2f: the total cost is locked
//! in after targets). Before, Deadly Rollick was offered on four lands, targeted the Skybonder,
//! and then couldn't be paid: a rollback in a guarded game, a panic in the search's imagined ones.
mod common;

use bolt_cards::set;
use bolt_core::{Action, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name}"))
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Player 0 at its first main phase with `swamps` Swamps, unguarded (as the search plays), and
/// Deadly Rollick in hand; player 1 controls `theirs`.
fn game(swamps: usize, theirs: &[&str]) -> (Game, ObjId, Vec<ObjId>) {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    g.cast_guard = false;
    for _ in 0..swamps {
        put(&mut g, 0, "Swamp");
    }
    let them = theirs.iter().map(|n| put(&mut g, 1, n)).collect();
    g.start_turn(3, 0);
    for _ in 0..100 {
        if g.step == Step::Main1 && g.pending == Pending::Priority(0) {
            break;
        }
        let a = *g.legal_actions().first().unwrap();
        act(&mut g, a);
    }
    let r = g.add_card(0, cid("Deadly Rollick"), Zone::Hand);
    (g, r, them)
}

#[test]
fn a_taxed_target_is_offered_only_when_affordable() {
    // Four lands, only the Skybonder to target: {5}{B} can't be paid, so it isn't castable.
    let (g, r, _) = game(4, &["Jubilant Skybonder"]);
    assert!(!g.legal_actions().contains(&Action::Cast(r)));
    // A second creature: castable, and only the untaxed target is offered.
    let (mut g, r, them) = game(4, &["Jubilant Skybonder", "Grizzly Bears"]);
    act(&mut g, Action::Cast(r));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Target(Target::Object(them[0]))),
        "{legal:?}"
    );
    assert!(legal.contains(&Action::Target(Target::Object(them[1]))));
    act(&mut g, Action::Target(Target::Object(them[1])));
    while g.pending != Pending::Priority(0) || !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(them[1]).zone, Zone::Exile);
    // Six lands pay the tax: the Skybonder is a target.
    let (mut g, r, them) = game(6, &["Jubilant Skybonder"]);
    act(&mut g, Action::Cast(r));
    act(&mut g, Action::Target(Target::Object(them[0])));
    while g.pending != Pending::Priority(0) || !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(them[0]).zone, Zone::Exile);
}
