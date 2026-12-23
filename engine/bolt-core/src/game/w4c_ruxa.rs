//! Push 4 lane "ruxa": which cards have no abilities (Ruxa, Patient Professor).
//!
//! [`CardDef::w4c_ruxa_no_abilities`] is the own-text check: whether a card's own definition has no
//! abilities. It has two halves, and a card needs both:
//! - `ManaExt::w4c_ruxa_rules_text`: bolt-cards sets it from the card's text, so an ability the
//!   engine keeps nowhere (devoid, partner) counts too. Reminder text isn't rules text (CR 207.2a).
//! - The definition is a bare one: with the characteristics that aren't abilities taken out (name,
//!   cost, types, colors, power, toughness), nothing is left. That's what tells for tokens, which have
//!   no text of their own here, and for a mana ability from a basic land type (Dryad Arbor, CR 305.6).
//!
//! The other half of a card isn't its ability: an Adventure or Omen spell and a back face are other
//! characteristics (CR 715.4, 712.8a), so they don't count for the creature on the front.
//!
//! In a filter: `W3cECards::CreatureWithoutAbilities` ("creature card with no abilities").

use crate::card::CardDef;
use crate::mana::ManaCost;
use crate::Types;

impl CardDef {
    /// Whether this card has no abilities of its own, printed or from a basic land type.
    pub fn w4c_ruxa_no_abilities(&self) -> bool {
        // Quick answers for nearly every card.
        if self.mana_ext.w4c_ruxa_rules_text
            || !self.triggers.is_empty()
            || !self.activated.is_empty()
            || !self.statics.is_empty()
            || self.keywords != crate::Keywords::NONE
            || self.mana.is_some()
        {
            return false;
        }
        self.w4c_ruxa_bare()
    }

    /// Whether nothing is left of this definition once everything that isn't an ability is out. A
    /// field added to `CardDef` later counts as an ability unless it's named here.
    #[inline(never)]
    fn w4c_ruxa_bare(&self) -> bool {
        let mut d = Box::new(self.clone());
        d.name = String::new();
        d.cost = ManaCost::default();
        d.types = Types::default();
        d.subtypes = Vec::new();
        (d.power, d.toughness) = (0, 0);
        d.colors = [false; 5];
        d.color_identity = [false; 5];
        d.token = false;
        d.phyrexian = [0; 5]; // pips of the mana cost
        d.mana_ext.phyrexian_hybrid = [0; 10];
        d.lp_pa.kindred = false; // a card type
        if !d.prepare.card {
            (d.omen, d.adventure) = (None, false);
        }
        (d.back, d.modal_back) = (None, false);
        *d == CardDef::default()
    }
}
