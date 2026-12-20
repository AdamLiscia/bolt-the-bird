//! NL league decks, lane NA: missing cards of near-playable Nerd Leagues Commander decks,
//! card-only (no engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/nl_na.rs.
#![allow(unused_imports)]

use super::*;

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Owlbear" => s(&["Keen Senses — When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Gigantic Big Bear" => s(&["This spell can't be countered."], |d, _| d.uncounterable = true),
        "Steady Progress" => s(&["Proliferate.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Proliferate, draw(1)]);
        }),
        "Atomize" => s(&["Destroy target nonland permanent. Proliferate."], |d, _| {
            spell(d, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0), Effect::Proliferate]);
        }),
        // As Ram Through's bite (pg_grow_r3_pd), without its trample rider.
        "Quarrel" => s(
            &["Target creature you control deals damage equal to its power to target creature an opponent controls."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const NL_NA_SCRIPTED: &[&str] = &[
    "Owlbear",
    "Gigantic Big Bear",
    "Steady Progress",
    "Atomize",
    "Quarrel",
];
