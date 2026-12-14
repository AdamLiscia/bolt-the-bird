//! Audit 1 (12-14): "Spend this mana only to cast creature spells" abilities are mana abilities (CR 605.1a):
//! they resolve at once, without the stack. `Effect::AddCreatureSpellMana` (Somberwald Sage, Shaman of
//! Forgotten Ways) and `AddCreatureSpellManaExtraMvPlusOne` (Food Chain) weren't in `Game::adds_mana`, so
//! they went on the stack: opponents got priority, and the auto-payer never used them.
#![allow(dead_code)]

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Step, Zone};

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

/// Player 0's main phase, nothing on the battlefield.
fn bare() -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![plains.as_slice(), plains.as_slice()];
    let c0 = [cid("Najeela, the Blade-Blossom")];
    let c1 = [cid("Ms. Bumbleflower")];
    let cmd: Vec<&[usize]> = vec![&c0, &c1];
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        g.apply(Action::PassPriority).unwrap();
    }
    g
}

#[test]
fn somberwald_sage_and_shaman_add_mana_without_the_stack() {
    for name in ["Somberwald Sage", "Shaman of Forgotten Ways"] {
        let mut g = bare();
        let s = put(&mut g, 0, name);
        let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Hand);
        let lions = g.add_card(0, cid("Savannah Lions"), Zone::Hand);
        let first = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) if *x == s))
            .unwrap_or_else(|| panic!("{name}: no activation"));
        g.apply(first).unwrap();
        assert!(g.items.is_empty(), "{name}: a mana ability doesn't use the stack");
        let legal = g.legal_actions();
        assert!(
            legal.contains(&Action::Cast(elves)) || legal.contains(&Action::Cast(lions)),
            "{name}: the creature-only mana casts a creature at once"
        );
    }
}

#[test]
fn food_chain_adds_mana_without_the_stack() {
    let mut g = bare();
    let fc = put(&mut g, 0, "Food Chain");
    put(&mut g, 0, "Grizzly Bears");
    let lions = g.add_card(0, cid("Savannah Lions"), Zone::Hand);
    let act = g
        .legal_actions()
        .into_iter()
        .find(|a| format!("{a:?}").contains(&format!("ObjId({})", fc.0)))
        .expect("Food Chain: an activation");
    g.apply(act).unwrap();
    // Any choice it asks (the color) answered with the first option.
    let mut guard = 0;
    while !matches!(g.pending, bolt_core::Pending::Priority(_)) && guard < 5 {
        let a = g.legal_actions()[0];
        g.apply(a).unwrap();
        guard += 1;
    }
    assert!(g.items.is_empty(), "Food Chain's ability is a mana ability");
    let _ = lions;
}
