//! Push 4 core, lane bugs26: abilities on the stack as targets.
//!
//! CR 113.7a: "Once activated or triggered, an ability exists on the stack independently of its source.
//! Destruction or removal of the source after that time won't affect the ability." The engine names an
//! ability target by its source, so:
//!
//! 1. An ability whose source is itself on the stack (a "when you cast this spell" trigger, storm) is a
//!    target of its own. "Target spell or ability" asks which one is meant (`Decision::W3cPStackAbility`,
//!    whose options may now be the spell too).
//! 2. Every targeted ability is remembered as itself (`W3cPState::abilities`), so it stays a legal target
//!    when its source changes zones, and another ability of that source never stands in for it.

use super::w3c_p::NO_PICK;
use super::*;

/// The spell itself. (A copy is a target like an ability, lane bugs40.)
fn is_original(i: &StackItem) -> bool {
    i.kind == StackKind::Spell
}

fn is_spell(i: &StackItem) -> bool {
    matches!(i.kind, StackKind::Spell | StackKind::SpellCopy)
}

impl Game {
    /// `x`, named as a target, means the spell on the stack: not the ability of it that's being checked.
    pub(super) fn w4cb26_is_spell(&self, x: ObjId) -> bool {
        let ability = |(v, n): (ObjId, usize)| v == x && self.items.get(n).is_some_and(|i| !is_spell(i));
        self.obj(x).zone == Zone::Stack && !self.w3cp.viewed.is_some_and(ability)
    }

    /// The spell `x`'s entry in `items`, if it's on the stack.
    pub(super) fn w4cb26_spell_entry(&self, x: ObjId) -> Option<usize> {
        let on_stack = self.obj(x).zone == Zone::Stack;
        let entry = self.items.iter().rposition(|i| i.source == x && is_original(i));
        entry.filter(|_| on_stack)
    }

    /// What `f` can mean by `x`: its abilities, or itself as a spell, topmost first. Equal abilities one
    /// right above the other are the same choice.
    pub(super) fn w4cb26_choices(&self, f: &Filter, controller: PlayerId, x: ObjId) -> Vec<usize> {
        let legal = self.w3cp_ability_options(f, controller, x);
        let mut options: Vec<usize> = legal
            .iter()
            .copied()
            .filter(|&n| !(legal.contains(&(n + 1)) && self.items[n] == self.items[n + 1]))
            .collect();
        options.truncate(u8::MAX as usize);
        options
    }

    /// `items[n]` is what the entry being put on the stack targets with `slot`.
    pub(super) fn w4cb26_choose(&mut self, slot: usize, n: usize) {
        if let Some(c) = self.choosing.as_ref() {
            let source = c.item.source;
            self.w3cp.aimed = Some((source, self.obj(source).zcc, n));
        }
        if is_original(&self.items[n]) {
            return; // the spell itself: its object is the target
        }
        let k = self.w3cp_note_ability(n);
        if let (Some(k), Some(c)) = (k, self.choosing.as_mut()) {
            c.item.division.resize(slot, NO_PICK);
            c.item.division.push(k);
        }
    }

    /// The stack entry `item` targets with `slot`, `x` being the object named there.
    pub(super) fn w4cb26_in_slot(&self, item: &StackItem, slot: u8, x: ObjId) -> Option<usize> {
        match self.w3cp_picked(item, slot as usize) {
            Some(k) => self.w3cp_locate(k),
            None => self.targeted_item(x),
        }
    }

    /// CR 608.2b for a target that's a spell with an ability of its own on the stack: that ability
    /// doesn't stand in for the spell. `None`: it isn't one.
    pub(super) fn w4cb26_spell_still_legal(&self, item: &StackItem, slot: usize) -> Option<bool> {
        let f = self
            .ability_of(item)
            .targets
            .get(slot)
            .filter(|f| f.abilities || f.spells)?;
        let &Chosen::Object(x, zcc) = item.targets.get(slot)? else {
            return None;
        };
        let n = self.w4cb26_spell_entry(x)?;
        if !self.w3cp_several_abilities(f, x) {
            return None;
        }
        let mut g = self.clone();
        g.w3cp.viewed = Some((x, n));
        let t = Target::Object(x);
        Some(self.obj(x).zcc == zcc && g.slot_ok(item, f, t) && g.target_ok(f, item.controller, t))
    }

    /// For the cost of `c`, cast by `p` with `x` as its first target: what it's aimed at. Before that's
    /// chosen, everything it could be.
    pub(super) fn w4cb26_aimed(&self, p: PlayerId, c: ObjId, x: ObjId) -> Vec<usize> {
        let f = self.def_of(c).spell.as_ref().and_then(|a| a.targets.first());
        let several = |f: &&Filter| {
            (f.abilities && !self.w3cp_abilities_of(x).is_empty())
                || (f.spells && !self.w4cb40_copies(x).is_empty())
        };
        let Some(f) = f.filter(several) else {
            return self.targeted_item(x).into_iter().collect();
        };
        let zcc = self.obj(c).zcc;
        match self.w3cp.aimed.filter(|e| (e.0, e.1) == (c, zcc)) {
            Some((_, _, n)) if self.items.get(n).is_some_and(|i| i.source == x) => vec![n],
            _ => self.w4cb26_choices(f, p, x),
        }
    }

