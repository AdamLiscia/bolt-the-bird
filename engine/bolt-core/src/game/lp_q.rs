//! Lane Q, Counter Proliferation (Atraxa, NL 102): the pieces its cards need. Reached only by these
//! cards' scripts (`Effect::LaneLpQ`), the `When::LpQ*` triggers they carry and the flags they set
//! (`CardDef::lp_q`, `Activated::lpq_remove_plus_counter_from_yours`), so no other card's behaviour
//! depends on them.
//!
//! - Primal Vigor (`LpQExt::doubles_all_tokens_and_creature_counters`): a factor of 2 per copy on
//!   the battlefield, anyone's, in `Game::token_doubling` (every player's tokens) and
//!   `Game::creature_counter_doubling` (+1/+1 counters on any creature).
//! - Master Biomancer and Custodi Soulbinders: the +1/+1 counters a creature enters with
//!   (`Game::lpq_enter_bonus`, added where Arwen's are), Master Biomancer's Mutant type
//!   (a lasting `TypeChange`).
//! - Fathom Mage: "Whenever a +1/+1 counter is put on this creature", once per counter
//!   (`When::LpQEachPlusCounterPutOnThis`, from `Game::plus_counters_on_your_creature`).
//! - Phyrexian Hydra and Sekki, Seasons' Guide: damage that would be dealt to them is prevented
//!   and replaced (`Game::lpq_damage_replaced`, in `deal_damage` beside Protean Hydra's).
//! - Predator Ooze: the creatures it dealt damage to this turn (`LpQState::damaged`) and
//!   `When::LpQCreatureDealtDamageByThisDies`.
//! - Reyhan, Last of the Abzan: `When::LpQYourCreatureWithPlusCountersDiesOrCommand`, for a death
//!   and for a commander put into the command zone from the battlefield.
//! - Bred for the Hunt: `When::LpQYourCreatureWithPlusCounterDealsCombatDamageToPlayer`.
//! - Corrupted Conscience: "Enchanted creature has infect." (`Game::lpq_enchanted_infect`).
//! - Darksteel Reactor: a state trigger (`When::LpQKindCountersAtLeast`, `Game::lpq_state_triggers`).
//! - Ajani Goldmane's Avatar: power and toughness equal to its controller's life total.
//! - Ghave, Guru of Spores: "Remove a +1/+1 counter from a creature you control" as a cost.
//! - The effects in `LpQEffect`: Ajani, the Greathearted's loyalty counters, Nykthos Paragon,
//!   Coalition Relic, Yisan, the Wanderer Bard.

use super::*;
use crate::effect::LpQEffect;

/// Lane Q's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpQState {
    /// Predator Ooze: (source, its zcc, the creature it dealt damage to, that creature's zcc, turn).
    pub damaged: Vec<(ObjId, u32, ObjId, u32, u32)>,
}

