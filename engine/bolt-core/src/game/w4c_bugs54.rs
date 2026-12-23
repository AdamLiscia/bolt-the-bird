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
//! One spell can target the same permanent with several "target" words (CR 115.3). It still becomes a target
//! of that spell once: CR 601.2c, "The chosen objects and/or players each become a target of that spell.
//! (Any abilities that trigger when those objects and/or players become the target of a spell trigger at
//! this point [...].)" The cards' rulings say so outright (Bonecrusher Giant, 2019-10-04: "If a spell
//! targets Bonecrusher Giant more than once, its ability triggers only once"; Battle Mammoth, 2021-02-05,
//! the same for a spell or ability).
//!
//! "That creature" of a trigger has a slot like a target's (`Filter::triggering`), but CR 115.10a: "Just
//! because an object or player is being affected by a spell or ability doesn't make that object or player a
//! target of that spell or ability. Unless that object or player is identified by the word 'target' in the
//! text of that spell or ability, or the rule for that keyword ability, it's not a target."
//! So it isn't one for ward and the like, for a crime (CR 700.13), or for a spell or ability "that targets
//! [something]" (CR 115.9b).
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
        // For `ward_check`, its own controller stands in for the others, so that each of the rest keeps its
        // slot.
        let mut seen = before;
        let mut new = false;
        for s in 0..item.targets.len() {
            let t = item.targets[s];
            let it = &self.items[n];
            if self.w4cb54_that(it, s) || self.w4cb29_ability_slot(it, s) || seen.contains(&t) {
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

    /// Whether `item`'s slot `s` is "that creature", what caused the trigger, and not a target.
    pub(super) fn w4cb54_that(&self, item: &StackItem, s: usize) -> bool {
        self.ability_of(item).targets.get(s).is_some_and(|f| f.triggering)
    }

    /// `item` without those, for `ward_check`: its controller stands in for them. `None`: it has none.
    pub(super) fn w4cb54_without_that(&self, item: &StackItem) -> Option<StackItem> {
        let that = (0..item.targets.len()).filter(|&s| self.w4cb54_that(item, s));
        let slots: Vec<usize> = that.collect();
        if slots.is_empty() {
            return None;
        }
        let mut named = item.clone();
        for s in slots {
            named.targets[s] = Chosen::Player(item.controller);
        }
        Some(named)
    }

    /// `item` with each object and player among its targets only once, for `ward_check`: its controller
    /// stands in for the repeated ones. `None`: use it as it is.
    pub(super) fn w4cb54_each_once(item: &StackItem) -> Option<StackItem> {
        let again = |s: usize| item.targets[..s].contains(&item.targets[s]);
        let slots: Vec<usize> = (0..item.targets.len()).filter(|&s| again(s)).collect();
        if slots.is_empty() {
            return None;
        }
        let mut once = item.clone();
        for s in slots {
            once.targets[s] = Chosen::Player(item.controller);
        }
        Some(once)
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
