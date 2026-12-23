//! Cards push 3, core lane Q: firebending. Every hook sits behind `W3cQState::on`, set by
//! `Game::w3cq_note_def` when a card definition with one of this lane's pieces is added to the
//! game, so a game without one runs exactly as before.
//!
//! - **Firebending N**: "Whenever this creature attacks, add N {R}. This mana lasts until end of
//!   combat." A triggered ability that uses the stack (it triggers on attacking, not on a mana
//!   ability, so it's no mana ability: CR 605.1b). Scripted as `When::W3cQFirebending` with
//!   `W3cQEffect::Firebend` and kin. The mana sits in the pool like any other, and
//!   [`W3cQState::fire`] counts how much of each player's red mana is it: that much is taken out
//!   before `Game::enter` empties the pools (CR 500.5) and put back after, as long as the same
//!   combat phase goes on.
//! - Which mana is spent first: mana that would be lost sooner, if that taps nothing the payment
//!   wouldn't tap anyway: this step's mana, then firebending mana, then mana kept until end of
//!   turn (Birgi, Savage Ventmaw). Red mana is all alike, so for it this is a matter of counting.

use super::*;
use crate::effect::W3cQEffect;

#[derive(Clone, Debug, Default)]
pub struct W3cQState {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// How much of each player's unspent red mana lasts until end of combat.
    pub fire: Seats<u32>,
    /// During an end of combat step: the creatures still attacking (CR 511.3), as (creature, its
    /// zcc, its controller). `Game::combat` is already cleared then.
    pub end_attackers: Vec<(ObjId, u32, PlayerId)>,
    /// "When you next cast a Lesson spell this turn, copy it": (source, its trigger, who, turn).
    pub next_lesson: Vec<(ObjId, usize, PlayerId, u32)>,
    /// During a payment with mana set aside: the only sources it may tap, the ones it would have
    /// tapped anyway. (Else it could tap a land rather than spend floating mana of any color.)
    pub pay_only: Option<Vec<ObjId>>,
    /// The turn `casts` are from.
    pub casts_turn: u32,
    /// Spells as they were cast, for a copy made after the spell itself has left the stack.
    pub casts: Vec<StackItem>,
}

/// What [`Game::w3cq_before_payment`] took out of a pool, and what the payment will add to it.
pub(super) struct W3cQAside {
    mana: Vec<ManaSource>,
    /// Red mana in the pool that lasts longer than firebending's.
    longer_red: u32,
    /// Red mana a Signet's or filter land's spare output will leave in the pool.
    spare_red: u32,
}

fn red() -> ManaSource {
    ManaSource::of(&[crate::Color::Red])
}

fn count(pool: &[ManaSource], m: ManaSource) -> u32 {
    pool.iter().filter(|&&x| x == m).count() as u32
}

/// Takes the last `n` of `m` out of `pool`.
fn take_last(pool: &mut Vec<ManaSource>, m: ManaSource, n: u32) {
    for _ in 0..n {
        if let Some(i) = pool.iter().rposition(|&x| x == m) {
            pool.remove(i);
        }
    }
}

