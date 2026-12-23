//! Push 4 core, lane rest1: small pieces for the last parked cards, on top of the lanes sunburst
//! (mana spent), castx (X in a permanent's own enters abilities), targets, p3 and count3.
//!
//! - [`W4cRest1Ext::plus_counters_for_mana_spent`]: "enters with a number of +1/+1 counters on it
//!   equal to the amount of mana spent to cast it" (Kurbis).
//! - [`W4cRest1Effect::TappedTokenPerDesertMana`]: Cataclysmic Prospecting.
//! - [`W4cRest1Effect::DoublePlusCounters`]: Kinetic Ooze.
//! - [`W4cRest1Effect::TokenPerLoreCounter`], [`W4cRest1Effect::TargetFacesChoice`],
//!   [`W4cRest1Effect::DestroyCreaturesOf`] and [`W4cRest1Effect::OpponentsLosePowerDied`]:
//!   Genesis of the Daleks. What died this turn and the lore counters of a Saga that left are noted
//!   as they leave, by the lane's flags.
//!
//! - [`Game::w4c_rest1_create_xx`]: an X/X token that is that size as it enters (Profane Transfusion).
//!
//! The first two hooks in game.rs run only in a game with a card that has a [`W4cRest1Ext`], the third
//! only while such an X/X token is being created.

use super::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};
use super::w4c_p3::W4cP3Effect;
use super::*;

/// This lane's part of a card definition (in [`crate::card::SubsystemExt`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cRest1Ext {
    /// "Enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it."
    /// The card also sets lane sunburst's `counts_mana_spent`.
    pub plus_counters_for_mana_spent: bool,
    /// Creatures of this type that die are noted with their power
    /// ([`W4cRest1Effect::OpponentsLosePowerDied`]).
    pub notes_deaths_of: Option<&'static str>,
    /// This permanent's lore counters are noted as it leaves
    /// ([`W4cRest1Effect::TokenPerLoreCounter`]).
    pub notes_lore: bool,
}

