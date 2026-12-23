//! Cards push 4, core lane last1: Noble Quarry and Hostility, the last cards some precon decks lacked.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_last1.rs. Engine:
//! bolt-core/src/game/w4c_last1.rs (Hostility), w4c_restrict.rs (Noble Quarry).

use super::*;
use bolt_core::{W4cRestrictRule, W4cRestrictWhen, W4cRestrictWho, W4cRestrictWhose};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Bestow as Boon Satyr's: `Action::CastAlternative`, targeting a creature.
        "Noble Quarry" => s(
            &["Bestow {5}{G}", "All creatures able to block this creature or enchanted creature do so.", "Enchanted creature gets +1/+1."],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{5}{G}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                attached(d, false, 1, 1, Keywords::NONE);
                for these in [W4cRestrictWho::THIS, W4cRestrictWho::all(W4cRestrictWhose::Attached)] {
                    let lure = W4cRestrictRule::AllMustBlock(these);
                    d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, lure));
                }
            },
        ),
        "Hostility" => s(
            &[
                "If a spell you control would deal damage to an opponent, prevent that damage. Create a 3/1 red Elemental Shaman creature token with haste for each 1 damage prevented this way.",
                "When Hostility is put into a graveyard from anywhere, shuffle it into its owner's library.",
            ],
            |d, t| {
                let shaman = t.grown("elemental_shaman_3_1_red_haste");
                d.mana_ext.w4c_last1.spell_damage_to_opponents_becomes = Some(shaman);
                let back = Effect::ShuffleSourceFromGraveyardIntoLibrary;
                on(d, When::PutIntoGraveyardFromAnywhere, vec![], vec![back]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts.
pub const W4_C_LAST1_SCRIPTED: &[&str] = &["Noble Quarry", "Hostility"];
