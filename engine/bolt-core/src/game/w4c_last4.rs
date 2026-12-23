//! Push 4 core, lane last4: what Sephiroth, Fallen Hero still needed. Scripts in
//! bolt-cards/src/scripts/w4_c_last4.rs, tests in bolt-cards/tests/w4_c_last4.rs.
//!
//! The cell counter is one of lane counters2's named kinds (game/w4c_counters2.rs), so a card that puts
//! one sets that lane's flag. "Sacrifice a modified creature" is `W4cActcostWhat::modified`.

use super::*;

/// A cell counter, by lane counters2's numbers (lane counters3 has 93 and 94).
pub const W4C_LAST4_CELL: u8 = 99;

/// Lane last4's effects ([`Effect::LaneW4cLast4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLast4Effect {
    /// "Until end of turn, each modified creature you control has base power and toughness N/N."
    ModifiedHaveBase { power: i32, toughness: i32 },
}

impl Game {
    pub(super) fn w4c_last4_effect(&mut self, item: &StackItem, e: W4cLast4Effect) {
        match e {
            W4cLast4Effect::ModifiedHaveBase { power, toughness } => {
                // The creatures are those modified now (CR 611.2c).
                let these: Vec<ObjId> = self
                    .creatures(item.controller)
                    .filter(|&x| self.lph_is_modified(x))
                    .collect();
                let turn = self.turn;
                for x in these {
                    let change = TypeChange {
                        turn,
                        base_pt: Some((power, toughness)),
                        ..TypeChange::default()
                    };
                    self.add_type_change(x, change);
                }
            }
        }
    }
}
