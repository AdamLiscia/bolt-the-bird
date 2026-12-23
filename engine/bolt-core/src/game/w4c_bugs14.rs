//! Push 4 core, lane bugs14: rules fixes.
//!
//! - Explore (CR 701.44): the effect moves the revealed card itself, without milling it, and a
//!   creature that has left still explores.
//! - Only `Game::mill` mills: "whenever ... milled" doesn't see a surveil (CR 701.25a).
//! - A Saga's chapters don't trigger from it entering, so Yarok and the like don't double them.

use super::*;

/// Lane bugs14's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs14State {
    /// The nonland card revealed by exploring, while its player is asked about it.
    pub(super) exploring: Option<ObjId>,
    /// `Game::mill` is moving cards: only those are milled (CR 701.17a), not the ones that surveil,
    /// explore or a "put the rest into your graveyard" move out of a library.
    pub(super) milling: bool,
}

impl Game {
    // ---- Sagas ----

    /// Whether `item` is a Saga's chapter ability: a lore counter triggers it (CR 715.2b, 714.2b in
    /// older editions), not the Saga entering with that counter.
    pub(super) fn w4c_bugs14_chapter(&self, item: &StackItem) -> bool {
        let StackKind::Trigger(k) = item.kind else {
            return false;
        };
        let when = self.def_of(item.source).triggers.get(k).map(|t| t.when);
        matches!(when, Some(When::Chapter(_)))
    }

    // ---- Explore ----

    /// Whether slot `slot` of `item` isn't a target but "it", the object the trigger is about.
    fn w4c_bugs14_not_a_target(&self, item: &StackItem, slot: u8) -> bool {
        let targets = &self.ability_of(item).targets;
        targets.get(slot as usize).is_some_and(|f| f.triggering)
    }

    /// "It explores", about an object that has changed zones: it still explores, as it last existed
    /// (CR 701.44c), so the ability isn't one whose targets are all illegal (CR 608.2b).
    pub(super) fn w4c_bugs14_explores_anyway(&self, item: &StackItem) -> bool {
        let effects = &self.ability_of(item).effects;
        effects
            .iter()
            .any(|e| matches!(*e, Effect::Explore(slot) if self.w4c_bugs14_not_a_target(item, slot)))
    }

    /// `Effect::Explore` (CR 701.44a).
    pub(super) fn w4c_bugs14_explore(&mut self, item: &StackItem, legal: &[bool], slot: u8) {
        let Some(&Chosen::Object(x, zcc)) = item.targets.get(slot as usize) else {
            return;
        };
        if !legal.get(slot as usize).is_some_and(|&b| b) && !self.w4c_bugs14_not_a_target(item, slot) {
            return; // an illegal target (CR 608.2b)
        }
        let o = self.obj(x);
        let here = o.zone == Zone::Battlefield && o.zcc == zcc;
        let p = match o.w4b14_last {
            _ if here => o.controller,
            Some((q, z)) if z == zcc => q,
            _ => item.controller,
        };
        let top = self.players[p].library.last().copied();
        if let Some(c) = top.filter(|&c| self.def_of(c).types.land) {
            self.move_to(c, Zone::Hand);
            return;
        }
        if here {
            self.add_counters(x, 1);
        }
        if let Some(c) = top.filter(|_| !self.has_left(p)) {
            self.w4b14.exploring = Some(c);
            self.ask(p, Decision::May); // Yes: into the graveyard; No: it stays on top
        }
    }

    /// The answer about the card revealed by exploring.
    pub(super) fn w4c_bugs14_explored(&mut self, card: ObjId, graveyard: bool) {
        self.w4b14.exploring = None;
        if graveyard && self.obj(card).zone == Zone::Library {
            self.move_to(card, Zone::Graveyard); // "put", not "mill" (CR 701.17a)
        }
    }
}
