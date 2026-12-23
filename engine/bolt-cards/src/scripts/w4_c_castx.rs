//! Cards push 4, engine lane "castx": cards whose "when this enters" abilities read the X or the
//! number of kicks of the spell they were (bolt-core game/w4c_castx.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_castx.rs.

use super::*;

use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWho as W};

// Kinetic Ooze: [needs:choice] "up to one target artifact or enchantment" and then "any number of other target creatures": passing on the first word must still offer the second (lane targets' `skippable`). Its X works: tests/w4_c_castx.rs has it without the last sentence

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Lightkeeper of Emeria" => s(
            &[
                "Multikicker {W}",
                "When this creature enters, you gain 2 life for each time it was kicked.",
            ],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{W}");
                // The ability's X is the number of kicks.
                let gain = W3cAEffect::Run(N::Times(2, &N::X), Do::GainLife(W::You)).effect();
                on(d, When::Enters, vec![], vec![gain]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CASTX_SCRIPTED: &[&str] = &["Lightkeeper of Emeria"];
