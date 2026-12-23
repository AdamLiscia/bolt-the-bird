//! Cards push 4, core lane copy6: Vesuvan Shapeshifter and Infinite Reflection (game/w4c_copy6.rs in
//! bolt-core). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_copy6.rs.

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{W3cEnterExtra, W4cCopy6Effect};

const fn fx(e: W4cCopy6Effect) -> Effect {
    Effect::LaneW4cCopy6(e)
}

/// "It has 'At the beginning of your upkeep, you may turn this creature face down.'"
fn may_turn_face_down(d: &mut CardDef) {
    let upkeep = When::Upkeep { your_turn_only: true };
    may(d, upkeep, vec![], vec![fx(W4cCopy6Effect::TurnSourceFaceDown)]);
}

pub fn script(name: &str) -> Option<Script> {
    match name {
        "Vesuvan Shapeshifter" => s(
            &[
                "As this creature enters or is turned face up, you may choose another creature on the battlefield. If you do, until this creature is turned face down, it becomes a copy of that creature, except it has \"At the beginning of your upkeep, you may turn this creature face down.\"",
                "Morph {1}{U}",
            ],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    extra: W3cEnterExtra::UntilTurnedFaceDown,
                    ..W3cEnter::creature(may_turn_face_down)
                });
                d.gr_pc.w4c_copy6.copies_as_turned_up = true;
                d.morph = ManaCost::parse("{1}{U}");
            },
        ),
        "Infinite Reflection" => s(
            &[
                "Enchant creature",
                "When this Aura enters attached to a creature, each other nontoken creature you control becomes a copy of that creature.",
                "Nontoken creatures you control enter as a copy of enchanted creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![fx(W4cCopy6Effect::OthersBecomeEnchanted)]);
                d.gr_pc.w4c_copy6.creatures_enter_as_enchanted = true;
            },
        ),
        _ => None,
    }
}

/// Every card scripted here.
pub const W4_C_COPY6_SCRIPTED: &[&str] = &["Vesuvan Shapeshifter", "Infinite Reflection"];
