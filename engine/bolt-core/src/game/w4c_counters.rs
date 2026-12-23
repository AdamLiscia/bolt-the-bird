//! Push 4 lane "counters": counters, bonuses that grow, and what a few cards about them need.
//!
//! - `When::W4cCountersAnotherCreatureEnters`: "whenever another creature enters", anyone's, the
//!   creature in the item's `extra` (its power is read by last-known information once it left).
//! - `When::W4cCountersEntersWithX`: "when this enters, if X is N or more", X taken from the spell it
//!   was and kept in the item, so that it's still known once the permanent left (CR 608.2h).
//! - [`W4cCountersEffect::DistributeX`]: "distribute X +1/+1 counters among any number of" its
//!   targets, divided as the ability goes on the stack (CR 601.2d).
//! - `When::W4cCountersEnchantedDrawStep`: "at the beginning of the draw step of enchanted creature's
//!   controller" (that player is the active one).
//! - [`W4cCountersExt`]'s statics: an extra loyalty counter on your planeswalkers, double strike with
//!   enough Equipment, the size of the imprinted card, and counters that stay through zone changes.
//! - [`W4cCountersEffect::ImprintTarget`] and [`W4cCountersEffect::AttachAllEquipment`].
//!
//! The hooks wait for a flag in [`W4cCountersState`], set only by a card that uses them.

use super::*;

/// A card's static text, in `ManaExt::w4c_counters` (behind a reference: `CardDef` stays small).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cCountersExt {
    /// "Each planeswalker you control enters with an additional loyalty counter on it."
    pub extra_loyalty: bool,
    /// "This has double strike as long as N or more Equipment are attached to it." (0: no such text.)
    pub double_strike_with_equipment: u8,
    /// "This creature gets +X/+Y, where X is the exiled creature card's power and Y is its
    /// toughness", of the card [`W4cCountersEffect::ImprintTarget`] exiled.
    pub imprinted_size: bool,
    /// "Counters remain on this as it moves to any zone other than a player's hand or library."
    pub counters_remain: bool,
}

/// This lane's effects (`Effect::LaneW4cCounters`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCountersEffect {
    /// Distribute the item's X +1/+1 counters among its targets.
    DistributeX,
    /// Imprint: exile the target in this slot, "the exiled card" of the source.
    ImprintTarget(u8),
    /// "Attach all Equipment you control to this creature."
    AttachAllEquipment,
}

/// An imprinted card: the source and the card, each with its zone-change count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cImprint {
    pub source: (ObjId, u32),
    pub card: (ObjId, u32),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCountersState {
    /// Some object has been a card with one of the lane's entering triggers.
    pub enters: bool,
    /// ... with [`W4cCountersEffect::DistributeX`].
    pub distributes: bool,
    /// ... with `When::W4cCountersEnchantedDrawStep`.
    pub draw_step: bool,
    pub loyalty: bool,
    pub double_strike: bool,
    pub remain: bool,
    /// Filled only by [`W4cCountersEffect::ImprintTarget`].
    pub imprints: Vec<W4cImprint>,
}

/// The counters an object has, of every kind but loyalty and defense.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kept {
    counters: i32,
    stun: i32,
    incubation: i32,
    soul: i32,
    revival: i32,
    fellowship: i32,
    bait: i32,
    quest: i32,
    kind_counters: i32,
    slime: i32,
    time_counters: u8,
    shield_counters: u8,
    lore: u8,
    finality: bool,
    corpse_counter: bool,
    keyword_counters: Keywords,
}

impl Kept {
    fn of(o: &Object) -> Kept {
        Kept {
            counters: o.counters,
            stun: o.stun,
            incubation: o.incubation,
            soul: o.soul,
            revival: o.revival,
            fellowship: o.fellowship,
            bait: o.bait,
            quest: o.quest,
            kind_counters: o.kind_counters,
            slime: o.slime,
            time_counters: o.time_counters,
            shield_counters: o.shield_counters,
            lore: o.lore,
            finality: o.finality,
            corpse_counter: o.corpse_counter,
            keyword_counters: o.keyword_counters,
        }
    }

    fn put(self, o: &mut Object) {
        o.counters = self.counters;
        o.stun = self.stun;
        o.incubation = self.incubation;
        o.soul = self.soul;
        o.revival = self.revival;
        o.fellowship = self.fellowship;
        o.bait = self.bait;
        o.quest = self.quest;
        o.kind_counters = self.kind_counters;
        o.slime = self.slime;
        o.time_counters = self.time_counters;
        o.shield_counters = self.shield_counters;
        o.lore = self.lore;
        o.finality = self.finality;
        o.corpse_counter = self.corpse_counter;
        o.keyword_counters = self.keyword_counters;
    }
}

