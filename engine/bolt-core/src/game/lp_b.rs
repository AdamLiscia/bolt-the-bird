//! Lane B (Sythis NL 2293, Y'shtola NL 1367, Baylen NL 427): the pieces these decks' cards need.
//! Reached only by these cards' scripts (`Effect::LaneLpB`) and their `CardDef::lp_b` flags, so no
//! other card's behaviour depends on them.
//!
//! - Bilbo's Gambit: "Gift a Treasure" (`LpBEffect::GiftToken`) and "players can't cast spells this
//!   turn" (`LpBEffect::NoSpellsThisTurn`).
//! - Champions from Beyond: X tokens from the source's X (`LpBEffect::CreateTokensSourceX`) and its
//!   full party pump of the attackers (`LpBEffect::PumpAttackers`).
//! - Containment Priest (`LpBExt::exiles_uncast_creatures`, read first thing in `move_to`), Linvala,
//!   Keeper of Silence (`LpBExt::opponents_creature_abilities_stopped`, in `activation_stopped`) and
//!   Gauntlets of Light (`LpBExt::enchanted_assigns_by_toughness`, in `combat_damage_amount`).

use super::*;
use crate::effect::LpBEffect;

/// Lane B's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpBState {
    /// Y'shtola Rhul: (turn, n): n additional end steps still to come this turn.
    pub extra_end_steps: (u32, u8),
    /// Y'shtola Rhul: the last turn an additional end step began (so the next end step that turn
    /// isn't "the first end step of the turn").
    pub extra_end_step_turn: u32,
    /// Secret Arcade has been on the battlefield this game, so `types_of` checks for one (it costs
    /// nothing in games without it).
    pub arcade_seen: bool,
}

