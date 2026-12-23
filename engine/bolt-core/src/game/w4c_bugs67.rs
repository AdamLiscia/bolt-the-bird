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

    /// The counters of its own kind on `src`, for an effect of `item` (its own ability; `None` when
    /// the caller has no entry). Counters cease to exist as it leaves the battlefield (CR 122.2), so
    /// once the object the ability came from is gone, those it last had there (CR 608.2h), and never
    /// those of the new object it came back as (CR 400.7).
    pub(super) fn w4b67_kind_counters(&self, src: ObjId, item: Option<&StackItem>) -> i32 {
        let o = self.obj(src);
        let (last, was) = o.last_kind_counters;
        match item.and_then(|i| i.source_zcc) {
            Some(z) if z != o.zcc || o.zone != Zone::Battlefield => {
                // On the stack before it left, or (a dies trigger, a sacrifice cost) just after.
                if z == was || z == was + 1 {
                    last
                } else {
                    o.kind_counters
                }
            }
            None if o.zone != Zone::Battlefield => last,
            _ => o.kind_counters,
        }
    }
}
