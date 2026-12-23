//! Push 4 core, lane umbra: umbra armor (CR 702.89a) when its Aura is destroyed by the same effect.
//!
//! "Destroy all artifacts, creatures, and enchantments" is one event (CR 608.2f), so umbra armor
//! saves the enchanted permanent although its Aura is destroyed as well. The engine destroys one
//! permanent after another: what had umbra armor when the resolving effect began to destroy is
//! remembered until that effect is done.
//!
//! Nothing here runs in a game without a card that has or gives umbra armor.

use super::*;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cUmbraState {
    /// Some card in the game has umbra armor, or gives it.
    on: bool,
    /// Each permanent that had umbra armor as the resolving effect destroyed its first permanent, and
    /// the Aura it had it from, with their zone-change counts.
    armored: Option<Vec<W4cUmbraPair>>,
}

/// (The permanent, its zone-change count), (the Aura, its zone-change count).
type W4cUmbraPair = ((ObjId, u32), (ObjId, u32));

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cum_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cum.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.umbra_armor || f.zones.auras_have_umbra_armor);
    }

    /// The next effect of the resolving spell or ability is another event.
    pub(super) fn w4cum_next_effect(&mut self) {
        self.w4cum.armored = None;
    }

    /// The resolving effect is about to destroy a permanent: remembers what has umbra armor, if it's
    /// the effect's first.
    pub(super) fn w4cum_note(&mut self) {
        if !self.w4cum.on || self.resolving.is_none() || self.w4cum.armored.is_some() {
            return;
        }
        let pairs = self.battlefield.iter().filter_map(|&a| {
            let (id, zcc) = self.obj(a).attached_to?;
            let o = self.obj(id);
            let armor = (o.zone, o.zcc) == (Zone::Battlefield, zcc)
                && (self.def_of(a).umbra_armor || self.lpt_granted_umbra_armor(a, id))
                && !self.lost_abilities(a);
            armor.then(|| ((id, zcc), (a, self.obj(a).zcc)))
        });
        self.w4cum.armored = Some(pairs.collect());
    }

    /// `id` would be destroyed, and nothing gives it umbra armor any more: whether it had it as this
    /// effect began to destroy. Then it loses all damage instead, and that Aura is destroyed, if it
    /// isn't yet.
    pub(super) fn w4cum_saved(&mut self, id: ObjId) -> bool {
        if self.resolving.is_none() {
            return false;
        }
        let here = (id, self.obj(id).zcc);
        let mut armored = self.w4cum.armored.iter().flatten();
        let Some(&(_, (aura, zcc))) = armored.find(|p| p.0 == here) else {
            return false;
        };
        let o = self.obj_mut(id);
        o.damage = 0;
        o.deathtouched = false;
        if (self.obj(aura).zone, self.obj(aura).zcc) == (Zone::Battlefield, zcc) {
            self.destroy(aura);
        }
        true
    }
}