impl Game {
    pub(super) fn lpq_effect(&mut self, item: &StackItem, _legal: &[bool], e: LpQEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpQEffect::LoyaltyEachOtherPlaneswalker => {
                let walkers: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&w| w != src && self.types_of(w).planeswalker)
                    .collect();
                for w in walkers {
                    let n = self.doubling(p);
                    self.obj_mut(w).loyalty += n;
                    self.counters_placed(p, n);
                }
            }
            LpQEffect::CountersAmountEachYoursOnceEachTurn => {
                let turn = self.turn;
                if self.obj(src).once_each_turn == turn || item.amount <= 0 {
                    return;
                }
                self.obj_mut(src).once_each_turn = turn;
                let creatures: Vec<ObjId> = self.creatures(p).collect();
                for c in creatures {
                    self.add_counters(c, item.amount);
                }
            }
            LpQEffect::RemoveKindCountersAddAnyColor => {
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                let n = self.obj(src).kind_counters.max(0);
                self.obj_mut(src).kind_counters = 0;
                let m = ManaSource::of(&crate::Color::ALL);
                self.players[p].pool.extend(std::iter::repeat_n(m, n as usize));
            }
            LpQEffect::SearchCreatureMvKindCounters => {
                let n = self.obj(src).kind_counters.max(0) as u32;
                let d = Decision::Search {
                    what: SearchFor::CreatureMvExactly(n),
                    to: SearchTo::Battlefield { tapped: false },
                    left: 1,
                };
                self.ask(p, d);
            }
        }
    }

    /// Primal Vigor: 2 for each one on the battlefield (anyone's), else 1.
    pub(super) fn lpq_primal_vigor_doubling(&self) -> i32 {
        let n = self
            .battlefield
            .iter()
            .filter(|&&x| {
                self.def_of(x).lp_q.doubles_all_tokens_and_creature_counters && !self.lost_abilities(x)
            })
            .count();
        1 << n.min(4)
    }

    /// The additional +1/+1 counters creature `id` enters with under `p`'s control: Master
    /// Biomancer's (the power of each other one `p` controls; it also becomes a Mutant) and Custodi
    /// Soulbinders' own (the other creatures on the battlefield).
    pub(super) fn lpq_enter_bonus(&mut self, id: ObjId, p: PlayerId) -> i32 {
        if !self.types_of(id).creature {
            return 0;
        }
        let biomancers: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| x != id)
            .filter(|&x| {
                self.def_of(x).lp_q.others_enter_with_power_counters_as_mutant && !self.lost_abilities(x)
            })
            .collect();
        let mut n: i32 = biomancers.iter().map(|&x| self.power(x).max(0)).sum();
        if !biomancers.is_empty() {
            let change = TypeChange {
                turn: u32::MAX,
                subtypes: &["Mutant"],
                ..TypeChange::default()
            };
            self.add_type_change(id, change);
        }
        if self.def_of(id).lp_q.enters_with_other_creatures_counters {
            n += self
                .battlefield
                .iter()
                .filter(|&&x| x != id && self.types_of(x).creature)
                .count() as i32;
        }
        n
    }

    /// Fathom Mage: `n` +1/+1 counters were just put on `id`; its "Whenever a +1/+1 counter is put
    /// on this creature" triggers once for each.
    pub(super) fn lpq_plus_counters_put(&mut self, id: ObjId, n: i32) {
        let has = self
            .def_of(id)
            .triggers
            .iter()
            .any(|t| t.when == When::LpQEachPlusCounterPutOnThis);
        if !has {
            return;
        }
        for _ in 0..n.min(100) {
            self.fire_source(id, When::LpQEachPlusCounterPutOnThis);
        }
    }

    /// Phyrexian Hydra and Sekki: whether `amount` damage that would be dealt to `id` is prevented
    /// and replaced (-1/-1 counters; or +1/+1 counters removed and that many tokens).
    pub(super) fn lpq_damage_replaced(&mut self, id: ObjId, amount: i32) -> bool {
        if self.obj(id).zone != Zone::Battlefield || self.lost_abilities(id) {
            return false;
        }
        let ext = &self.def_of(id).lp_q;
        let (minus, tokens) = (
            ext.damage_becomes_minus_counters,
            ext.damage_removes_counters_makes_tokens,
        );
        let controller = self.obj(id).controller;
        if minus {
            let m = self.minus_counters_for(id, amount); // Vizier of Remedies
            self.obj_mut(id).counters -= m;
            self.counters_placed(controller, m);
            return true;
        }
        if let Some(def) = tokens {
            let removed = amount.min(self.obj(id).counters.max(0));
            self.obj_mut(id).counters -= removed;
            for _ in 0..amount.min(100) {
                self.create_token(controller, def);
            }
            return true;
        }
        false
    }

    /// Predator Ooze: `source` dealt damage to `victim`.
    pub(super) fn lpq_damage_dealt(&mut self, source: ObjId, victim: ObjId) {
        if !self.def_of(source).lp_q.tracks_creatures_damaged
            || self.obj(source).zone != Zone::Battlefield
            || !self.types_of(victim).creature
        {
            return;
        }
        let turn = self.turn;
        let entry = (source, self.obj(source).zcc, victim, self.obj(victim).zcc, turn);
        self.lpq.damaged.retain(|e| e.4 == turn);
        if !self.lpq.damaged.contains(&entry) {
            self.lpq.damaged.push(entry);
        }
    }

    /// Creature `id` died (`died`) or was put into the command zone from the battlefield, last
    /// controlled by `p`: Reyhan's trigger if it had +1/+1 counters, and (if it died) Predator
    /// Ooze's for each one that dealt it damage this turn.
    pub(super) fn lpq_died_or_command(&mut self, id: ObjId, p: PlayerId, died: bool) {
        if !self.types_of(id).creature {
            return;
        }
        let plus = self.obj(id).last_counters.0;
        if plus > 0 {
            let before = self.triggered.len();
            self.fire(p, When::LpQYourCreatureWithPlusCountersDiesOrCommand, Some(id));
            // Its own (Reyhan itself): a leaves-the-battlefield trigger looks back (CR 603.10a).
            let own: Vec<usize> = self
                .def_of(id)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| t.when == When::LpQYourCreatureWithPlusCountersDiesOrCommand)
                .map(|(n, _)| n)
                .collect();
            for n in own {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(id, p)
                });
            }
            for t in &mut self.triggered[before..] {
                t.extra = Some(id);
                t.amount = plus;
            }
        }
        if !died {
            return;
        }
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        let (hits, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lpq.damaged)
            .into_iter()
            .filter(|e| e.4 == turn)
            .partition(|e| e.2 == id && e.3 + 1 == zcc);
        self.lpq.damaged = keep;
        let mut sources: Vec<ObjId> = Vec::new();
        for (s, szcc, ..) in hits {
            if self.obj(s).zone == Zone::Battlefield && self.obj(s).zcc == szcc && !sources.contains(&s) {
                sources.push(s);
            }
        }
        for s in sources {
            self.fire_source(s, When::LpQCreatureDealtDamageByThisDies);
        }
    }

    /// Bred for the Hunt: each creature in `hit` (combat damage to a player) with a +1/+1 counter on
    /// it.
    pub(super) fn lpq_plus_counter_hits(&mut self, hit: &[(ObjId, i32)]) {
        for &(a, _) in hit {
            if self.obj(a).counters > 0 {
                let controller = self.obj(a).controller;
                let before = self.triggered.len();
                self.fire(
                    controller,
                    When::LpQYourCreatureWithPlusCounterDealsCombatDamageToPlayer,
                    None,
                );
                self.note_defending_player(before, a);
            }
        }
    }

    /// Corrupted Conscience: an Aura with "Enchanted creature has infect." is attached to `id`.
    pub(super) fn lpq_enchanted_infect(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return false;
        }
        let zcc = o.zcc;
        self.battlefield.iter().any(|&a| {
            self.def_of(a).lp_q.enchanted_has_infect
                && self.obj(a).attached_to == Some((id, zcc))
                && !self.lost_abilities(a)
        })
    }

    /// Darksteel Reactor's state trigger (CR 603.8): it triggers while it has N or more charge
    /// counters, unless that trigger is already waiting or on the stack.
    pub(super) fn lpq_state_triggers(&mut self) {
        let reactors: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                let n = self.def_of(x).lp_q.state_trigger_kind_counters;
                n > 0 && self.obj(x).kind_counters >= n && !self.lost_abilities(x)
            })
            .collect();
        for x in reactors {
            let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|t| t.when == When::LpQKindCountersAtLeast)
            else {
                continue;
            };
            let waiting = self
                .triggered
                .iter()
                .chain(self.items.iter())
                .any(|t| t.source == x && t.kind == StackKind::Trigger(n));
            if !waiting {
                self.fire_source(x, When::LpQKindCountersAtLeast);
            }
        }
    }
}
