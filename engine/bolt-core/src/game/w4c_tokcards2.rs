//! Push 4 core, lane tokcards2: two small effects ([`Effect::LaneW4cTokcards2`]).
//!
//! - The Moment: destroy by its time counters, then sacrifice it. The rest of the card is lanes suspend's
//!   and phases' pieces.
//! - Vrestin, Menoptra Leader: X tokens as it enters, X taken as the ability triggers. One hook, in
//!   `move_to`, where "when this enters" abilities trigger (`w4tc2_enters_x`): 0 for every other card.

use super::*;

/// Lane tokcards2's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTokcards2Effect {
    /// "Destroy each nonland permanent with mana value less than or equal to the number of time counters
    /// on [this]. Then sacrifice [this]." If it left, the counters it last had (CR 608.2h; lane suspend
    /// remembers them, so its card turns that lane on).
    DestroyByTimeCountersThenSacrifice,
    /// "When [this] enters, create X [tokens]": X of the spell it was, also if it has left since (CR
    /// 107.3m, 113.7a). Only for a `When::Enters` ability.
    CreateTokensEnteredX(usize),
}

impl Game {
    /// The X that the "when this enters" ability `n` of `id`, triggering now, keeps in its stack entry: for
    /// `CreateTokensEnteredX` the X its spell was cast with, and 0 for any other ability.
    pub(super) fn w4tc2_enters_x(&self, id: ObjId, n: usize) -> u8 {
        let mine = |e: &Effect| {
            matches!(
                e,
                Effect::LaneW4cTokcards2(W4cTokcards2Effect::CreateTokensEnteredX(_))
            )
        };
        match self.def_of(id).triggers.get(n) {
            Some(t) if t.ability.effects.iter().any(mine) => self.obj(id).x,
            _ => 0,
        }
    }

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
                // One event (CR 608.2f): what is destroyed, and what is indestructible, is settled before
                // anything goes.
                let mut doomed: Vec<(ObjId, u32)> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| {
                        !self.types_of(c).land
                            // An eternalized token has no mana cost (CR 702.129a, 202.3a).
                            && (self.obj(c).eternalized || self.def_of(c).cost.mana_value() <= n)
                            && !self.keywords(c).has(Keywords::INDESTRUCTIBLE)
                    })
                    .map(|c| (c, self.obj(c).zcc))
                    .collect();
                // Attached permanents after the others, so that umbra armor still saves its creature. The
                // source last: what it holds phased out comes back only after all of these are gone.
                doomed.sort_by_key(|&(c, _)| (c == src, self.obj(c).attached_to.is_some()));
                for (c, zcc) in doomed {
                    // One that left with another of them is a new object (CR 400.7).
                    if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc {
                        self.destroy(c);
                    }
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
            W4cTokcards2Effect::CreateTokensEnteredX(def) => {
                // Through the effect, which asks about Mirrormind Crown.
                let (who, n) = (Who::You, item.x);
                self.run_effect(item, &[], Effect::CreateToken { who, def, n });
            }
        }
    }
}
