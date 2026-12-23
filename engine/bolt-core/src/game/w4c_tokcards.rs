//! Push 4 core, lane tokcards: three small effects for cards that waited for a token. Scripts:
//! bolt-cards/src/scripts/w4_c_tokcards.rs. Nothing here runs unless a card of this lane resolves one
//! of these effects: the one hook, in `Game::create_token`, needs [`W4cTokcardsState::enters_with`],
//! which is 0 except while `TokenWithCounterPerOther` creates its token.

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
    /// The source, a Vehicle, becomes an artifact creature until end of turn. One that's already a
    /// creature through an effect keeps the size and types that gave it (CR 301.7b).
    BecomesCreature,
}

/// Lane tokcards' state.
#[derive(Clone, Copy, Debug, Default)]
pub struct W4cTokcardsState {
    /// How many +1/+1 counters the tokens being created enter with.
    pub(super) enters_with: i32,
}

impl Game {
    pub(super) fn w4ctk_effect(&mut self, item: &StackItem, e: W4cTokcardsEffect) {
        match e {
            W4cTokcardsEffect::TokenWithCounterPerOther { def } => {
                let p = item.controller;
                // Counted before it's created, so none of them is the token.
                self.w4ctk.enters_with = self.creatures(p).count() as i32;
                self.create_token(p, def);
                self.w4ctk.enters_with = 0;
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
            W4cTokcardsEffect::BecomesCreature => {
                let src = item.source;
                if self.eot_creature(src).is_none() && self.obj(src).animated.is_none() {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(Effect::CrewedSelf);
                    }
                }
            }
        }
    }

    /// The token `id` was just created and its "enters" triggers haven't been looked for yet: it
    /// enters with its counters, so abilities that read its power see them (CR 614.1c).
    pub(super) fn w4ctk_enters(&mut self, id: ObjId) {
        self.enter_add_counters(id, self.w4ctk.enters_with);
    }
}
