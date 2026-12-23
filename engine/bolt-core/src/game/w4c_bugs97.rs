//! Push 4, lane bugs97: casting a card face down with morph (CR 702.37), told apart from other ways to
//! cast it, priced as the face-down spell it is, and offered from wherever that spell could be cast.
use super::*;

impl Game {
    /// Whether casting `c` in `mode` uses its morph ability: `alt` with Nissa's energy is another
    /// alternative cost, and only one can apply (CR 118.9a). `c` isn't face down yet.
    pub(super) fn w4b97_morphs(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        let energy = |x: ObjId| self.def_of(x).permanents_for_energy > 0;
        mode.alt && d.morph.is_some() && d.alt_cost.is_none() && !mode.extra.is_some_and(energy)
    }

    /// The cost `c` has cast face down before anything changes it: {3} (CR 702.37a).
    pub(super) fn w4b97_morph_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        let o = self.obj(c);
        (mode.alt && o.face_down && self.defs[o.def].morph.is_some()).then(|| ManaCost {
            generic: 3,
            ..ManaCost::default()
        })
    }
}
