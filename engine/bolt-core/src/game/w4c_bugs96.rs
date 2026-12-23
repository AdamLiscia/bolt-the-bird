//! Push 4 core, lane bugs96: the mana cost and mana value of a permanent, read in one place.
//!
//! A prototyped permanent has only its prototype's mana cost (CR 719.3b), an eternalized token has none (CR
//! 702.129a), so its mana value is 0 (CR 202.3a). A nonmodal back face has its front's mana value (CR 202.3b);
//! its definition carries that cost (bolt-cards/src/lib.rs).
//!
//! Which one to call:
//! - `w4b58_mv_now` (game/w4c_bugs58.rs): the object where it is now. A card in a graveyard, a hand, a library
//!   or exile has its card's.
//! - `w4b96_left_mv`: a permanent that was sacrificed or exiled as a cost, as it last existed (CR 608.2h).
//! - `w4b96_seen_mv`: a permanent something saw enter, which may have left since.

use super::*;

impl Game {
    /// The mana cost of the object `id`, a spell cast as something else than its card aside
    /// (`Game::stack_mana_cost`). `Object::prototyped` is a permanent's, until its leaving has been looked at.
    pub(super) fn w4b96_cost(&self, id: ObjId) -> ManaCost {
        let (o, d) = (self.obj(id), self.def_of(id));
        match d.mana_ext.prototype {
            _ if o.eternalized => ManaCost::default(),
            Some(p) if o.prototyped => p.0,
            _ => d.cost,
        }
    }

    /// The permanent `id` left the battlefield, where its mana value was `was`: kept if the card's is
    /// another (a prototype, a copy, a face-down card).
    pub(super) fn w4b96_left(&mut self, id: ObjId, was: u32) {
        let differs = self.def_of(id).cost.mana_value() != was;
        self.obj_mut(id).w4b96_left_mv = differs.then_some(was);
    }

    /// The mana value the permanent `id` had as it last left the battlefield (CR 608.2h).
    pub(super) fn w4b96_left_mv(&self, id: ObjId) -> u32 {
        let left = self.obj(id).w4b96_left_mv;
        left.unwrap_or_else(|| self.w4b58_mv_now(id))
    }

    /// The mana value of a permanent that something saw enter: now, or as it left (CR 608.2h).
    pub(super) fn w4b96_seen_mv(&self, id: ObjId) -> u32 {
        if self.obj(id).zone == Zone::Battlefield {
            self.w4b58_mv_now(id)
        } else {
            self.w4b96_left_mv(id)
        }
    }

    /// The permanent spell `item`, its object `id`, is about to enter: a prototyped one enters as one, so
    /// whatever looks at it as it enters sees its prototype (CR 719.3b).
    pub(super) fn w4b96_enters(&mut self, id: ObjId, item: &StackItem) {
        if item.alt && self.defs[self.obj(id).def].mana_ext.prototype.is_some() {
            self.obj_mut(id).prototyped = true;
        }
    }

    /// After `w4b96_enters`: `id` may have gone somewhere else instead.
    pub(super) fn w4b96_entered(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield {
            self.obj_mut(id).prototyped = false;
        }
    }
}
