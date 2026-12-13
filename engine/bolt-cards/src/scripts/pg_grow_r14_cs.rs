//! Pool-grow round 14 (lane CS, f3): top-1,000 staples missing from the CMD pool, card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r14_cs.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Seething Song" => s(&["Add {R}{R}{R}{R}{R}."], |d, _| {
            spell(
                d,
                vec![],
                vec![Effect::AddMana {
                    color: Color::Red,
                    n: 5,
                }],
            );
        }),
        // "Another creature" is any player's (CR 603.6a): yours, or an opponent's (Midnight Guard's pair).
        "Soul Warden" => s(&["Whenever another creature enters, you gain 1 life."], |d, _| {
            for when in [
                When::AnotherCreatureYouControlEnters,
                When::CreatureOpponentControlsEnters,
            ] {
                on(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        _ => None,
    }
}

pub const PG_GROW_R14_CS_SCRIPTED: &[&str] = &["Seething Song", "Soul Warden"];
