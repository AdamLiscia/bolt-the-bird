//! Push 4, lane bugs2: helpers for rules fixes.
use super::*;

/// Arcane Denial's delayed trigger (`StackKind::W4Bugs2UpkeepDraw`): no targets.
pub(super) fn w4bugs2_upkeep_draw_ability() -> &'static Ability {
    static A: std::sync::OnceLock<Ability> = std::sync::OnceLock::new();
    A.get_or_init(|| Ability::new(Vec::new(), vec![Effect::W4Bugs2UpkeepDraw]))
}

/// A clone spell whose copy choice is made (`Game::w4bugs2_what_to_copy`): what's left to do once
/// it has entered.
#[derive(Clone, Debug)]
pub struct W4Bugs2Copy {
    pub card: ObjId,
    /// `Object::zcc` on the stack.
    pub zcc: u32,
    /// Flesh Duplicate's vanishing counters.
    pub kind_counters: i32,
    /// Spark Double's additional loyalty counter.
    pub loyalty: i32,
    /// Tannuk's granted warp.
    pub warped: bool,
}

/// Lane bugs2: clones that entered without being cast, until what they copy is chosen.
#[derive(Clone, Debug, Default)]
pub struct W4Bugs2Clones {
    pub held: Vec<W4Bugs2Held>,
    /// Questions that wait for theirs.
    pub stashed: Vec<(PlayerId, Decision)>,
    /// Asked before this player gets priority.
    pub then: Option<PlayerId>,
    /// `zone_triggers` runs for one that was asked about.
    pub releasing: bool,
    /// Where `Game::entered_pending` began as the effect that's running did, or the first of the
    /// effects that are one instruction with it (`Game::w4bugs2_effect_next`).
    pub entered_from: usize,
    /// The effect that's running returns one of the cards of such an instruction.
    pub returning: bool,
}

/// Lane bugs2: one of them: `zone_triggers`' arguments, "tapped", and what it could copy.
#[derive(Clone, Debug)]
pub struct W4Bugs2Held {
    pub card: ObjId,
    pub zcc: u32,
    pub from: Zone,
    pub last: PlayerId,
    pub tapped: bool,
    pub of: Vec<(ObjId, u32)>,
}

impl Game {
    /// The source's own-kind counters for an effect of `item` that reads them: those of the object
    /// the item came from, as it last existed if it has left and come back as a new one since (CR
    /// 400.7, 608.2h).
    pub(super) fn w4bugs2_kind_counters(&self, item: &StackItem) -> i32 {
        let o = self.obj(item.source);
        if o.zone == Zone::Battlefield && !self.still_same_source(item) {
            o.w4bugs2_last_kind_counters
        } else {
            o.kind_counters
        }
    }

    /// `Effect::DoubleEachCounter`, for the kinds that effect doesn't count itself: incubation,
    /// soul, revival, fellowship, bait, slime, shield and lore (`counter_kinds_on`' codes).
    pub(super) fn w4bugs2_double_other_kinds(&mut self, p: PlayerId, id: ObjId) {
        let o = self.obj(id);
        let kinds = [
            (3, o.incubation),
            (4, o.soul),
            (5, o.revival),
            (6, o.fellowship),
            (7, o.bait),
            (10, o.slime),
            (12, i32::from(o.shield_counters)),
            (14, i32::from(o.lore)),
        ];
        let mut n = 0;
        for (k, have) in kinds {
            for _ in 0..have.max(0) {
                n += self.add_counter_kind(id, k);
            }
        }
        self.counters_placed(p, n);
    }

    /// Whether the card `d` has the subtype `sub` in any zone: printed, or every creature type with
    /// changeling (CR 702.73a, a characteristic-defining ability: CR 604.3).
    pub(super) fn w4bugs2_card_has_subtype(d: &CardDef, sub: &str) -> bool {
        d.subtypes.iter().any(|s| s == sub) || (d.changeling && !NONCREATURE_SUBTYPES.contains(&sub))
    }

