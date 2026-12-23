//! Lane T, Light-Paws (NL 160): the pieces its Aura cards need. Reached only by these cards'
//! scripts and flags, so no other card's behaviour depends on them.
//!
//! - Aura cards put onto the battlefield from a graveyard without being cast (CR 303.4f): Retether
//!   and Open the Vaults (`LpTEffect::ReturnFromGraveyards`, each Aura's owner picks its host with
//!   `Decision::GraveyardAuraEntersAttachedTo`), Mantle of the Ancients
//!   (`LpTEffect::ReturnSlotsAttachedToEnchanted`). An Aura with nothing legal to enchant stays
//!   where it is (CR 303.4g).
//! - Flickerform (`LpTEffect::ExileEnchantedWithAurasReturnAtEnd`, `LpTState::flickerform`).
//! - Heroic (`When::YouCastSpellTargetingThis`, fired from `finish_cast`).
//! - Sunbond's granted lifegain trigger (`When::EnchantedControllerGainsLife`, fired from
//!   `gain_life`; `LpTEffect::CountersAmountOnExtra`).
//! - Umbra Mystic (`ZonesExt::auras_have_umbra_armor`, read by `use_umbra_armor`).
//! - Mantle of the Ancients' `Scale::PerAuraOrEquipmentAttachedToIt`.

use super::*;
use crate::effect::LpTEffect;

/// One Flickerform activation's exiled cards: the creature (its zcc in exile), the Auras (each with
/// its zcc in exile), the turn it was activated in, and whether that was at or after that turn's
/// end step began (then the return waits for the next turn's end step).
pub type FlickerformExiled = (ObjId, u32, Vec<(ObjId, u32)>, u32, bool);

/// Lane T's Light-Paws state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpTState {
    /// Flickerform: the cards waiting for "the beginning of the next end step".
    pub flickerform: Vec<FlickerformExiled>,
}

