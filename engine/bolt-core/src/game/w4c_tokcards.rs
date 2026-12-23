//! Push 4 core, lane tokcards: two small effects for cards that waited for a token. Scripts:
//! bolt-cards/src/scripts/w4_c_tokcards.rs. No state and no hooks: nothing here runs unless a card
//! of this lane resolves one of these effects.

use super::*;

/// This lane's effects ([`Effect::LaneW4cTokcards`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTokcardsEffect {
    /// You create this 0/0 token, entering with a +1/+1 counter for each other creature you control
    /// (Printlifter Ooze).
    TokenWithCounterPerOther { def: usize },
    /// These, only while the source is still the permanent whose ability this is: one that left and
    /// came back is another object (CR 400.7), so it isn't animated or sacrificed by the old one's
    /// ability (The Fantasticar).
    IfSameSource(&'static [Effect]),
}

impl Game {
    pub(super) fn w4ctk_effect(&mut self, item: &StackItem, e: W4cTokcardsEffect) {
        match e {
            W4cTokcardsEffect::TokenWithCounterPerOther { def } => {
                let p = item.controller;
                // Counted before it's created, so none of them is the token.
                let n = self.creatures(p).count().min(255) as u8;
                self.endure_token(p, n, def);
            }
            W4cTokcardsEffect::IfSameSource(effects) => {
                if self.obj(item.source).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return;
                }
                if let Some(r) = self.resolving.as_mut() {
                    for &e in effects.iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
        }
    }
}
