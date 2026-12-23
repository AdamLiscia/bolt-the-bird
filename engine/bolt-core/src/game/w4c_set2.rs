//! Push 4 core, lane set2: two small effects ([`Effect::LaneW4cSet2`]) for cards that otherwise use other
//! lanes' pieces. No hooks and no state: nothing here runs in a game without those cards.

use super::*;

/// Lane set2's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSet2Effect {
    /// Create a `def` token. Put a number of +1/+1 counters on it equal to the number of counters of
    /// the source's own named kind on the source (Lattice Library: study counters), as it last existed
    /// if it left (CR 608.2h; core lane H remembers them, so its card turns that lane on).
    TokenWithOwnCounters { def: usize },
    /// "Destroy target [permanent in `slot`]. Its controller creates a `def` token", whoever controlled
    /// it last (CR 608.2h), and even if it wasn't destroyed (Transmogrifying Wand).
    DestroyItsControllerCreates { slot: u8, def: usize },
}

impl Game {
    pub(super) fn w4set2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSet2Effect) {
        match e {
            W4cSet2Effect::TokenWithOwnCounters { def } => {
                let n = self.w3ch_count_on(item.source, crate::effect::W3cHKinds::OWN);
                self.create_token(item.controller, def);
                if n > 0 {
                    for t in self.last_created.clone() {
                        self.add_counters(t, n);
                    }
                }
            }
            W4cSet2Effect::DestroyItsControllerCreates { slot, def } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let controller = self.obj(c).controller;
                self.run_effect(item, legal, Effect::Destroy(slot));
                self.create_token(controller, def);
            }
        }
    }
}
