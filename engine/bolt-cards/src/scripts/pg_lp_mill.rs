//! Playgroup decks, Mac lane MILL: the mill replacement Phenax, God of Deception's mill deck (NL 65)
//! still needed. Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_mill.rs. Engine pieces: bolt-core/src/game/lp_mill.rs (every mill goes through
//! `Game::mill`).
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bruvac the Grandiloquent" => s(
            &["If an opponent would mill one or more cards, they mill twice that many cards instead."],
            // A replacement effect (CR 614.1a) on every mill, in `Game::mill_count`.
            |d, _| d.lp_mill.opponents_mill_doubled = true,
        ),
        _ => None,
    }
}

pub const PG_LP_MILL_SCRIPTED: &[&str] = &["Bruvac the Grandiloquent"];
