//! Cards push 4, lane U18: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u18.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Behold the Beyond" => s(
            &["Discard your hand. Search your library for three cards, put them into your hand, then shuffle."],
            |d, _| {
                let three = Effect::Search {
                    what: SearchFor::Any,
                    to: SearchTo::Hand,
                    n: 3,
                    kicked_n: None,
                };
                spell(d, vec![], vec![Effect::YouDiscardHand, three]);
            },
        ),
        _ => None,
    }
}

pub const W4_U18_SCRIPTED: &[&str] = &["Behold the Beyond"];
