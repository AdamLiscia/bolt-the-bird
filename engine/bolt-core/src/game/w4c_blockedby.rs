//! Push 4 core, lane blockedby: decayed and lost abilities (CR 702.147a, 613.1f).
//!
//! Printed decayed goes with a creature's other abilities. Decayed from a counter or an effect
//! (`Object::decayed`) has a timestamp of its own (CR 613.7b, 613.7c): it's lost to whatever takes the
//! creature's abilities away afterwards, and stays through what already did. The engine keeps no
//! timestamps for that, so what had taken them away is remembered as decayed is given
//! ([`W4cBlockedbyState`]); nothing is, in the usual case.

use super::*;

/// Something that takes all abilities from a permanent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loss {
    /// A permanent, as this object (its zone-change count).
    By(ObjId, u32),
    /// A resolved effect.
    Effect(TypeChange),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBlockedbyState {
    /// Decayed given to a permanent (its zone-change count) without abilities, and to what it had lost
    /// them.
    given: Vec<(ObjId, u32, Vec<Loss>)>,
}

impl Game {
    /// What takes `id`'s abilities away now (`lost_abilities`), but for what makes a land a basic one:
    /// that takes no granted ability (CR 305.7).
    fn w4c_blockedby_losses(&self, id: ObjId) -> Vec<Loss> {
        let by = |x: ObjId| Loss::By(x, self.obj(x).zcc);
        let zcc = self.obj(id).zcc;
        let dressed = self.lpc_dressed_down(id);
        let toxic = self.toxic_land(id);
        let mut all: Vec<Loss> = self
            .static_sources
            .iter()
            .copied()
            .filter(|&x| {
                let aura = self.obj(x).attached_to == Some((id, zcc))
                    && self.def_of(x).statics.iter().any(|s| s.lose_abilities);
                aura || (dressed && self.def_of(x).mana_ext.creatures_lose_all_abilities)
            })
            .map(by)
            .collect();
        if toxic {
            let list = self.battlefield.iter().copied();
            all.extend(
                list.filter(|&x| x != id && self.def_of(x).lp_pd.toxicrene)
                    .map(by),
            );
        }
        if self.grpc.on {
            let bound = self.grpc.tidebound.iter().filter(|e| (e.0, e.1) == (id, zcc));
            all.extend(
                bound
                    .map(|e| Loss::By(e.2, e.3))
                    .filter(|l| matches!(*l, Loss::By(t, z) if self.obj(t).zone == Zone::Battlefield && self.obj(t).zcc == z)),
            );
        }
        all.extend(
            self.type_changes(id)
                .filter(|c| c.lose_abilities)
                .map(|&c| Loss::Effect(c)),
        );
        all
    }

    /// `id` was just given decayed.
    pub(super) fn w4c_blockedby_decayed_given(&mut self, id: ObjId) {
        let objects = &self.objects;
        self.w4c_blockedby
            .given
            .retain(|e| e.0 != id && objects[e.0 .0 as usize].zcc == e.1);
        if self.lost_abilities(id) {
            let entry = (id, self.obj(id).zcc, self.w4c_blockedby_losses(id));
            self.w4c_blockedby.given.push(entry);
        }
    }

    /// Whether the decayed `id` was given still counts.
    pub(super) fn w4c_blockedby_given_counts(&self, id: ObjId) -> bool {
        if !self.lost_abilities(id) {
            return true;
        }
        let zcc = self.obj(id).zcc;
        let given = &self.w4c_blockedby.given;
        let before = given.iter().find(|e| (e.0, e.1) == (id, zcc));
        self.w4c_blockedby_losses(id)
            .iter()
            .all(|l| before.is_some_and(|e| e.2.contains(l)))
    }
}