    /// `Effect::Reanimate` on an Aura card that enchants a permanent: `p`, under whose control it
    /// would enter, chooses what it enters attached to, not as a target (CR 303.4f); with nothing
    /// it could enchant it stays in the graveyard (CR 303.4g). False for any other card, and for an
    /// Aura that enchants a player or a card in a graveyard: the choice can't offer those.
    pub(super) fn w4bugs2_returns_as_aura(&mut self, aura: ObjId, p: PlayerId) -> bool {
        let d = self.def_of(aura);
        let enchants_permanent = d
            .spell
            .as_ref()
            .and_then(|s| s.targets.first())
            .is_some_and(|f| !f.players && f.graveyard.is_none());
        if !d.aura || d.reanimating_aura || !enchants_permanent {
            return false;
        }
        if !self.aura_hosts(aura, p).is_empty() {
            let (auras, rest) = (Vec::new(), Vec::new());
            self.ask(p, Decision::AuraEntersAttachedTo { aura, auras, rest });
        }
        true
    }

    /// `Effect::W4Bugs2UpkeepDraw`: the player `item` is about draws its amount of cards, or up to
    /// that many: they choose the number first, then draw (as Diminishing Returns).
    pub(super) fn w4bugs2_upkeep_draw(&mut self, item: &StackItem) {
        if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
            if item.kind == (StackKind::W4Bugs2UpkeepDraw { up_to: true }) {
                let mut most = item.amount.clamp(0, 255) as u8;
                // CR 121.2b: with Narset, a player can't choose to draw more than they can.
                let narset = self.opponents(q).any(|o| {
                    self.permanents(o)
                        .any(|x| self.def_of(x).opponents_draw_at_most_one && !self.lost_abilities(x))
                });
                if narset {
                    most = most.min(u8::from(self.draws_this_turn[q] == 0));
                }
                if most > 0 {
                    self.lppb.numbers = Some(lp_pb::LpPbNumbers {
                        card: item.source,
                        up_to: Some(most),
                        left: vec![q],
                        chosen: Vec::new(),
                    });
                    self.lppb_number_next();
                }
                return;
            }
            // A dredge decision may be pending: the rest follows its answer.
            self.draws_with_dredge(vec![(q, item.amount.max(0) as u32)], false);
        }
    }

    /// `q` draws while nothing resolves (combat damage). Dredge can replace any draw (CR 702.52a),
    /// but the game can't stop here to ask, so such a draw is queued, and those after it, until a
    /// player would get priority (`w4bugs2_outside_draws`).
    pub(super) fn w4bugs2_draw_outside(&mut self, q: PlayerId) {
        if self.resolving.is_none() && (!self.t9.deferred.is_empty() || self.t9_draw_needs_choice(q)) {
            self.t9_queue_draw(q);
        } else {
            self.draw(q);
        }
    }

    /// `p` would get priority: the draws queued outside a resolution happen first. True if one of
    /// them asks a question; `p` gets priority after its answer (`after_draw_replacement`).
    pub(super) fn w4bugs2_outside_draws(&mut self, p: PlayerId) -> bool {
        if self.resolving.is_some() || self.t9.deferred.is_empty() {
            return false;
        }
        self.t9.w4bugs2_then = Some(p);
        if self.t9_run_deferred() && !self.is_over() {
            return true;
        }
        self.t9.w4bugs2_then = None;
        false
    }

    /// The rest of `item`'s effect, which reads the cards it drew: at once, or if a draw waits for
    /// a question (dredge, CR 702.52a), as the resolution's next effect, after the draws.
    pub(super) fn w4bugs2_after_draws(&mut self, item: &StackItem, what: W4Bugs2AfterDraws) {
        match self.resolving.as_mut().filter(|_| !self.t9.deferred.is_empty()) {
            Some(r) => r.remaining.push_front(Effect::W4Bugs2AfterDraws(what)),
            None => self.w4bugs2_finish_draws(item, what),
        }
    }

    /// Communal Brewing: each of `drawing` draws a card, then the source gets a counter and one more
    /// for each card drawn this way.
    pub(super) fn w4bugs2_draw_counting(&mut self, item: &StackItem, drawing: &[PlayerId]) {
        self.t9.w4bugs2_count = (1, Vec::new());
        for &q in drawing {
            let (hand, draws) = (self.players[q].hand.len(), self.draws_this_turn[q]);
            let waiting = self.t9.deferred.len();
            self.draw(q);
            if self.t9.deferred.len() > waiting {
                self.t9.w4bugs2_count.1.push((q, draws));
            } else {
                self.t9.w4bugs2_count.0 += self.players[q].hand.len().saturating_sub(hand) as i32;
            }
        }
        self.w4bugs2_after_draws(item, W4Bugs2AfterDraws::CountDrawn);
    }

    /// `Effect::W4Bugs2AfterDraws`: every draw of `item`'s effect is done or replaced.
    pub(super) fn w4bugs2_finish_draws(&mut self, item: &StackItem, what: W4Bugs2AfterDraws) {
        let (p, src) = (item.controller, item.source);
        match what {
            W4Bugs2AfterDraws::W4cBugs47(step) => self.w4c_bugs47_step(step),
            W4Bugs2AfterDraws::CountFromHere => {
                self.w4c_bugs47_count_from_now(&[p]);
                self.t9.w4c_bugs47_told = false;
            }
            W4Bugs2AfterDraws::DiscardIfDrawn(n) => {
                if self.w4c_bugs47_drew(p) || !self.t9.w4c_bugs47_told {
                    self.run_effect(item, &[], Effect::Discard { who: Who::You, n });
                }
            }
            W4Bugs2AfterDraws::SourceOnTop => {
                if self.obj(src).zone == Zone::Battlefield {
                    self.move_to(src, Zone::Library);
                }
            }
            W4Bugs2AfterDraws::CountDrawn => {
                let (mut n, waited) = std::mem::take(&mut self.t9.w4bugs2_count);
                for (q, draws) in waited {
                    n += self.draws_this_turn[q].saturating_sub(draws) as i32; // a dredged one isn't drawn
                }
                if self.obj(src).zone == Zone::Battlefield {
                    let n = n * self.doubling(self.obj(src).controller);
                    self.obj_mut(src).kind_counters += n;
                    self.counters_placed(p, n);
                }
            }
            W4Bugs2AfterDraws::CastOneFree => {
                let before = std::mem::take(&mut self.t9.w4bugs2_drawn_before);
                let drawn: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let entry = (c, self.obj(c).zcc, self.turn);
                        self.drawn_this_turn.contains(&entry)
                            && !before.contains(&entry)
                            && !self.types_of(c).land
                    })
                    .collect();
                if !drawn.is_empty() {
                    for &c in &drawn {
                        self.obj_mut(c).cast_free = true;
                    }
                    self.free_casts.extend(drawn);
                    self.free_caster = p;
                    self.free_casts_one = true;
                }
            }
        }
    }

    /// A doubler makes the waiting trigger `triggered[i]` trigger an additional time. "This ability
    /// triggers only once each turn" is checked as each instance resolves
    /// (`Effect::OnlyOnceEachTurn`), so the additional instances of the event it triggered for are
    /// noted here and act too (CR 603.2d). An instance of a later event isn't the first one: the
    /// ability didn't trigger for that event, so there's nothing to double.
    pub(super) fn w4bugs2_triggers_again(&mut self, i: usize) {
        let item = &self.triggered[i];
        let StackKind::Trigger(n) = item.kind else {
            return;
        };
        let Some(trigger) = self.def_of(item.source).triggers.get(n) else {
            return;
        };
        if !trigger.ability.effects.contains(&Effect::OnlyOnceEachTurn)
            // "You may ... Do this only once each turn" (Deep Gnome Terramancer, Donal) limits what
            // it does, not how often it triggers (CR 603.2h).
            || trigger.ability.optional
        {
            return;
        }
        let (src, turn) = (item.source, self.turn);
        let zcc = self.obj(src).zcc;
        let same = |t: &StackItem| t.source == src && t.kind == StackKind::Trigger(n);
        let earlier = self.triggered[..i].iter().any(same)
            || self
                .items
                .iter()
                .any(|t| same(t) && t.source_zcc.is_none_or(|z| z == zcc))
            || self.triggered_once_turn.contains(&(src, zcc, n, turn));
        if !earlier {
            self.w4bugs2_once_again.retain(|e| e.3 == turn);
            self.w4bugs2_once_again.push((src, zcc, n, turn));
        }
    }

    /// Whether `item`, trigger `n` of its source, acts although an instance already did this turn:
    /// one additional time is left (`w4bugs2_triggers_again`). It's used up.
    pub(super) fn w4bugs2_acts_again(&mut self, item: &StackItem, n: usize) -> bool {
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        let turn = self.turn;
        // It may have left since the ability triggered, before that was put on the stack (it died
        // together with what it saw die).
        let this = |e: &(ObjId, u32, usize, u32)| {
            (e.0, e.2, e.3) == (item.source, n, turn) && (e.1 == zcc || e.1 + 1 == zcc)
        };
        let Some(i) = self.w4bugs2_once_again.iter().position(this) else {
            return false;
        };
        self.w4bugs2_once_again.swap_remove(i);
        true
    }

    /// A clone spell is about to enter: asks what it enters as a copy of, if there's anything to
    /// copy. The choice is made before it enters (CR 614.12a), so it enters as that permanent:
    /// with its counters, loyalty and lore, and with its enters triggers (CR 707.5).
    pub(super) fn w4bugs2_asks_what_to_copy(&mut self) -> bool {
        let Some(r) = &self.resolving else {
            return false;
        };
        let (source, p) = (r.item.source, r.item.controller);
        // `OMEN_MODE`: the other half of the card, not the clone.
        if r.item.kind != StackKind::Spell || !r.acts || r.item.mode == Some(OMEN_MODE) {
            return false;
        }
        let o = self.obj(source);
        let asked = self
            .w4bugs2_copy
            .as_ref()
            .is_some_and(|c| c.card == source && c.zcc == o.zcc);
        if asked || o.zone != Zone::Stack || !self.w4bugs2_is_clone(source) {
            return false;
        }
        self.obj_mut(source).controller = p; // "a creature you control": whoever it enters under
        let any = self.lpp_body_double_asks(source)
            || self.grpd_sleeper_asks(source)
            || self.s13_mimeoplasm_asks(source)
            || (self.def_of(source).enter_as_copy
                && self.battlefield.iter().any(|&x| self.copy_option(source, x)));
        if any {
            self.ask(p, Decision::EnterAsCopy { card: source });
        }
        any
    }

    /// `Decision::EnterAsCopy` answered for the spell `card`: it becomes the copy, exceptions
    /// included, while it's still on the stack, and then enters. `extra`: The Mimeoplasm's counters.
    pub(super) fn w4bugs2_what_to_copy(&mut self, card: ObjId, a: Action, extra: i32) {
        // On the stack it becomes a new object as it enters (CR 400.7); a held one already is.
        let bump = u32::from(self.obj(card).zone == Zone::Stack);
        let mut copy = W4Bugs2Copy {
            card,
            zcc: self.obj(card).zcc + bump - 1,
            kind_counters: 0,
            loyalty: 0,
            warped: false,
        };
        if let Action::Pick(of) = a {
            let (def, printed, x) = (self.obj(of).def, self.obj(card).def, self.obj(card).x as i32);
            self.become_copy(card, def);
            // What the exceptions note is about the permanent it's about to become, whose `zcc` is
            // one higher (it's a new object, CR 400.7).
            self.obj_mut(card).zcc += bump;
            self.obj_mut(card).copy_exceptions = true;
            let zcc = self.obj(card).zcc;
            let kinds = self.obj(card).kind_counters;
            if self.grpc.on {
                self.grpc11_copied(card, printed); // Flesh Duplicate, Imposter Mech
            }
            copy.kind_counters = self.obj(card).kind_counters - kinds;
            self.obj_mut(card).kind_counters = kinds; // put on it once it has entered
            let own = self.defs[printed].zones.clone();
            let changeling = self.defs[printed].copy_adds_changeling; // Omni-Changeling
            let o = self.obj_mut(card);
            o.copy_changeling = changeling;
            o.extra_subtypes.extend(own.copy_adds_subtypes.iter().copied());
            o.granted = o.granted.with(own.copy_adds_keywords);
            if own.copy_sacrifice_when_targeted {
                o.sacrifice_when_targeted = Some(zcc); // Phantasmal Image
            }
            if own.copy_adds_upkeep_token_copy {
                o.upkeep_copy_token = Some(zcc); // Progenitor Mimic
            }
            // A copy of a Progenitor Mimic copy has its exception too (CR 707.9b).
            self.inherit_copy_grants(of, card);
            if self.defs[printed].copy_until_eot_haste {
                // Cursed Mirror: until end of turn, with haste.
                self.copy_until_eot.push((card, zcc, printed));
                self.until_eot.push(Modifier {
                    obj: card,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::HASTE,
                    dies: None,
                });
            }
            // Additional +1/+1 counters it enters with, besides the copied card's own.
            let mut plus = extra;
            if self.defs[printed].enters_with_x_counters {
                plus += x; // Altered Ego
            }
            if own.copy_spark_double {
                self.obj_mut(card).not_legendary = true;
                let t = self.types_of(card);
                plus += t.creature as i32;
                copy.loyalty = t.planeswalker as i32;
            }
            if plus > 0 {
                self.spell_enters_with_counters.push((card, zcc, plus));
            }
            self.obj_mut(card).zcc -= bump;
            // How the clone was cast (its granted warp) says nothing about the copied card's own
            // dash, blitz or prototype.
            if let Some(r) = self.resolving.as_mut().filter(|r| bump == 1 && r.item.alt) {
                r.item.alt = false;
                copy.warped = self.lppb.g5.warp_casts.contains(&card);
                self.lppb.g5.warp_casts.retain(|&c| c != card);
            }
        }
        self.w4bugs2_copy = Some(copy);
        if bump == 1 {
            self.continue_resolving();
        }
    }

    /// A card with "you may have this enter as a copy of", asked about here (lane C's have their own
    /// way, `W3cEnter`, and lands theirs).
    fn w4bugs2_is_clone(&self, id: ObjId) -> bool {
        let d = self.def_of(id);
        d.enter_as_copy
            || d.lp_p.enters_as_copy_of_graveyard_creature
            || d.gr_pd.enter_as_copy_of_died_this_turn
            || d.zones.enters_as_copy_of_exiled_graveyard_creature
    }

    /// `zone_triggers`' hook: the clone `id` entered without being cast (returned, put onto the
    /// battlefield, a token, a copy of a clone spell). What it copies is chosen before it enters
    /// (CR 614.12a), so everything about it entering waits for the answer: its counters, whether
    /// it's tapped, and what triggers. Returns true if it waits.
    pub(super) fn w4bugs2_holds(&mut self, id: ObjId, from: Zone, last: PlayerId) -> bool {
        if self.w4bugs2_clones.releasing || matches!(from, Zone::Stack | Zone::Battlefield) {
            return false;
        }
        if self.obj(id).zone != Zone::Battlefield
            || self.obj(id).printed_def.is_some()
            || !self.w4bugs2_is_clone(id)
        {
            return false;
        }
        self.obj_mut(id).mana_spent = 0; // Mockingbird: no mana was spent to cast it
        let two = self.s13_is_mimeoplasm(id);
        if two {
            self.s13.mimeoplasm_first = None;
        }
        let of = self.w4bugs2_could_copy(id);
        if of.len() < 1 + usize::from(two) {
            return false;
        }
        let tapped = self.grpd.enter_tapped.contains(&id);
        self.w4bugs2_clones.held.push(W4Bugs2Held {
            card: id,
            zcc: self.obj(id).zcc,
            from,
            last,
            tapped,
            of,
        });
        true
    }

    /// `continue_resolving` is about to run the next effect: what enters from here on enters at the
    /// same time. "Return them to the battlefield" (Brought Back, Reveillark) is one effect for each
    /// card in a script, but one instruction, so those cards enter together, too (CR 608.2f). Not
    /// with modes: a mode chosen more than once happens that many times in sequence (CR 700.2d;
    /// Moment of Reckoning).
    pub(super) fn w4bugs2_effect_next(&mut self) {
        let returns = self.resolving.as_ref().is_some_and(|r| {
            let next = r.remaining.front();
            r.item.mode.is_none() && matches!(next, Some(Effect::Reanimate(_) | Effect::ReanimateTapped(_)))
        });
        if !(returns && self.w4bugs2_clones.returning) {
            self.w4bugs2_clones.entered_from = self.entered_pending.len();
        }
        self.w4bugs2_clones.returning = returns;
    }

    /// What the clone `id`, entering now, could copy. Not what enters at the same time: that wasn't
    /// on the battlefield as the choice was made.
    fn w4bugs2_could_copy(&mut self, id: ObjId) -> Vec<(ObjId, u32)> {
        let p = self.obj(id).controller;
        let pending = self.decision.replace(Decision::EnterAsCopy { card: id });
        let answers = self.decision_answers(p);
        self.decision = pending;
        let c = &self.w4bugs2_clones;
        let with_it = match self.resolving {
            Some(_) => self.entered_pending.get(c.entered_from..).unwrap_or(&[]),
            None => &[],
        };
        answers
            .into_iter()
            .filter_map(|a| match a {
                Action::Pick(x) => Some((x, self.obj(x).zcc)),
                _ => None,
            })
            .filter(|x| !with_it.contains(x) && !c.held.iter().any(|h| h.card == x.0))
            .collect()
    }

    /// `card` is the clone that's asked about.
    pub(super) fn w4bugs2_is_held(&self, card: ObjId) -> bool {
        self.w4bugs2_clones.held.first().is_some_and(|h| h.card == card)
    }

    /// `Decision::EnterAsCopy`'s answers for a held clone: what it could copy as it entered. `None`:
    /// not one, or The Mimeoplasm (two cards of the graveyards, game/s13.rs).
    pub(super) fn w4bugs2_held_answers(&self, card: ObjId) -> Option<Vec<Action>> {
        let h = self.w4bugs2_clones.held.first().filter(|h| h.card == card)?;
        if self.s13_is_mimeoplasm(card) {
            return None;
        }
        let still = h.of.iter().filter(|x| self.obj(x.0).zcc == x.1);
        let mut v: Vec<Action> = still.map(|x| Action::Pick(x.0)).collect();
        v.push(Action::No);
        Some(v)
    }

    /// Asks what the first held clone copies. False if none is waiting.
    pub(super) fn w4bugs2_ask_held(&mut self) -> bool {
        while let Some(h) = self.w4bugs2_clones.held.first() {
            let (card, zcc) = (h.card, h.zcc);
            if self.obj(card).zone != Zone::Battlefield || self.obj(card).zcc != zcc {
                self.w4bugs2_clones.held.remove(0);
                continue;
            }
            let p = self.obj(card).controller;
            let any = match self.w4bugs2_held_answers(card) {
                Some(v) => v.len() > 1,
                None => self.s13_graveyard_creature_cards(p).len() >= 2,
            };
            if any && !self.has_left(p) {
                self.ask(p, Decision::EnterAsCopy { card });
                return true;
            }
            self.w4bugs2_release();
        }
        false
    }

    /// `give_priority`'s hook: a clone that entered outside a resolution, or as a spell copy resolved.
    pub(super) fn w4bugs2_ask_held_before_priority(&mut self, p: PlayerId) -> bool {
        self.w4bugs2_clones.returning = false;
        if self.w4bugs2_clones.held.is_empty() || self.decision.is_some() || self.is_over() {
            return false;
        }
        self.w4bugs2_clones.then = Some(p);
        if !self.w4bugs2_ask_held() || self.decision.is_none() {
            self.w4bugs2_clones.then = None;
            return false;
        }
        true
    }

    /// `ask`'s hook: another question of the effect that put a clone onto the battlefield waits for
    /// the clone's. True if it does.
    pub(super) fn w4bugs2_stashes(&mut self, p: PlayerId, d: &Decision) -> bool {
        if self.w4bugs2_clones.held.is_empty()
            || matches!(
                d,
                Decision::EnterAsCopy { .. } | Decision::LpJnTokensInstead { .. }
            )
            || !self.w4bugs2_ask_held()
        {
            return false;
        }
        self.w4bugs2_clones.stashed.push((p, d.clone()));
        true
    }

    /// `Decision::EnterAsCopy` answered for a held clone: it's the copy, then it has entered.
    pub(super) fn w4bugs2_held_answered(&mut self, card: ObjId, a: Action, extra: i32) {
        if matches!(a, Action::Pick(_)) {
            self.w4bugs2_what_to_copy(card, a, extra);
        }
        self.w4bugs2_release();
        if self.w4bugs2_ask_held() {
            return;
        }
        if !self.w4bugs2_clones.stashed.is_empty() {
            let (q, d) = self.w4bugs2_clones.stashed.remove(0);
            return self.ask(q, d);
        }
        if let Some(q) = self.w4bugs2_clones.then.take() {
            if self.end_turn {
                self.end_the_turn();
            } else {
                self.give_priority(q);
            }
        } else if self.resolving.is_some() {
            self.continue_resolving();
        } else {
            self.give_priority(self.active);
        }
    }

    /// The first held clone, as what it is now, enters: the rest of `zone_triggers`.
    fn w4bugs2_release(&mut self) {
        let h = self.w4bugs2_clones.held.remove(0);
        // Jinnie Fay was already asked about it, if it's a token.
        let not_created = std::mem::replace(&mut self.lpjn.not_created, true);
        self.w4bugs2_clones.releasing = true;
        if h.tapped {
            self.grpd.enter_tapped.push(h.card);
        }
        self.zone_triggers(h.card, h.from, Zone::Battlefield, h.last);
        if h.tapped {
            self.grpd.enter_tapped.retain(|&x| x != h.card);
        }
        self.w4bugs2_clones.releasing = false;
        self.lpjn.not_created = not_created;
        self.w4bugs2_copy_entered(h.card);
    }

    /// The clone `card` has entered: what its copy exceptions add besides +1/+1 counters.
    pub(super) fn w4bugs2_copy_entered(&mut self, card: ObjId) {
        let Some(c) = self.w4bugs2_copy.take_if(|c| c.card == card) else {
            return;
        };
        let o = self.obj_mut(card);
        if o.zone == Zone::Battlefield && o.zcc == c.zcc + 1 {
            o.kind_counters += c.kind_counters;
            o.loyalty += c.loyalty;
            o.warped |= c.warped;
        }
    }

    /// The spell `card` goes to the graveyard instead of entering (a clone of Mox Diamond without a
    /// land discarded): it's its own card there.
    pub(super) fn w4bugs2_not_a_copy(&mut self, card: ObjId) {
        let o = self.obj_mut(card);
        let Some(d) = o.printed_def.take() else {
            return;
        };
        o.def = d;
        o.w3cc.form = 0;
        o.copy_exceptions = false;
        o.copy_changeling = false;
        o.not_legendary = false;
        o.extra_subtypes.clear();
        o.granted = Keywords::NONE;
        self.copy_until_eot.retain(|e| e.0 != card);
        self.w4bugs2_copy = None;
    }

    /// Triggers caused by `id` entering were added after its other ones (since `before`): what
    /// stops or doubles the triggers of a permanent entering applies to them too (CR 603.2d).
    pub(super) fn w4bugs2_also_entering(&mut self, before: usize, id: ObjId) {
        if self.triggered.len() > before {
            self.suppress_zone_triggers(before, id, Zone::Stack, Zone::Battlefield);
            self.w4bugs2_entering_triggers_again(before, id);
        }
    }

    /// State-based actions put `dies` into their graveyards, all at once (CR 704.3). One after
    /// another, in this order, is the same unless one that goes earlier matters for a later one:
    /// it would have seen it die (CR 603.10a), or its static ability still applied. Then they
    /// leave the way a mass effect's permanents do (`w4cmass_leave`, game/w4c_mass.rs).
    pub(super) fn w4bugs2_die_together(&mut self, dies: Vec<ObjId>) {
        let earlier = &dies[..dies.len().saturating_sub(1)];
        // As they last existed: all of them still there (CR 608.2h; "power equal to the number of
        // creatures you control").
        let last: Vec<(ObjId, i32, i32)> = match dies.len() {
            0 | 1 => Vec::new(),
            _ => dies
                .iter()
                .map(|&x| (x, self.power(x), self.toughness(x)))
                .collect(),
        };
        let together = earlier.iter().any(|&x| self.w4cmass_leave_rank(x) > 0).then(|| {
            let mut g = self.clone();
            g.w4cmass_leave(dies.clone(), Zone::Graveyard);
            g
        });
        for &id in &dies {
            self.move_to(id, Zone::Graveyard);
        }
        // Where both ways give the same, the order stays as it always was.
        if let Some(g) = together {
            if !self.w4bugs2_same_deaths(&g, &dies) {
                *self = g;
                return;
            }
        }
        for (x, power, toughness) in last {
            if self.obj(x).zone != Zone::Battlefield {
                let o = self.obj_mut(x);
                (o.last_power, o.last_toughness) = (power, toughness);
            }
        }
    }

    /// Whether `dies` went to the same places here and in `g`, last seen the same, and caused the
    /// same triggers, in any order.
    fn w4bugs2_same_deaths(&self, g: &Game, dies: &[ObjId]) -> bool {
        let same = |x: &ObjId| {
            let (a, b) = (self.obj(*x), g.obj(*x));
            (a.zone, a.last_power, a.last_toughness) == (b.zone, b.last_power, b.last_toughness)
        };
        let mut left: Vec<&StackItem> = g.triggered.iter().collect();
        self.triggered.len() == left.len()
            && dies.iter().all(same)
            && self.triggered.iter().all(|t| {
                let i = left.iter().position(|&u| u == t);
                i.map(|i| left.swap_remove(i)).is_some()
            })
    }

    /// `w4cmass_take_triggers` for `w4bugs2_once_again`: the additional times the abilities of
    /// `from`, already gone here, trigger in `g`.
    pub(super) fn w4bugs2_take_doubled(&mut self, g: &Game, from: &[ObjId]) {
        for e in g.w4bugs2_once_again.iter().filter(|e| from.contains(&e.0)) {
            let count = |v: &[(ObjId, u32, usize, u32)]| {
                v.iter().filter(|x| (x.0, x.2, x.3) == (e.0, e.2, e.3)).count()
            };
            if count(&self.w4bugs2_once_again) < count(&g.w4bugs2_once_again) {
                self.w4bugs2_once_again.push(*e);
            }
        }
    }
}
