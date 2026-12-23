//! Push 4 core, lane bugs85: which spells are of a creature type for lane D's cost changes ("Hero spells
//! you cast cost {1} less to cast").
//!
//! CR 702.73a: "'Changeling' means 'This object is every creature type.' This ability works everywhere, even
//! outside the game."

use super::*;

/// Subtypes that aren't creature types (CR 205.3g to 205.3q) and aren't in `NONCREATURE_SUBTYPES`: the
/// list of core-w4-bugs67 (`W4B67_NOT_CREATURE_TYPES`); one of the two goes when both are merged.
const W4C_BUGS85_NOT_CREATURE_TYPES: [&str; 28] = [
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

fn w4c_bugs85_creature_type(sub: &str) -> bool {
    !NONCREATURE_SUBTYPES.contains(&sub) && !W4C_BUGS85_NOT_CREATURE_TYPES.contains(&sub)
}

impl Game {
    /// Whether card `c`, as a spell `p` casts with its own characteristics (not a half, not face down), has
    /// subtype `sub`: its own or one an effect gave it, changeling (CR 702.73a), or `p`'s Maskwood Nexus.
    /// `p` controls the spell as its cost is worked out (CR 601.2a, 601.2f), whoever owns the card.
    pub(super) fn w4c_bugs85_spell_is(&self, p: PlayerId, c: ObjId, bestowed: bool, sub: &str) -> bool {
        if !w4c_bugs85_creature_type(sub) {
            return self.has_base_subtype(c, sub) || (bestowed && sub == "Aura");
        }
        // CR 702.103b: bestowed, it's an Aura enchantment spell, no creature.
        !bestowed
            && (self.has_base_subtype(c, sub)
                || self.def_of(c).changeling
                || (self.def_of(c).types.creature && self.w4c_bugs85_nexus(p)))
    }

    /// `p` controls a Maskwood Nexus that has its abilities.
    fn w4c_bugs85_nexus(&self, p: PlayerId) -> bool {
        self.permanents(p)
            .any(|x| self.def_of(x).your_creatures_every_creature_type && !self.lost_abilities(x))
    }
}
