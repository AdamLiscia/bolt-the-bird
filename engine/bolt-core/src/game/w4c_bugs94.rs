//! Push 4 core, lane bugs94: an Equipment that becomes a creature, or stops being an Equipment, while
//! it's attached falls off (CR 301.5c, 704.5n, 704.5p). Read by the state-based check in
//! `Game::state_based_actions` next to what it is attached to. Tests: bolt-cards/tests/w4_c_bugs94.rs.

use super::*;

impl Game {
    /// Whether `id`, attached to something, is still a permanent that can be: an Aura (which the check
    /// handles by its own rules, a bestowed creature included), or an Equipment that isn't a creature.
    /// An Equipment creature with reconfigure can equip (CR 301.5c), unless it has lost that ability.
    pub(super) fn w4b94_can_stay_attached(&self, id: ObjId) -> bool {
        if self.has_subtype(id, "Aura") {
            return true;
        }
        let t = self.types_of(id);
        // Only artifacts have the subtype: one that became just a land or a creature lost it (CR 205.1b).
        t.artifact
            && self.has_subtype(id, "Equipment")
            && (!t.creature || (self.lppa_reconfigured(id) && !self.lost_abilities(id)))
    }
}
