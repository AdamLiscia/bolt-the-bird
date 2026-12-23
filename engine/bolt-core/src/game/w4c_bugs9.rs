//! Push 4 core, lane bugs9: storm's count, cards exiled with a permanent, conspire on every cast.

use super::*;

impl Game {
    /// Spells cast this turn before the one just cast, by every player, also one who has left the
    /// game since (CR 702.40a).
    pub(super) fn w4c_bugs9_earlier_spells(&self) -> i32 {
        self.spells_cast.iter().sum::<u32>().saturating_sub(1) as i32
    }
}
