//! Push 4 core, lane tokcards2: one small effect ([`Effect::LaneW4cTokcards2`]) for The Moment, which
//! otherwise uses lanes suspend's and phases' pieces. No hooks and no state: nothing here runs in a game
//! without that card.

use super::*;

/// Lane tokcards2's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTokcards2Effect {
    /// "Destroy each nonland permanent with mana value less than or equal to the number of time counters
    /// on [this]. Then sacrifice [this]." If it left, the counters it last had (CR 608.2h; lane suspend
    /// remembers them, so its card turns that lane on).
    DestroyByTimeCountersThenSacrifice,
}

impl Game {
    pub(super) fn w4tc2_effect(&mut self, item: &StackItem, e: W4cTokcards2Effect) {
        match e {
            W4cTokcards2Effect::DestroyByTimeCountersThenSacrifice => {
                let src = item.source;
                let n = if self.still_same_source(item) {
                    i32::from(self.obj(src).time_counters)
                } else {
                    let last = self.w4csuspend.last.iter();
                    last.filter(|e| e.0 == src && item.source_zcc == Some(e.1))
                        .map(|e| e.2)
                        .next()
                        .unwrap_or(0)
                };
                let n = n.max(0) as u32;
                let mut doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| !self.types_of(c).land && self.def_of(c).cost.mana_value() <= n)
                    .collect();
                // The source last: what it holds phased out comes back only after all of these are gone.
                doomed.sort_by_key(|&c| c == src);
                for c in doomed {
                    self.destroy(c);
                }
                if self.still_same_source(item)
                    && self.obj(src).zone == Zone::Battlefield
                    && self.obj(src).controller == item.controller
                    && !self.cant_be_sacrificed(src)
                {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, item.controller);
                }
            }
        }
    }
}
