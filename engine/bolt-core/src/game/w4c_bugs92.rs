//! Push 4, lane bugs92: "that ability triggers an additional time" (Roaming Throne, Harmonic
//! Prodigy, Delney, Yarok, Teysa Karlov, Windcrag Siege, ...) is only about abilities an object has.
//!
//! CR 603.2d: "An effect that states a triggered ability of an object triggers additional times
//! refers only to triggered abilities that object has, not to any delayed or reflexive triggered
//! abilities (see rule 603.7 and rule 603.12) that may be created by abilities the object has."
//!
//! The engine writes a delayed or a reflexive trigger as one more trigger of its source's
//! definition. The place that creates one marks its number (`Game::w4bugs92_apart`), and every
//! doubler leaves marked triggers alone. Not marked, so still doubled: an ability linked to a static
//! one in the same paragraph (CR 607.2h: Phyrexian Vindicator, exert by CR 701.43d), and triggers
//! granted to another object or belonging to an emblem, as before.

use super::*;

impl Game {
    /// The trigger being created, `src`'s number `n`, is delayed or reflexive.
    pub(super) fn w4bugs92_apart(&mut self, src: ObjId, n: usize) {
        let mark = (self.obj(src).def, n);
        if !self.w4bugs92.contains(&mark) {
            self.w4bugs92.push(mark);
        }
    }

    /// Whether the waiting trigger `t` is delayed or reflexive: nothing makes it trigger again.
    pub(super) fn w4bugs92_is_apart(&self, t: &StackItem) -> bool {
        match t.kind {
            StackKind::Trigger(n) => self.w4bugs92.contains(&(self.obj(t.source).def, n)),
            _ => false,
        }
    }
}
