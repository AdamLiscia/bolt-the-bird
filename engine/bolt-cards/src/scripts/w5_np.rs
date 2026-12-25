//! Cards push 5, lane NP: never-parked cards in deck-demand order, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_np.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(_name: &str) -> Option<Script> {
    None
}

pub const W5_NP_SCRIPTED: &[&str] = &[];
