//! Push 4, lane bugs60: a permanent that left and came back is a new object (CR 400.7: "An object that
//! moves from one zone to another becomes a new object with no memory of, or relation to, its previous
//! existence."), also for what the engine notes about it outside its abilities.
//!
//! - "Once each turn": `Object::once_each_turn`, `Object::activated_turn`, `Object::exerted_turn` and
//!   the modes of `Game::modes_chosen` are gone as it enters. What the old one had done is kept for its
//!   abilities still on the stack ([`Game::w4bugs60_once`]).
//! - So are the turns noted for a planeswalker's loyalty ability (CR 606.3), a Devotee's mana, the
//!   first counters and the first time it's targeted, Koma's "can't be activated" and the attacks.
//! - "If this is the second time this ability has resolved this turn", and "the exiled card": lane
//!   bugs39 keeps the old object's. One that has left but isn't back still has them itself
//!   ([`Game::w4bugs60_is_back`]).
//! - Linked exiles (CR 607.2a): what Oblivion Ring, Angel of Serenity or Pit of Offerings exiles after
//!   it has left is linked to nothing, not to the new object; and the ability for leaving finds what
//!   the object that left had exiled, also once that's back.
//! - Stalking Leonin's chosen opponent (CR 607.2d) is the one the object its ability came from chose.

use super::*;

impl Game {
    /// Permanent `id` has just entered: a new object that has done nothing this turn.
    pub(super) fn w4bugs60_entered(&mut self, id: ObjId) {
        self.modes_chosen.retain(|e| e.0 != id);
        let o = self.obj_mut(id);
        o.w4bugs39_last.entered = o.zcc;
        o.w4bugs39_last.once = std::mem::take(&mut o.once_each_turn);
        o.activated_turn = None;
        o.exerted_turn = None;
        o.loyalty_turn = 0;
        o.filter_used_turn = 0;
        o.counter_trigger_turn = 0;
        o.counters_put_turn = 0;
        o.kira_targeted_turn = 0;
        o.activations_stopped_turn = 0;
        o.attacks_turn = (0, 0);
    }

    /// Which object the source of `item` was: its zone-change count.
    pub(super) fn w4bugs60_zcc(&self, item: &StackItem) -> u32 {
        item.source_zcc.unwrap_or(self.obj(item.source).zcc)
    }

    /// The same for `src` in the answer to a question that the resolving ability asked.
    pub(super) fn w4bugs60_asking_zcc(&self, src: ObjId) -> u32 {
        match &self.resolving {
            Some(r) if r.item.source == src => self.w4bugs60_zcc(&r.item),
            _ => self.obj(src).zcc,
        }
    }

    /// Whether the source of `item` left and its card has entered since, so that what's noted on the
    /// `Object` is the new one's and `Object::w4bugs39_last` has the old one's. While it's only gone,
    /// the `Object` still has it.
    pub(super) fn w4bugs60_is_back(&self, item: &StackItem) -> bool {
        item.source_zcc
            .is_some_and(|z| z < self.obj(item.source).w4bugs39_last.entered)
    }

    /// "Do this only once each turn", as the ability `item` does it: whether its source, the object it
    /// came from, hadn't yet this turn. Now it has.
    pub(super) fn w4bugs60_once(&mut self, item: &StackItem) -> bool {
        let (turn, back) = (self.turn, self.w4bugs60_is_back(item));
        let o = self.obj_mut(item.source);
        let last = if back {
            &mut o.w4bugs39_last.once
        } else {
            &mut o.once_each_turn
        };
        std::mem::replace(last, turn) != turn
    }

    /// The same for `Effect::OnlyOnceEachTurn` in trigger `n`, noted in `Game::triggered_once_turn`.
    pub(super) fn w4bugs60_first_time(&mut self, item: &StackItem, n: usize) -> bool {
        let (key, turn) = ((item.source, self.w4bugs60_zcc(item), n), self.turn);
        self.triggered_once_turn.retain(|e| e.3 == turn);
        let first = !self.triggered_once_turn.iter().any(|e| (e.0, e.1, e.2) == key);
        if first {
            self.triggered_once_turn.push((key.0, key.1, key.2, turn));
        }
        first
    }
}
