//! Push 4 core, lane lastpower: "that creature" and "that spell" once it has left (CR 608.2h).
//!
//! A trigger on something entering or dealing damage has that object in a slot marked
//! `Filter::triggering`. It isn't a target, so the ability resolves without it too (CR 608.2b is only
//! about targets), and reads its power, toughness and controller as they last were. So it does when
//! the card is back as another object (CR 400.7): the slot's zone-change count says which one it was.
//!
//! What leaves is noted only in a game that has seen a card with one of these effects
//! ([`W4cLastpowerState::on`]), and only until the turn ends.
//!
//! What an ability reads off its own source is lane bugs39's.

use super::*;
use crate::effect::{G13Effect, GrowPcEffect, LpOEffect, LpPbEffect, LpPdEffect, MpPaEffect, MpPbEffect};

#[derive(Clone, Debug, Default)]
pub struct W4cLastpowerState {
    /// A card with one of the effects in `looks_up`, or Eshki, was in this game.
    pub on: bool,
    left: Vec<W4cLastpowerLeft>,
}

/// An object as it left the battlefield or the stack.
#[derive(Clone, Copy, Debug)]
struct W4cLastpowerLeft {
    turn: u32,
    id: ObjId,
    /// While it was that object.
    zcc: u32,
    from: Zone,
    power: i32,
    toughness: i32,
    controller: PlayerId,
}

/// "That creature", as it is or as it last was.
pub(super) struct W4cLastpowerThat {
    pub id: ObjId,
    /// It's still there, so something can still be done to it.
    pub here: bool,
    pub power: i32,
    pub toughness: i32,
    pub controller: PlayerId,
}

/// The effects that only need to know what "that creature" was.
fn looks_up(e: &Effect) -> bool {
    matches!(
        e,
        Effect::DrawIfPowerThreeElseTwoCounters(_)
            | Effect::DrawIfGreatestPower(_)
            | Effect::GainLifeEqualSlotToughness(_)
            | Effect::GainLifeSlotToughness(_)
            | Effect::GainLifeSlotPower(_)
            | Effect::LaneLpPb(LpPbEffect::G13(G13Effect::LoseLifeDifference { .. }))
    )
}

/// "It deals that much damage" to someone already known: the creature is only the source.
fn it_deals(e: &Effect) -> bool {
    matches!(
        e,
        Effect::SlotDealsDamageAmountToPlayer { .. }
            | Effect::LaneMpPa(MpPaEffect::SlotDealsAmountToEachOtherOpponent(_))
    )
}

/// "Its controller", for the object in a slot.
fn slots_controller(e: &Effect) -> bool {
    matches!(
        e,
        Effect::Mill {
            who: Who::ControllerOf(_),
            ..
        } | Effect::LaneLpPd(LpPdEffect::SourceToControllerOf(_))
    )
}

/// "Its controller", for the object in `StackItem::extra`.
fn asks_controller(e: &Effect) -> bool {
    matches!(
        e,
        Effect::ExtrasControllerMayDraw
            | Effect::ExtrasControllerSacrificesAmount
            | Effect::LaneLpO(LpOEffect::ExtraDealsOneToItsController)
            | Effect::MpPb(MpPbEffect::ExtraControllerMayDraw)
    )
}

/// Which object `StackItem::extra` was as `item` triggered, if [`Game::w4c_lastpower_about`] noted it.
/// (Lane lastknown doesn't note it again as the entry goes on the stack: `Game::w4lk_note_extra`.)
pub(super) fn extra_zcc(item: &StackItem) -> Option<u32> {
    if !item.targets.is_empty() {
        return None; // a real division
    }
    let bytes = <[u8; 4]>::try_from(item.division.as_slice());
    bytes.ok().map(u32::from_le_bytes)
}

impl Game {
    /// `id` is the `extra` of the triggers from `before` on. Those that ask for its controller remember
    /// which object it is (CR 400.7): its zone-change count, in the bytes of `StackItem::division`,
    /// which nothing else reads for them (they have no targets to divide anything among).
    pub(super) fn w4c_lastpower_about(&mut self, before: usize, id: ObjId) {
        if !self.w4c_lastpower.on || self.triggered.len() == before {
            return;
        }
        let o = self.obj(id);
        let zcc = if let Some(e) = self.w4lk_from(id) {
            // It deals damage after it left, whatever its card is now (game/w4c_lastknown.rs).
            e.zcc.checked_sub(1)
        } else if matches!(o.zone, Zone::Battlefield | Zone::Stack) {
            Some(o.zcc)
        } else {
            // It left already: it died, or was gone before it dealt damage.
            let mut left = self.w4c_lastpower.left.iter().rev();
            left.find(|l| l.id == id).map(|l| l.zcc)
        };
        let Some(zcc) = zcc else { return };
        for i in before..self.triggered.len() {
            let t = &self.triggered[i];
            let asks = t.extra == Some(id) && self.ability_of(t).effects.iter().any(asks_controller);
            if asks {
                self.triggered[i].division = zcc.to_le_bytes().to_vec();
            }
        }
    }

