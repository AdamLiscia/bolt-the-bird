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

    // ---- Item 1b: the mana value of the spell a cascade casts ----

    /// Card `c`, offered in a free-cast window, may only be cast as a spell of mana value at most
    /// `max` (cascade, CR 702.85a: "if the resulting spell's mana value is less"; discover,
    /// CR 701.57a: "N or less").
    pub(super) fn w4bugs3_limit_free_cast(&mut self, c: ObjId, max: u32) {
        self.w4bugs3_free_cast_max.retain(|e| e.0 != c);
        self.w4bugs3_free_cast_max.push((c, max));
    }

    /// Whether casting `c` as `mode` from a free-cast window keeps to its limit: the half of a split
    /// card or the Adventure being cast is the spell that counts (CR 709.3b, 715.3b).
    pub(super) fn w4bugs3_free_cast_ok(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let Some(&(_, max)) = self.w4bugs3_free_cast_max.iter().find(|e| e.0 == c) else {
            return true;
        };
        let item = StackItem {
            x: mode.x,
            kicked: mode.kicked,
            alt: mode.alt,
            mode: mode.mode,
            ..Game::casting(c, p)
        };
        self.w4bugs3_item_mv(&item) <= max
    }
}
