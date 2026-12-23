//! Lane S, Light-Paws (NL 160, aura voltron): the pieces its Auras need. Reached only by these
//! cards' flags and scripts, so nothing changes for other cards.
//!
//! - On Serra's Wings' "Enchanted creature is legendary" (`ZonesExt::enchanted_is_legendary`, read
//!   in the type pass beside the Ring's).
//! - Temporal Isolation's "Prevent all damage that would be dealt by enchanted creature"
//!   (`ZonesExt::enchanted_deals_no_damage`) and Surge of Salvation's black/red prevention for this
//!   turn (`LpSState::black_red_prevented`), both read in `deal_damage` with the other
//!   preventions.
//! - Heliod's Punishment: "Enchanted creature can't attack or block" and its granted "{T}: Remove a
//!   task counter" that the creature keeps although it loses all abilities
//!   (`ZonesExt::enchanted_cant_attack_or_block`).
//! - Sigarda's Aid's flash for Aura and Equipment spells and its "Whenever an Equipment you control
//!   enters" (`When::LpSEquipmentYouControlEnters`); Timely Ward's flash when it targets a commander
//!   (`ZonesExt::flash_if_targets_commander` with `Filter::commander_unless_sorcery_timing`).
//! - Guardian's Magemark (`Scope::YourEnchantedCreatures`) and Kor Spiritdancer
//!   (`Scale::PerAuraAttachedToThis`) are read where the other scopes and scales are.

use super::*;
use crate::effect::LpSEffect;
use crate::ZonesExt;

/// Lane S's Light-Paws state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpSState {
    /// Surge of Salvation: (player, turn): damage black and/or red sources would deal to creatures
    /// that player controls is prevented that turn.
    pub black_red_prevented: Vec<(PlayerId, u32)>,
}

impl Game {
    pub(super) fn lps_effect(&mut self, item: &StackItem, legal: &[bool], e: LpSEffect) {
        let src = item.source;
        match e {
            LpSEffect::PreventBlackRedToYourCreaturesThisTurn => {
                let turn = self.turn;
                self.lps.black_red_prevented.retain(|e| e.1 == turn);
                self.lps.black_red_prevented.push((item.controller, turn));
            }
            LpSEffect::RemoveKindCounterThenDestroyIfNone => {
                if self.obj(src).zone == Zone::Battlefield {
                    let o = self.obj_mut(src);
                    o.kind_counters = (o.kind_counters - 1).max(0);
                    if o.kind_counters == 0 {
                        self.destroy(src);
                    }
                }
            }
            LpSEffect::AttachSlotTo { what, to } => {
                if let (Some(x), Some(c)) = (
                    Game::slot_object(item, legal, what),
                    Game::slot_object(item, legal, to),
                ) {
                    let on = |g: &Game, id: ObjId| g.obj(id).zone == Zone::Battlefield;
                    if on(self, x)
                        && on(self, c)
                        && self.types_of(c).creature
                        && x != c
                        && !self.w4c_bugs20_cant_equip(x)
                    {
                        let zcc = self.obj(c).zcc;
                        self.obj_mut(x).attached_to = Some((c, zcc));
                    }
                }
            }
        }
    }

    /// On Serra's Wings: an Aura with `enchanted_is_legendary` is attached to `id`. Read in the type
    /// pass, so it doesn't look at types itself.
    pub(super) fn lps_enchanted_legendary(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.static_sources.iter().any(|&a| {
                self.def_of(a).zones.enchanted_is_legendary && self.obj(a).attached_to == Some((id, o.zcc))
            })
    }

    /// The Auras with a Light-Paws flag attached to `id`, abilities intact.
    fn lps_auras_on(&self, id: ObjId, flag: fn(&ZonesExt) -> bool) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.static_sources.iter().any(|&a| {
                flag(&self.def_of(a).zones)
                    && self.obj(a).attached_to == Some((id, o.zcc))
                    && !self.lost_abilities(a)
            })
    }

    /// Damage `source` would deal to `target` that these cards prevent: Temporal Isolation's
    /// enchanted creature deals none, and Surge of Salvation's black and/or red sources deal none to
    /// that player's creatures this turn. The caller has checked that it can be prevented.
    pub(super) fn lps_prevents_damage(&self, source: ObjId, target: Target) -> bool {
        if self.lps_auras_on(source, |z| z.enchanted_deals_no_damage) {
            return true;
        }
        if self.lps.black_red_prevented.is_empty() {
            return false;
        }
        let Target::Object(id) = target else {
            return false;
        };
        let c = self.colors_of(source);
        let p = self.obj(id).controller;
        (c[2] || c[3])
            && self.obj(id).zone == Zone::Battlefield
            && self.types_of(id).creature
            && self
                .lps
                .black_red_prevented
                .iter()
                .any(|&(q, t)| q == p && t == self.turn)
    }

    /// Heliod's Punishment: `id` can't attack or block.
    pub(super) fn lps_cant_attack_or_block(&self, id: ObjId) -> bool {
        // Every Aura on the battlefield, not only static sources: the flag alone (Cage of Hands,
        // game/w3c_k.rs).
        self.w3ck_enchanted_cant_attack_or_block(id)
    }

    /// Sigarda's Aid (Aura and Equipment spells) and Timely Ward (itself, while a commander is on
    /// the battlefield; its target filter then insists on one): `p` may cast `c` as though it had
    /// flash.
    pub(super) fn lps_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        if d.zones.flash_if_targets_commander
            && self
                .battlefield
                .iter()
                .any(|&x| self.is_commander(x) && self.types_of(x).creature)
        {
            return true;
        }
        let aura_or_equipment = d.subtypes.iter().any(|s| s == "Aura" || s == "Equipment");
        aura_or_equipment
            && self
                .permanents(p)
                .any(|x| self.def_of(x).zones.aura_equipment_flash && !self.lost_abilities(x))
    }

    /// `Filter::commander_unless_sorcery_timing`: `x` is a commander, or `item`'s controller could
    /// cast a sorcery now (their main phase, nothing else on the stack).
    pub(super) fn lps_commander_target_ok(&self, item: &StackItem, x: ObjId) -> bool {
        let sorcery_timing = self.active == item.controller
            && matches!(self.step, Step::Main1 | Step::Main2)
            && self.items.iter().all(|i| i.source == item.source);
        sorcery_timing || self.is_commander(x)
    }

    /// Sigarda's Aid: `When::LpSEquipmentYouControlEnters` for Equipment `id` entering under `p`.
    pub(super) fn lps_equipment_entered(&mut self, p: PlayerId, id: ObjId) {
        if self.has_subtype(id, "Equipment") {
            let before = self.triggered.len();
            self.fire(p, When::LpSEquipmentYouControlEnters, None);
            self.fill_triggering(before, id);
        }
    }
}
