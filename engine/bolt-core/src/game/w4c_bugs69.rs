//! Push 4 core, lane bugs69: what a copy of a spell is, on the stack and as the token it becomes, when the
//! spell was cast as something other than its card's front (CR 707.10). The copy's entry on the stack
//! ([`StackKind::SpellCopy`]) has the card of the original as its source.

use super::*;

impl Game {
    /// The definition of `id`'s own card.
    fn w4b69_card(&self, id: ObjId) -> usize {
        let o = self.obj(id);
        o.printed_def.unwrap_or(o.def)
    }

    /// Whether the spell `item` copies was cast face down (also once that card has left the stack).
    pub(super) fn w4b69_face_down(&self, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        (o.zone == Zone::Stack && o.face_down)
            || (item.alt && self.defs[self.w4b69_card(item.source)].morph.is_some())
    }

    /// The card number for a copy of a face-down spell of card `def`. Its values are a form's (CR 707.2,
    /// 708.2), but the number is public: it's a plain colorless 2/2 creature token's, never the hidden card's
    /// (a card pool without such a token has nothing better than the card itself).
    pub(super) fn w4b69_blank(&self, def: usize) -> usize {
        let plain = |d: &CardDef| {
            d.token
                && d.types.creature
                && !d.types.artifact
                && (d.power, d.toughness, d.colors) == (2, 2, [false; 5])
                && d.keywords == Keywords::NONE
                && d.triggers.is_empty()
                && d.activated.is_empty()
                && d.statics.is_empty()
        };
        self.defs.iter().position(plain).unwrap_or(def)
    }
}
