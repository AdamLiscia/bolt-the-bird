//! Push 4, lane bugs: helpers for rules fixes.
use super::*;

impl Game {
    /// CR 510.4: the attacking and blocking creatures with first strike or double strike now, as
    /// the combat damage step begins. Any at all means a first-strike damage step comes first.
    /// A blocker stays a blocking creature when what it blocked is gone (CR 509.1g).
    pub(super) fn w4bugs_first_strikers(&self) -> Vec<ObjId> {
        let Some(combat) = &self.combat else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let blockers = combat.blocks.iter().map(|&(b, _)| b);
        for x in combat.attackers.iter().copied().chain(blockers) {
            let k = self.keywords(x);
            if (k.has(Keywords::FIRST_STRIKE) || k.has(Keywords::DOUBLE_STRIKE))
                && self.obj(x).zone == Zone::Battlefield
                && self.types_of(x).creature
                && !found.contains(&x)
            {
                found.push(x);
            }
        }
        found
    }
}
