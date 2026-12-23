//! Cards push 4, core lane doublers: how many counters an effect really puts.
//!
//! Places that put counters of a card's own kind (charge, age, page, ...) each worked out Doubling
//! Season and Vorinclex, Monstrous Raider for themselves, or left them out. They ask here instead.
//! +1/+1 counters have `Game::plus_counter_replacements` (game/lp_hs.rs), with the same order.
//!
//! Known limit: when a doubling and a halving both apply, the affected permanent's controller should
//! choose the order (CR 616.1). The engine doubles first, always. Tests: bolt-cards
//! tests/w4_c_doublers.rs.

use super::*;

impl Game {
    /// How many counters are put when `by` would put `n` on the permanent `x`, by an effect ("enters
    /// with" included: CR 614.1c, 122.6). Not for +1/+1 counters.
    pub(super) fn w4c_doublers_effect_puts(&self, by: PlayerId, x: ObjId, n: i32) -> i32 {
        let n = n.saturating_mul(self.doubling(self.obj(x).controller));
        self.vorinclex_scale(by, n)
    }

    /// The same for counters put to pay a cost: Doubling Season says "if an effect would put", so it
    /// doesn't apply; Vorinclex's "if you would put" does.
    pub(super) fn w4c_doublers_cost_puts(&self, by: PlayerId, n: i32) -> i32 {
        self.vorinclex_scale(by, n)
    }
}
