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
//!
//! The static cards carry an empty static so they're among `Game::static_sources`, which keeps the
//! checks cheap (as Kormus Bell).

use super::*;
use crate::effect::LpCEffect;

/// Lane C's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpCState {
    /// Ranger-Captain of Eos: per player, the turn they can't cast noncreature spells (0: none).
    pub noncreature_lock_turn: [u32; 2],
    /// Notion Thief: the players whose Notion Thief already replaced the draw being made (CR
    /// 614.5: a replacement effect doesn't apply twice to one event).
    pub thief_chain: Vec<PlayerId>,
    /// The turn whose draw step's first draw has been made (Notion Thief's exception).
    pub draw_step_first_turn: u32,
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
                let q = opponent(p);
                self.lp_c.noncreature_lock_turn[q] = self.turn;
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
        let q = opponent(p);
        if self.lp_c.thief_chain.contains(&q)
            || self.players[q].lost
            || !self
                .permanents(q)
                .any(|x| self.def_of(x).mana_ext.steals_opponents_extra_draws && !self.lost_abilities(x))
        {
            return false;
        }
        self.lp_c.thief_chain.push(q);
        self.draw_now(q);
        self.lp_c.thief_chain.pop();
        true
    }
}
