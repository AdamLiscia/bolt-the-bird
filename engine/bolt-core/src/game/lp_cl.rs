//! Lane CL, Cloud Strife's parked cards (NL 398): three rules mechanisms. Each is reached only
//! through these cards' flags, effects, triggers and state, so every other card plays as before.
//!
//! - Ninjutsu (CR 702.49): `Activated::lpcl_ninjutsu`. Activated from hand (CR 702.49a) once
//!   blockers are declared, while an unblocked attacker you control exists (an attacking creature
//!   is unblocked only from the declare blockers step on, CR 509.1h, 506.4), at instant speed.
//!   Which unblocked attacker to return is the player's choice: one `Action::ActivateWith` per
//!   attacker (`Game::lpcl_ninjutsu_returns`). Paying the cost returns it to its owner's hand and
//!   records what it was attacking (`Game::lpcl_pay_ninjutsu`); the ability puts the card onto the
//!   battlefield tapped and attacking that player or planeswalker (CR 702.49c). It was never
//!   declared as an attacker, so "whenever ... attacks" abilities don't trigger (CR 508.4).
//! - "[Target creature] blocks it this combat if able" (Fighter Class, level 3): a blocking
//!   requirement (CR 509.1c). The defending player's declaration must obey as many of these
//!   requirements as any declaration that breaks no restriction could
//!   (`Game::lpcl_requirements_met`, read by `Game::blocks_are_legal`); a requirement that can't
//!   be obeyed (the creature is tapped, or can't block that attacker) doesn't apply.
//!   `Game::lpcl_blocks_completable` keeps the reset cap's "can still be finished" check exact.
//!   "Must be blocked if able" (Anzrag) stays a hard requirement whenever it can be met, as the
//!   engine had it.
//! - The Aetherspark (`LpClExt::cant_be_attacked_while_attached`): while it's attached to a
//!   creature it can't be attacked (left out of the attack targets, CR 508.1b) and has "Whenever
//!   equipped creature deals combat damage during your turn, put that many loyalty counters on
//!   The Aetherspark." (`When::LpClEquippedDealsCombatDamageYourTurn`, `Game::lpcl_combat_damage`;
//!   unattached, there's no equipped creature, so it never triggers).

use super::*;
use crate::effect::LpClEffect;

/// Lane CL's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpClState {
    /// Ninjutsu costs paid: (the card with ninjutsu, its zcc in hand, the planeswalker the returned
    /// creature was attacking, or `None` for the defending player). Its ability reads the entry
    /// as it resolves.
    pub ninjutsu: Vec<(ObjId, u32, Option<ObjId>)>,
    /// "Blocks it this combat if able" (CR 509.1c): (blocker, zcc, attacker, zcc, turn, combat
    /// number that turn).
    pub must_block: Vec<(ObjId, u32, ObjId, u32, u32, u8)>,
}

