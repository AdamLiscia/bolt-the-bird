//! Playgroup decks, Mac lane LIFE: "whenever you pay life" (K'rrik, Son of Yawgmoth, NL 99).
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_life.rs.
//! Engine pieces: bolt-core/src/game/lp_life.rs (`Game::pay_life`, `When::YouPayLife`).
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Font of Agonies" => s(
            &[
                "Whenever you pay life, put that many blood counters on this enchantment.",
                "{1}{B}, Remove four blood counters from this enchantment: Destroy target creature.",
            ],
            |d, _| {
                // One trigger for each payment, the life paid as its amount (CR 119.4).
                on(d, When::YouPayLife, vec![], vec![Effect::KindCountersSelfAmount]);
                let n = activated(d, "{1}{B}", false, vec![CREATURE], vec![Effect::Destroy(0)]);
                d.activated[n].remove_kind_counters = 4;
            },
        ),
        _ => None,
    }
}

pub const PG_LP_LIFE_SCRIPTED: &[&str] = &["Font of Agonies"];
