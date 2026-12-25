//! Lane C, Dakkon Blackblade (NL 475): the pieces its cards need. Each is reached only through
//! these cards' effects (`Effect::LaneLpC`) or their own `ManaExt` flags, so no other card's
//! behaviour depends on them.
//!
//! - Delay: counter a spell and exile it suspended with time counters
//!   (`LpCEffect::CounterExileSuspended`); the upkeep's existing suspend step does the rest.
//! - Ranger-Captain of Eos: "Your opponents can't cast noncreature spells this turn"
//!   (`LpCEffect::OpponentsCantCastNoncreatureThisTurn`, checked in `cast_modes`).
//! - Sevinne's Reclamation: "If this spell was cast from a graveyard, you may copy this spell"
//!   (`LpCEffect::MayIfCastFromGraveyard`, `LpCEffect::CopyThisSpell`).
//! - Back to Basics (`ManaExt::nonbasic_lands_dont_untap`): in the active player's untap step only.
//! - Cursed Totem (`ManaExt::stops_creature_abilities`): in `activation_stopped`, mana abilities
//!   included.
//! - Dress Down (`ManaExt::creatures_lose_all_abilities`): in `lost_abilities`, for creatures.
//! - Notion Thief (`ManaExt::steals_opponents_extra_draws`): a draw replacement in `draw_now`.
//! - March of Swirling Mist (`ManaExt::exile_blue_cards_for_two_less`): as it's cast, the caster
//!   picks blue cards from their hand one at a time (`Decision::ExileBlueCardsForCost`), {2} less
//!   each; they're exiled as the cast finishes (where delve's cards are). Its X choices count every
//!   blue card it could exile.
//!
//! The static cards carry an empty static so they're among `Game::static_sources`, which keeps the
//! checks cheap (as Kormus Bell).

use super::*;
use crate::effect::LpCEffect;

/// Lane C's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpCState {
    /// Ranger-Captain of Eos: per player, the turn they can't cast noncreature spells (0: none).
    pub noncreature_lock_turn: Seats<u32>,
    /// Notion Thief: the players whose Notion Thief already replaced the draw being made (CR
    /// 614.5: a replacement effect doesn't apply twice to one event).
    pub thief_chain: Vec<PlayerId>,
    /// The turn whose draw step's first draw has been made (Notion Thief's exception).
    pub draw_step_first_turn: u32,
    /// March of Swirling Mist: (the spell being cast, the blue cards from its caster's hand to
    /// exile as its additional cost), until the cast finishes.
    pub exiled_blue: Vec<(ObjId, Vec<ObjId>)>,
}

