//! Lane S, round 15: the pieces Galadriel (NL 470) needs. Reached only by these cards' scripts.
//!
//! - Arwen, Weaver of Hope: other creatures enter with counters equal to her toughness
//!   (`ManaExt::others_enter_with_toughness_counters`, read where creatures enter with counters).
//! - Mentor's "attacking creature with lesser power" (`Filter::power_less_than_source`).
//! - The one-shot effects in [`S15Effect`].

use super::*;
use crate::effect::S15Effect;

impl Game {
    pub(super) fn s15_effect(&mut self, item: &StackItem, legal: &[bool], e: S15Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            S15Effect::DestroySlotTokensPerManaValue { slot, def } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let mv = self.def_of(c).cost.mana_value();
                    self.run_effect(item, legal, Effect::Destroy(slot));
                    for _ in 0..mv {
                        self.create_token(p, def);
                    }
                }
            }
            S15Effect::AddPerOtherCreature(color) => {
                let n = self.creatures(p).filter(|&c| c != src).count();
                self.players[p]
                    .pool
                    .extend(std::iter::repeat_n(ManaSource::of(&[color]), n));
            }
            S15Effect::DestroyAllCreaturesWithoutCounters => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !self.has_counter(c))
                    .collect();
                for c in all {
                    self.destroy(c);
                }
            }
            S15Effect::CreateTokensPerAttackingCreature { def } => {
                let n = self.combat.as_ref().map_or(0, |c| c.attackers.len());
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            S15Effect::BounceCreaturesWithoutPlusCounter => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && self.obj(c).counters <= 0)
                    .collect();
                for c in all {
                    self.move_to(c, Zone::Hand);
                }
            }
            S15Effect::GrantCreatedPermanently(k) => {
                for c in self.last_created.clone() {
                    let o = self.obj_mut(c);
                    o.granted = o.granted.with(k);
                }
            }
        }
    }

    /// Arwen: the additional +1/+1 counters creature `id` enters with under `p`'s control, her
    /// toughness for each other Arwen-like permanent `p` controls.
    pub(super) fn s15_arwen_counters(&self, id: ObjId, p: PlayerId) -> i32 {
        if !self.types_of(id).creature {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| x != id)
            .filter(|&x| {
                self.def_of(x).mana_ext.others_enter_with_toughness_counters && !self.lost_abilities(x)
            })
            .map(|x| self.toughness(x).max(0))
            .sum()
    }

    /// Mentor: `x`'s power is less than `source`'s (last known, if it left the battlefield).
    pub(super) fn s15_power_less_than_source(&self, x: ObjId, source: ObjId) -> bool {
        let s = self.obj(source);
        let power = if s.zone == Zone::Battlefield {
            self.power(source)
        } else {
            s.last_power
        };
        self.power(x) < power
    }
}
