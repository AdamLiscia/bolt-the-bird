//! Push 4 core, lane bugs9: storm's count, cards exiled with a permanent, conspire on every cast.

use super::*;

impl Game {
    /// Spells cast this turn before the one just cast, by every player, also one who has left the
    /// game since (CR 702.40a).
    pub(super) fn w4c_bugs9_earlier_spells(&self) -> i32 {
        self.spells_cast.iter().sum::<u32>().saturating_sub(1) as i32
    }

    /// `card` was just exiled with the item's source (CR 607.2a), for good: unlike `Game::links`,
    /// nothing brings it back when the source leaves the battlefield.
    pub(super) fn w4c_bugs9_exiled_with(&mut self, item: &StackItem, card: ObjId) {
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        let entry = (item.source, zcc, card, self.obj(card).zcc);
        self.exiled_with.push(entry);
    }

    /// The cards still exiled with `source`, the object with this zone-change count.
    pub(super) fn w4c_bugs9_cards_exiled_with(&self, source: ObjId, zcc: u32) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|&&(s, z, c, cz)| {
                (s, z) == (source, zcc) && self.obj(c).zone == Zone::Exile && self.obj(c).zcc == cz
            })
            .map(|e| e.2)
            .collect()
    }
}