impl Game {
    pub(super) fn lpcl_effect(&mut self, item: &StackItem, legal: &[bool], e: LpClEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpClEffect::Ninjutsu => {
                // The latest payment for this card: the stack resolves last in, first out.
                let Some(i) = self.lpcl.ninjutsu.iter().rposition(|e| e.0 == src) else {
                    return;
                };
                let (_, zcc, walker) = self.lpcl.ninjutsu.remove(i);
                // CR 702.49a: from your hand; a card that left it is a new object (CR 400.7).
                let o = self.obj(src);
                if o.zone != Zone::Hand || o.zcc != zcc || o.owner != p {
                    return;
                }
                self.put_onto_battlefield_attacking(src, p);
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                // CR 702.49c: attacking what the returned creature was attacking. A planeswalker
                // that has since left still counts: the creature deals no combat damage (CR
                // 506.4c, as `combat_damage` reads it).
                if let (Some(w), Some(c)) = (walker, self.combat.as_mut()) {
                    if c.attackers.contains(&src) {
                        c.at_planeswalker.push((src, w));
                    }
                }
            }
            LpClEffect::MayAttachEquipmentToSource => {
                let o = self.obj(src);
                if o.zone == Zone::Battlefield
                    && o.controller == p
                    && !self.lpcl_attach_options(p, src).is_empty()
                {
                    self.ask(p, Decision::LpClAttachEquipment { to: src });
                }
            }
            LpClEffect::SlotBlocksExtraIfAble(slot) => {
                let (Some(b), Some(a)) = (Game::slot_object(item, legal, slot), item.extra) else {
                    return;
                };
                let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&a));
                if attacking && self.obj(b).zone == Zone::Battlefield {
                    let (bz, az) = (self.obj(b).zcc, self.obj(a).zcc);
                    let (turn, n) = (self.turn, self.combats_this_turn);
                    self.lpcl.must_block.retain(|e| e.4 == turn);
                    self.lpcl.must_block.push((b, bz, a, az, turn, n));
                }
            }
            LpClEffect::LoyaltyCountersAmount => {
                if self.obj(src).zone == Zone::Battlefield && item.amount > 0 {
                    // Counters an effect puts (CR 122.6): counter doublers apply.
                    let n = item.amount * self.doubling(self.obj(src).controller);
                    self.obj_mut(src).loyalty += n;
                    self.counters_placed(item.controller, n);
                }
            }
        }
    }

    // ------------------------------------------------------------------ ninjutsu

    /// The unblocked attackers `p` could return for a ninjutsu cost now: only once blockers are
    /// declared (the declare blockers step on, with priority, CR 509.1h) and only `p`'s.
    pub(super) fn lpcl_ninjutsu_returns(&self, p: PlayerId) -> Vec<ObjId> {
        if !matches!(
            self.step,
            Step::DeclareBlockers | Step::FirstStrikeDamage | Step::CombatDamage
        ) || !matches!(self.pending, Pending::Priority(_) | Pending::FreeCast(_))
        {
            return Vec::new();
        }
        let Some(c) = self.combat.as_ref() else {
            return Vec::new();
        };
        c.attackers
            .iter()
            .copied()
            .filter(|&a| {
                let o = self.obj(a);
                o.zone == Zone::Battlefield && o.controller == p && !c.is_blocked(a)
            })
            .collect()
    }

    /// Ninjutsu's cost: return `attacker` to its owner's hand, after noting what it was attacking
    /// for the ability (CR 702.49c).
    pub(super) fn lpcl_pay_ninjutsu(&mut self, card: ObjId, attacker: ObjId) {
        let walker = self.combat.as_ref().and_then(|c| {
            c.at_planeswalker
                .iter()
                .find(|&&(a, _)| a == attacker)
                .map(|&(_, w)| w)
        });
        let zcc = self.obj(card).zcc;
        self.lpcl.ninjutsu.push((card, zcc, walker));
        if self.obj(attacker).zone == Zone::Battlefield {
            if let Some(c) = self.combat.as_mut() {
                c.at_planeswalker.retain(|&(a, _)| a != attacker);
            }
            self.move_to(attacker, Zone::Hand);
        }
    }

    // ------------------------------------------------------------------ Yuffie's attach

    /// Equipment `p` controls that could be attached to `to` and aren't already.
    fn lpcl_attach_options(&self, p: PlayerId, to: ObjId) -> Vec<ObjId> {
        let zcc = self.obj(to).zcc;
        self.permanents(p)
            .filter(|&x| self.has_subtype(x, "Equipment"))
            .filter(|&x| self.obj(x).attached_to != Some((to, zcc)) && self.lpf_can_attach(x, to, p))
            .collect()
    }

    pub(super) fn lpcl_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpClAttachEquipment { to } => {
                let mut v: Vec<Action> = self
                    .lpcl_attach_options(p, *to)
                    .into_iter()
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn lpcl_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::LpClAttachEquipment { to }, Action::Pick(x)) => {
                if self.lpf_can_attach(x, to, p) {
                    let zcc = self.obj(to).zcc;
                    self.obj_mut(x).attached_to = Some((to, zcc));
                }
            }
            (Decision::LpClAttachEquipment { .. }, Action::No) => {}
            (d, a) => unreachable!("legal action {a:?} unhandled for {d:?}"),
        }
    }

    // ------------------------------------------------------------------ must block

    /// The "blocks it this combat if able" requirements on the defending player in `combat`, as
    /// (blocker, attacker): each blocker still the same object on the battlefield under the
    /// defending player's control, each attacker still attacking.
    pub(super) fn lpcl_requirements(&self, combat: &Combat) -> Vec<(ObjId, ObjId)> {
        // Lane PD: Khârn the Betrayer blocks each combat if able (game/lp_pd.rs).
        let mut v: Vec<(ObjId, ObjId)> = self.lppd_block_requirements(combat);
        if self.lpcl.must_block.is_empty() {
            return v;
        }
        let (turn, n) = (self.turn, self.combats_this_turn);
        let defender = self.defender();
        for &(b, bz, a, az, t, k) in &self.lpcl.must_block {
            let (ob, oa) = (self.obj(b), self.obj(a));
            if t == turn
                && k == n
                && ob.zcc == bz
                && oa.zcc == az
                && ob.zone == Zone::Battlefield
                && ob.controller == defender
                && combat.attackers.contains(&a)
                && !v.contains(&(b, a))
            {
                v.push((b, a));
            }
        }
        v
    }

    /// Whether any "blocks it this combat if able" requirement applies in `combat`.
    pub(super) fn lpcl_has_requirements(&self, combat: &Combat) -> bool {
        !self.lpcl_requirements(combat).is_empty() || self.ones1_has_requirements(combat)
    }

    /// How many of `reqs` the blocks in `blocks` obey.
    fn lpcl_obeyed(reqs: &[(ObjId, ObjId)], blocks: &[(ObjId, ObjId)]) -> usize {
        reqs.iter().filter(|r| blocks.contains(r)).count()
    }

    /// The most requirements any legal declaration by the defending player could obey (CR
    /// 509.1c): the largest set of them, each blocker able to block its attacker and blocking
    /// only one, that can be completed into a declaration breaking no restriction (menace, "N or
    /// more", Silent Arbiter; `blocks_completable_base`).
    fn lpcl_max_obeyed(&self, combat: &Combat, reqs: &[(ObjId, ObjId)]) -> usize {
        let p = self.defender();
        let able: Vec<(ObjId, ObjId)> = reqs
            .iter()
            .copied()
            .filter(|&(b, a)| !self.obj(b).tapped && self.can_block(b, a))
            .collect();
        let empty = Combat {
            blocks: Vec::new(),
            ..combat.clone()
        };
        let mut best = 0;
        self.lpcl_best_subset(p, &empty, &able, 0, &mut Vec::new(), &mut best);
        best
    }

    /// Depth-first over subsets of `able` (from `i`), with `chosen` so far: the size of the
    /// largest feasible one into `best`.
    fn lpcl_best_subset(
        &self,
        p: PlayerId,
        empty: &Combat,
        able: &[(ObjId, ObjId)],
        i: usize,
        chosen: &mut Vec<(ObjId, ObjId)>,
        best: &mut usize,
    ) {
        if chosen.len() + (able.len() - i) <= *best {
            return; // can't beat what's found
        }
        if i == able.len() {
            if self.blocks_completable_base(p, empty, chosen) {
                *best = chosen.len();
            }
            return;
        }
        let (b, a) = able[i];
        if !chosen.iter().any(|&(x, _)| x == b) {
            chosen.push((b, a));
            if self.blocks_completable_base(p, empty, chosen) {
                self.lpcl_best_subset(p, empty, able, i + 1, chosen, best);
            }
            chosen.pop();
        }
        self.lpcl_best_subset(p, empty, able, i + 1, chosen, best);
    }

    /// CR 509.1c: the blocks in `combat` obey as many "blocks it this combat if able"
    /// requirements as possible. True when there are none.
    pub(super) fn lpcl_requirements_met(&self, combat: &Combat) -> bool {
        if let Some(met) = self.ones1_requirements_met(combat) {
            return met; // Ace's Baseball Bat (game/w4c_ones1.rs)
        }
        let reqs = self.lpcl_requirements(combat);
        if reqs.is_empty() {
            return true;
        }
        Game::lpcl_obeyed(&reqs, &combat.blocks) >= self.lpcl_max_obeyed(combat, &reqs)
    }

    /// `blocks_completable` with requirements: some unmet requirements whose blockers are still
    /// free can be added so enough are obeyed, and the rest completed legally.
    pub(super) fn lpcl_blocks_completable(
        &self,
        p: PlayerId,
        combat: &Combat,
        blocks: &[(ObjId, ObjId)],
    ) -> bool {
        if let Some(ok) = self.ones1_blocks_completable(p, combat, blocks) {
            return ok; // Ace's Baseball Bat (game/w4c_ones1.rs)
        }
        let trial = Combat {
            blocks: blocks.to_vec(),
            ..combat.clone()
        };
        let reqs = self.lpcl_requirements(&trial);
        let need = self.lpcl_max_obeyed(&trial, &reqs);
        let have = Game::lpcl_obeyed(&reqs, blocks);
        if have >= need {
            return self.blocks_completable_base(p, combat, blocks);
        }
        let addable: Vec<(ObjId, ObjId)> = reqs
            .iter()
            .copied()
            .filter(|&(b, a)| {
                !blocks.iter().any(|&(x, _)| x == b) && !self.obj(b).tapped && self.can_block(b, a)
            })
            .collect();
        let mut with = blocks.to_vec();
        self.lpcl_add_to_complete(p, combat, &addable, 0, need - have, &mut with)
    }

    /// Adds `left` more of `addable` (from `i`, one per blocker) to `with` and checks the result
    /// can be completed.
    fn lpcl_add_to_complete(
        &self,
        p: PlayerId,
        combat: &Combat,
        addable: &[(ObjId, ObjId)],
        i: usize,
        left: usize,
        with: &mut Vec<(ObjId, ObjId)>,
    ) -> bool {
        if left == 0 {
            return self.blocks_completable_base(p, combat, with);
        }
        if addable.len() - i < left {
            return false;
        }
        let (b, a) = addable[i];
        if !with.iter().any(|&(x, _)| x == b) {
            with.push((b, a));
            let ok = self.lpcl_add_to_complete(p, combat, addable, i + 1, left - 1, with);
            with.pop();
            if ok {
                return true;
            }
        }
        self.lpcl_add_to_complete(p, combat, addable, i + 1, left, with)
    }

    // ------------------------------------------------------------------ triggers

    /// "Whenever a creature you control attacks" with the attacker in `extra`
    /// (`When::LpClCreatureYouControlAttacksExtra`), once per declared attacker.
    pub(super) fn lpcl_attackers_declared(&mut self) {
        let p = self.active;
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        let watchers: Vec<(ObjId, usize)> = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .flat_map(|x| {
                self.def_of(x)
                    .triggers
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.when == When::LpClCreatureYouControlAttacksExtra)
                    .map(move |(k, _)| (x, k))
                    .collect::<Vec<_>>()
            })
            .collect();
        for (x, k) in watchers {
            for &a in &attackers {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k),
                    extra: Some(a),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// The Aetherspark: each Equipment with `When::LpClEquippedDealsCombatDamageYourTurn`
    /// attached to a creature that dealt combat damage since `events_before`, during its
    /// controller's turn, triggers once with the total that creature dealt (CR 510.2: combat
    /// damage is dealt at once, so one event per step).
    pub(super) fn lpcl_combat_damage(&mut self, events_before: usize) {
        let gear: Vec<(ObjId, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&e| self.obj(e).controller == self.active && !self.lost_abilities(e))
            .flat_map(|e| {
                self.def_of(e)
                    .triggers
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.when == When::LpClEquippedDealsCombatDamageYourTurn)
                    .map(move |(k, _)| (e, k))
                    .collect::<Vec<_>>()
            })
            .collect();
        if gear.is_empty() {
            return;
        }
        let mut dealt: Vec<(ObjId, i32)> = Vec::new();
        for ev in &self.events[events_before..] {
            if let Event::Damage { source, amount, .. } = *ev {
                if amount > 0 {
                    match dealt.iter_mut().find(|d| d.0 == source) {
                        Some(d) => d.1 += amount,
                        None => dealt.push((source, amount)),
                    }
                }
            }
        }
        for (e, k) in gear {
            let Some((c, zcc)) = self.obj(e).attached_to else {
                continue;
            };
            let o = self.obj(c);
            if o.zcc != zcc || o.zone != Zone::Battlefield || !self.types_of(c).creature {
                continue;
            }
            if let Some(&(_, amount)) = dealt.iter().find(|d| d.0 == c) {
                let q = self.obj(e).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k),
                    amount,
                    ..Game::casting(e, q)
                });
            }
        }
    }

    // ------------------------------------------------------------------ The Aetherspark

    /// "As long as [this] is attached to a creature, [this] can't be attacked." (The Aetherspark)
    pub(super) fn lpcl_cant_be_attacked(&self, w: ObjId) -> bool {
        if !self.def_of(w).lp_cl.cant_be_attacked_while_attached || self.lost_abilities(w) {
            return false;
        }
        self.obj(w).attached_to.is_some_and(|(c, zcc)| {
            let o = self.obj(c);
            o.zcc == zcc && o.zone == Zone::Battlefield && self.types_of(c).creature
        })
    }
}
