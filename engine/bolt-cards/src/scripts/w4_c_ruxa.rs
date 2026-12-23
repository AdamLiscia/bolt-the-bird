//! Cards push 4, engine lane "ruxa": cards that ask which creatures have no abilities (bolt-core
//! game/w4c_ruxa.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_ruxa.rs.

use super::*;

use bolt_core::W3cECards;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ruxa, Patient Professor" => s(
            &[
                "Whenever Ruxa enters or attacks, return target creature card with no abilities from your graveyard to your hand.",
                "Creatures you control with no abilities get +1/+1.",
                "For each creature you control with no abilities, you may have that creature assign its combat damage as though it weren't blocked.",
            ],
            |d, _| {
                let card = Filter {
                    w3ce: W3cECards::CreatureWithoutAbilities,
                    ..graveyard_cards(true, Controller::You)
                };
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![card], vec![Effect::Bounce(0)]);
                }
                d.mana_ext.w4c_ruxa_professor = true; // both statics
            },
        ),
        _ => None,
    }
}

pub const W4_C_RUXA_SCRIPTED: &[&str] = &["Ruxa, Patient Professor"];