impl Game {
    pub(super) fn lpb_effect(&mut self, item: &StackItem, legal: &[bool], e: LpBEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpBEffect::GiftToken(def) => {
                let Some(q) = self.effect_opponent(p, Effect::LaneLpB(e)) else {
                    return;
                };
                self.create_token(q, def);
                self.fire(p, When::YouGiveGift, None);
            }
            LpBEffect::NoSpellsThisTurn => {
                self.no_more_spells_turn = [self.turn; MAX_SEATS];
            }
            LpBEffect::PumpAttackers { power, toughness } => {
                let attackers: Vec<ObjId> = self
                    .combat
                    .as_ref()
                    .map(|c| c.attackers.clone())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|&a| {
                        let o = self.obj(a);
                        o.zone == Zone::Battlefield && o.controller == p && self.types_of(a).creature
                    })
                    .collect();
                for id in attackers {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power,
                        toughness,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            LpBEffect::CreateTokensSourceX(def) => {
                for _ in 0..self.obj(src).x {
                    self.create_token(p, def);
                }
            }
            LpBEffect::CreateTokenAttachSource(def) => {
                self.create_token(p, def);
                let made = self.last_created.first().copied();
                if let Some(tok) = made {
                    let on = |g: &Game, x: ObjId| g.obj(x).zone == Zone::Battlefield;
                    if on(self, src) && on(self, tok) && self.types_of(tok).creature {
                        let zcc = self.obj(tok).zcc;
                        self.obj_mut(src).attached_to = Some((tok, zcc));
                    }
                }
            }
            LpBEffect::AttachedDealsDamageEachOpponent(n) => {
                // The creature that had the ability as it triggered, there still or not (CR 113.7a).
                if let Some(c) = item.extra {
                    for q in self.opponents(p) {
                        self.deal_damage(c, Target::Player(q), n);
                    }
                }
            }
            LpBEffect::PumpSubtypeGrant {
                sub,
                power,
                toughness,
                keywords,
            } => {
                let ids: Vec<ObjId> = self.creatures(p).filter(|&c| self.has_subtype(c, sub)).collect();
                for id in ids {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power,
                        toughness,
                        keywords,
                        dies: None,
                    });
                }
            }
            LpBEffect::DamageEachOpponentFullParty { n, full } => {
                let amount = if self.lpb_full_party(p) { full } else { n };
                for q in self.opponents(p) {
                    self.deal_damage(src, Target::Player(q), amount);
                }
            }
            LpBEffect::CreateTokenIfCastFromHand(def) => {
                if self.obj(src).from_hand {
                    self.create_token(p, def);
                }
            }
            LpBEffect::ExtraEndStepIfFirst => {
                let turn = self.turn;
                if self.step == Step::End && self.lpb.extra_end_step_turn != turn {
                    let (t, n) = self.lpb.extra_end_steps;
                    let n = if t == turn { n } else { 0 };
                    self.lpb.extra_end_steps = (turn, n.saturating_add(1));
                }
            }
            LpBEffect::IncubateSpellManaValue(def) => {
                let x = item.extra.map_or(0, |s| {
                    self.stack_mana_cost(s).with_x(self.obj(s).x).mana_value() as i32
                });
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    if x > 0 && self.obj(t).zone == Zone::Battlefield {
                        self.add_counters(t, x);
                    }
                }
            }
            LpBEffect::DestroyNoRegenTokensPerManaValue { slot, def } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let mv = self.def_of(c).cost.mana_value();
                    self.run_effect(item, legal, Effect::DestroyNoRegen(slot));
                    for _ in 0..mv {
                        self.create_token(p, def);
                    }
                }
            }
            LpBEffect::CountersSlotSpellManaValue(slot) => {
                let mv = item.extra.map_or(0, |s| {
                    self.stack_mana_cost(s).with_x(self.obj(s).x).mana_value() as i32
                });
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if mv > 0 && self.obj(c).zone == Zone::Battlefield {
                        self.add_counters(c, mv);
                    }
                }
            }
            LpBEffect::SacrificeFoodToken => {
                let food = self.permanents(p).find(|&c| {
                    self.is_token(c) && self.has_subtype(c, "Food") && !self.cant_be_sacrificed(c)
                });
                if let Some(c) = food {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
            }
        }
    }

    /// Black Mage's Rod: "has 'Whenever you cast a noncreature spell, this creature deals 1 damage to
    /// each opponent.'" is the creature's ability, kept on the Equipment: each such trigger since
    /// `before` is about the creature it's on now, and there's none while it's on no creature.
    pub(super) fn lpb_attached_triggered(&mut self, before: usize) {
        let new = self.triggered.split_off(before);
        for mut t in new {
            let effects = &self.ability_of(&t).effects;
            let attached =
                |e: &Effect| matches!(e, Effect::LaneLpB(LpBEffect::AttachedDealsDamageEachOpponent(_)));
            if effects.iter().any(attached) {
                t.extra = self.lpb_attached_creature(t.source);
                if t.extra.is_none() {
                    continue;
                }
            }
            self.triggered.push(t);
        }
    }

    /// The creature `src` (an Equipment) is attached to, if it's still there.
    fn lpb_attached_creature(&self, src: ObjId) -> Option<ObjId> {
        if self.obj(src).zone != Zone::Battlefield {
            return None;
        }
        let (c, zcc) = self.obj(src).attached_to?;
        let o = self.obj(c);
        (o.zone == Zone::Battlefield && o.zcc == zcc && self.types_of(c).creature).then_some(c)
    }

    /// CR 700.8: `p` has a full party: among the creatures they control, a different one for each
    /// of Cleric, Rogue, Warrior and Wizard (a changeling may fill any one role).
    pub(super) fn lpb_full_party(&self, p: PlayerId) -> bool {
        const ROLES: [&str; 4] = ["Cleric", "Rogue", "Warrior", "Wizard"];
        // How many creatures fill each set of roles (a bit per role).
        let mut count = [0u8; 16];
        for c in self.creatures(p) {
            let mask = ROLES
                .iter()
                .enumerate()
                .filter(|(_, r)| self.has_subtype(c, r))
                .fold(0usize, |m, (i, _)| m | 1 << i);
            if mask != 0 {
                count[mask] = count[mask].saturating_add(1);
            }
        }
        fn fill(role: usize, count: &mut [u8; 16]) -> bool {
            if role == 4 {
                return true;
            }
            for mask in 1..16 {
                if mask & (1 << role) != 0 && count[mask] > 0 {
                    count[mask] -= 1;
                    let ok = fill(role + 1, count);
                    count[mask] += 1;
                    if ok {
                        return true;
                    }
                }
            }
            false
        }
        fill(0, &mut count)
    }

    /// Black Mage's Rod: an Equipment granting subtype `s` is attached to creature `id`.
    pub(super) fn lpb_equipped_subtype(&self, id: ObjId, s: &str) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.battlefield.iter().any(|&a| {
                self.def_of(a).lp_b.equipped_subtype == Some(s)
                    && self.obj(a).attached_to == Some((id, o.zcc))
                    && !self.lost_abilities(a)
            })
    }

    /// Secret Arcade: `id` (whose types so far are `t`) is a nonland permanent or a permanent spell
    /// whose controller controls a Secret Arcade with its door unlocked. Its abilities aren't
    /// checked for loss here: that check reads types, which would loop back.
    pub(super) fn lpb_arcade_enchantment(&self, id: ObjId, t: &Types) -> bool {
        let o = self.obj(id);
        let ours = match o.zone {
            Zone::Battlefield => !t.land,
            Zone::Stack => t.is_permanent(), // a permanent spell (it may not be listed yet)
            _ => false,
        };
        ours && self.battlefield.iter().any(|&x| {
            x != id
                && self.def_of(x).lp_b.your_permanents_are_enchantments
                && self.obj(x).controller == o.controller
                && self.door_applies(x, 0)
        })
    }

    /// Springleaf Parade: `id` is a creature token and `p` controls a Parade.
    pub(super) fn lpb_token_taps_any_color(&self, p: PlayerId, id: ObjId) -> bool {
        self.is_token(id)
            && self.types_of(id).creature
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_b.creature_tokens_tap_any_color && !self.lost_abilities(x))
    }

    /// Linvala, Keeper of Silence: `id` is a creature whose controller's opponent controls a
    /// Linvala (abilities intact).
    pub(super) fn lpb_activation_stopped(&self, id: ObjId) -> bool {
        let c = self.obj(id).controller;
        self.types_of(id).creature
            && self.battlefield.iter().any(|&x| {
                self.def_of(x).lp_b.opponents_creature_abilities_stopped
                    && self.obj(x).controller != c
                    && !self.lost_abilities(x)
            })
    }

    /// Containment Priest: `id`, about to be put onto the battlefield, is a nontoken creature card
    /// that isn't a resolving spell (it wasn't cast), while a Priest is on the battlefield.
    pub(super) fn lpb_contained(&self, id: ObjId) -> bool {
        self.obj(id).zone != Zone::Stack
            && !self.is_token(id)
            && self.def_of(id).types.creature
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_b.exiles_uncast_creatures && !self.lost_abilities(x))
    }

    /// Gauntlets of Light: an Aura with `enchanted_assigns_by_toughness` is attached to `a`.
    pub(super) fn lpb_assigns_by_toughness(&self, a: ObjId) -> bool {
        let zcc = self.obj(a).zcc;
        self.battlefield.iter().any(|&x| {
            self.obj(x).attached_to == Some((a, zcc))
                && self.def_of(x).lp_b.enchanted_assigns_by_toughness
                && !self.lost_abilities(x)
        })
    }

    /// Y'shtola Rhul: at the end of an end step, whether an additional end step comes next (and
    /// uses it up).
    pub(super) fn lpb_take_extra_end_step(&mut self) -> bool {
        let (turn, n) = self.lpb.extra_end_steps;
        if turn != self.turn || n == 0 {
            return false;
        }
        self.lpb.extra_end_steps = (turn, n - 1);
        self.lpb.extra_end_step_turn = turn;
        true
    }
}