/// This lane's effects ([`Effect::LaneW4cRest1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRest1Effect {
    /// "For each mana from a Desert spent to cast this spell, create a tapped `def` token." The card
    /// sets lane sunburst's `counts_desert_mana`.
    TappedTokenPerDesertMana { def: usize },
    /// Double the number of +1/+1 counters on each target from slot `from` on, if X is at least
    /// `min_x`.
    DoublePlusCounters { from: u8, min_x: u8 },
    /// "Create a `def` token for each lore counter on this" (as it last was, if it's gone).
    TokenPerLoreCounter { def: usize },
    /// "Target opponent faces a villainous choice": the player in the slot is the one lane p3's
    /// [`W4cP3Effect::Villainous`] asks.
    TargetFacesChoice { slot: u8, choice: &'static W4cP3Effect },
    /// "Destroy all [type] creatures", which die at once: each with the power it had before.
    DestroyCreaturesOf(&'static str),
    /// "Each of your opponents loses life equal to the total power of [type]s that died this turn."
    /// The card sets [`W4cRest1Ext::notes_deaths_of`].
    OpponentsLosePowerDied(&'static str),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cRest1State {
    /// Some object has been a card with `plus_counters_for_mana_spent`.
    pub enters: bool,
    /// Some object has been a card with `notes_deaths_of` or `notes_lore`.
    pub leaves: bool,
    /// The types whose deaths some card reads.
    types: Vec<&'static str>,
    /// (turn, type, power) of each such creature that died.
    died: Vec<(u32, &'static str, i32)>,
    /// The creatures being destroyed together, with their power before any left.
    together: Vec<(ObjId, i32)>,
    /// (permanent, its zone-change count on the battlefield, its lore counters as it left).
    lore: Vec<(ObjId, u32, u8)>,
    /// The token being created is this definition as an X/X, and that X.
    pub token_xx: Option<(usize, i32)>,
}

impl Game {
    /// Sets this lane's gates for card `def` and its back (`Game::note_def_gates`).
    pub(super) fn w4c_rest1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for e in std::iter::once(d)
            .chain(d.back.as_deref())
            .filter_map(|d| d.subsystems.w4c_rest1.as_deref())
        {
            let s = &mut self.w4c_rest1;
            s.enters |= e.plus_counters_for_mana_spent;
            s.leaves |= e.notes_deaths_of.is_some() || e.notes_lore;
            if let Some(sub) = e.notes_deaths_of {
                if !s.types.contains(&sub) {
                    s.types.push(sub);
                }
            }
        }
    }

    /// `id` is entering from `from`: the counters it enters with. A permanent that wasn't cast, and
    /// one that a copy of a spell became, had no mana spent on it.
    pub(super) fn w4c_rest1_entered(&mut self, id: ObjId, from: Zone) {
        let counts = |e: &W4cRest1Ext| e.plus_counters_for_mana_spent;
        let has = self
            .def_of(id)
            .subsystems
            .w4c_rest1
            .as_deref()
            .is_some_and(counts);
        if from != Zone::Stack || self.obj(id).face_down || !has {
            return;
        }
        let n = self.w4c_sunburst_spent_on(id, true).map_or(0, |e| e.total);
        if n > 0 {
            self.enter_add_counters(id, n as i32);
        }
    }

    /// `id` is leaving the battlefield for `to`, still as it was there.
    pub(super) fn w4c_rest1_leaving(&mut self, id: ObjId, to: Zone) {
        let turn = self.turn;
        if self
            .def_of(id)
            .subsystems
            .w4c_rest1
            .as_ref()
            .is_some_and(|e| e.notes_lore)
        {
            let (zcc, lore) = (self.obj(id).zcc, self.obj(id).lore);
            // Kept while a chapter ability of that object is on the stack (CR 400.7: one that came back
            // is another object).
            let items = &self.items;
            let waits = |z: u32| items.iter().any(|i| i.source == id && i.source_zcc == Some(z));
            self.w4c_rest1.lore.retain(|e| e.0 != id || waits(e.1));
            self.w4c_rest1.lore.push((id, zcc, lore));
        }
        if to != Zone::Graveyard || !self.types_of(id).creature {
            return; // CR 700.4: "dies"
        }
        self.w4c_rest1.died.retain(|e| e.0 == turn);
        for sub in self.w4c_rest1.types.clone() {
            if self.has_subtype(id, sub) {
                let before = self.w4c_rest1.together.iter().find(|e| e.0 == id).map(|e| e.1);
                let power = before.unwrap_or(self.obj(id).last_power);
                self.w4c_rest1.died.push((turn, sub, power));
            }
        }
    }

    /// `p` creates a `def` token as an X/X, X = `n`. It enters with that size, so "a creature with power 3
    /// or greater enters" sees it (Elemental Bond).
    pub(super) fn w4c_rest1_create_xx(&mut self, p: PlayerId, def: usize, n: i32) {
        self.w4c_rest1.token_xx = Some((def, n));
        self.create_token(p, def);
        self.w4c_rest1.token_xx = None;
    }

    /// `id` is on the battlefield, and nothing has triggered yet.
    pub(super) fn w4c_rest1_token_enters(&mut self, id: ObjId) {
        if let Some((def, n)) = self.w4c_rest1.token_xx {
            if self.is_token(id) && self.obj(id).def == def {
                self.obj_mut(id).copy_base_pt = Some((n, n));
            }
        }
    }

    /// `effect` is the next one of this resolution.
    fn w4c_rest1_queue(&mut self, effect: Effect) {
        let r = self.resolving.as_mut().expect("resolving");
        r.remaining.push_front(effect);
    }

    pub(super) fn w4c_rest1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cRest1Effect) {
        let p = item.controller;
        match e {
            W4cRest1Effect::TappedTokenPerDesertMana { def } => {
                let n = self.w4c_sunburst_spent_by(item).map_or(0, |e| e.desert);
                if n > 0 {
                    let make = W3cADo::TokensTapped { def };
                    self.w4c_rest1_queue(W3cAEffect::Run(W3cACount::Fixed(n as i32), make).effect());
                }
            }
            W4cRest1Effect::DoublePlusCounters { from, min_x } => {
                if item.x < min_x {
                    return;
                }
                let doubled: Vec<(ObjId, i32)> = (from..item.targets.len() as u8)
                    .filter_map(|slot| Game::slot_object(item, legal, slot))
                    .map(|c| (c, self.obj(c).counters))
                    .collect();
                for (c, n) in doubled {
                    if n > 0 {
                        self.add_counters(c, n); // CR 701.10e
                    }
                }
            }
            W4cRest1Effect::TokenPerLoreCounter { def } => {
                let o = self.obj(item.source);
                let here = o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc);
                let n = if here {
                    o.lore
                } else {
                    // The object it's from; one put on the stack only after that left: the last.
                    let mut left = self.w4c_rest1.lore.clone();
                    left.retain(|e| e.0 == item.source);
                    let own = left.iter().find(|e| item.source_zcc == Some(e.1));
                    own.or(left.last()).map_or(0, |e| e.2)
                };
                if n > 0 {
                    let make = W3cADo::Tokens {
                        who: W3cAWho::You,
                        def,
                    };
                    self.w4c_rest1_queue(W3cAEffect::Run(W3cACount::Fixed(i32::from(n)), make).effect());
                }
            }
            W4cRest1Effect::TargetFacesChoice { slot, choice } => {
                let who = self.players_for(item, legal, Who::TargetPlayer(slot));
                if let Some(&q) = who.first() {
                    let r = self.resolving.as_mut().expect("resolving");
                    r.item.about = Some(q); // "that player" for lane p3
                    self.w4c_rest1_queue(Effect::LaneW4cP3(*choice));
                }
            }
            W4cRest1Effect::DestroyCreaturesOf(sub) => {
                let all: Vec<(ObjId, i32)> = self
                    .battlefield
                    .iter()
                    .filter(|&&c| self.types_of(c).creature && self.has_subtype(c, sub))
                    .map(|&c| (c, self.power(c)))
                    .collect();
                self.w4c_rest1.together = all.clone();
                for (c, _) in all {
                    self.destroy(c);
                }
                self.w4c_rest1.together.clear();
            }
            W4cRest1Effect::OpponentsLosePowerDied(sub) => {
                let turn = self.turn;
                let total: i32 = self
                    .w4c_rest1
                    .died
                    .iter()
                    .filter(|e| e.0 == turn && e.1 == sub)
                    .map(|e| e.2)
                    .sum();
                if total > 0 {
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        self.lose_life(q, total);
                    }
                }
            }
        }
    }
}
