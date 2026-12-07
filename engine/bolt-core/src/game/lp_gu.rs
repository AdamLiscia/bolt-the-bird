//! Lane GU: the pieces Adam's Gears of Urza deck (NL 5, Urza, Chief Artificer) needs. Each is
//! reached only through its own effect, variant or flag, so every other card plays as before.
//!
//! - Vedalken Humiliator's untargeted "creatures your opponents control lose all abilities and
//!   have base power and toughness 1/1 until end of turn" ([`LpGuEffect::OpponentsCreaturesLoseAbilitiesBaseEot`]),
//!   in the same type-changing store as Sudden Spoiling's (CR 613.1f, 613.4b).
//! - `Scope::LpGuYourArtifacts` (Darksteel Forge, Indomitable Archangel), an arm of `statics_on`.
//! - `Reduction::LpGuPerArtifactCreatureYouControl`: affinity for artifact creatures (CR 702.41a,
//!   Urza, Chief Artificer).
//! - `Condition::LpGuControlNoArtifacts` (Glimmervoid) and `Condition::LpGuYourUpkeep`
//!   (Scourglass's activation restriction, CR 602.5b).
//! - Steel Overseer's counters, Scourglass's wrath, Memnarch's "becomes an artifact" (a
//!   `TypeChange` lasting while it's the same object, CR 400.7, 611.2c), March of Progress's
//!   overloaded copies, Arcum Dagsson's sacrifice and search.

use super::*;
use crate::effect::LpGuEffect;

impl Game {
    pub(super) fn lpgu_effect(&mut self, item: &StackItem, legal: &[bool], e: LpGuEffect) {
        let p = item.controller;
        match e {
            LpGuEffect::OpponentsCreaturesLoseAbilitiesBaseEot(power, toughness) => {
                self.creatures_lose_abilities_base_eot(opponent(p), power, toughness);
            }
            LpGuEffect::CountersOnEachYourArtifactCreature => {
                let mine: Vec<ObjId> = self.creatures(p).filter(|&c| self.types_of(c).artifact).collect();
                for c in mine {
                    self.add_counters(c, 1);
                }
            }
            LpGuEffect::DestroyAllExceptArtifactsAndLands => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = self.types_of(c);
                        !t.artifact && !t.land
                    })
                    .collect();
                for c in all {
                    self.destroy(c);
                }
            }
            LpGuEffect::SlotBecomesArtifact(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let change = TypeChange {
                        turn: u32::MAX,
                        artifact: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                }
            }
            LpGuEffect::TokenCopyOfEachYourArtifactCreature => {
                // "For each creature chosen this way": the ones you control as it resolves.
                let mine: Vec<ObjId> = self.creatures(p).filter(|&c| self.types_of(c).artifact).collect();
                for c in mine {
                    self.token_copy_of_slot(p, c, None, false);
                }
            }
            LpGuEffect::ControllerSacrificesSlotMaySearchNoncreatureArtifact(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(c).controller;
                if self.obj(c).zone == Zone::Battlefield && !self.cant_be_sacrificed_by(c, p) {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, q);
                }
                // "That player may search" (a `No` finds nothing), whether or not it was sacrificed.
                self.ask(
                    q,
                    Decision::Search {
                        what: SearchFor::LpGuNoncreatureArtifact,
                        to: SearchTo::Battlefield { tapped: false },
                        left: 1,
                    },
                );
            }
        }
    }

    /// Affinity for artifact creatures: the artifact creatures `p` controls.
    pub(super) fn lpgu_artifact_creatures(&self, p: PlayerId) -> u8 {
        self.creatures(p)
            .filter(|&c| self.types_of(c).artifact)
            .count()
            .min(255) as u8
    }

    /// Lane GU's conditions, for `controller`.
    pub(super) fn lpgu_condition(&self, c: &Condition, controller: PlayerId) -> bool {
        match c {
            Condition::LpGuControlNoArtifacts => {
                !self.permanents(controller).any(|x| self.types_of(x).artifact)
            }
            Condition::LpGuYourUpkeep => self.active == controller && self.step == Step::Upkeep,
            _ => false,
        }
    }
}
