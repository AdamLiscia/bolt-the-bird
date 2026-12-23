//! Cards push 4, core lane bugs75: a permanent that had lost its abilities as it left the battlefield
//! doesn't trigger on leaving. CR 603.10a: leaves-the-battlefield abilities look back in time, "using
//! the existence of those abilities and the appearance of objects immediately prior to the event"
//! (CR 603.10). So a Solemn Simulacrum enchanted with Darksteel Mutation dies without a trigger.
//!
//! Whether it had is noted on the object as it moves, since `lost_abilities` only answers for the
//! battlefield. Every place that fires a leaving permanent's own abilities asks `w4b75_left_lost`:
//! "dies", "leaves the battlefield", "this or another creature dies", Reyhan's and Breathkeeper
//! Seraph's own, Polukranos's as he dies transformed, Teysa Karlov doubling her own death's triggers,
//! Fiend Hunter's return of the exiled card, and Hushbringer stopping those of her own death.
//!
//! "Put into a graveyard from anywhere" isn't such an ability (CR 603.6c) and isn't changed here.

use super::*;

impl Game {
    /// `id` is about to move from `from`: notes whether it leaves the battlefield without abilities.
    pub(super) fn w4b75_moving(&mut self, id: ObjId, from: Zone) {
        let lost = from == Zone::Battlefield && self.lost_abilities(id);
        self.obj_mut(id).left_without_abilities = lost;
    }

    /// Whether `id` has left the battlefield, and had lost its abilities by then.
    pub(super) fn w4b75_left_lost(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.left_without_abilities && o.zone != Zone::Battlefield
    }

    /// `id` left as the object with this zone-change count. Fiend Hunter and Leonin Relic-Warder
    /// return the exiled card by an ability of their own ("When this creature leaves the
    /// battlefield, return the exiled card"), not by a duration (CR 610.3): without it, the card
    /// stays in exile.
    pub(super) fn w4b75_no_return(&mut self, id: ObjId, zcc: u32) {
        let mine = (id, zcc);
        if !self.lppd.returns_by_trigger.contains(&mine) {
            return;
        }
        self.lppd.returns_by_trigger.retain(|&e| e != mine);
        if self.w4b75_left_lost(id) {
            self.links.retain(|&(src, z, _)| (src, z) != mine);
        }
    }
}
