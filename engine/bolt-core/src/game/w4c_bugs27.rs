//! Core lane bugs27: evolve's comparison (CR 702.100), and who puts the counters a permanent enters
//! with (CR 122.6a). Tests: bolt-cards/tests/w4_c_bugs27.rs.

use super::*;

impl Game {
    /// "If that creature has greater power or toughness than this creature": the creature in `slot`,
    /// as it last existed on the battlefield if it has left (CR 608.2h), against `item`'s source.
    pub(super) fn w4c_evolve_bigger(&self, item: &StackItem, slot: u8) -> bool {
        let src = item.source;
        let Some(&Chosen::Object(c, zcc)) = item.targets.get(slot as usize) else {
            return false;
        };
        if self.obj(src).zone != Zone::Battlefield {
            return false;
        }
        let it = self.obj(c);
        let (power, toughness) = if it.zone == Zone::Battlefield && it.zcc == zcc {
            (self.power(c), self.toughness(c))
        } else {
            (it.last_power, it.last_toughness)
        };
        power > self.power(src) || toughness > self.toughness(src)
    }

    /// The "if" of an evolve ability, checked as it would go on the stack (CR 603.4), so with every
    /// counter the creature entered with. True for any other ability.
    pub(super) fn w4c_evolve_triggers(&self, ability: &Ability, item: &StackItem) -> bool {
        ability.effects.iter().all(|e| match *e {
            Effect::Evolve(slot) => self.w4c_evolve_bigger(item, slot),
            _ => true,
        })
    }

    /// Whether `item` is an evolve ability. It doesn't target the creature, so it still resolves
    /// once that has left.
    pub(super) fn w4c_is_evolve(&self, item: &StackItem) -> bool {
        matches!(item.kind, StackKind::Trigger(_))
            && self
                .ability_of(item)
                .effects
                .iter()
                .any(|e| matches!(e, Effect::Evolve(_)))
    }
}