impl Game {
    pub(super) fn w3cq_note_def(&mut self, def: usize) {
        let has = |f: &crate::card::CardDef| {
            f.triggers.iter().any(|t| {
                Game::w3cq_when(t.when) || t.ability.effects.iter().any(|e| matches!(e, Effect::LaneW3cQ(_)))
            })
        };
        let d = &self.defs[def];
        self.w3cq.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// Whether `w` is one of this lane's trigger events.
    fn w3cq_when(w: When) -> bool {
        matches!(
            w,
            When::W3cQFirebending
                | When::W3cQFirebendingWithLessonInGraveyard
                | When::W3cQYouCastWhileAttacking
                | When::W3cQPermanentYouControlEntersFromExile
        )
    }

    pub(super) fn w3cq_effect(&mut self, item: &StackItem, _legal: &[bool], e: W3cQEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W3cQEffect::Firebend(n) => self.w3cq_firebend(p, n as i32),
            W3cQEffect::FirebendSourcePower => {
                // As it resolves, or as it last existed (CR 608.2h). `amount` is the attacker's zcc.
                let o = self.obj(src);
                let here = o.zone == Zone::Battlefield && o.zcc as i32 == item.amount;
                let x = if here { self.power(src) } else { o.last_power };
                self.w3cq_firebend(p, x);
            }
            W3cQEffect::FirebendPerCreatureYouControl => {
                let x = self.creatures(p).count() as i32;
                self.w3cq_firebend(p, x);
            }
            W3cQEffect::YourCreaturesGainAttackTrigger { trigger } => {
                for c in self.creatures(p).collect::<Vec<_>>() {
                    let entry = (c, self.obj(c).zcc, src, trigger, self.turn);
                    self.granted_attack.push(entry);
                }
            }
            W3cQEffect::CopyCastSpell => {
                let Some(card) = item.extra else { return };
                let now = self
                    .items
                    .iter()
                    .rev()
                    .find(|i| i.kind == StackKind::Spell && i.source == card);
                // Countered since: copied as it last existed (CR 707.10, 608.2h).
                let Some(spell) = now.or(self.w3cq.casts.get(item.amount as usize)).cloned() else {
                    return;
                };
                self.pending_copies.push(StackItem {
                    kind: StackKind::SpellCopy,
                    controller: p,
                    ..spell
                });
                self.copied_or_cast_instant_sorcery(p, card);
            }
            W3cQEffect::CopyNextLessonThisTurn { trigger } => {
                let entry = (src, trigger, p, self.turn);
                self.w3cq.next_lesson.push(entry);
            }
            W3cQEffect::CopySourceNonlegendary => {
                if self.obj(src).zone == Zone::Battlefield {
                    self.token_copy_of_slot(p, src, None, true);
                    return;
                }
                // It has left: a copy of it as it last existed.
                self.last_created.clear();
                let def = self.obj(src).def;
                for _ in 0..self.token_doubling(p) {
                    let id = self.add_card(p, def, Zone::Hand);
                    self.obj_mut(id).copy_token = true;
                    self.move_to(id, Zone::Battlefield);
                    self.obj_mut(id).not_legendary = true;
                    self.last_created.push(id);
                }
            }
        }
    }

    /// Adds `n` {R} that lasts until end of combat.
    fn w3cq_firebend(&mut self, p: PlayerId, n: i32) {
        let n = n.max(0) as u32;
        self.players[p]
            .pool
            .extend(std::iter::repeat_n(red(), n as usize));
        self.w3cq.fire[p] += n;
    }

    /// As a step ends (`self.step` is already the next one): takes the firebending mana that lasts
    /// out of the pools before they empty, and returns how much each player had. `birgi` and `kept`
    /// are what lasts until end of turn, spent after firebending mana.
    pub(super) fn w3cq_mana_keep(
        &mut self,
        birgi: &[u32; MAX_SEATS],
        kept: &[(PlayerId, ManaSource, u32)],
    ) -> [u32; MAX_SEATS] {
        let mut keep = [0; MAX_SEATS];
        if !self.w3cq.on {
            return keep;
        }
        self.w3cq.end_attackers.clear();
        if self.step == Step::EndCombat {
            let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
            self.w3cq.end_attackers = attackers
                .into_iter()
                .map(|c| (c, self.obj(c).zcc, self.obj(c).controller))
                .collect();
        }
        // A beginning of combat step starts another combat phase: the last one is over.
        let same_combat = matches!(
            self.step,
            Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstStrikeDamage
                | Step::CombatDamage
                | Step::EndCombat
        );
        for (q, k) in keep.iter_mut().enumerate() {
            let fire = std::mem::take(&mut self.w3cq.fire[q]);
            if fire == 0 || !same_combat {
                continue;
            }
            let have = count(&self.players[q].pool, red());
            let g9 = kept.iter().find(|e| e.0 == q && e.1 == red()).map_or(0, |e| e.2);
            *k = fire.min(have.saturating_sub(birgi[q].max(g9)));
            self.w3cq.fire[q] = *k;
            take_last(&mut self.players[q].pool, red(), *k);
        }
        keep
    }

    /// Puts back what `w3cq_mana_keep` took.
    pub(super) fn w3cq_mana_restore(&mut self, keep: [u32; MAX_SEATS]) {
        for (q, k) in keep.into_iter().enumerate() {
            self.players[q]
                .pool
                .extend(std::iter::repeat_n(red(), k as usize));
        }
    }