    /// Sets the gate for a card in the game (`Game::note_def_gates`).
    pub(super) fn w4c_lastpower_note_def(&mut self, def: usize) {
        if self.w4c_lastpower.on {
            return;
        }
        let d = &self.defs[def];
        self.w4c_lastpower.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers.iter().any(|t| {
                let that = t.ability.targets.iter().any(|f| f.triggering);
                t.ability.effects.iter().any(|e| {
                    (that && (looks_up(e) || slots_controller(e)))
                        || asks_controller(e)
                        || matches!(e, Effect::GrowPc(GrowPcEffect::EshkiCast))
                })
            })
        });
    }

    /// `id` is about to leave the zone `from`, the battlefield or the stack.
    pub(super) fn w4c_lastpower_leaves(&mut self, id: ObjId, from: Zone) {
        let turn = self.turn;
        let left = W4cLastpowerLeft {
            turn,
            id,
            zcc: self.obj(id).zcc,
            from,
            power: self.power(id),
            toughness: self.toughness(id),
            controller: self.obj(id).controller,
        };
        self.w4c_lastpower.left.retain(|l| l.turn == turn);
        self.w4c_lastpower.left.push(left);
    }

    /// Whether `item` resolves though nothing in its slots is legal: a trigger with no targets, only
    /// "that creature", that asks what it was or has it deal damage (CR 608.2b, 608.2h).
    pub(super) fn w4c_lastpower_resolves(&self, item: &StackItem) -> bool {
        if !matches!(item.kind, StackKind::Trigger(_)) {
            return false;
        }
        let a = self.ability_of(item);
        let on = self.w4c_lastpower.on;
        a.targets.iter().all(|f| f.triggering)
            && a.effects
                .iter()
                .any(|e| it_deals(e) || (on && (looks_up(e) || slots_controller(e))))
    }

    /// The object in `slot`: a target only while it's legal, "that creature" also once it has left.
    pub(super) fn w4c_lastpower_that(
        &self,
        item: &StackItem,
        legal: &[bool],
        slot: u8,
    ) -> Option<W4cLastpowerThat> {
        let Some(&Chosen::Object(id, zcc)) = item.targets.get(slot as usize) else {
            return None;
        };
        let o = self.obj(id);
        let now = |here| W4cLastpowerThat {
            id,
            here,
            power: self.power(id),
            toughness: self.toughness(id),
            controller: o.controller,
        };
        let filter = self.ability_of(item).targets.get(slot as usize);
        if !filter.is_some_and(|f| f.triggering) {
            return Game::slot_object(item, legal, slot).map(|_| now(true));
        }
        if o.zone == Zone::Battlefield && o.zcc == zcc {
            return Some(now(!self.phased_out_now(id)));
        }
        let mut left = self.w4c_lastpower.left.iter().rev();
        Some(
            match left.find(|l| l.id == id && l.zcc == zcc && l.from == Zone::Battlefield) {
                Some(l) => W4cLastpowerThat {
                    id,
                    here: false,
                    power: l.power,
                    toughness: l.toughness,
                    controller: l.controller,
                },
                None => W4cLastpowerThat {
                    id,
                    here: false,
                    power: o.last_power,
                    toughness: o.last_toughness,
                    controller: o.controller,
                },
            },
        )
    }

    /// The controller of `id`, or the last one it had once it has left (CR 608.2h). `zcc`: which
    /// object it was, if that's known.
    pub(super) fn w4c_lastpower_controller(&self, id: ObjId, zcc: Option<u32>) -> PlayerId {
        let o = self.obj(id);
        let that = |z: u32| zcc.is_none_or(|w| w == z);
        if matches!(o.zone, Zone::Battlefield | Zone::Stack) && that(o.zcc) {
            return o.controller;
        }
        let mut left = self.w4c_lastpower.left.iter().rev();
        if let Some(l) = left.find(|l| l.id == id && that(l.zcc)) {
            return l.controller;
        }
        // It left in an earlier turn: lane lastknown remembers it while something that waits names it.
        let mut last = self.w4c_dmgmod.last.iter().rev();
        last.find(|e| e.id == id && zcc.is_some_and(|z| e.zcc == z + 1))
            .map_or(o.controller, |e| e.controller)
    }

    /// "That creature's controller" for `slot`, once it has left (CR 608.2h). `None` for a target.
    pub(super) fn w4c_lastpower_slots_controller(&self, item: &StackItem, slot: u8) -> Option<PlayerId> {
        let f = self.ability_of(item).targets.get(slot as usize)?;
        match item.targets.get(slot as usize) {
            Some(&Chosen::Object(id, zcc)) if f.triggering => {
                Some(self.w4c_lastpower_controller(id, Some(zcc)))
            }
            _ => None,
        }
    }

    /// "That spell's power" for the spell `s` (Eshki, Temur's Roar): as it is on the stack, or as it
    /// last was there. A card in another zone has its printed power, not a face-down spell's 2.
    pub(super) fn w4c_lastpower_spell(&self, s: ObjId) -> i32 {
        let mut left = self.w4c_lastpower.left.iter().rev();
        match left.find(|l| l.id == s && l.from == Zone::Stack) {
            Some(l) if self.obj(s).zone != Zone::Stack => l.power,
            _ => self.power(s),
        }
    }
}
