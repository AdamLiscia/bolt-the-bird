//! Push 4 core, lane bugs13: rules fixes. Tests: bolt-cards/tests/w4_c_bugs13.rs.

use super::*;

impl Game {
    /// The power of `item`'s source: now, or as it last existed on the battlefield once it has left
    /// (CR 608.2h), also when the card has come back as another object (CR 400.7).
    pub(super) fn w4bugs13_source_power(&self, item: &StackItem) -> i32 {
        let o = self.obj(item.source);
        if o.zone == Zone::Battlefield && self.still_same_source(item) {
            self.power(item.source)
        } else {
            o.last_power
        }
    }
}
