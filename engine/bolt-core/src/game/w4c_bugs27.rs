//! Core lane bugs27: evolve's comparison (CR 702.100), and who puts the counters a permanent enters
//! with (CR 122.6a), and a planeswalker's loyalty as it enters. Tests: bolt-cards/tests/w4_c_bugs27.rs.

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

    /// `id` enters with its printed loyalty `l` (CR 306.5b), as itself or as a copy: one event with
    /// every other loyalty counter it enters with, put by its controller.
    pub(super) fn w4c_enter_loyalty(&mut self, id: ObjId, l: i32) {
        let controller = self.obj(id).controller;
        // Compleated: two fewer for each Phyrexian pip paid with life.
        let zcc = self.obj(id).zcc;
        let fewer = self
            .compleated_life
            .iter()
            .find(|e| e.0 == id && e.1 == zcc)
            .map_or(0, |e| 2 * e.2 as i32);
        // Ral, Leyline Prodigy: one more for each instant and sorcery cast this turn.
        let more = if self.def_of(id).loyalty_plus_instants_sorceries_cast {
            self.instants_sorceries_cast[controller] as i32
        } else {
            0
        };
        // Semester's End, Spark Double: an additional loyalty counter (game/d3.rs, game.rs).
        let extra = match self.lphs.enter_loyalty {
            Some((x, n)) if x == id => {
                self.lphs.enter_loyalty = None;
                n
            }
            _ => 0,
        };
        let l = (l - fewer + more + extra).max(0);
        let l = if l > 0 {
            l + self.s16_laezel_plus(controller, id) // Lae'zel (lane S16)
        } else {
            l
        };
        let l = l * self.doubling(controller);
        let l = self.vorinclex_scale(controller, l); // lane T: Vorinclex
        self.obj_mut(id).loyalty = l;
        let putter = self.lphs.enter_putter.replace(controller);
        self.counters_placed(controller, l);
        self.lphs.enter_putter = putter;
    }
}
