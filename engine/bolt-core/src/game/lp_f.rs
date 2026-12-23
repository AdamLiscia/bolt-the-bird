//! Lane F, Cloud Strife (NL 398, equipment voltron): the pieces its cards need. Reached only by
//! these cards' scripts (`Effect::LaneLpF`, `CardDef::lp_f`, and the lane F variants of `Scope`,
//! `Scale`, `StaticCondition`, `When`, `Reduction`, `TriggerDoubler` and `Filter`) and the
//! decisions they ask, so no other card's behaviour depends on them.
//!
//! - Equip costs (`Game::lpf_equip_cost`): an equip ability is an Equipment's sorcery-speed "attach
//!   to target creature" (`Game::lpf_is_equip`, what `equip()` scripts). Bureau Headmaster and
//!   Fighter Class make every equip ability cheaper, Cloud, Planet's Champion those that target it,
//!   Firion's token copies their own; Bruenor and Forge Anew make the first equip each turn free
//!   (the engine always takes the {0}); Puresteel Paladin's metalcraft makes them all {0}. Forge
//!   Anew also lets equip abilities be activated at instant speed during your turn.
//! - Spell costs: Equipment/Vehicle/Aura spells {1} less (`LpFExt::spell_discount_subtypes`),
//!   Excalibur's historic discount (`Reduction::LpFHistoricManaValue`).
//! - Attaching: `Game::lpf_can_attach` (an Equipment to a creature; an Aura to what it could
//!   enchant), Ardenn's "any number" and Inventory Management's "for each" as decisions, Akiri's
//!   unattach.

use super::*;
use crate::effect::LpFEffect;

/// Lane F's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpFState {
    /// Each player's equip activations: (turn, how many that turn) for the last turn they
    /// activated one ("the first equip ability you activate each turn").
    pub equips: Seats<(u32, u32)>,
    /// Turns each player has begun (Starting Town: "your first, second, or third turn").
    pub turns_begun: Seats<u32>,
    /// Firion's token copies, (token, zcc): their equip abilities cost {2} less, and they're
    /// sacrificed at the beginning of the next upkeep.
    pub firion_tokens: Vec<(ObjId, u32)>,
    /// The target of the equip ability being paid for (`Game::pay_activation`), if any.
    pub equip_target: Option<ObjId>,
    /// The last card that returned itself to the battlefield (Gryff's Boon): (card, its zone-change
    /// count as its ability went on the stack, the one it came back with).
    pub returned_itself: Option<(ObjId, u32, u32)>,
}

