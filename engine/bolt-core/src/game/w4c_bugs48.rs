//! Push 4 core, lane bugs48: the half or face being cast (or that was cast) where rules read the card's front:
//! the colors of a spell on the stack ([`Game::w4b48_spell_colors`]).
//!
//! An Adventure or Omen spell has only its alternative characteristics (CR 716.3b, 721.3b), a split card's
//! half only its own (709.3b), a prototyped spell the prototype's color (719.3b). What a cast in some mode
//! is stands in game/w4c_bugs36.rs.

use super::*;

/// Lane bugs48's part of the game state.
#[derive(Clone, Debug, Default)]
pub struct W4b48State {
    /// The spell whose costs were just paid and how it's cast, until it has its entry in `Game::items`:
    /// what triggers on its casting reads its colors in between.
    pub(super) casting: Option<(ObjId, CastMode)>,
}

impl Game {
    /// The colors of the spell `id` where they aren't its card's: one half of a card, or a prototype.
    pub(super) fn w4b48_spell_colors(&self, id: ObjId) -> Option<[bool; 5]> {
        let d = self.def_of(id);
        if d.omen.is_none() && !d.subsystems.split_card && d.mana_ext.prototype.is_none() {
            return None;
        }
        let casting = self.w4b48.casting.filter(|e| e.0 == id).map(|e| e.1);
        let entry = || {
            self.items
                .iter()
                .chain(self.resolving.as_ref().map(|r| &r.item))
                .chain(self.choosing.as_ref().map(|c| &c.item))
                .find(|i| i.source == id && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy))
                .map(w4b48_mode)
        };
        self.w4b36_colors(id, casting.or_else(entry)?)
    }
}

/// How the spell `item` was cast.
pub(super) fn w4b48_mode(item: &StackItem) -> CastMode {
    CastMode {
        x: item.x,
        alt: item.alt,
        kicked: item.kicked,
        flashback: item.flashback,
        extra: item.extra,
        mode: item.mode,
    }
}
