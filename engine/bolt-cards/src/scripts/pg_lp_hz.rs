//! Playgroup deck, Mac lane HZ: the last four cards of Adam's Hazel (Hazel of the Rootbloom, NL
//! 3546). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_hz.rs. Engine pieces: bolt-core/src/game/lp_hz.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Nuka-Cola Vending Machine" => s(
            &[
                "{1}, {T}: Create a Food token.",
                "Whenever you sacrifice a Food, create a tapped Treasure token.",
            ],
            |d, t| {
                activated(
                    d,
                    "{1}",
                    true,
                    vec![],
                    vec![Effect::CreateToken {
                        who: Who::You,
                        def: t.food,
                        n: 1,
                    }],
                );
                on(
                    d,
                    When::YouSacrificeSubtype("Food"),
                    vec![],
                    vec![Effect::CreateTokensTapped {
                        def: t.treasure,
                        n: 1,
                    }],
                );
            },
        ),
        _ => None,
    }
}

pub const PG_LP_HZ_SCRIPTED: &[&str] = &["Nuka-Cola Vending Machine"];