    // ---- changed targets (CR 115.7) ----

    /// What `it` could newly target through `x`: its choices, less those it already targets.
    /// `was`: the slot that was just changed, and what it targeted before.
    fn w4cb26_new_choices(
        &self,
        it: &StackItem,
        f: &Filter,
        x: ObjId,
        was: Option<(usize, Option<usize>)>,
    ) -> Vec<usize> {
        let taken: Vec<usize> = (0..it.targets.len())
            .filter_map(|s| match was {
                Some((slot, before)) if slot == s => before,
                _ => self.w4cb40_target_entry(it, s),
            })
            .collect();
        let mut v = self.w4cb26_choices(f, it.controller, x);
        v.retain(|n| !taken.contains(n));
        if f.spells && !self.w4cb40_copies(x).is_empty() {
            // Not itself (CR 115.5).
            v.retain(|&n| !std::ptr::eq(&self.items[n], it) && self.w4cb40_entry_ok(it, f, x, n));
        }
        v
    }

    /// Whether `t` would be a new target for `it`. `None`: `t` has no ability on the stack to mean.
    pub(super) fn w4cb26_new_target(&self, it: &StackItem, f: &Filter, t: Target) -> Option<bool> {
        let Target::Object(x) = t else {
            return None;
        };
        let copies = f.spells && !self.w4cb40_copies(x).is_empty();
        if !copies && (!f.abilities || self.w3cp_abilities_of(x).is_empty()) {
            return None;
        }
        Some(!self.w4cb26_new_choices(it, f, x, None).is_empty())
    }

    /// The choices for the target `items[item]` was just given in `slot`.
    fn w4cb26_changed(&self, item: usize, slot: usize) -> Option<(ObjId, Vec<usize>)> {
        let it = self.items.get(item)?;
        let f = self
            .ability_of(it)
            .targets
            .get(slot)
            .filter(|f| f.abilities || f.spells)?;
        let was = self.w4cb40_was(item, slot).map(|n| (slot, n));
        match it.targets.get(slot) {
            // A plain "target spell" with no copies about.
            Some(&Chosen::Object(x, _))
                if !f.abilities
                    && !self.w3cp_several_abilities(f, x)
                    && it.division.get(slot).is_none_or(|&k| k == NO_PICK) =>
            {
                None
            }
            Some(&Chosen::Object(x, _)) => Some((x, self.w4cb26_new_choices(it, f, x, was))),
            _ => None,
        }
    }

    /// `items[item]` now targets `items[n]` with `slot`.
    pub(super) fn w4cb26_record(&mut self, item: usize, slot: usize, n: Option<usize>) {
        let n = n.filter(|&n| !is_original(&self.items[n]));
        let k = n.and_then(|n| self.w3cp_note_ability(n)).unwrap_or(NO_PICK);
        let d = &mut self.items[item].division;
        if d.len() <= slot {
            d.resize(slot + 1, NO_PICK);
        }
        d[slot] = k;
    }

    /// `p` changed the target in `slot` of `items[item]`: with several things that can mean, asks which
    /// one (true). `more`: its later targets may change too.
    pub(super) fn w4cb26_retargeted(&mut self, p: PlayerId, item: usize, slot: usize, more: bool) -> bool {
        let Some((source, options)) = self.w4cb26_changed(item, slot) else {
            return false;
        };
        if options.len() > 1 {
            self.w3cp.retarget = Some((item, slot, more));
            self.ask(p, Decision::W3cPStackAbility { source, options });
            return true;
        }
        self.w4cb26_record(item, slot, options.first().copied());
        false
    }

    /// The target was changed at random (Grip of Chaos): the topmost ability of that source.
    pub(super) fn w4cb26_retargeted_topmost(&mut self, item: usize, slot: usize) {
        if let Some((_, options)) = self.w4cb26_changed(item, slot) {
            self.w4cb26_record(item, slot, options.first().copied());
        }
    }

    /// The answer to `w4cb26_retargeted`'s question.
    pub(super) fn w4cb26_retarget_answered(&mut self, p: PlayerId, n: Option<usize>) {
        if let Some((item, slot, more)) = self.w3cp.retarget.take() {
            self.w4cb26_record(item, slot, n);
            if more {
                self.ask_new_target(p, item, slot + 1);
            } else {
                self.w4cb54_changed(); // game/w4c_bugs54.rs
            }
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }
}
