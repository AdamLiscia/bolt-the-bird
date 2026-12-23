//! Cards push 4, core lane trek4: the last cards of the Star Trek decks. Card text:
//! assets/TRC_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_trek4.rs.
use super::*;

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Pavel Chekov, First Posting" => s(
            &["If you would draw a card, you may instead choose land or nonland and reveal cards from the top of your library until you reveal a card of the chosen kind. Put that card into your hand and put all other cards revealed this way on the bottom of your library in a random order."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.draw_land_or_nonland_random = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_TREK4_SCRIPTED: &[&str] = &["Pavel Chekov, First Posting"];