impl Game {
    pub(super) fn lpt_effect(&mut self, item: &StackItem, legal: &[bool], e: LpTEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpTEffect::ReturnFromGraveyards {
                artifacts_and_enchantments,
                creatures_only,
            } => {
                let players: Vec<PlayerId> = if artifacts_and_enchantments {
                    self.w4bugs_every_player()
                } else {
                    vec![p]
                };
                let mut auras = Vec::new();
                let mut others = Vec::new();
                for q in players {
                    for c in self.players[q].graveyard.clone() {
                        let d = self.def_of(c);
                        if d.aura || d.reanimating_aura {
                            auras.push(c);
                        } else if artifacts_and_enchantments && (d.types.artifact || d.types.enchantment) {
                            others.push(c);
                        }
                    }
                }
                if !creatures_only {
                    // Open the Vaults: under their owners' control (game/w4c_bugs8.rs).
                    others.extend(auras);
                    let all: Vec<(ObjId, PlayerId)> =
                        others.into_iter().map(|c| (c, self.obj(c).owner)).collect();
                    return self.w4c_bugs8_return_all(&all, Default::default(), &[]);
                }
                self.lpt_graveyard_permanents_enter(auras, others, Vec::new(), creatures_only);
            }
            LpTEffect::ReturnSlotsAttachedToEnchanted => {
                let host = self.obj(src).attached_to.filter(|&(x, z)| {
                    self.obj(src).zone == Zone::Battlefield
                        && self.obj(x).zone == Zone::Battlefield
                        && self.obj(x).zcc == z
                });
                let Some((host, zcc)) = host else {
                    return;
                };
                let mut entered = Vec::new();
                for n in 0..item.targets.len() {
                    let Some(c) = Game::slot_object(item, legal, n as u8) else {
                        continue;
                    };
                    if self.obj(c).zone != Zone::Graveyard {
                        continue;
                    }
                    if self.lpt_is_aura_card(c) {
                        if self.put_aura_attached(c, host, zcc, p) {
                            entered.push(c);
                        }
                        continue;
                    }
                    // An Equipment: it enters, then is attached if it can be (CR 301.5c).
                    self.move_to_under(c, p);
                    if self.obj(c).zone != Zone::Battlefield {
                        continue;
                    }
                    entered.push(c);
                    let ok = self.obj(host).zone == Zone::Battlefield
                        && self.obj(host).zcc == zcc
                        && self.types_of(host).creature
                        && !self.protected_from(host, c);
                    if ok {
                        self.obj_mut(c).attached_to = Some((host, zcc));
                    }
                }
                self.entered_together(&entered);
            }
            LpTEffect::ExileEnchantedWithAurasReturnAtEnd => self.lpt_flickerform_exile(src),
            LpTEffect::CountersAmountOnExtra => {
                if let Some(c) = item.extra {
                    if self.obj(c).zone == Zone::Battlefield && self.types_of(c).creature && item.amount > 0 {
                        self.add_counters(c, item.amount);
                    }
                }
            }
        }
    }

    /// An Aura card or permanent (by its card, or a bestowed one).
    fn lpt_is_aura_card(&self, a: ObjId) -> bool {
        let d = self.def_of(a);
        d.aura || d.reanimating_aura || self.obj(a).bestowed
    }

    /// What the Aura card `aura` could enter attached to for its owner (CR 303.4f), creatures only
    /// with `creatures_only` (Retether).
    pub(super) fn lpt_aura_hosts(&self, aura: ObjId, creatures_only: bool) -> Vec<ObjId> {
        let owner = self.obj(aura).owner;
        self.aura_hosts(aura, owner)
            .into_iter()
            .filter(|&x| !creatures_only || self.types_of(x).creature)
            .collect()
    }

    /// Retether and Open the Vaults once the cards are known: each Aura card still in a graveyard
    /// first gets the object it will enter attached to (`Decision::GraveyardAuraEntersAttachedTo`,
    /// asked of its owner, one at a time, from what's already on the battlefield; one that could
    /// enchant nothing stays in the graveyard), then `others` and the Auras enter under their
    /// owners' control together.
    pub(super) fn lpt_graveyard_permanents_enter(
        &mut self,
        mut auras: Vec<ObjId>,
        others: Vec<ObjId>,
        chosen: Vec<(ObjId, ObjId, u32)>,
        creatures_only: bool,
    ) {
        while !auras.is_empty() {
            let aura = auras.remove(0);
            if self.obj(aura).zone == Zone::Graveyard && !self.lpt_aura_hosts(aura, creatures_only).is_empty()
            {
                let owner = self.obj(aura).owner;
                self.ask(
                    owner,
                    Decision::GraveyardAuraEntersAttachedTo {
                        aura,
                        auras,
                        others,
                        chosen,
                        creatures_only,
                    },
                );
                return;
            }
        }
        let mut entered = Vec::new();
        for c in others {
            if self.obj(c).zone == Zone::Graveyard {
                let owner = self.obj(c).owner;
                self.move_to_under(c, owner);
                if self.obj(c).zone == Zone::Battlefield {
                    entered.push(c);
                }
            }
        }
        for (aura, to, zcc) in chosen {
            let owner = self.obj(aura).owner;
            if self.obj(aura).zone == Zone::Graveyard
                && (!creatures_only || self.types_of(to).creature)
                && self.put_aura_attached(aura, to, zcc, owner)
            {
                entered.push(aura);
            }
        }
        self.entered_together(&entered);
    }

    /// Flickerform: exile the creature `src` enchants, then every Aura attached to it, and remember
    /// the cards for the next end step.
    fn lpt_flickerform_exile(&mut self, src: ObjId) {
        if self.obj(src).zone != Zone::Battlefield {
            return;
        }
        let Some((c, z)) = self.obj(src).attached_to else {
            return;
        };
        if self.obj(c).zone != Zone::Battlefield || self.obj(c).zcc != z {
            return;
        }
        let auras: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&a| self.obj(a).attached_to == Some((c, z)) && self.lpt_is_aura_card(a))
            .collect();
        self.move_to(c, Zone::Exile);
        let mut exiled = Vec::new();
        for a in auras {
            if self.obj(a).zone == Zone::Battlefield {
                self.move_to(a, Zone::Exile);
            }
            if self.obj(a).zone == Zone::Exile && !self.is_token(a) {
                exiled.push((a, self.obj(a).zcc));
            }
        }
        if self.obj(c).zone == Zone::Exile && !self.is_token(c) {
            let late = matches!(self.step, Step::End | Step::Cleanup);
            let zcc = self.obj(c).zcc;
            self.lpt.flickerform.push((c, zcc, exiled, self.turn, late));
        }
    }

    /// At the beginning of the end step: Flickerform's creatures come back under their owners'
    /// control, then the Auras exiled with each come back attached to it (each that still can
    /// enchant it; the rest stay in exile).
    pub(super) fn lpt_flickerform_returns(&mut self) {
        if self.lpt.flickerform.is_empty() {
            return;
        }
        let turn = self.turn;
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lpt.flickerform)
            .into_iter()
            .partition(|e| e.3 < turn || (e.3 == turn && !e.4));
        self.lpt.flickerform = wait;
        for (c, zcc, auras, _, _) in due {
            if self.obj(c).zone != Zone::Exile || self.obj(c).zcc != zcc {
                continue;
            }
            let owner = self.obj(c).owner;
            self.move_to_under(c, owner);
            if self.obj(c).zone != Zone::Battlefield {
                continue; // "If you do"
            }
            let mut entered = vec![c];
            let cz = self.obj(c).zcc;
            for (a, az) in auras {
                if self.obj(a).zone == Zone::Exile && self.obj(a).zcc == az {
                    let q = self.obj(a).owner;
                    if self.put_aura_attached(a, c, cz, q) {
                        entered.push(a);
                    }
                }
            }
            self.entered_together(&entered);
        }
    }

    /// Heroic: "Whenever you cast a spell that targets this creature" for each permanent the cast
    /// spell `item` targets whose controller cast it (once per spell).
    pub(super) fn lpt_heroic(&mut self, item: &StackItem) {
        if item.kind != StackKind::Spell {
            return;
        }
        let mut seen = Vec::new();
        for &t in &item.targets {
            if let Chosen::Object(id, _) = t {
                let o = self.obj(id);
                if o.zone == Zone::Battlefield && o.controller == item.controller && !seen.contains(&id) {
                    seen.push(id);
                    if self
                        .def_of(id)
                        .triggers
                        .iter()
                        .any(|tr| tr.when == When::YouCastSpellTargetingThis)
                    {
                        self.fire_source(id, When::YouCastSpellTargetingThis);
                    }
                }
            }
        }
    }

    /// Sunbond: each Aura with `When::EnchantedControllerGainsLife` attached to a creature `p`
    /// controls triggers, controlled by `p`, with that creature as `extra` (`gain_life` then sets
    /// the amount).
    pub(super) fn lpt_enchanted_controller_gained_life(&mut self, p: PlayerId) {
        let auras: Vec<(ObjId, ObjId)> = self
            .battlefield
            .iter()
            .copied()
            .filter_map(|a| {
                let (c, z) = self.obj(a).attached_to?;
                let o = self.obj(c);
                (o.zone == Zone::Battlefield && o.zcc == z && o.controller == p && !self.lost_abilities(a))
                    .then_some((a, c))
            })
            .collect();
        for (a, c) in auras {
            let hits: Vec<usize> = self
                .def_of(a)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, tr)| tr.when == When::EnchantedControllerGainsLife)
                .map(|(n, _)| n)
                .collect();
            for n in hits {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(c),
                    ..Game::casting(a, p)
                });
            }
        }
    }

    /// Umbra Mystic: whether the Aura `a`, attached to `id`, has umbra armor because `id`'s
    /// controller controls a permanent with `ZonesExt::auras_have_umbra_armor`.
    pub(super) fn lpt_granted_umbra_armor(&self, a: ObjId, id: ObjId) -> bool {
        self.lpt_is_aura_card(a)
            && self
                .permanents(self.obj(id).controller)
                .any(|x| self.def_of(x).zones.auras_have_umbra_armor && !self.lost_abilities(x))
    }

    /// The Auras and Equipment attached to whatever `src` is attached to (`src` included); 0 when
    /// `src` isn't attached.
    pub(super) fn lpt_auras_and_equipment_on_host_of(&self, src: ObjId) -> usize {
        let Some((x, z)) = self.obj(src).attached_to.filter(|&(x, z)| self.obj(x).zcc == z) else {
            return 0;
        };
        self.battlefield
            .iter()
            .filter(|&&a| {
                self.obj(a).attached_to == Some((x, z))
                    && (self.lpt_is_aura_card(a) || self.def_of(a).subtypes.iter().any(|s| s == "Equipment"))
            })
            .count()
    }
}
