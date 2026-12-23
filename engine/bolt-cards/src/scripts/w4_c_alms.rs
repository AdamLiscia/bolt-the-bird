//! Cards push 4, engine lane alms: Alms Collector. Engine piece: bolt-core/src/game/w4c_alms.rs. Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_alms.rs.

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Alms Collector" => s(
            &["If an opponent would draw two or more cards, instead you and that player each draw a card."],
            |d, _| d.lp_pb.w4c_alms = true,
        ),
        _ => None,
    }
}

pub const W4_C_ALMS_SCRIPTED: &[&str] = &["Alms Collector"];
