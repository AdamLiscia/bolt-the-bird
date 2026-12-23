//! Push 4, lane bugs72: how much mana paid for a spell's {2/W}-type symbols.
//!
//! "A monocolored hybrid symbol such as {2/B} can be paid with either one black mana or two mana of
//! any type" (CR 107.4e). Its mana value is 2 however it's paid (CR 202.3f), so the mana spent on the
//! spell is its cost's mana value less one for each of them that one mana (or one creature
//! convoking) paid. Every other symbol is as much mana as its mana value, so nothing is counted for
//! a cost without them.
use super::*;

impl Game {
    /// Mana that only some spells take (Food Chain, Somberwald Sage, restricted mana) paid `cost`
    /// down to `left`: it pays a {2/W} with one mana, never half of one.
    pub(super) fn w4bugs72_pool_paid(&mut self, cost: &ManaCost, left: &ManaCost) {
        let symbols = |k: &ManaCost| k.twobrid.iter().map(|&n| u32::from(n)).sum::<u32>();
        self.w4bugs72_saved_now += symbols(cost).saturating_sub(symbols(left));
    }

    /// `units` mana (and creatures convoking, artifacts improvising) paid all of `cost`.
    pub(super) fn w4bugs72_paid(&mut self, cost: &ManaCost, units: usize) {
        self.w4bugs72_convoked(cost, &ManaCost::default(), units);
    }

    /// `units` creatures picked to convoke paid `cost` down to `left`: each a {1}, a colored mana, a
    /// {2/W} of its color, or half of one (CR 702.51a).
    pub(super) fn w4bugs72_convoked(&mut self, cost: &ManaCost, left: &ManaCost, units: usize) {
        let paid = cost.mana_value().saturating_sub(left.mana_value());
        self.w4bugs72_saved_now += paid.saturating_sub(units as u32);
    }
}
