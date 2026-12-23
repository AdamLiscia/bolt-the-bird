//! Push 4 core, lane bugs52.
//!
//! What a copy's own trigger makes happen later. CR 113.7a: "Once activated or triggered, an ability exists
//! on the stack independently of its source." So "when you do" (CR 603.12), "whenever a creature dies this
//! turn" (CR 603.7) and the like, made by a trigger of a permanent that was a copy, are the copied card's,
//! though the copy has left and is its own card again. Lane bugs43 did this for activated abilities: the
//! triggers an ability names by their number in its source's definition are kept with it. Here the triggered
//! ones get the same as they go on the stack (`Game::push_item`), or as a copy that dies takes its triggers
//! along (`Game::w3cc_left`).
//!
//! And Grip of Chaos: "Whenever a spell or ability is put onto the stack, if it has a single target, reselect
//! its target at random." Its trigger is about that one entry of `Game::items`. The entry has a number of its
//! own (`W4cBugs52State::places`), and everything that takes one off the stack other than from its top goes
//! through `Game::w4cb52_take` or `Game::w4cb52_retain`, which keep its place up to date. (The top one has no
//! waiting Grip trigger: that would be above it. Ending the turn takes the triggers along.)

use super::w4c_bugs43::trigger_of;
use super::*;
use crate::effect::W3cHEffect;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs52State {
    /// Triggers named inside another effect ("you may pay {E}{E}{E}. When you do", Guide of Souls), whose
    /// effects are `'static`: (the source, its zcc, the number there, the number it's kept under).
    pub(super) named: Vec<(ObjId, u32, usize, usize)>,
    /// The entries Grip of Chaos triggered on, by number (its trigger's `amount`): where each is in
    /// `Game::items`, `None` once it has left.
    places: Vec<Option<usize>>,
}

/// The effects written inside `e` that name triggers in some card.
pub(super) fn inside(e: &Effect) -> [&'static [Effect]; 2] {
    let Effect::LaneW3cH(e) = *e else {
        return [&[], &[]];
    };
    match e {
        W3cHEffect::MayPayEnergy { then, .. }
        | W3cHEffect::MayPayAnyEnergy { then }
        | W3cHEffect::May { then, .. } => [then, &[]],
        W3cHEffect::If { then, otherwise, .. } => [then, otherwise],
        W3cHEffect::With { e, .. } => [std::slice::from_ref(e), &[]],
        _ => [&[], &[]],
    }
}

impl Game {
    /// `a` is a triggered ability of `id`, a copy (or melded): the triggers it names are kept with it. `zcc`:
    /// the source's, as its stack entry has it.
    pub(super) fn w4cb52_trigger(&mut self, id: ObjId, zcc: u32, a: &mut Ability) {
        self.w4cb43_activating(id, true, a);
        let modes = a.modes.iter().flat_map(|m| &m.effects);
        let nested = a.effects.iter().chain(modes).flat_map(inside).flatten();
        for e in nested {
            let mut e = *e;
            let Some(&mut n) = trigger_of(&mut e) else {
                continue;
            };
            let Some(t) = self.def_of(id).triggers.get(n).map(|t| t.ability.clone()) else {
                continue;
            };
            let kept = self.w4cb34_keep(t);
            self.w4cb52.named.retain(|e| !(e.0 == id && e.2 == n));
            self.w4cb52.named.push((id, zcc, n, kept));
        }
    }

    /// `effects`, written inside another effect of what's resolving, with the triggers they name.
    pub(super) fn w4cb52_queued(&self, effects: &'static [Effect]) -> Vec<Effect> {
        if let Some(all) = self.w4cb62_queued(effects) {
            return all; // game/w4c_bugs62.rs
        }
        let mut all = effects.to_vec();
        let Some(r) = self.resolving.as_ref().filter(|_| !self.w4cb52.named.is_empty()) else {
            return all;
        };
        let (id, zcc) = (r.item.source, r.item.source_zcc);
        for n in all.iter_mut().filter_map(trigger_of) {
            let kept = self
                .w4cb52
                .named
                .iter()
                .find(|e| e.0 == id && Some(e.1) == zcc && e.2 == *n);
            if let Some(e) = kept {
                *n = e.3;
            }
        }
        all
    }

    // ---- Grip of Chaos ----

    /// A number for the entry `items[i]`, by which `w4cb52_place` finds it from now on.
    pub(super) fn w4cb52_entry(&mut self, i: usize) -> i32 {
        self.w4cb52.places.push(Some(i));
        self.w4cb52.places.len() as i32 - 1
    }

    /// Where the entry with that number is in `items` now, if it's still there.
    pub(super) fn w4cb52_place(&self, entry: i32) -> Option<usize> {
        *self.w4cb52.places.get(usize::try_from(entry).ok()?)?
    }

    /// Takes `items[i]` off the stack: `items.remove(i)`.
    pub(super) fn w4cb52_take(&mut self, i: usize) -> StackItem {
        for place in &mut self.w4cb52.places {
            *place = place.filter(|&k| k != i).map(|k| k - usize::from(k > i));
        }
        self.w4cb62_left(i); // game/w4c_bugs62.rs
        self.items.remove(i)
    }

    /// Takes all but those `keep` says yes to off the stack: `items.retain(keep)`.
    pub(super) fn w4cb52_retain(&mut self, keep: impl Fn(&StackItem) -> bool) {
        for i in (0..self.items.len()).rev() {
            if !keep(&self.items[i]) {
                self.w4cb52_take(i);
            }
        }
    }
}
