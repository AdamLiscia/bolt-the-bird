//! Cards push 4, lane PC6: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc6.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Life from the Loam: three slots with one filter can't take the same card.
        "Soul of Innistrad" => s(
            &[
                "{3}{B}{B}: Return up to three target creature cards from your graveyard to your hand.",
                "{3}{B}{B}, Exile this card from your graveyard: Return up to three target creature cards from your graveyard to your hand.",
            ],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                for from_graveyard in [false, true] {
                    let back = vec![Effect::Bounce(0), Effect::Bounce(1), Effect::Bounce(2)];
                    let n = activated(d, "{3}{B}{B}", false, vec![card; 3], back);
                    let a = &mut d.activated[n];
                    a.ability.min_targets = Some(0);
                    a.from_graveyard = from_graveyard;
                    a.exile_self = from_graveyard;
                }
            },
        ),
        _ => None,
    }
}

pub const W4_PC6_SCRIPTED: &[&str] = &[
    "Soul of Innistrad", //
];
