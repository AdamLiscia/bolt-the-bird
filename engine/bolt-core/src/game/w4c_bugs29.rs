//! Push 4 core, lane bugs29: a spell or ability that targets an ability doesn't target its source.
//!
//! CR 113.7a: "Once activated or triggered, an ability exists on the stack independently of its source."
//! CR 115.10a: only what the word "target" identifies is a target. The engine names an ability target by
//! its source, so whatever asks "what does this target?" reads the targets through here: no ward
//! (CR 702.21a), no "becomes the target", no tax for targeting it, and what protects the source (CR
//! 702.11b, 702.16b, 702.18a) doesn't protect its ability.

use super::*;
use std::borrow::Cow;

impl Game {
    /// `targets`, chosen for these filters, without those that are abilities. (A filter that takes
    /// abilities takes no permanents; a spell on the stack may still be the spell.)
    pub(super) fn w4cb29_not_abilities<'a>(
        &self,
        filters: &[Filter],
        targets: &'a [Chosen],
    ) -> Cow<'a, [Chosen]> {
        if !filters.iter().take(targets.len()).any(|f| f.abilities) {
            return Cow::Borrowed(targets);
        }
        let kept = targets.iter().enumerate().filter(|&(i, &t)| match t {
            Chosen::Object(x, _) => {
                !filters.get(i).is_some_and(|f| f.abilities) || self.obj(x).zone == Zone::Stack
            }
            Chosen::Player(_) => true,
        });
        Cow::Owned(kept.map(|(_, &t)| t).collect())
    }

    /// Whether `item` targets an ability with `slot` (or a copy of a spell, lane bugs40: what its object
    /// is isn't targeted either).
    pub(super) fn w4cb29_ability_slot(&self, item: &StackItem, slot: usize) -> bool {
        let f = self.ability_of(item).targets.get(slot);
        match item.targets.get(slot) {
            Some(&Chosen::Object(x, _)) => {
                self.w3cp_picked(item, slot).is_some()
                    || (f.is_some_and(|f| f.abilities) && self.obj(x).zone != Zone::Stack)
            }
            _ => false,
        }
    }

    /// `item` without the targets that are abilities. `None`: it has none, use it as it is.
    pub(super) fn w4cb29_without_abilities(&self, item: &StackItem) -> Option<StackItem> {
        if !(0..item.targets.len()).any(|s| self.w4cb29_ability_slot(item, s)) {
            return None;
        }
        let kept = (0..item.targets.len()).filter(|&s| !self.w4cb29_ability_slot(item, s));
        let targets = kept.map(|s| item.targets[s]).collect();
        Some(StackItem {
            targets,
            division: Vec::new(),
            ..item.clone()
        })
    }

    /// The permanents, players and spells `item` targets ("that creature" isn't one: game/w4c_bugs54.rs).
    pub(super) fn w4cb29_targets<'a>(&self, item: &'a StackItem) -> Cow<'a, [Chosen]> {
        let is_one = |&s: &usize| !self.w4cb54_that(item, s) && !self.w4cb29_ability_slot(item, s);
        let slots = 0..item.targets.len();
        if slots.clone().all(|s| is_one(&s)) {
            return Cow::Borrowed(&item.targets);
        }
        Cow::Owned(slots.filter(is_one).map(|s| item.targets[s]).collect())
    }

    /// The controller of the ability `item` targets with `slot` (the last one it had, if it's gone).
    pub(super) fn w4cb29_ability_controller(&self, item: &StackItem, slot: usize) -> Option<PlayerId> {
        let picked = self.w3cp_picked(item, slot)?;
        let at = self.w3cp_locate(picked);
        Some(at.map_or(picked.0.controller, |n| self.items[n].controller))
    }

    /// Whether `item` targets an ability an opponent of its controller controls (CR 700.13).
    pub(super) fn w4cb29_opposing_ability(&self, item: &StackItem) -> bool {
        let theirs = |s| {
            self.w4cb29_ability_controller(item, s)
                .is_some_and(|q| q != item.controller)
        };
        (0..item.targets.len()).any(theirs)
    }
    /// Whether `item` is a spell that can't be countered. A copy has what the spell says of itself (CR
    /// 707.2, 707.10) and what its own controller's spells have, but not what an effect gave the
    /// original as it was cast (Cavern of Souls): a copy isn't cast. It shares the original's object
    /// here, so it's looked at as that object without those.
    pub(super) fn w4cb29_cant_be_countered(&self, item: &StackItem) -> bool {
        match item.kind {
            StackKind::Spell => self.uncounterable(item.source),
            StackKind::SpellCopy => {
                let mut g = self.clone();
                let o = g.obj_mut(item.source);
                o.zone = Zone::Stack; // also when the original has left it
                o.controller = item.controller;
                o.cast_uncounterable = false;
                g.uncounterable(item.source)
            }
            _ => false,
        }
    }
}
