//! Push 5 core, round 2, lane ctrs: counter pieces for parked post-rotation Standard and Commander
//! precon cards (`[needs:counters]`). Nothing here is read by a card that doesn't opt in
//! (`W5cCtrsExt`, `Effect::LaneW5cCtrs`, `When::LaneW5cCtrs`, `Scope::W5cCtrs`,
//! `StaticCondition::W5cCtrs`, `Condition::W5cCtrs`), so no existing card or game changes; every
//! choice is the player's, through what already exists (targets, `MayPay`, `Reflexive`, optional
//! triggers).
//!
//! Counters of every kind are core lane H's (game/w3c_h.rs): `Game::w3ch_counters` lists them,
//! `Game::w3ch_put` puts them (with the usual replacements and triggers), and a permanent's
//! counters as it last existed on the battlefield are lane H's memory (`W3cHState::last`, kept
//! only while lane H's hooks are on: a card that reads it sets `LpPbExt::w3c_h.on`).
//!
//! - **"Put its counters on" something** ([`W5cCtrsEffect::PutCountersOf`]): every kind it had as
//!   it last existed (CR 608.2h), put by the ability's controller, onto a target or this permanent.
//!   With the triggers [`W5cCtrsWhen::AnotherCreatureYouControlDiesWithCounters`] ("whenever
//!   another creature you control dies, if it had counters on it") and
//!   [`W5cCtrsWhen::ThisDiesWithCounters`] ("when this creature dies, if it had counters on it"):
//!   the creature is `StackItem::extra`, how many counters it had the amount.
//! - **Return with a finality counter** ([`W5cCtrsEffect::ReturnFinality`], CR 122.1h): a card from a
//!   graveyard (this card, or a target) onto the battlefield under your control, tapped and/or
//!   attacking (never declared as an attacker; with per-attacker combat its controller chooses the
//!   player it attacks, CR 508.4), gaining haste until end of turn where the card says so.
//! - **Monstrosity N** ([`W5cCtrsEffect::Monstrosity`], CR 701.37): a fixed N (lane H has
//!   Monstrosity X); "when this creature becomes monstrous" is lane H's `When::LpHBecomesMonstrous`.
//! - [`W5cCtrsEffect::OpponentsNonFliersCantBlockThisTurn`]: "creatures without flying your
//!   opponents control can't block this turn" (those on the battlefield as it resolves).
//! - [`W5cCtrsEffect::PlusOrLoyaltyBySlotType`]: "Put a +1/+1 counter on it if it's a creature. Put
//!   a loyalty counter on it if it's a planeswalker." (both, for a creature planeswalker).
//! - [`W5cCtrsEffect::PlusOnEachYourCreatureWithCounter`]: "put a +1/+1 counter on each creature you
//!   control with a counter on it" (any kind, as it resolves).
//! - [`W5cCtrsEffect::AnotherOfEachKind`]: "for each kind of counter on target permanent or player,
//!   give that permanent or player another counter of that kind" (a player's: poison, energy,
//!   experience, rad).
//! - [`W5cCtrsEffect::PutTwiceX`]: "put twice X [kind] counters on it" (one event).
//! - [`W5cCtrsEffect::TappedTokensPerAmount`]: "create X tapped [token]s", X the trigger's amount
//!   (with [`W5cCtrsWhen`]'s and lane H's dies triggers, the counters the creature had).
//! - [`W5cCtrsEffect::DamageActivePlayerByOwnCounters`]: "this deals damage equal to the number of
//!   [its kind of] counters on it to that player", that player the active player.
//! - **"Whenever you put one or more +1/+1 counters on a creature"** ([`W5cCtrsWhen::YouPutPlus`]):
//!   any creature or only another one, the number put the amount, optionally "this ability
//!   triggers only once each turn". [`W5cCtrsEffect::GainAmountOnceEachTurn`]: "you may gain that
//!   much life. Do this only once each turn." (declining doesn't use it up).
//! - **"You've put one or more +1/+1 counters on it this turn"** (each creature, by the player who
//!   put them): [`W5cCtrsStatic::YouPutPlusOnThisThisTurn`] ("as long as you've put one or more +1/+1
//!   counters on Beast this turn, he has flying") and [`W5cCtrsScope::YourCreaturesYouPutPlusOnThisTurn`]
//!   ("each creature you control that you've put one or more +1/+1 counters on this turn has
//!   hexproof").
//! - Static scopes: [`W5cCtrsScope::AttackingCreatures`] (anyone's) and
//!   [`W5cCtrsScope::YourBlockingCreatures`]; [`W5cCtrsStatic::HasCounter`]: "as long as this has a
//!   [kind] counter on it"; [`W5cCtrsExt::player_hexproof_if`]: "you have hexproof" while such a
//!   condition holds.
//! - [`W5cCtrsCond::NoCreaturesAttackedThisTurn`]: "if no creatures attacked this turn".
//! - [`W5cCtrsExt::walkers_enter_with_one_more`]: "Each planeswalker you control enters with an
//!   additional loyalty counter on it." (added before "that many plus one" and the doublers, the
//!   order best for its controller, as the engine always takes it).
//! - [`W5cCtrsExt::plus_one_on_creature_or_vehicle`]: "If one or more +1/+1 counters would be put on
//!   a creature or Vehicle you control, that many plus one +1/+1 counters are put on it instead."
//!   (Hardened Scales' replacement, Vehicles included, applied with it.)
//!
//! Caps: lane H keeps one keyword counter of each keyword (a bit set), so another flying counter on
//! a permanent that has one changes nothing, as proliferate already does.

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_ctrs`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cCtrsExt {
    /// "Each planeswalker you control enters with an additional loyalty counter on it."
    pub walkers_enter_with_one_more: bool,
    /// "+1/+1 counters put on a creature or Vehicle you control: that many plus one."
    pub plus_one_on_creature_or_vehicle: bool,
    /// "You have hexproof" as long as this condition holds for the permanent.
    pub player_hexproof_if: Option<W5cCtrsStatic>,
}

impl W5cCtrsExt {
    fn any(&self) -> bool {
        *self != W5cCtrsExt::default()
    }
}

/// Whose counters [`W5cCtrsEffect::PutCountersOf`] puts, or which card returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCtrsOf {
    /// The source (this permanent, or this card in a graveyard).
    Source,
    /// The object the trigger is about (`StackItem::extra`).
    Event,
    /// The object in this target slot.
    Slot(u8),
}

/// The lane's effects ([`Effect::LaneW5cCtrs`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCtrsEffect {
    /// Put the counters `of` had as it last existed on the battlefield on `on` (a target slot, or the
    /// source with [`W5cCtrsOf::Source`]). Nothing if `on` is an illegal target or left.
    PutCountersOf { of: W5cCtrsOf, on: W5cCtrsOf },
    /// Return `card` from a graveyard to the battlefield under your control with a finality counter.
    ReturnFinality {
        card: W5cCtrsOf,
        tapped: bool,
        attacking: bool,
        haste_eot: bool,
    },
    /// "Monstrosity N."
    Monstrosity(u8),
    /// "Creatures without flying your opponents control can't block this turn."
    OpponentsNonFliersCantBlockThisTurn,
    /// "Put a +1/+1 counter on it if it's a creature. Put a loyalty counter on it if it's a
    /// planeswalker." (the permanent in this slot)
    PlusOrLoyaltyBySlotType(u8),
    /// "Put a +1/+1 counter on each creature you control with a counter on it."
    PlusOnEachYourCreatureWithCounter,
    /// "For each kind of counter on target permanent or player, give that permanent or player
    /// another counter of that kind." (this slot)
    AnotherOfEachKind(u8),
    /// "Put twice X [kind] counters on it" (`W3cHKinds` code), on the permanent in this slot.
    PutTwiceX { slot: u8, kind: u8 },
    /// "This deals damage equal to the number of [its own kind of] counters on it to that player",
    /// the active player.
    DamageActivePlayerByOwnCounters,
    /// "You may gain that much life. Do this only once each turn." (the trigger's amount; the
    /// trigger is optional, so `No` leaves it unused this turn).
    GainAmountOnceEachTurn,
    /// "Create X tapped [def] tokens", X the trigger's amount.
    TappedTokensPerAmount { def: usize },
}

/// The lane's triggers ([`When::LaneW5cCtrs`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCtrsWhen {
    /// "Whenever another creature you control dies, if it had counters on it" (any kind).
    AnotherCreatureYouControlDiesWithCounters,
    /// "When this creature dies, if it had counters on it".
    ThisDiesWithCounters,
    /// "Whenever you put one or more +1/+1 counters on a creature" (`another`: other than this one),
    /// the number put the amount, the creature `extra`; `once`: "This ability triggers only once
    /// each turn."
    YouPutPlus { another: bool, once: bool },
}

/// The lane's static scopes ([`Scope::W5cCtrs`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCtrsScope {
    /// Attacking creatures (anyone's).
    AttackingCreatures,
    /// Blocking creatures you control.
    YourBlockingCreatures,
    /// Each creature you control that you've put one or more +1/+1 counters on this turn.
    YourCreaturesYouPutPlusOnThisTurn,
}

/// The lane's static conditions ([`StaticCondition::W5cCtrs`]), about the static's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCtrsStatic {
    /// "As long as this has a [kind] counter on it" (`W3cHKinds` code).
    HasCounter(u8),
    /// "As long as you've put one or more +1/+1 counters on this this turn."
    YouPutPlusOnThisThisTurn,
}

/// The lane's conditions ([`Condition::W5cCtrs`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCtrsCond {
    /// "If no creatures attacked this turn."
    NoCreaturesAttackedThisTurn,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cCtrsState {
    /// A card with this lane's text or triggers is in the game.
    pub on: bool,
    /// +1/+1 counters put this turn: (creature, its zcc, turn, the player who put them).
    pub plus_put: Vec<(ObjId, u32, u32, PlayerId)>,
    /// Once-each-turn triggers that triggered: (source, its zcc, trigger number, turn).
    pub once: Vec<(ObjId, u32, usize, u32)>,
    /// "Do this only once each turn" done: (source, its zcc, turn).
    pub gained: Vec<(ObjId, u32, u32)>,
}

impl Game {
    pub(super) fn w5cctrs_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cctrs.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_ctrs.any()
                || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cCtrs(_)))
                || f.statics.iter().any(|s| {
                    matches!(s.scope, Scope::W5cCtrs(_))
                        || matches!(s.condition, Some(StaticCondition::W5cCtrs(_)))
                })
        });
    }

    fn w5cctrs_ext(&self, id: ObjId) -> &W5cCtrsExt {
        &self.def_of(id).lp_pb.w5c_ctrs
    }

    /// The counters `id` had as it last existed on the battlefield (CR 608.2h), from lane H's memory
    /// of its latest departure. Never its live counters: the "its counters" abilities trigger on it
    /// leaving, and if it's back (persist, a blink) that's a new object (CR 400.7) with its own.
    fn w5cctrs_counters_of(&self, id: ObjId) -> Vec<(u8, i32)> {
        self.w3ch
            .last
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.counters.clone())
            .unwrap_or_default()
    }

    /// The object `of` names for `item`, if it's still the one meant.
    fn w5cctrs_object(&self, of: W5cCtrsOf, item: &StackItem, legal: &[bool]) -> Option<ObjId> {
        match of {
            W5cCtrsOf::Source => {
                let src = item.source;
                (item.source_zcc.is_none_or(|z| z == self.obj(src).zcc)).then_some(src)
            }
            W5cCtrsOf::Event => item.extra,
            W5cCtrsOf::Slot(s) => Game::slot_object(item, legal, s),
        }
    }

    pub(super) fn w5cctrs_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cCtrsEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W5cCtrsEffect::PutCountersOf { of, on } => {
                // "Its counters": the source as it last existed, even if it's back as a new object.
                let from = match of {
                    W5cCtrsOf::Source => Some(src),
                    _ => self.w5cctrs_object(of, item, legal),
                };
                let (Some(from), Some(to)) = (from, self.w5cctrs_object(on, item, legal)) else {
                    return;
                };
                // `to` may be `from`'s ObjId back as a new object (a blinked Hei Bai): a legal target.
                if self.obj(to).zone != Zone::Battlefield {
                    return;
                }
                for (k, n) in self.w5cctrs_counters_of(from) {
                    if n > 0 {
                        self.w3ch_put(p, to, k, n);
                    }
                }
            }
            W5cCtrsEffect::ReturnFinality {
                card,
                tapped,
                attacking,
                haste_eot,
            } => {
                let Some(c) = self.w5cctrs_object(card, item, legal) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.obj_mut(c).enters_with_finality = true;
                if attacking {
                    self.put_onto_battlefield_attacking(c, p);
                } else {
                    self.move_to_under(c, p);
                }
                if self.obj(c).zone != Zone::Battlefield {
                    self.obj_mut(c).enters_with_finality = false;
                    return;
                }
                let o = self.obj_mut(c);
                o.enters_with_finality = false;
                o.finality = true;
                if tapped {
                    o.tapped = true;
                }
                let zcc = o.zcc;
                self.counter_put_on(c);
                if haste_eot {
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::HASTE,
                        dies: None,
                    });
                }
                if attacking {
                    self.mppd_choose_attacked(c); // CR 508.4, per-attacker combat (game/mp_pd.rs)
                }
            }
            W5cCtrsEffect::Monstrosity(n) => {
                if self.obj(src).zone != Zone::Battlefield
                    || item.source_zcc.is_some_and(|z| z != self.obj(src).zcc)
                {
                    return;
                }
                let zcc = self.obj(src).zcc;
                if self.lph.monstrous.contains(&(src, zcc)) {
                    return; // CR 701.37a: only if it isn't monstrous
                }
                self.add_counters(src, i32::from(n));
                self.lph.monstrous.push((src, zcc));
                let before = self.triggered.len();
                self.fire_source(src, When::LpHBecomesMonstrous);
                for t in &mut self.triggered[before..] {
                    t.amount = i32::from(n);
                }
            }
            W5cCtrsEffect::OpponentsNonFliersCantBlockThisTurn => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                let ids: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| {
                        self.types_of(c).creature
                            && opponents.contains(&self.obj(c).controller)
                            && !self.keywords(c).has(Keywords::FLYING)
                    })
                    .collect();
                for id in ids {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::CANT_BLOCK,
                        dies: None,
                    });
                }
            }
            W5cCtrsEffect::PlusOrLoyaltyBySlotType(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.types_of(x).creature {
                    self.w3ch_put(p, x, 0, 1);
                }
                if self.obj(x).zone == Zone::Battlefield && self.types_of(x).planeswalker {
                    self.w3ch_put(p, x, 13, 1);
                }
            }
            W5cCtrsEffect::PlusOnEachYourCreatureWithCounter => {
                let ids: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| self.w3ch_counters(c).iter().any(|&(_, n)| n > 0))
                    .collect();
                for c in ids {
                    self.w3ch_put(p, c, 0, 1);
                }
            }
            W5cCtrsEffect::AnotherOfEachKind(slot) => match item.targets.get(slot as usize).copied() {
                Some(Chosen::Player(q)) if legal.get(slot as usize).copied().unwrap_or(false) => {
                    self.w5cctrs_another_on_player(p, q, src);
                }
                Some(Chosen::Object(..)) => {
                    if let Some(x) = Game::slot_object(item, legal, slot) {
                        for (k, n) in self.w3ch_counters(x) {
                            if n > 0 {
                                self.w3ch_put(p, x, k, 1);
                            }
                        }
                    }
                }
                _ => {}
            },
            W5cCtrsEffect::PutTwiceX { slot, kind } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    self.w3ch_put(p, x, kind, 2 * i32::from(item.x));
                }
            }
            W5cCtrsEffect::DamageActivePlayerByOwnCounters => {
                let n = self.w3ch_count_on(src, crate::effect::W3cHKinds::OWN);
                let q = self.active;
                if n > 0 && !self.players[q].lost {
                    self.deal_damage(src, Target::Player(q), n);
                }
            }
            W5cCtrsEffect::TappedTokensPerAmount { def } => {
                let n = item.amount.clamp(0, u8::MAX as i32) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::CreateTokensTapped { def, n });
                }
            }
            W5cCtrsEffect::GainAmountOnceEachTurn => {
                let (zcc, turn) = (self.obj(src).zcc, self.turn);
                if self.w5cctrs.gained.contains(&(src, zcc, turn)) || item.amount <= 0 {
                    return;
                }
                self.w5cctrs.gained.retain(|e| e.2 == turn);
                self.w5cctrs.gained.push((src, zcc, turn));
                self.gain_life(p, item.amount);
            }
        }
    }

    /// Player `q` gets another counter of each kind they have (poison, energy, experience, rad),
    /// `p` giving them.
    fn w5cctrs_another_on_player(&mut self, p: PlayerId, q: PlayerId, src: ObjId) {
        let one = self.vorinclex_scale(p, 1);
        let mut n = 0;
        if self.players[q].poison > 0 {
            let before = self.players[q].poison;
            self.gain_poison(q, one, Some(src));
            n += self.players[q].poison - before; // none if Melira stops it
        }
        if self.players[q].energy > 0 {
            self.players[q].energy += one.max(0) as u32;
            n += one;
        }
        if self.grpd.experience[q] > 0 {
            self.grpd.experience[q] += one.max(0) as u32;
            n += one;
        }
        if self.t8.rad[q].0 > 0 {
            self.t8.rad[q].0 += one.max(0);
            n += one;
        }
        self.counters_placed(p, n);
    }

    /// [`Condition::W5cCtrs`].
    pub(super) fn w5cctrs_condition(&self, c: W5cCtrsCond) -> bool {
        match c {
            W5cCtrsCond::NoCreaturesAttackedThisTurn => self.attacked_creatures_this_turn.is_empty(),
        }
    }

    // ---- leaving the battlefield ----

    /// `id` left the battlefield to `to`, last controlled by `was` (`Game::zone_triggers_once`).
    pub(super) fn w5cctrs_left(&mut self, id: ObjId, to: Zone, was: PlayerId) {
        if to != Zone::Graveyard {
            return;
        }
        let Some(l) = self.w3ch.last.iter().find(|l| l.id == id).cloned() else {
            return;
        };
        let count: i32 = l.counters.iter().map(|&(_, n)| n.max(0)).sum();
        if !l.creature || count <= 0 {
            return;
        }
        let mut watchers: Vec<ObjId> = self.battlefield.clone();
        watchers.push(id); // it sees itself die (CR 603.10a)
        for x in watchers {
            let own = x == id;
            if (own && l.lost_abilities) || (!own && self.lost_abilities(x)) {
                continue;
            }
            let p = if own { was } else { self.obj(x).controller };
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let hit = match w {
                    When::LaneW5cCtrs(W5cCtrsWhen::AnotherCreatureYouControlDiesWithCounters) => {
                        !own && was == p
                    }
                    When::LaneW5cCtrs(W5cCtrsWhen::ThisDiesWithCounters) => own,
                    _ => false,
                };
                if hit {
                    let before = self.triggered.len();
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(id),
                        amount: count,
                        ..Game::casting(x, p)
                    });
                    self.fill_triggering(before, id);
                }
            }
        }
    }

    // ---- +1/+1 counters put ----

    /// `n` +1/+1 counters were just put on `id` (`Game::put_plus_counters`).
    pub(super) fn w5cctrs_plus_put(&mut self, id: ObjId, n: i32) {
        if n <= 0 || !self.types_of(id).creature {
            return;
        }
        let putter = self.counter_putter(self.obj(id).controller);
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        if !self.w5cctrs.plus_put.contains(&(id, zcc, turn, putter)) {
            self.w5cctrs.plus_put.retain(|e| e.2 == turn);
            self.w5cctrs.plus_put.push((id, zcc, turn, putter));
        }
        for x in self.permanents(putter).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (k, w) in whens.into_iter().enumerate() {
                let When::LaneW5cCtrs(W5cCtrsWhen::YouPutPlus { another, once }) = w else {
                    continue;
                };
                if another && x == id {
                    continue;
                }
                let xz = self.obj(x).zcc;
                if once {
                    if self.w5cctrs.once.contains(&(x, xz, k, turn)) {
                        continue;
                    }
                    self.w5cctrs.once.retain(|e| e.3 == turn);
                    self.w5cctrs.once.push((x, xz, k, turn));
                }
                let before = self.triggered.len();
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k),
                    extra: Some(id),
                    amount: n,
                    ..Game::casting(x, putter)
                });
                self.fill_triggering(before, id);
            }
        }
    }

    /// Whether `p` put one or more +1/+1 counters on `id` (this object) this turn.
    fn w5cctrs_put_plus_this_turn(&self, p: PlayerId, id: ObjId) -> bool {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        turn > 0 && self.w5cctrs.plus_put.contains(&(id, zcc, turn, p))
    }

    // ---- statics ----

    /// [`Scope::W5cCtrs`]: whether the static of `src` applies to `id`.
    pub(super) fn w5cctrs_scope(&self, s: W5cCtrsScope, src: ObjId, id: ObjId) -> bool {
        let you = self.obj(src).controller;
        let mine = self.obj(id).controller == you;
        let creature = self.types_of(id).creature;
        match s {
            W5cCtrsScope::AttackingCreatures => {
                creature && self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
            }
            W5cCtrsScope::YourBlockingCreatures => {
                mine && creature && self.combat.as_ref().is_some_and(|c| c.is_blocking(id))
            }
            W5cCtrsScope::YourCreaturesYouPutPlusOnThisTurn => {
                mine && creature && self.w5cctrs_put_plus_this_turn(you, id)
            }
        }
    }

    /// [`StaticCondition::W5cCtrs`] for the static's source `src`.
    pub(super) fn w5cctrs_static(&self, c: W5cCtrsStatic, src: ObjId) -> bool {
        match c {
            W5cCtrsStatic::HasCounter(k) => self
                .w3ch_counters(src)
                .iter()
                .any(|&(kind, n)| kind == k && n > 0),
            W5cCtrsStatic::YouPutPlusOnThisThisTurn => {
                self.w5cctrs_put_plus_this_turn(self.obj(src).controller, src)
            }
        }
    }

    /// Whether `p` has hexproof from this lane's text.
    pub(super) fn w5cctrs_player_hexproof(&self, p: PlayerId) -> bool {
        self.permanents(p).any(|x| {
            !self.lost_abilities(x)
                && self
                    .w5cctrs_ext(x)
                    .player_hexproof_if
                    .is_some_and(|c| self.w5cctrs_static(c, x))
        })
    }

    // ---- replacements ----

    /// The additional loyalty counters planeswalker `id` enters with (Oath of Gideon).
    pub(super) fn w5cctrs_walker_bonus(&self, id: ObjId) -> i32 {
        if !self.types_of(id).planeswalker {
            return 0;
        }
        let c = self.obj(id).controller;
        self.permanents(c)
            .filter(|&x| {
                x != id && !self.lost_abilities(x) && self.w5cctrs_ext(x).walkers_enter_with_one_more
            })
            .count() as i32
    }

    /// "That many plus one" for +1/+1 counters on a creature or Vehicle `id` (Caradora).
    pub(super) fn w5cctrs_plus_one(&self, id: ObjId) -> i32 {
        if !self.types_of(id).creature && !self.has_subtype(id, "Vehicle") {
            return 0;
        }
        let c = self.obj(id).controller;
        self.permanents(c)
            .filter(|&x| !self.lost_abilities(x) && self.w5cctrs_ext(x).plus_one_on_creature_or_vehicle)
            .count() as i32
    }
}
