//! Cards week 12-20, lane WB: the still-unsupported cards of four playgroup decks (Temur Roar,
//! Magda, World Shaper, Jurassic Park), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/week_wb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- World Shaper (Spr3adsh33t) ----
        // As Pernicious Deed's X sweep, the nonland form (planeswalkers and battles included).
        "Gaze of Granite" => s(
            &["Destroy each nonland permanent with mana value X or less."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![Effect::LaneLpPa(LpPaEffect::DestroyEachMvAtMostX {
                        nonland: true,
                    })],
                )
            },
        ),
        // ---- Magda (Time) ----
        // Maze's End's "Return this ... to its owner's hand" cost; no target and it adds mana, so it's
        // a mana ability (CR 605.1a) that resolves at once, only as a sorcery.
        "Grinning Ignus" => s(
            &["{R}, Return this creature to its owner's hand: Add {C}{C}{R}. Activate only as a sorcery."],
            |d, _| {
                let mana = vec![
                    Effect::AddColorless(2),
                    Effect::AddMana {
                        color: Color::Red,
                        n: 1,
                    },
                ];
                let n = activated(d, "{R}", false, vec![], mana);
                d.activated[n].sorcery = true;
                d.activated[n].lppb_return_self = true;
            },
        ),
        _ => None,
    }
}

pub const WEEK_WB_SCRIPTED: &[&str] = &["Gaze of Granite", "Grinning Ignus"];
