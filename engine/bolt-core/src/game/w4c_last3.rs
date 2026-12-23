//! Push 4 core, lane last3: the ability Frenetic Sliver gives: "If this permanent is on the
//! battlefield, flip a coin. If you win the flip, exile this permanent and return it [...]. If you
//! lose the flip, sacrifice it."
//!
//! The flip is `W3cGEffect::Flip` and the return is `Effect::FlickerSelf`; these are the "if" before
//! it and a sacrifice that is one (its triggers, and only by the permanent's controller).
//!
//! Only effects of a resolving ability, no hook anywhere else, so there is no gate: a game without
//! the card runs exactly as before.

use super::*;

/// Lane last3's effects ([`Effect::LaneW4cLast3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLast3Effect {
    /// "If this permanent is on the battlefield, `then`." One that left and came back is a new
    /// object (CR 400.7), so its old abilities do nothing.
    IfSourceOnBattlefield(&'static [Effect]),
    /// "Sacrifice it": the source. A player can only sacrifice what they control (CR 701.21a).
    SacrificeSource,
}

impl Game {
    pub(super) fn w4c_last3_effect(&mut self, item: &StackItem, e: W4cLast3Effect) {
        let (src, p) = (item.source, item.controller);
        if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
            return;
        }
        match e {
            W4cLast3Effect::IfSourceOnBattlefield(then) => {
                if let Some(r) = self.resolving.as_mut() {
                    for &e in then.iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
            W4cLast3Effect::SacrificeSource => {
                if self.obj(src).controller == p && !self.cant_be_sacrificed(src) {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, p);
                }
            }
        }
    }
}
