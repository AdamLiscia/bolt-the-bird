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

    /// Whether `item` targets an ability with `slot`.
    fn w4cb29_ability_slot(&self, item: &StackItem, slot: usize) -> bool {
        self.ability_of(item)
            .targets
            .get(slot)
            .is_some_and(|f| f.abilities)
            && match item.targets.get(slot) {
                Some(&Chosen::Object(x, _)) => {
                    self.obj(x).zone != Zone::Stack || self.w3cp_picked(item, slot).is_some()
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

    /// The permanents, players and spells `item` targets.
    pub(super) fn w4cb29_targets<'a>(&self, item: &'a StackItem) -> Cow<'a, [Chosen]> {
        match self.w4cb29_without_abilities(item) {
            Some(i) => Cow::Owned(i.targets),
            None => Cow::Borrowed(&item.targets),
        }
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
}
