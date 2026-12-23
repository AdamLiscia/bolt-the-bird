//! Cards push 4, lane PC5: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc5.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines: &'static [&'static str], build: fn(&mut CardDef, &Tokens)| Some(Script { lines, build });
    match name {
        // "Another" and "two other": this creature can't pay either cost with itself. The player picks
        // every creature sacrificed (`sacrifice_two_others` would leave the second to a victim named
        // first; this is Priest of Forgotten Gods' cost).
        "Eater of Hope" => s(
            &[
                "{B}, Sacrifice another creature: Regenerate this creature.",
                "{2}{B}, Sacrifice two other creatures: Destroy target creature.",
            ],
            |d, _| {
                let n = activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].sacrifice_other_creature = true;
                let n = activated(d, "{2}{B}", false, vec![CREATURE], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_n_creatures = 2;
                d.activated[n].lppa_sacrifice_others = true;
            },
        ),
        _ => None,
    }
}

pub const W4_PC5_SCRIPTED: &[&str] = &[
    "Eater of Hope",
];