impl Game {
    pub(super) fn lpf_effect(&mut self, item: &StackItem, legal: &[bool], e: LpFEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpFEffect::AttachSlotToSource(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let o = self.obj(x);
                    if o.zone == Zone::Battlefield
                        && o.controller == p
                        && self.has_subtype(x, "Equipment")
                        && self.lpf_can_attach(x, src, p)
                    {
                        self.lpf_attach(x, src);
                    }
                }
            }
            LpFEffect::DrawPerEquippedAttacker => {
                let n = self.combat.as_ref().map_or(0, |c| {
                    c.attackers
                        .iter()
                        .filter(|&&a| self.obj(a).controller == p && self.lpf_equipped(a))
                        .count()
                });
                if n > 0 {
                    let draw = Effect::Draw {
                        who: Who::You,
                        n: n.min(255) as u8,
                    };
                    self.run_effect(item, legal, draw);
                }
            }
            LpFEffect::TwoTokensIfSourcePowerSevenOrMore { def } => {
                let power = if self.obj(src).zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                if power >= 7 {
                    let make = Effect::CreateToken {
                        who: Who::You,
                        def,
                        n: 2,
                    };
                    self.run_effect(item, legal, make);
                }
            }
            LpFEffect::UnattachEquipmentTapIndestructible => {
                if !self.lpf_unattach_options(p).is_empty() {
                    self.ask(p, Decision::LpFUnattach);
                }
            }
            LpFEffect::AttachAnyNumberToSlot(slot) => {
                let Some(&to) = item.targets.get(slot as usize) else {
                    return;
                };
                if !legal.get(slot as usize).copied().unwrap_or(false) {
                    return;
                }
                if !self.lpf_attach_any_options(p, to).is_empty() {
                    self.ask(p, Decision::LpFAttachAnyNumber { to });
                }
            }
            LpFEffect::AttachEachToYourCreature => {
                let all: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.has_subtype(x, "Aura") || self.has_subtype(x, "Equipment"))
                    .collect();
                self.lpf_attach_each_next(p, all);
            }
            LpFEffect::AttachSlotTo { what, to } => {
                if let (Some(x), Some(c)) = (
                    Game::slot_object(item, legal, what),
                    Game::slot_object(item, legal, to),
                ) {
                    self.lpf_attach_if_able(x, c, p);
                }
            }
            LpFEffect::CastFromHandFreeMvAtMostAmount => {
                let max_mv = item.amount.max(0) as u32;
                let cards: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| !self.types_of(c).land && self.def_of(c).cost.mana_value() <= max_mv)
                    .collect();
                if !cards.is_empty() {
                    for &c in &cards {
                        self.obj_mut(c).cast_free = true;
                    }
                    self.free_casts.extend(cards);
                    self.free_caster = p;
                    self.free_casts_one = true;
                }
            }
            LpFEffect::ReturnExtraToOwnersHand => {
                if let Some(x) = item.extra {
                    if self.obj(x).zone == Zone::Graveyard {
                        self.move_to(x, Zone::Hand);
                    }
                }
            }
            LpFEffect::ExileTopPlayableEquipmentFree => {
                let turn = self.turn;
                if let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let equipment = self.has_subtype(c, "Equipment");
                        let o = self.obj_mut(c);
                        o.playable = Some((p, turn)); // this turn
                        if equipment {
                            o.cast_free = true; // "without paying their mana costs"
                        }
                    }
                }
            }
            LpFEffect::MayPutEquipmentFromHand => {
                if !self.lpf_equipment_in_hand(p).is_empty() {
                    self.ask(p, Decision::LpFEquipmentFromHand);
                }
            }
            LpFEffect::FirionCopy => {
                let Some(x) = item.extra else {
                    return;
                };
                if let Some(t) = self.token_copy_of(p, x) {
                    let zcc = self.obj(t).zcc;
                    self.lpf.firion_tokens.push((t, zcc));
                }
            }
        }
    }

    /// The answers to lane F's decisions.
    pub(super) fn lpf_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        let mut v: Vec<Action> = match d {
            Decision::LpFUnattach => self.lpf_unattach_options(p),
            Decision::LpFAttachAnyNumber { to } => self.lpf_attach_any_options(p, *to),
            Decision::LpFAttachEach { what, .. } => self.lpf_attach_each_options(p, *what),
            Decision::LpFEquipmentFromHand => self.lpf_equipment_in_hand(p),
            _ => Vec::new(),
        }
        .into_iter()
        .map(Action::Pick)
        .collect();
        v.push(Action::No);
        v
    }

    /// A lane F decision answered.
    pub(super) fn lpf_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::LpFUnattach, Action::Pick(e)) => {
                if let Some((c, zcc)) = self.obj(e).attached_to {
                    self.obj_mut(e).attached_to = None;
                    if self.obj(c).zcc == zcc && self.obj(c).zone == Zone::Battlefield {
                        self.become_tapped(c);
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords: Keywords::INDESTRUCTIBLE,
                            dies: None,
                        });
                    }
                }
            }
            (Decision::LpFAttachAnyNumber { to }, Action::Pick(x)) => {
                match to {
                    Chosen::Object(t, _) => self.lpf_attach(x, t),
                    Chosen::Player(q) => {
                        let o = self.obj_mut(x);
                        o.attached_to = None;
                        o.enchanted_player = Some(q);
                    }
                }
                if !self.lpf_attach_any_options(p, to).is_empty() {
                    self.ask(p, Decision::LpFAttachAnyNumber { to });
                }
            }
            (Decision::LpFAttachEach { what, rest }, a) => {
                if let Action::Pick(c) = a {
                    self.lpf_attach(what, c);
                }
                self.lpf_attach_each_next(p, rest);
            }
            (Decision::LpFEquipmentFromHand, Action::Pick(c)) => self.move_to_under(c, p),
            _ => {} // No: nothing (more)
        }
    }

    /// Whether `id` has an Equipment attached to it.
    pub(super) fn lpf_equipped(&self, id: ObjId) -> bool {
        self.lpf_attached(id).any(|e| self.has_subtype(e, "Equipment"))
    }

    /// The permanents attached to `id` (Auras, Equipment, anyone's).
    fn lpf_attached(&self, id: ObjId) -> impl Iterator<Item = ObjId> + '_ {
        let zcc = self.obj(id).zcc;
        self.battlefield
            .iter()
            .copied()
            .filter(move |&x| self.obj(x).attached_to == Some((id, zcc)))
    }

    /// Halvar: an Aura or an Equipment is attached to `id`.
    pub(super) fn lpf_enchanted_or_equipped(&self, id: ObjId) -> bool {
        self.lpf_attached(id)
            .any(|x| self.has_subtype(x, "Aura") || self.has_subtype(x, "Equipment"))
    }

    /// `Scale::LpFEquipmentAttachedToIt`, `Scale::LpFAuraOrEquipmentAttachedToThis`.
    pub(super) fn lpf_scale(&self, sc: Scale, src: ObjId, id: ObjId) -> usize {
        match sc {
            Scale::LpFEquipmentAttachedToIt => self
                .lpf_attached(id)
                .filter(|&e| self.has_subtype(e, "Equipment"))
                .count(),
            Scale::LpFAuraOrEquipmentAttachedToThis => self
                .lpf_attached(src)
                .filter(|&x| self.has_subtype(x, "Aura") || self.has_subtype(x, "Equipment"))
                .count(),
            _ => 0,
        }
    }

    /// `Filter::lpf_attached_to_your_creature`: `x` is attached to a creature `p` controls.
    pub(super) fn lpf_target_ok(&self, p: PlayerId, x: ObjId) -> bool {
        self.obj(x).attached_to.is_some_and(|(c, zcc)| {
            let o = self.obj(c);
            o.zcc == zcc && o.zone == Zone::Battlefield && o.controller == p && self.types_of(c).creature
        })
    }

    /// Whether `x` (an Aura or Equipment) could be attached to `to` for `p` (CR 301.5c, 303.4d): an
    /// Equipment to a creature (not itself, not one with protection from it), an Aura to what it
    /// could enchant.
    pub(super) fn lpf_can_attach(&self, x: ObjId, to: ObjId, p: PlayerId) -> bool {
        let (ox, ot) = (self.obj(x), self.obj(to));
        if x == to || ox.zone != Zone::Battlefield || ot.zone != Zone::Battlefield {
            return false;
        }
        if self.has_subtype(x, "Equipment") {
            // An Equipment creature only with reconfigure.
            let creature =
                self.types_of(x).creature && (!self.lppa_reconfigured(x) || self.lost_abilities(x));
            return self.types_of(to).creature && !creature && !self.protected_from(to, x);
        }
        // "An Aura that's also a creature can't enchant anything." (CR 303.4d)
        self.has_subtype(x, "Aura") && !self.types_of(x).creature && self.could_enchant(x, to, p)
    }

    /// Whether the source of `item` is still what "attach this" means: the object the ability came
    /// from, not one that left and came back since (CR 400.7), or the one this ability itself put onto
    /// the battlefield (Gryff's Boon, CR 400.7j).
    fn lpf_attaching_source_there(&self, item: &StackItem) -> bool {
        self.still_same_source(item)
            || item.source_zcc.is_some_and(|was| {
                self.lpf.returned_itself == Some((item.source, was, self.obj(item.source).zcc))
            })
    }

    /// Attaches the source of `item` to `to`, if it's still there and may be attached.
    pub(super) fn lpf_attach_source(&mut self, item: &StackItem, to: ObjId) {
        if self.lpf_attaching_source_there(item) {
            self.lpf_attach_if_able(item.source, to, item.controller);
        }
    }

    /// Attaches `x` to `to` for `p` if it may be; otherwise it doesn't move (CR 701.3b). Whether it did.
    /// The one check for every effect that attaches an Equipment.
    pub(super) fn lpf_attach_if_able(&mut self, x: ObjId, to: ObjId, p: PlayerId) -> bool {
        let ok = self.lpf_can_attach(x, to, p);
        if ok {
            self.lpf_attach(x, to);
        }
        ok
    }

    fn lpf_attach(&mut self, x: ObjId, to: ObjId) {
        let zcc = self.obj(to).zcc;
        let o = self.obj_mut(x);
        o.attached_to = Some((to, zcc));
        o.enchanted_player = None;
    }

    /// Akiri: the Equipment attached to creatures `p` controls.
    fn lpf_unattach_options(&self, p: PlayerId) -> Vec<ObjId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&e| self.has_subtype(e, "Equipment"))
            .filter(|&e| {
                self.obj(e).attached_to.is_some_and(|(c, zcc)| {
                    let o = self.obj(c);
                    o.zcc == zcc && o.zone == Zone::Battlefield && o.controller == p
                })
            })
            .collect()
    }

    /// Ardenn: `p`'s Auras and Equipment that could be attached to `to` and aren't already.
    pub(super) fn lpf_attach_any_options(&self, p: PlayerId, to: Chosen) -> Vec<ObjId> {
        let mine: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.has_subtype(x, "Aura") || self.has_subtype(x, "Equipment"))
            .collect();
        match to {
            Chosen::Object(t, zcc) => {
                if self.obj(t).zcc != zcc || self.obj(t).zone != Zone::Battlefield {
                    return Vec::new();
                }
                mine.into_iter()
                    .filter(|&x| self.obj(x).attached_to != Some((t, zcc)) && self.lpf_can_attach(x, t, p))
                    .collect()
            }
            Chosen::Player(q) => mine
                .into_iter()
                .filter(|&x| {
                    let d = self.def_of(x);
                    d.aura
                        && self.obj(x).enchanted_player != Some(q)
                        && d.spell
                            .as_ref()
                            .and_then(|s| s.targets.first())
                            .is_some_and(|f| f.players && self.target_ok(f, p, Target::Player(q)))
                })
                .collect(),
        }
    }

    /// Inventory Management: the creatures `p` controls `what` could be attached to (not the one
    /// it's on).
    fn lpf_attach_each_options(&self, p: PlayerId, what: ObjId) -> Vec<ObjId> {
        let on = self.obj(what).attached_to.map(|(c, _)| c);
        self.creatures(p)
            .filter(|&c| Some(c) != on && self.lpf_can_attach(what, c, p))
            .collect()
    }

    /// Inventory Management: ask about the next of `rest` that has somewhere to go.
    fn lpf_attach_each_next(&mut self, p: PlayerId, mut rest: Vec<ObjId>) {
        while !rest.is_empty() {
            let what = rest.remove(0);
            let o = self.obj(what);
            if o.zone != Zone::Battlefield || o.controller != p {
                continue;
            }
            if !self.lpf_attach_each_options(p, what).is_empty() {
                self.ask(p, Decision::LpFAttachEach { what, rest });
                return;
            }
        }
    }

    /// Stoneforge Mystic: the Equipment cards in `p`'s hand.
    fn lpf_equipment_in_hand(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&c| self.has_subtype(c, "Equipment"))
            .collect()
    }

    /// Whether ability `a` of `src` is an equip ability: an Equipment's sorcery-speed "attach to
    /// target creature" (CR 702.6a), as `equip()` scripts it.
    pub(super) fn lpf_is_equip(&self, src: ObjId, a: &Activated) -> bool {
        a.sorcery
            && a.ability.targets.len() == 1
            && a.ability.effects == [Effect::Attach { slot: 0 }]
            && self.has_subtype(src, "Equipment")
    }

    /// Whether `p`'s next equip ability may be paid with {0} (Bruenor: the first each turn; Forge
    /// Anew: the first during each of your turns).
    fn lpf_free_equip(&self, p: PlayerId) -> bool {
        let (t, n) = self.lpf.equips[p];
        if t == self.turn && n > 0 {
            return false;
        }
        self.permanents(p).filter(|&x| !self.lost_abilities(x)).any(|x| {
            let f = &self.def_of(x).lp_f;
            f.first_equip_free_each_turn || (f.first_equip_free_your_turn && self.active == p)
        })
    }

    /// The cost of equip ability `a` of `src` for `p`, after lane F's changes (anything else's are
    /// already in `cost`): {0} if free (Bruenor, Forge Anew, Puresteel Paladin's metalcraft), else
    /// the generic part less the discounts. `target` is the creature it targets; `None`: the best
    /// one (Cloud, Planet's Champion's discount if `p` controls it), for offering the ability.
    pub(super) fn lpf_equip_cost(
        &self,
        p: PlayerId,
        src: ObjId,
        a: &Activated,
        mut cost: ManaCost,
        target: Option<ObjId>,
    ) -> ManaCost {
        if !self.lpf_is_equip(src, a) {
            return cost;
        }
        let artifacts = self.permanents(p).filter(|&x| self.types_of(x).artifact).count();
        let mine: Vec<ObjId> = self.permanents(p).filter(|&x| !self.lost_abilities(x)).collect();
        let metalcraft = artifacts >= 3 && mine.iter().any(|&x| self.def_of(x).lp_f.metalcraft_equip_zero);
        if metalcraft || self.lpf_free_equip(p) {
            return ManaCost::default();
        }
        let mut n: u32 = 0;
        for &x in &mine {
            let f = &self.def_of(x).lp_f;
            if f.equip_discount > 0
                && (f.equip_discount_class_level == 0 || self.class_level(x) >= f.equip_discount_class_level)
            {
                n += f.equip_discount as u32;
            }
        }
        let self_discount = |x: ObjId| -> u32 {
            if self.lost_abilities(x) {
                0
            } else {
                self.def_of(x).lp_f.equip_discount_targeting_self as u32
            }
        };
        n += match target {
            Some(t) => self_discount(t),
            None => self.creatures(p).map(self_discount).max().unwrap_or(0),
        };
        if self
            .lpf
            .firion_tokens
            .iter()
            .any(|&(t, z)| t == src && self.obj(src).zcc == z)
        {
            n += 2; // Firion's copy: "This Equipment's equip abilities cost {2} less"
        }
        cost.generic = cost.generic.saturating_sub(n.min(255) as u8);
        cost
    }

    /// Whether `p`'s equip costs depend on the target (`p` controls a creature with Cloud, Planet's
    /// Champion's "Equip abilities you activate that target [this] cost {2} less").
    pub(super) fn lpf_equip_cost_by_target(&self, p: PlayerId) -> bool {
        self.creatures(p)
            .any(|c| self.def_of(c).lp_f.equip_discount_targeting_self > 0 && !self.lost_abilities(c))
    }

    /// An equip ability of `src` was paid for by `p` (the first each turn is counted).
    pub(super) fn lpf_equip_paid(&mut self, p: PlayerId, src: ObjId, a: &Activated) {
        if self.lpf_is_equip(src, a) {
            let (t, n) = self.lpf.equips[p];
            self.lpf.equips[p] = (self.turn, if t == self.turn { n + 1 } else { 1 });
        }
    }

    /// Forge Anew: during `p`'s turn, `p`'s equip abilities may be activated at instant speed.
    pub(super) fn lpf_instant_equip(&self, p: PlayerId, src: ObjId, a: &Activated) -> bool {
        p == self.active
            && self.lpf_is_equip(src, a)
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_f.instant_equip_your_turn && !self.lost_abilities(x))
    }

    /// Bureau Headmaster, Cid, Danitha: {1} less from permanent `x` for spell `c` with one of its
    /// subtypes (read in `Game::mana_ext_discount`'s loop over the caster's permanents).
    pub(super) fn lpf_spell_discount_from(&self, x: ObjId, c: ObjId, omen: bool) -> usize {
        if omen {
            return 0; // an adventure or Omen half doesn't have the permanent's subtypes
        }
        let subs = self.def_of(x).lp_f.spell_discount_subtypes;
        usize::from(subs.iter().any(|s| self.has_base_subtype(c, s)))
    }

    /// Excalibur: the total mana value of the historic permanents `p` controls (artifacts,
    /// legendaries and Sagas).
    pub(super) fn lpf_historic_mana_value(&self, p: PlayerId) -> u32 {
        self.permanents(p)
            .filter(|&x| {
                let t = self.types_of(x);
                t.artifact || t.legendary || self.has_subtype(x, "Saga")
            })
            .map(|x| self.def_of(x).cost.mana_value())
            .sum()
    }

    /// Codsworth: the ward costs `id` has as a commander of a player with "Commanders you control
    /// have ward {N}".
    pub(super) fn lpf_granted_ward(&self, id: ObjId) -> Vec<ManaCost> {
        if !self.is_commander(id) {
            return Vec::new();
        }
        let p = self.obj(id).controller;
        self.permanents(p)
            .filter(|&x| self.def_of(x).lp_f.commanders_ward > 0 && !self.lost_abilities(x))
            .map(|x| ManaCost {
                generic: self.def_of(x).lp_f.commanders_ward,
                ..ManaCost::default()
            })
            .collect()
    }

    /// Codsworth's mana: only for Aura and/or Equipment spells.
    pub(super) fn lpf_mana_may_pay(&self, src: ObjId, spell: PayFor) -> bool {
        !self.def_of(src).lp_f.mana_only_aura_equipment
            || matches!(spell, PayFor::Spell(c)
                if self.has_base_subtype(c, "Aura") || self.has_base_subtype(c, "Equipment"))
    }

    /// Starting Town: it enters tapped unless it's `p`'s first, second, or third turn.
    pub(super) fn lpf_enters_tapped(&self, id: ObjId, p: PlayerId) -> bool {
        self.def_of(id).lp_f.enters_tapped_after_third_turn
            && !(self.active == p && self.lpf.turns_begun[p] <= 3)
    }

    pub(super) fn lpf_turn_began(&mut self, p: PlayerId) {
        self.lpf.turns_begun[p] += 1;
    }

    /// At the beginning of each upkeep: Firion's token copies made before it are sacrificed.
    pub(super) fn lpf_upkeep(&mut self) {
        for (t, zcc) in std::mem::take(&mut self.lpf.firion_tokens) {
            let o = self.obj(t);
            if o.zcc == zcc && o.zone == Zone::Battlefield && !self.cant_be_sacrificed(t) {
                let c = o.controller;
                self.move_to(t, Zone::Graveyard);
                self.sacrificed(t, c);
            }
        }
    }

    /// Nahiri: "Whenever an equipped creature you control attacks", for attacker `c`.
    pub(super) fn lpf_creature_attacks(&mut self, c: ObjId) {
        if self.lpf_equipped(c) {
            let before = self.triggered.len();
            self.fire(self.obj(c).controller, When::LpFEquippedYouControlAttacks, None);
            for t in &mut self.triggered[before..] {
                t.extra = Some(c);
            }
        }
    }

    /// Sword of the Realms: Equipment `e` was attached to `died` as it died.
    pub(super) fn lpf_equipped_died(&mut self, e: ObjId, died: ObjId) {
        let before = self.triggered.len();
        self.fire_source(e, When::LpFEquippedDies);
        for t in &mut self.triggered[before..] {
            t.extra = Some(died);
        }
    }

    /// Firion: a nontoken Equipment `id` entered under `p`'s control.
    pub(super) fn lpf_equipment_entered(&mut self, p: PlayerId, id: ObjId) {
        if self.has_subtype(id, "Equipment") && !self.is_token(id) {
            let before = self.triggered.len();
            self.fire(p, When::LpFNontokenEquipmentYouControlEnters, None);
            for t in &mut self.triggered[before..] {
                t.extra = Some(id);
            }
        }
    }

    /// Akiri: an equipped creature among `attackers` attacks a player (not a planeswalker).
    pub(super) fn lpf_attacks_player_with_equipped(&self, attackers: &[ObjId]) -> bool {
        let at_walker: Vec<ObjId> = self.combat.as_ref().map_or(Vec::new(), |c| {
            c.at_planeswalker.iter().map(|&(a, _)| a).collect()
        });
        attackers
            .iter()
            .any(|&a| !at_walker.contains(&a) && self.lpf_equipped(a))
    }
}
