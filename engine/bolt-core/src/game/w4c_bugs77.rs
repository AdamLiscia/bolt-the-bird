//! Push 4 core, lane bugs77: who controls a source that has left the battlefield. `move_to` gives the
//! card back to its owner, but its last controller counts (CR 608.2h). For protection from a player
//! (CR 702.16k): "protection from each object that player controls and protection from each object that
//! player owns not controlled by another player".
//! Damage that is multiplied or prevented by who controls its source asks the same.

use super::*;

impl Game {
    /// Who controls `source` as `item`, the spell or ability that resolves or gets its targets, means it.
    pub(super) fn source_controller(&self, source: ObjId, item: Option<&StackItem>) -> PlayerId {
        let o = self.obj(source);
        let Some(item) = item else {
            return o.controller;
        };
        if item.source != source {
            // Another card's effect has it do something ("that creature deals damage").
            return match o.last_left {
                Some((_, p)) if !matches!(o.zone, Zone::Battlefield | Zone::Stack) => p,
                _ => o.controller,
            };
        }
        if matches!(item.kind, StackKind::Spell | StackKind::SpellCopy) {
            return item.controller; // a copy's source is the original's card
        }
        if o.zone == Zone::Battlefield && self.still_same_source(item) {
            return o.controller;
        }
        match o.last_left {
            // The ability was on the stack before its source left.
            Some((z, p)) if item.source_zcc == Some(z) => p,
            // It triggered as its source left, its cost was the source, or it's from another zone.
            _ => item.controller,
        }
    }

    /// Who controls `source`, which deals damage now.
    pub(super) fn damage_controller(&self, source: ObjId) -> PlayerId {
        self.source_controller(source, self.resolving.as_ref().map(|r| &r.item))
    }
}
