//! Push 4 core, lane bugs67: faults found in the review of lane tokens.
use super::*;

impl Game {
    /// CR 602.5d: an ability that's activated only as a sorcery, `p`'s to activate now.
    pub(super) fn w4b67_sorcery_ok(&self, p: PlayerId, a: &Activated) -> bool {
        !a.sorcery
            || (p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty())
    }

    /// CR 118.3: the permanent `id` is attached to, when `a`'s cost taps it ("Equipped creature has
    /// \"{1}, {T}: ...\""). Tapped for its own mana, it couldn't pay that {T}. An ability that untaps
    /// it ({Q}, Umbral Mantle) isn't one: its mana comes first.
    pub(super) fn w4b67_taps_attached(&self, id: ObjId, a: &Activated) -> Option<ObjId> {
        let (c, zcc) = self.obj(id).attached_to.filter(|_| a.tap_attached)?;
        (self.obj(c).zcc == zcc).then_some(c)
    }
}
