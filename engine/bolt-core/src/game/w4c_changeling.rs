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

    /// Once an effect made `id` a creature of one type and nothing else (Oko's +1; `creature_form`):
    /// whether it has subtype `s`. With its other card types it lost their subtypes too, land types
    /// included (CR 205.1a), so only that type is left, and what a later effect gives.
    pub(super) fn w4c_changeling_form(&self, id: ObjId, s: &str) -> Option<bool> {
        let mut has = None;
        for c in self.type_changes(id) {
            if let Some(only) = c.creature_form {
                has = Some(only == s);
            } else if has.is_none() {
                continue;
            } else if c.treasure_form {
                has = Some(s == "Treasure"); // Vraska's -2, later
            } else if c.subtypes.contains(&s) || (c.all_creature_types && w4c_changeling_creature_type(s)) {
                has = Some(true);
            }
        }
        has
    }

    /// Whether an Aura changes only creature types of `id` (Noggle the Mind, Lignify) and `s` isn't one:
    /// its card types stay, and their subtypes with them (CR 205.1a, 205.1b).
    pub(super) fn w4c_changeling_noggled(&self, id: ObjId, s: &str) -> bool {
        !w4c_changeling_creature_type(s)
            && self.attached_creature_type(id).is_some()
            && self.aura_card_types(id).is_none()
    }

    /// The creature types other permanents and passing effects give `id`, on the battlefield, by name
    /// (for `current_creature_types`, which asks `has_subtype` about each).
    pub(super) fn w4c_changeling_given_types(&self, id: ObjId) -> Vec<&'static str> {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return Vec::new();
        }
        let mut v: Vec<&'static str> = Vec::new();
        // "... and are Oozes in addition to their other types" (March of the World Ooze).
        let mut named: Vec<&'static str> = Vec::new();
        for &src in &self.static_sources {
            named.extend(self.def_of(src).statics.iter().filter_map(|s| s.subtype));
        }
        named.sort_unstable();
        named.dedup();
        named.retain(|t| self.statics_on_giving(id, Some(*t)).next().is_some());
        v.extend(named);
        // Job select's Equipment (`lpb_equipped_subtype`).
        for &a in &self.battlefield {
            if self.obj(a).attached_to == Some((id, o.zcc)) && !self.lost_abilities(a) {
                v.extend(self.def_of(a).lp_b.equipped_subtype);
            }
        }
        v.extend(o.eot_subtype.filter(|e| e.0 == self.turn).map(|e| e.1));
        v.extend(self.eot_creature(id).map(|e| e.3));
        if self.bello_animates(id) {
            v.push("Elemental");
        }
        if self.lpo_spirit_detective(id, "Spirit").is_some() {
            v.extend(["Spirit", "Detective"]); // Otherworldly Escort
        }
        let becomes = self.attached_static(id).filter(|s| !s.becomes_land);
        if becomes.is_some_and(|s| s.base_pt.is_some() || s.set_colors.is_some()) {
            v.push("Citizen"); // Witness Protection
        }
        v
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
