//! Push 4, lane bugs3: helpers for rules fixes.
use super::*;

impl Game {
    // ---- Item 1: a spell's mana value ----

    /// The mana value of the spell `item`: X is the value chosen for it (CR 202.3e), a split card
    /// has only the half being cast (CR 709.3b), an Adventure or Omen only that half's cost
    /// (CR 715.3b, 720.3b), and a face-down spell none (CR 708.2a, through `def_of`).
    pub(super) fn w4bugs3_item_mv(&self, item: &StackItem) -> u32 {
        let def = self.def_of(item.source);
        let cost = match &def.omen {
            Some(o) if item.mode == Some(OMEN_MODE) && !def.subsystems.split_card => o.cost,
            _ => self.cast_mana_cost(item),
        };
        cost.mana_value() + cost.x as u32 * item.x as u32
    }

    /// "That spell's mana value": of the spell `spell` on the stack, or as it was cast if it has
    /// left the stack since (last known information, CR 608.2h).
    pub(super) fn w4bugs3_spell_mv(&self, spell: ObjId) -> u32 {
        self.items
            .iter()
            .rfind(|i| i.source == spell && i.kind == StackKind::Spell)
            .map_or(self.obj(spell).w4bugs3_spell_mv, |i| self.w4bugs3_item_mv(i))
    }
}
