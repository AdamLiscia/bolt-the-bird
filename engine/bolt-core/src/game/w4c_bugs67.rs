//! Push 4 core, lane bugs67: faults found in the review of lane tokens.
use super::*;

/// Subtypes that aren't creature types (CR 205.3g to 205.3q) and aren't in `NONCREATURE_SUBTYPES`:
/// a changeling isn't one of these.
const W4B67_NOT_CREATURE_TYPES: [&str; 28] = [
    "Adventure",
    "Arcane",
    "Attraction",
    "Background",
    "Battlefield",
    "Blood",
    "Cartouche",
    "Case",
    "Contraption",
    "Fortification",
    "Gold",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Lesson",
    "Map",
    "Omen",
    "Plan",
    "Planet",
    "Powerstone",
    "Role",
    "Room",
    "Rune",
    "Shard",
    "Siege",
    "Spacecraft",
    "Trap",
];

/// Whether `sub` is a creature type. At the merge with core-w4-changeling, its one function for this.
fn w4b67_creature_type(sub: &str) -> bool {
    !NONCREATURE_SUBTYPES.contains(&sub) && !W4B67_NOT_CREATURE_TYPES.contains(&sub)
}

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

    /// Whether `c` has creature type `sub` because it has them all: changeling, which works in every
    /// zone (CR 702.73a), or Maskwood Nexus for its controller's creature spells and cards.
    pub(super) fn w4b67_every_type(&self, c: ObjId, sub: &str) -> bool {
        w4b67_creature_type(sub) && (self.def_of(c).changeling || self.maskwood_every_type(c))
    }

    /// Whether card or spell `c` has subtype `sub`: printed, or as `w4b67_every_type`.
    pub(super) fn w4b67_card_is(&self, c: ObjId, sub: &str) -> bool {
        self.def_of(c).subtypes.iter().any(|s| s == sub) || self.w4b67_every_type(c, sub)
    }

    /// `w4b67_card_is` for a spell being cast, with the subtypes effects gave it.
    pub(super) fn w4b67_spell_is(&self, c: ObjId, sub: &str) -> bool {
        self.has_base_subtype(c, sub) || self.w4b67_every_type(c, sub)
    }
}
