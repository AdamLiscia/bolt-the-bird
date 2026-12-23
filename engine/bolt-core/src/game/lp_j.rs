//! Lane J, Jetmir, Nexus of Revels (NL 225): the pieces its cards need. Reached only by these
//! cards' scripts (`Effect::LaneLpJ`) and the variants and flags they set, so no other card's
//! behaviour depends on them.
//!
//! - Anim Pakal, Thousandth Moon: `When::LpJYouAttackWithNonSubtype` (fired beside Hermes's
//!   `YouAttackWithSubtype` as attackers are declared) and
//!   `LpJEffect::CreateTokensAttackingPerSourceCounters`.
//! - Assemble the Legion: muster counters are the source's own kind of counter
//!   (`Effect::KindCounterSelf`), then `LpJEffect::CreateTokensPerKindCounter`.
//! - Deranged Hermit: `Scope::LpJSubtypeCreatures` (every Squirrel, anyone's).
//! - Epic Struggle: `Condition::LpJControlCreaturesAtLeast`.
//! - Hour of Reckoning: `LpJEffect::DestroyAllNontokenCreatures`.
//! - Jetmir and Thunderfoot Baloth's lieutenant: `StaticCondition::LpJControlCreaturesAtLeast` and
//!   `StaticCondition::LpJControlCommander`.
//! - March of Souls: `LpJEffect::DestroyAllCreaturesNoRegenTokenPerDestroyed`.
//! - Marisi, Breaker of the Coil: `ZonesExt::lpj_opponents_cant_cast_during_combat` (read by
//!   `Game::cant_cast_now`) and `LpJEffect::GoadEachCreatureOpponentControls`.
//! - Shaman of Forgotten Ways's formidable: `Activated::lpj_min_total_power`.

use super::*;
use crate::effect::LpJEffect;

impl Game {
    pub(super) fn lpj_effect(&mut self, item: &StackItem, e: LpJEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            LpJEffect::CreateTokensAttackingPerSourceCounters { def } => {
                let n = if self.obj(src).zone == Zone::Battlefield {
                    self.obj(src).counters
                } else {
                    self.obj(src).last_counters.0
                };
                for _ in 0..n.max(0) {
                    self.create_token(p, def);
                    for id in self.last_created.clone() {
                        self.obj_mut(id).tapped = true;
                        if let Some(c) = self.combat.as_mut() {
                            c.attackers.push(id); // CR 506.3a: attacking without being declared
                        }
                        self.w4bugs_attacks_what(id); // its controller chooses (CR 508.4)
                    }
                }
            }
            LpJEffect::CreateTokensPerKindCounter { def } => {
                for _ in 0..self.obj(src).kind_counters.max(0) {
                    self.create_token(p, def);
                }
            }
            LpJEffect::DestroyAllNontokenCreatures => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !self.is_token(c))
                    .collect();
                for c in all {
                    self.destroy(c);
                }
            }
            LpJEffect::DestroyAllCreaturesNoRegenTokenPerDestroyed { def } => {
                let all: Vec<(ObjId, PlayerId)> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature)
                    .map(|c| (c, self.obj(c).controller))
                    .collect();
                let mut made = [0u32; crate::game::MAX_SEATS];
                for (c, q) in all {
                    self.destroy_no_regen(c);
                    if self.obj(c).zone != Zone::Battlefield {
                        made[q] += 1;
                    }
                }
                for q in std::iter::once(p).chain(self.opponents(p)) {
                    for _ in 0..made[q] {
                        self.create_token(q, def);
                    }
                }
            }
            LpJEffect::GoadEachCreatureOpponentControls => {
                let until = self.next_turn_of(p);
                // "Each creature that player controls": the player dealt combat damage (1v1: the
                // opponent).
                let theirs: Vec<ObjId> = if self.n_players() > 2 {
                    let q = self.damaged_player(item);
                    self.creatures(q).collect()
                } else {
                    self.opponents_creatures(p).collect()
                };
                for c in theirs {
                    let zcc = self.obj(c).zcc;
                    self.goaded.push((c, zcc, until, p));
                }
            }
            LpJEffect::GoadEachCreatureOpponentsControl => {
                let until = self.next_turn_of(p);
                let theirs: Vec<ObjId> = self.opponents_creatures(p).collect();
                for c in theirs {
                    let zcc = self.obj(c).zcc;
                    self.goaded.push((c, zcc, until, p));
                }
            }
        }
    }

    /// Lieutenant: `p` controls their own commander (Thunderfoot Baloth), as
    /// `Condition::ControlCommander`.
    pub(super) fn lpj_controls_commander(&self, p: PlayerId) -> bool {
        self.permanents(p)
            .any(|x| self.is_commander(x) && self.obj(x).owner == p)
    }

    /// Marisi, Breaker of the Coil: `p` can't cast spells while an opponent of theirs controls it
    /// and it's a combat step.
    pub(super) fn lpj_cant_cast_in_combat(&self, p: PlayerId) -> bool {
        matches!(
            self.step,
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstStrikeDamage
                | Step::CombatDamage
                | Step::EndCombat
        ) && self
            .opponents_permanents(p)
            .any(|x| self.def_of(x).zones.lpj_opponents_cant_cast_during_combat && !self.lost_abilities(x))
    }

    /// Formidable: the total power of the creatures `p` controls (Shaman of Forgotten Ways).
    pub(super) fn lpj_total_power(&self, p: PlayerId) -> i32 {
        self.creatures(p).map(|c| self.power(c)).sum()
    }
}
