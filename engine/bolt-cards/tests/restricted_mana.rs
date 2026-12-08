//! Restricted mana (bolt-core game/restricted_mana.rs): `Effect::AddRestrictedMana` adds mana kept
//! apart from the pool that pays only for what its `RestrictedManaUse` allows. Tested on a Mind
//! Stone given "{T}: Add two mana in any combination of colors. Spend this mana only to cast
//! Dragon creature spells." (Rivaz of the Claw's).

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::card::Activated;
use bolt_core::effect::{Ability, Effect};
use bolt_core::{Action, CardDef, Game, Keywords, ObjId, RestrictedManaUse, Step, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD").unwrap().index_of(name).unwrap()
}

/// Player 0 at their first main phase with only `lands` (and a Mind Stone that makes `use_` mana).
fn table(use_: RestrictedManaUse, lands: &[&str]) -> (Game, ObjId) {
    let mut defs: Vec<CardDef> = (*set("CMD").unwrap().defs).clone();
    defs[cid("Mind Stone")].activated.push(Activated {
        tap: true,
        ability: Ability::new(vec![], vec![Effect::AddRestrictedMana { n: 2, use_ }]),
        ..Activated::default()
    });
    // Flash for Shivan Dragon, so one test can cast it with a spell waiting (sorcery-speed tests
    // cast it in their main phase anyway).
    let k = &mut defs[cid("Shivan Dragon")].keywords;
    *k = k.with(Keywords::FLASH);
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        Arc::new(defs),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for land in lands {
        g.add_card(0, cid(land), Zone::Battlefield);
    }
    let stone = g.add_card(0, cid("Mind Stone"), Zone::Battlefield);
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    (g, stone)
}

/// Taps the Mind Stone for its restricted mana (its last ability): a mana ability, so it resolves
/// at once, without the stack and without a priority pass (CR 605.3a).
fn tap_stone(g: &mut Game, stone: ObjId) {
    let n = g.def_of(stone).activated.len() - 1;
    let on_stack = g.items.len();
    act(g, Action::Activate(stone, n));
    assert_eq!(g.items.len(), on_stack, "a mana ability never uses the stack");
    assert!(g.rmana.pool.iter().any(|e| e.3 == 2), "added at once");
}

#[test]
fn dragon_creature_mana_pays_only_for_dragon_creature_spells() {
    let (mut g, stone) = table(RestrictedManaUse::DragonCreatureSpell, &["Mountain"; 4]);
    let shivan = g.add_card(0, cid("Shivan Dragon"), Zone::Hand);
    let maw = g.add_card(0, cid("Colossal Dreadmaw"), Zone::Hand);
    assert!(!g.legal_actions().contains(&Action::Cast(shivan)), "four lands");
    tap_stone(&mut g, stone);
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::Cast(shivan)),
        "a Dragon creature spell: {legal:?}"
    );
    assert!(!legal.contains(&Action::Cast(maw)), "not for other spells");
    act(&mut g, Action::Cast(shivan));
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(shivan).zone, Zone::Battlefield);
    assert!(g.rmana.pool.iter().all(|e| e.3 == 0), "spent");
}

#[test]
fn restricted_mana_empties_at_the_end_of_the_step() {
    let (mut g, stone) = table(RestrictedManaUse::DragonSpell, &["Mountain"; 4]);
    let shivan = g.add_card(0, cid("Shivan Dragon"), Zone::Hand);
    tap_stone(&mut g, stone);
    assert!(g.legal_actions().contains(&Action::Cast(shivan)));
    while g.step != Step::Main2 {
        let a = match g.pending {
            bolt_core::Pending::DeclareAttackers(_) => Action::FinishAttacks,
            bolt_core::Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(shivan)),
        "CR 106.4: gone with its step"
    );
}

#[test]
fn restricted_mana_is_a_mana_ability_even_in_response() {
    // Six Mountains: Lightning Bolt on the stack, then (holding priority, no pass) the Stone's
    // mana and four lands pay for Shivan Dragon (given flash by `table`).
    let (mut g, stone) = table(RestrictedManaUse::DragonCreatureSpell, &["Mountain"; 5]);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    let shivan = g.add_card(0, cid("Shivan Dragon"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    while g.items.is_empty() || !matches!(g.pending, bolt_core::Pending::Priority(_)) {
        let a = g.legal_actions()[0];
        act(&mut g, a);
    }
    assert_eq!(g.items.len(), 1, "the Bolt waits");
    tap_stone(&mut g, stone);
    assert!(
        g.legal_actions().contains(&Action::Cast(shivan)),
        "the Dragon, paid with it"
    );
    act(&mut g, Action::Cast(shivan));
    assert!(g.rmana.pool.iter().all(|e| e.3 == 0), "spent in that payment");
}