impl Game {
    pub(super) fn lpc_effect(&mut self, item: &StackItem, legal: &[bool], e: LpCEffect) {
        let p = item.controller;
        match e {
            LpCEffect::CounterExileSuspended { slot, time_counters } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(pos) = self
                    .items
                    .iter()
                    .position(|i| i.kind == StackKind::Spell && i.source == id)
                else {
                    return;
                };
                if self.uncounterable(id) {
                    return;
                }
                self.items.remove(pos);
                self.move_to(id, Zone::Exile);
                if self.obj(id).zone == Zone::Exile {
                    // Time counters on a card in exile make it suspended (CR 702.62).
                    self.obj_mut(id).time_counters = time_counters;
                }
            }
            LpCEffect::OpponentsCantCastNoncreatureThisTurn => {
                for q in self.opponents(p) {
                    self.lp_c.noncreature_lock_turn[q] = self.turn;
                }
            }
            LpCEffect::MayIfCastFromGraveyard => {
                if item.kind == StackKind::Spell && self.obj(item.source).graveyard_origin {
                    self.ask(p, Decision::May);
                } else if let Some(r) = self.resolving.as_mut() {
                    r.remaining.clear();
                }
            }
            LpCEffect::CopyThisSpell => {
                self.pending_copies.push(StackItem {
                    kind: StackKind::SpellCopy,
                    ..item.clone()
                });
                self.copied_or_cast_instant_sorcery(p, item.source);
            }
        }
    }

    /// Ranger-Captain of Eos: `p` can't cast noncreature spells this turn.
    pub(super) fn lpc_noncreature_locked(&self, p: PlayerId) -> bool {
        self.turn > 0 && self.lp_c.noncreature_lock_turn[p] == self.turn
    }

    /// Back to Basics: `id` is a nonbasic land, so it doesn't untap in its controller's untap step.
    pub(super) fn lpc_nonbasic_land_stays_tapped(&self, id: ObjId) -> bool {
        self.static_sources
            .iter()
            .any(|&x| self.def_of(x).mana_ext.nonbasic_lands_dont_untap && !self.lost_abilities(x))
            && {
                let t = self.types_of(id);
                t.land && !t.basic
            }
    }

    /// Cursed Totem: activated abilities of creatures can't be activated.
    pub(super) fn lpc_creature_abilities_stopped(&self) -> bool {
        self.static_sources
            .iter()
            .any(|&x| self.def_of(x).mana_ext.stops_creature_abilities && !self.lost_abilities(x))
    }

    /// Dress Down: `id` (on the battlefield) is a creature, so it loses all abilities. Its
    /// creature-ness is read from its printed types and the effects that animate it, not
    /// `types_of` (which asks `lost_abilities`).
    pub(super) fn lpc_dressed_down(&self, id: ObjId) -> bool {
        if !self
            .static_sources
            .iter()
            .any(|&x| self.def_of(x).mana_ext.creatures_lose_all_abilities)
        {
            return false;
        }
        let o = self.obj(id);
        let turn = self.turn;
        !o.bestowed
            && (self.def_of(id).types.creature
                || o.animated.is_some()
                || o.eot_creature.is_some_and(|e| e.0 == turn)
                || self.type_changes(id).any(|c| c.creature))
    }

    /// Notion Thief: `p` would draw a card. Unless it's the first draw of `p`'s draw step, an
    /// opponent's Notion Thief makes `p` skip it and its controller draws instead (returns true).
    pub(super) fn lpc_thief_takes_draw(&mut self, p: PlayerId) -> bool {
        let first_in_draw_step = self.in_draw_step_draw
            && self.step == Step::Draw
            && self.active == p
            && self.lp_c.draw_step_first_turn != self.turn;
        if first_in_draw_step {
            self.lp_c.draw_step_first_turn = self.turn;
            return false;
        }
        // Several opponents with a Notion Thief: the drawing player's choice when it was asked
        // (`Decision::MaNotionThief`, game/mp_ma.rs); else the first in turn order (approximation
        // left for draws outside a resolution and the draw step).
        let picked = self
            .mpma
            .thief_pick
            .take()
            .filter(|q| self.opponents(p).any(|o| o == *q));
        let Some(q) = picked.or_else(|| {
            self.opponents(p).find(|&q| {
                !self.lp_c.thief_chain.contains(&q)
                    && !self.players[q].lost
                    && self.permanents(q).any(|x| {
                        self.def_of(x).mana_ext.steals_opponents_extra_draws && !self.lost_abilities(x)
                    })
            })
        }) else {
            return false;
        };
        self.lp_c.thief_chain.push(q);
        self.draw_now(q);
        self.lp_c.thief_chain.pop();
        true
    }

    /// March of Swirling Mist: the blue cards in `p`'s hand other than `card` (another color's
    /// March, game/w5c_meta4.rs: that color's).
    fn lpc_blue_in_hand(&self, p: PlayerId, card: ObjId) -> Vec<ObjId> {
        let k = self.def_of(card).lp_pb.w5c_meta4.march_color.unwrap_or(1) as usize;
        self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&x| x != card && self.colors_of(x)[k])
            .collect()
    }

    /// The most generic mana exiling blue cards could pay for `card` (two per blue card in hand):
    /// for pricing its cast choices.
    pub(super) fn lpc_blue_discount_available(&self, p: PlayerId, card: ObjId) -> u8 {
        let def = self.def_of(card);
        let march = def.mana_ext.exile_blue_cards_for_two_less || def.lp_pb.w5c_meta4.march_color.is_some();
        if !march || self.obj(card).zone != Zone::Hand {
            return 0;
        }
        (self.lpc_blue_in_hand(p, card).len() * 2).min(255) as u8
    }

    /// The generic mana the blue cards chosen for `card`'s cast pay.
    pub(super) fn lpc_exiled_blue_discount(&self, card: ObjId) -> u8 {
        self.lp_c
            .exiled_blue
            .iter()
            .find(|e| e.0 == card)
            .map_or(0, |e| (e.1.len() * 2).min(255) as u8)
    }

    /// As `card` is cast: offer to exile blue cards when it has the cost and some generic mana to
    /// pay (returns true: asked).
    pub(super) fn lpc_offer_exile_blue(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        if self.lpc_blue_discount_available(p, card) == 0 {
            return false;
        }
        self.lp_c.exiled_blue.retain(|e| e.0 != card);
        let chosen = Vec::new();
        if self.lpc_exile_blue_answers(p, card, mode, &chosen) == [Action::No] {
            return false;
        }
        self.ask(p, Decision::ExileBlueCardsForCost { card, mode, chosen });
        true
    }

    /// The answers to `Decision::ExileBlueCardsForCost`: another blue card while it still saves
    /// generic mana, and stopping once the rest can be paid.
    pub(super) fn lpc_exile_blue_answers(
        &self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        chosen: &[ObjId],
    ) -> Vec<Action> {
        let mut cost = self.spell_cost(p, card, mode, &[]);
        cost.generic = cost.generic.saturating_sub((chosen.len() * 2).min(255) as u8);
        let saves = cost.generic > 0;
        let cost = self.w5cm4_floor(cost); // Trinisphere after the discount (game/w5c_meta4.rs)
        let mut v: Vec<Action> = Vec::new();
        if saves {
            v.extend(
                self.lpc_blue_in_hand(p, card)
                    .into_iter()
                    .filter(|x| !chosen.contains(x))
                    .map(Action::Pick),
            );
        }
        if v.is_empty() || self.can_pay_for(p, &cost, None, pay_for_spell(card, mode.mode)) {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn lpc_exile_blue_answered(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        mut chosen: Vec<ObjId>,
        a: Action,
    ) {
        if let Action::Pick(x) = a {
            chosen.push(x);
            if self.lpc_exile_blue_answers(p, card, mode, &chosen) != [Action::No] {
                self.ask(p, Decision::ExileBlueCardsForCost { card, mode, chosen });
                return;
            }
        }
        self.lp_c.exiled_blue.push((card, chosen));
        self.cast_now(p, card, mode);
    }

    /// The cast of `card` finished: exile the blue cards chosen for it.
    pub(super) fn lpc_exile_chosen_blue(&mut self, card: ObjId) {
        let Some(i) = self.lp_c.exiled_blue.iter().position(|e| e.0 == card) else {
            return;
        };
        let (_, cards) = self.lp_c.exiled_blue.remove(i);
        for x in cards {
            if self.obj(x).zone == Zone::Hand {
                self.move_to(x, Zone::Exile);
            }
        }
    }
}
