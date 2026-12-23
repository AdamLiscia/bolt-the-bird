//! Cards push 4, core lane last4: the last cards some precon decks lack, parked by lane becomes2 for
//! other lanes' pieces.
//! Card text: assets/CMD_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_last4.rs.

use super::*;
use bolt_core::{
    W4cBecomes2Static, W4cRestrictRule, W4cRestrictWhen, W4cRestrictWhich, W4cRestrictWho, W4cRestrictWhom,
    W4cRestrictWhose,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Its own islandwalk is a keyword, so it can attack.
        "Stormtide Leviathan" => s(
            &[
                "All lands are Islands in addition to their other types.",
                "Creatures without flying or islandwalk can't attack.",
            ],
            |d, _| {
                d.zones.w4c_becomes2.static_ = Some(W4cBecomes2Static::LandsAreIslands);
                let without = W4cRestrictWhich::WithNone(Keywords::FLYING.with(Keywords::ISLANDWALK));
                let these = W4cRestrictWho::that(W4cRestrictWhose::Anyone, without);
                let rule = W4cRestrictRule::CantAttack(these, W4cRestrictWhom::Anyone);
                d.mana_ext
                    .w4c_restrict
                    .rules
                    .push((W4cRestrictWhen::Always, rule));
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts, for the tests.
pub const W4_C_LAST4_SCRIPTED: &[&str] = &["Stormtide Leviathan"];
