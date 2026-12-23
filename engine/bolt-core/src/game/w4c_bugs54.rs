//! Push 4 core, lane bugs54: what becomes a target after its spell or ability was put on the stack.
//!
//! CR 702.21a: "Ward [cost] means 'Whenever this permanent becomes the target of a spell or ability an
//! opponent controls, counter that spell or ability unless that player pays [cost].'" That's so
//! however it became the target: "change the target" and "choose new targets" (CR 115.7) too.
//!
//! What was a target already doesn't become one. CR 603.2e: "Some trigger events use the word 'becomes'
//! [...]. These trigger only at the time the named event happens—they don't trigger if that state
//! already exists or retrigger if it persists." So a target that's kept (CR 115.7d: "the player may leave
//! any number of the targets unchanged"), or that only changed places with another (CR 115.7e: "only the
//! final set of targets is evaluated"), triggers nothing.
//!
//! A copy is another spell (CR 707.10), so what it targets becomes its target as it's put on the stack,
//! also when it keeps the original's targets: CR 707.10c, "Once the player has decided what the copy's
//! targets will be, the copy is put onto the stack with those targets." See `Game::ward_check`'s callers.

use super::*;

/// Lane bugs54's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cB54State {
    /// The entry in `items` whose targets are being changed, and what it targeted before.
    changing: Option<(usize, Vec<Chosen>)>,
}

impl Game {
    /// A target of `items[item]` is about to change, the first of them or a later one.
    pub(super) fn w4cb54_changing(&mut self, item: usize) {
        if self.w4cb54.changing.as_ref().is_none_or(|c| c.0 != item) {
            let before = self.w4cb29_targets(&self.items[item]).into_owned();
            self.w4cb54.changing = Some((item, before));
        }
    }

    /// The targets are final. Those it didn't have before have become its targets.
    pub(super) fn w4cb54_changed(&mut self) {
        let Some((n, before)) = self.w4cb54.changing.take() else {
            return;
        };
        let Some(mut item) = self.items.get(n).cloned() else {
            return;
        };
        // `ward_check` looks at permanents only: a player stands in for the others, so that each of the
        // rest keeps its slot.
        let mut seen = before;
        let mut new = false;
        for s in 0..item.targets.len() {
            let t = item.targets[s];
            if self.w4cb29_ability_slot(&self.items[n], s) || seen.contains(&t) {
                item.targets[s] = Chosen::Player(item.controller);
            } else {
                seen.push(t); // once, for two "target" words
                new = true;
            }
        }
        if new {
            self.w4cb40.placed = Some(n); // game/w4c_bugs40.rs
            self.ward_check(&item);
        }
    }

    // ---- Kira, Great Glass-Spinner ----

    /// Whether `t` is Kira's trigger, just made, about something of `x`.
    pub(super) fn w4cb54_kiras(&self, t: &StackItem, x: ObjId) -> bool {
        let hers = |n| self.def_of(t.source).kira_trigger == Some(n);
        t.extra == Some(x) && matches!(t.kind, StackKind::Trigger(n) if hers(n))
    }

    /// The entry `item`, which counters "that spell or ability" of `x`, means: for Kira's trigger the one
    /// that targeted the creature, or nothing if it's gone.
    pub(super) fn w4cb54_extra_entry(&self, item: &StackItem, x: ObjId) -> Option<usize> {
        self.w4cb40_numbered(item)
            .unwrap_or_else(|| self.targeted_item(x))
    }
}
