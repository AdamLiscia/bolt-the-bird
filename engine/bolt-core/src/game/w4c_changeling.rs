//! Push 4 core, lane changeling: which subtypes are creature types, for everything that has "every
//! creature type" (changeling, CR 702.73a; Maskwood Nexus) and everything that names, counts or
//! compares creature types.
use super::*;

/// Whether `s` is a creature type, "Time Lord" included (CR 205.3m): any subtype that isn't in
/// `NONCREATURE_SUBTYPES`. The one place that says so, asked very often: about seven comparisons.
pub(super) fn w4c_changeling_creature_type(s: &str) -> bool {
    NONCREATURE_SUBTYPES.binary_search(&s).is_err()
}

impl Game {
    /// Whether `card`, a spell `p` cast in this mode, is every creature type: changeling (CR
    /// 702.73a), or a creature spell with a Maskwood Nexus of `p`'s.
    pub(super) fn w4c_changeling_spell(&self, card: ObjId, p: PlayerId, mode: Option<u8>) -> bool {
        let what = w4c_bugs9::W4cBugs9As::Spell { by: p, mode };
        self.w4c_bugs9_is(card, what, w4c_bugs9::W4C_BUGS9_ANY)
    }

    /// Whether the creatures `a` and `b` share a creature type now.
    pub(super) fn w4c_changeling_share(&self, a: ObjId, b: ObjId) -> bool {
        let of = |x: ObjId, y: ObjId| {
            let types = self.current_creature_types(x);
            types.iter().any(|t| self.has_subtype(y, t))
        };
        let every = |x: ObjId| self.has_subtype(x, w4c_bugs9::W4C_BUGS9_ANY);
        of(a, b) || of(b, a) || (every(a) && every(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_subtypes_are_sorted_for_the_search() {
        assert!(NONCREATURE_SUBTYPES.windows(2).all(|w| w[0] < w[1]));
        assert!(NONCREATURE_SUBTYPES
            .iter()
            .all(|s| !w4c_changeling_creature_type(s)));
        for s in ["Time Lord", "Ally", "Zubera", "Mount", "Doctor", "Role-player"] {
            assert!(w4c_changeling_creature_type(s), "{s}");
        }
    }

    #[test]
    fn every_nonbasic_land_type_is_among_them() {
        assert!(NONBASIC_LAND_TYPES
            .iter()
            .all(|s| !w4c_changeling_creature_type(s)));
    }
}
