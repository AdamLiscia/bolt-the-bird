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

    /// The spell `id` is about to leave the stack: its copies there no longer have it to say what they are.
    pub(super) fn w4b69_leaves_stack(&mut self, id: ObjId) {
        let of = |i: &StackItem| i.kind == StackKind::SpellCopy && i.source == id;
        for n in 0..self.items.len() {
            if of(&self.items[n]) {
                let mut copy = self.items[n].clone();
                self.w4b69_own_object(&mut copy);
                self.items[n] = copy;
            }
        }
        for n in 0..self.pending_copies.len() {
            if of(&self.pending_copies[n]) {
                let mut copy = self.pending_copies[n].clone();
                self.w4b69_own_object(&mut copy);
                self.pending_copies[n] = copy;
            }
        }
    }

    /// `item` is about to be put onto the stack: a copy of a spell that has already left it gets an object of
    /// its own too.
    pub(super) fn w4b69_late_copy(&mut self, item: &mut StackItem) {
        if item.kind == StackKind::SpellCopy && self.obj(item.source).zone != Zone::Stack {
            self.w4b69_own_object(item);
        }
    }

    /// Gives the copy `item` an object of its own on the stack, if the spell was cast as something its card's
    /// front doesn't say: a half, its back face, a prototype or face down. Any other copy keeps the card as
    /// its source.
    fn w4b69_own_object(&mut self, item: &mut StackItem) {
        let card = self.w4b69_card(item.source);
        let d = &self.defs[card];
        let half = d.omen.is_some() || d.subsystems.split_card || d.subsystems.left_cost.is_some();
        let o = self.obj(item.source);
        let back = o.transformed && o.zone == Zone::Stack; // CR 707.10g
        if !(half || back || (item.alt && (d.morph.is_some() || d.mana_ext.prototype.is_some()))) {
            return;
        }
        let (mut def, mut form) = (card, 0);
        if self.obj(item.source).zone == Zone::Stack {
            form = self.obj(item.source).w3cc.form;
        }
        if self.w4b69_face_down(item) {
            (def, form) = (self.w4b69_blank(card), self.w3cc_blank_form());
        }
        let id = self.w3cc_copy_object(item.controller, def, form, item.kicked, item.x);
        self.obj_mut(id).transformed = back;
        item.source = id;
        item.source_zcc = Some(self.obj(id).zcc);
    }

    /// The card types of the spell `card`, just cast or copied: once it has left the stack, those of the half
    /// it was cast as this turn (CR 608.2h).
    pub(super) fn w4b69_copied_types(&self, card: ObjId) -> Types {
        if self.obj(card).zone != Zone::Stack && self.def_of(card).omen.is_some() {
            if let Some(s) = self.cast_snapshots.iter().rfind(|s| s.source == card) {
                return self.w4b36_types(card, w4c_bugs48::w4b48_mode(s));
            }
        }
        self.types_of(card)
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
