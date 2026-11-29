//! d3's engine helpers (effects and statics): Station (Hearthhull, the Worldseed) and Chain of
//! Vapor's land-for-a-copy.

use super::*;

impl Game {
    /// Station (CR 702.184): `id` is a Spacecraft on the battlefield with at least its
    /// `CardDef::station_creature_at` charge counters, so it's an artifact creature.
    pub(super) fn station_is_creature(&self, id: ObjId) -> bool {
        let n = self.def_of(id).station_creature_at;
        let o = self.obj(id);
        n > 0 && o.zone == Zone::Battlefield && o.kind_counters >= n as i32
    }

    /// Chain of Vapor: the permanent in `slot` goes to its owner's hand; then its controller (as it
    /// left) may sacrifice a land to copy the spell (`Decision::SacrificeLandToCopy`).
    pub(super) fn bounce_then_may_sacrifice_land_to_copy(
        &mut self,
        item: &StackItem,
        legal: &[bool],
        slot: u8,
    ) {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return;
        };
        let q = self.obj(id).controller;
        self.move_to(id, Zone::Hand);
        if !self.sacrifice_land_to_copy_actions(q).is_empty() {
            self.ask(q, Decision::SacrificeLandToCopy { source: item.source });
        }
    }

    /// `Decision::SacrificeLandToCopy`'s answers: each land `p` could sacrifice, then `No` (empty
    /// when there's none).
    pub(super) fn sacrifice_land_to_copy_actions(&self, p: PlayerId) -> Vec<Action> {
        let mut v: Vec<Action> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).land && !self.cant_be_sacrificed(x))
            .map(Action::Pick)
            .collect();
        if !v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    /// `p` answered `Decision::SacrificeLandToCopy`: on `Pick(land)` the land is sacrificed and `p`
    /// copies the resolving spell; the copy goes on the stack after it, `p` choosing its new
    /// target (`pending_copies`).
    pub(super) fn sacrifice_land_to_copy(&mut self, p: PlayerId, a: Action) {
        let Action::Pick(c) = a else {
            return;
        };
        self.move_to(c, Zone::Graveyard);
        self.sacrificed(c, p);
        let Some(item) = self.resolving.as_ref().map(|r| r.item.clone()) else {
            return;
        };
        let card = item.source;
        self.pending_copies.push(StackItem {
            kind: StackKind::SpellCopy,
            controller: p,
            ..item
        });
        self.copied_or_cast_instant_sorcery(p, card);
    }
}