impl Game {
    /// Sets this lane's flags (called from `note_def_gates`).
    pub(super) fn w4c_counters_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let s = &mut self.w4c_counters;
        for t in &d.triggers {
            s.enters |= matches!(
                t.when,
                When::W4cCountersAnotherCreatureEnters | When::W4cCountersEntersWithX(_)
            );
            s.draw_step |= t.when == When::W4cCountersEnchantedDrawStep;
            s.distributes |= Game::w4c_counters_is_distribute(&t.ability);
        }
        if let Some(e) = d.mana_ext.w4c_counters {
            s.loyalty |= e.extra_loyalty;
            s.double_strike |= e.double_strike_with_equipment > 0;
            s.remain |= e.counters_remain;
        }
    }

    fn w4c_counters_is_distribute(a: &Ability) -> bool {
        a.effects
            .contains(&Effect::LaneW4cCounters(W4cCountersEffect::DistributeX))
    }

    // ---- triggers ----

    /// `id` just entered the battlefield.
    pub(super) fn w4c_counters_entered(&mut self, id: ObjId) {
        let x = self.obj(id).x;
        let creature = self.types_of(id).creature;
        for src in self.battlefield.clone() {
            if self.lost_abilities(src) {
                continue;
            }
            let whens: Vec<When> = self.def_of(src).triggers.iter().map(|t| t.when).collect();
            for (n, when) in whens.into_iter().enumerate() {
                let item = StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(src, self.obj(src).controller)
                };
                match when {
                    When::W4cCountersAnotherCreatureEnters if creature && src != id => {
                        self.triggered.push(StackItem {
                            extra: Some(id),
                            ..item
                        });
                    }
                    When::W4cCountersEntersWithX(least) if src == id && x >= least => {
                        self.triggered.push(StackItem { x, ..item });
                    }
                    _ => {}
                }
            }
        }
    }

    /// The draw step of player `p` began: Auras on creatures they control.
    pub(super) fn w4c_counters_draw_step(&mut self, p: PlayerId) {
        for src in self.battlefield.clone() {
            let Some((c, zcc)) = self.obj(src).attached_to else {
                continue;
            };
            let o = self.obj(c);
            if o.zcc != zcc || o.controller != p || !self.types_of(c).creature || self.lost_abilities(src) {
                continue;
            }
            for n in 0..self.def_of(src).triggers.len() {
                if self.def_of(src).triggers[n].when == When::W4cCountersEnchantedDrawStep {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(src, self.obj(src).controller)
                    });
                }
            }
        }
    }

    // ---- distributing ----

    /// The +1/+1 counters `item` distributes, if it does.
    pub(super) fn w4c_counters_distributed(&self, item: &StackItem) -> Option<u8> {
        (self.w4c_counters.distributes && Game::w4c_counters_is_distribute(self.ability_of(item)))
            .then_some(item.x)
    }

    // ---- statics ----

    /// The additional loyalty counters `id` enters with.
    pub(super) fn w4c_counters_loyalty(&self, id: ObjId) -> i32 {
        self.permanents(self.obj(id).controller)
            .filter(|&x| {
                self.def_of(x)
                    .mana_ext
                    .w4c_counters
                    .is_some_and(|e| e.extra_loyalty)
            })
            .filter(|&x| !self.lost_abilities(x))
            .count() as i32
    }

    /// `k` with double strike, if `id` has enough Equipment attached for its own ability.
    pub(super) fn w4c_counters_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        let least = self
            .def_of(id)
            .mana_ext
            .w4c_counters
            .map_or(0, |e| e.double_strike_with_equipment);
        if least == 0 || o.zone != Zone::Battlefield || self.lost_abilities(id) {
            return k;
        }
        let gear = self
            .battlefield
            .iter()
            .filter(|&&e| self.obj(e).attached_to == Some((id, o.zcc)) && self.has_subtype(e, "Equipment"))
            .count();
        if gear >= least as usize {
            k.with(Keywords::DOUBLE_STRIKE)
        } else {
            k
        }
    }

    /// +X/+Y of the creature card exiled with `id` (CR 107.1b: a negative number counts as 0 here).
    /// Nothing once that card left exile, or if it's no creature card (a crewed Vehicle).
    pub(super) fn w4c_counters_imprinted(&self, id: ObjId) -> (i32, i32) {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield
            || !self
                .def_of(id)
                .mana_ext
                .w4c_counters
                .is_some_and(|e| e.imprinted_size)
            || self.lost_abilities(id)
        {
            return (0, 0);
        }
        let mut sum = (0, 0);
        for m in &self.w4c_counters.imprints {
            let (c, zcc) = m.card;
            if m.source == (id, o.zcc)
                && self.obj(c).zcc == zcc
                && self.obj(c).zone == Zone::Exile
                && self.def_of(c).types.creature
            {
                let (p, t) = self.w4c_counters_card_pt(c);
                sum = (sum.0 + p.max(0), sum.1 + t.max(0));
            }
        }
        sum
    }

    /// The power and toughness of the card `c`, which isn't on the battlefield: what's printed, with
    /// what a `*` counts, which works in every zone (CR 208.2a, 604.3). "You" is its owner. "Gets +1/+0
    /// for each" doesn't count (CR 113.6).
    fn w4c_counters_card_pt(&self, c: ObjId) -> (i32, i32) {
        let (p, t) = self.base_pt(c);
        let p = p + self.w4c_scope_left_out(c);
        if !self.w4c_scope_has_star(c) {
            return (p, t); // `base_pt` has counted a `W3cAExt::cda`
        }
        let star = self.w4c_scope_star(c);
        let mut sum = (p + star.0, t + star.1);
        for s in &self.def_of(c).statics {
            if let (Scope::This, None, Some(scale)) = (s.scope, s.condition, s.scale) {
                let n = self.w4c_counters_star_count(scale, c);
                sum = (sum.0 + s.power * n, sum.1 + s.toughness * n);
            }
        }
        sum
    }

    /// The counts the live cards with a `*` keep as a static with a scale, for the card `c`.
    fn w4c_counters_star_count(&self, scale: Scale, c: ObjId) -> i32 {
        let p = self.obj(c).owner;
        let mine = |f: &dyn Fn(ObjId) -> bool| self.permanents(p).filter(|&x| f(x)).count();
        let n = match scale {
            Scale::PerCreatureYouControl => self.creatures(p).count(),
            Scale::PerArtifactYouControl => mine(&|x| self.types_of(x).artifact),
            Scale::PerLandYouControl => mine(&|x| self.types_of(x).land),
            Scale::PerYouControlSubtype(sub) => mine(&|x| self.has_subtype(x, sub)),
            Scale::PerColorAmongYourPermanents => (0..5)
                .filter(|&k| self.permanents(p).any(|x| self.colors_of(x)[k]))
                .count(),
            Scale::PerCardInAllHands => self.players.iter().map(|pl| pl.hand.len()).sum(),
            Scale::PerCardInAllGraveyards => self.players.iter().map(|pl| pl.graveyard.len()).sum(),
            Scale::PerCreatureCardInAllGraveyards => self.lpp_creature_cards_in_graveyards(),
            Scale::LpNCreatureCardsInAllGraveyards | Scale::LpNCrabsOozesHorrorsYouControl => {
                self.lpn_scale(scale, c)
            }
            Scale::LpPaInstantSorceryInYourGraveyard => {
                let cards = self.players[p].graveyard.iter().map(|&x| self.def_of(x).types);
                cards.filter(|t| t.instant || t.sorcery).count()
            }
            Scale::LpDkSpiritsOrEnchantmentsYouControl => self.lpdk_spirits_or_enchantments(c),
            _ => 0, // Sewer Nemesis: no player is chosen for it (CR 208.2a)
        };
        n as i32
    }

    // ---- counters that remain ----

    /// The counters `id`, about to change zones, keeps.
    pub(super) fn w4c_counters_kept(&self, id: ObjId) -> Option<Kept> {
        let remain = self
            .def_of(id)
            .mana_ext
            .w4c_counters
            .is_some_and(|e| e.counters_remain);
        (remain && !self.lost_abilities(id)).then(|| Kept::of(self.obj(id)))
    }

    /// Puts them back on `id`, now in its new zone.
    pub(super) fn w4c_counters_put_back(&mut self, id: ObjId, kept: Kept) {
        if !matches!(self.obj(id).zone, Zone::Hand | Zone::Library) {
            kept.put(self.obj_mut(id));
        }
    }

    // ---- effects ----

    pub(super) fn w4c_counters_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCountersEffect) {
        let src = item.source;
        match e {
            W4cCountersEffect::DistributeX => {
                for (i, &n) in item.division.iter().enumerate() {
                    if let Some(c) = Game::slot_object(item, legal, i as u8) {
                        self.add_counters(c, n as i32);
                    }
                }
            }
            W4cCountersEffect::ImprintTarget(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let source = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
                self.move_to(c, Zone::Exile);
                // The source left meanwhile, or it exiled itself: nothing to get bigger.
                if self.obj(c).zone == Zone::Exile
                    && self.obj(src).zone == Zone::Battlefield
                    && self.obj(src).zcc == source.1
                {
                    let card = (c, self.obj(c).zcc);
                    self.w4c_counters.imprints.push(W4cImprint { source, card });
                }
            }
            W4cCountersEffect::AttachAllEquipment => {
                let to = (src, self.obj(src).zcc);
                if item.source_zcc.is_some_and(|z| z != to.1) {
                    return; // it left and came back: a new object (CR 400.7)
                }
                let gear: Vec<ObjId> = self
                    .permanents(item.controller)
                    .filter(|&x| self.has_subtype(x, "Equipment"))
                    .filter(|&x| self.obj(x).attached_to != Some(to))
                    .filter(|&x| self.lpf_can_attach(x, src, item.controller))
                    .collect();
                for x in gear {
                    let o = self.obj_mut(x);
                    o.attached_to = Some(to);
                    o.enchanted_player = None;
                }
            }
        }
    }
}