    /// `p`'s mana that stays until end of turn (Birgi, Savage Ventmaw) or for good (Omnath's
    /// green), as (the mana, at most how much of it).
    fn w3cq_longer(&self, p: PlayerId) -> Vec<(ManaSource, u32)> {
        let turn = self.turn;
        let mut v: Vec<(ManaSource, u32)> = self
            .lppb
            .g9
            .keep
            .iter()
            .filter(|e| e.0 == p && e.3 == turn)
            .map(|e| (e.1, e.2))
            .collect();
        let mut at_least = |m: ManaSource, n: u32| match v.iter_mut().find(|e| e.0 == m) {
            Some(e) => e.1 = e.1.max(n),
            None => v.push((m, n)),
        };
        let (birgi, t) = self.lp_d.birgi_red[p];
        if t == turn && birgi > 0 {
            at_least(red(), birgi);
        }
        if self
            .permanents(p)
            .any(|x| self.def_of(x).keeps_green_mana && !self.lost_abilities(x))
        {
            at_least(ManaSource::of(&[crate::Color::Green]), u32::MAX);
        }
        let pool = &self.players[p].pool;
        for e in &mut v {
            e.1 = e.1.min(count(pool, e.0));
        }
        v
    }

    /// Before `p`, with firebending mana, pays `cost`: sets aside the lasting mana that needn't be
    /// spent, longest-lasting first, so mana that would be lost sooner pays. It never makes the
    /// payment tap a source it wouldn't have tapped.
    pub(super) fn w3cq_before_payment(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> Option<W3cQAside> {
        let fire = self.w3cq.fire[p];
        if fire == 0 {
            return None;
        }
        // Mana that pays the same is spent in pool order: firebending's goes last.
        take_last(&mut self.players[p].pool, red(), fire);
        self.players[p]
            .pool
            .extend(std::iter::repeat_n(red(), fire as usize));
        let longer = self.w3cq_longer(p);
        let mut aside = W3cQAside {
            mana: Vec::new(),
            longer_red: longer.iter().find(|e| e.0 == red()).map_or(0, |e| e.1),
            spare_red: 0,
        };
        // Mana kept apart from the pool pays first, as `pay_mana_for_inner` has it.
        let mut bill = self.after_creature_mana(p, cost, spell).0;
        if !self.rmana.pool.is_empty() {
            self.apply_restricted_mana(p, &mut bill, spell);
        }
        if !self.can_pay_direct(p, &bill, exclude, spell) {
            if self.devotee_fix(p, &bill, exclude, spell).is_none() {
                aside.spare_red = self.w3cq_spare_red(p, &bill, exclude, spell);
            }
            return Some(aside);
        }
        let sources = self.payment_sources(p, exclude, spell);
        let mut pool = self.players[p].pool.clone();
        let all: Vec<ManaSource> = pool.iter().copied().chain(sources.iter().map(|s| s.1)).collect();
        let paid = if self.smart_pay {
            let keep = self.keep_weights(p, &all, spell);
            mana::pay_ranked(&bill, &all, pool.len(), &keep)
        } else {
            mana::pay(&bill, &all)
        };
        let Some(paid) = paid else { return Some(aside) };
        // What it would tap: all it may tap once mana is set aside.
        let tapped: Vec<ObjId> = paid
            .into_iter()
            .filter_map(|i| i.checked_sub(pool.len()))
            .map(|i| sources[i].0)
            .collect();
        let usable: Vec<ManaSource> = sources
            .iter()
            .filter(|s| tapped.contains(&s.0))
            .map(|s| s.1)
            .collect();
        let lasting = longer.into_iter().chain([(red(), fire)]);
        for m in lasting.flat_map(|(m, n)| std::iter::repeat_n(m, n as usize)) {
            let mut without = pool.clone();
            take_last(&mut without, m, 1);
            let all: Vec<ManaSource> = without.iter().chain(&usable).copied().collect();
            if without.len() < pool.len() && mana::pay(&bill, &all).is_some() {
                pool = without;
                aside.mana.push(m);
            }
        }
        if !aside.mana.is_empty() {
            self.w3cq.pay_only = Some(tapped);
        }
        self.players[p].pool = pool;
        Some(aside)
    }

    /// The red mana left over from the Signets and filter lands `p` pays `bill` with.
    fn w3cq_spare_red(&self, p: PlayerId, bill: &ManaCost, exclude: Option<ObjId>, spell: PayFor) -> u32 {
        let Some((_, bill, all)) = self.paid_mana_plan(p, bill, exclude, spell) else {
            return 0;
        };
        let plain: Vec<ManaSource> = all.iter().map(|s| s.1).collect();
        let paid = mana::pay(&bill, &plain).unwrap_or_default();
        (self.players[p].pool.len()..all.len())
            .filter(|i| all[*i] == (None, red()) && !paid.contains(i))
            .count() as u32
    }

    /// After that payment: puts the mana set aside back, and counts the firebending mana left.
    pub(super) fn w3cq_after_payment(&mut self, p: PlayerId, aside: Option<W3cQAside>) {
        let Some(a) = aside else { return };
        self.w3cq.pay_only = None;
        self.players[p].pool.extend(a.mana);
        let left = count(&self.players[p].pool, red()).saturating_sub(a.spare_red);
        self.w3cq.fire[p] = self.w3cq.fire[p].min(left.saturating_sub(a.longer_red));
    }

    /// `c` was declared as an attacker: its firebending triggers.
    pub(super) fn w3cq_attacks(&mut self, c: ObjId) {
        let before = self.triggered.len();
        self.fire_source(c, When::W3cQFirebending);
        let p = self.obj(c).controller;
        let lesson = self.players[p]
            .graveyard
            .iter()
            .any(|&x| self.has_subtype(x, "Lesson"));
        if lesson {
            self.fire_source(c, When::W3cQFirebendingWithLessonInGraveyard);
        }
        let zcc = self.obj(c).zcc as i32;
        for t in &mut self.triggered[before..] {
            t.amount = zcc;
        }
    }

    /// Whether `x` is an attacking creature, the end of combat step included (CR 511.3).
    fn w3cq_attacking(&self, x: ObjId) -> bool {
        let o = self.obj(x);
        self.combat.as_ref().is_some_and(|c| c.attackers.contains(&x))
            || (self.step == Step::EndCombat && self.w3cq.end_attackers.contains(&(x, o.zcc, o.controller)))
    }

    /// The spell `item` was cast (it isn't on the stack yet): "whenever you cast a spell while this
    /// is attacking" and "when you next cast a Lesson spell this turn".
    pub(super) fn w3cq_spell_cast(&mut self, item: &StackItem) {
        let (p, card, turn) = (item.controller, item.source, self.turn);
        let mut fired: Vec<(ObjId, usize)> = Vec::new();
        for x in self.permanents(p) {
            if self.lost_abilities(x) || !self.w3cq_attacking(x) {
                continue;
            }
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if t.when == When::W3cQYouCastWhileAttacking {
                    fired.push((x, n));
                }
            }
        }
        self.w3cq.next_lesson.retain(|e| e.3 == turn);
        if !self.w3cq.next_lesson.is_empty() && self.has_subtype(card, "Lesson") {
            fired.extend(
                self.w3cq
                    .next_lesson
                    .iter()
                    .filter(|e| e.2 == p)
                    .map(|e| (e.0, e.1)),
            );
            self.w3cq.next_lesson.retain(|e| e.2 != p);
        }
        if fired.is_empty() {
            return;
        }
        if self.w3cq.casts_turn != turn {
            self.w3cq.casts_turn = turn;
            self.w3cq.casts.clear();
        }
        let at = self.w3cq.casts.len() as i32;
        self.w3cq.casts.push(item.clone());
        for (source, n) in fired {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                amount: at,
                ..Game::casting(source, p)
            });
        }
    }

    /// `id` entered the battlefield from exile (its enters triggers are being gathered).
    pub(super) fn w3cq_entered_from_exile(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        self.fire(p, When::W3cQPermanentYouControlEntersFromExile, None);
    }

    /// `Condition::W3cQDragonLessonCardsInGraveyardAtLeast`: Dragon and/or Lesson cards.
    pub(super) fn w3cq_dragon_lesson_cards(&self, p: PlayerId) -> usize {
        self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.has_subtype(c, "Dragon") || self.has_subtype(c, "Lesson"))
            .count()
    }
}
