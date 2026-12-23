//! Push 4, lane bugs2: helpers for rules fixes.
use super::*;

/// What a time-counter trigger does (`StackKind::W4Bugs2Time`): no targets.
pub(super) fn w4bugs2_time_ability() -> &'static Ability {
    static A: std::sync::OnceLock<Ability> = std::sync::OnceLock::new();
    A.get_or_init(|| Ability::new(Vec::new(), vec![Effect::W4Bugs2TimeTrigger]))
}

/// Arcane Denial's delayed trigger (`StackKind::W4Bugs2UpkeepDraw`): no targets.
pub(super) fn w4bugs2_upkeep_draw_ability() -> &'static Ability {
    static A: std::sync::OnceLock<Ability> = std::sync::OnceLock::new();
    A.get_or_init(|| Ability::new(Vec::new(), vec![Effect::W4Bugs2UpkeepDraw]))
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

    /// A time-counter trigger of `id` for `p`, waiting to go on the stack.
    pub(super) fn w4bugs2_push_time(&mut self, id: ObjId, p: PlayerId, what: W4Bugs2TimeTrigger) {
        let zcc = self.obj(id).zcc;
        self.triggered.push(StackItem {
            kind: StackKind::W4Bugs2Time { zcc, what },
            ..Game::casting(id, p)
        });
    }

    /// The time counters on `id` if it's a permanent with vanishing, else 0. Flesh Duplicate's are
    /// its `kind_counters` (`grpc.vanishing`, game/gr_pc11.rs).
    pub(super) fn w4bugs2_vanishing_counters(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || self.lost_abilities(id) {
            0
        } else if self.def_of(id).vanishing > 0 {
            i32::from(o.time_counters)
        } else if self.grpc.vanishing.contains(&(id, o.zcc)) {
            o.kind_counters.max(0)
        } else {
            0
        }
    }

    /// Counters were just removed from `id`, which had `before` (`w4bugs2_vanishing_counters`):
    /// "When the last time counter is removed from this permanent, sacrifice it" (CR 702.63a),
    /// however they were removed.
    pub(super) fn w4bugs2_time_counters_removed(&mut self, id: ObjId, before: i32) {
        if before > 0 && self.w4bugs2_vanishing_counters(id) == 0 {
            let p = self.obj(id).controller;
            self.w4bugs2_push_time(id, p, W4Bugs2TimeTrigger::VanishSacrifice);
        }
    }

    /// `Effect::W4Bugs2TimeTrigger`: the trigger `item` resolves, if its source is still the object
    /// it was about (CR 400.7).
    pub(super) fn w4bugs2_time_trigger(&mut self, item: &StackItem) {
        let StackKind::W4Bugs2Time { zcc, what } = item.kind else {
            return;
        };
        let (id, p) = (item.source, item.controller);
        let o = self.obj(id);
        if o.zcc != zcc {
            return;
        }
        match what {
            W4Bugs2TimeTrigger::SuspendTick => {
                if o.zone == Zone::Exile && o.time_counters > 0 {
                    self.obj_mut(id).time_counters -= 1;
                    if self.obj(id).time_counters == 0 {
                        self.w4bugs2_push_time(id, p, W4Bugs2TimeTrigger::SuspendCast);
                    }
                }
            }
            W4Bugs2TimeTrigger::SuspendCast => {
                if o.zone == Zone::Exile {
                    let o = self.obj_mut(id);
                    o.cast_free = true;
                    o.suspend_haste = true;
                    self.free_casts.push(id);
                    self.free_caster = p; // the window opens once this has resolved
                }
            }
            W4Bugs2TimeTrigger::CopyVanishTick => {
                if o.zone == Zone::Battlefield && o.kind_counters > 0 {
                    let before = self.w4bugs2_vanishing_counters(id);
                    self.obj_mut(id).kind_counters -= 1;
                    self.w4bugs2_time_counters_removed(id, before);
                }
            }
            W4Bugs2TimeTrigger::VanishSacrifice => {
                // Only its controller can sacrifice it (CR 701.21a).
                if o.zone == Zone::Battlefield && o.controller == p && !self.cant_be_sacrificed(id) {
                    self.move_to(id, Zone::Graveyard);
                    self.sacrificed(id, p);
                }
            }
        }
    }

    /// `Effect::W4Bugs2UpkeepDraw`: the player `item` is about draws its amount of cards.
    pub(super) fn w4bugs2_upkeep_draw(&mut self, item: &StackItem) {
        if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
            // A dredge decision may be pending: the rest follows its answer.
            self.draws_with_dredge(vec![(q, item.amount.max(0) as u32)], false);
        }
    }

    /// `q` draws while nothing resolves (combat damage). Dredge can replace any draw (CR 702.52a),
    /// but the game can't stop here to ask, so such a draw is queued, and those after it, until a
    /// player would get priority (`w4bugs2_outside_draws`).
    pub(super) fn w4bugs2_draw_outside(&mut self, q: PlayerId) {
        if self.resolving.is_none() && (!self.t9.deferred.is_empty() || self.t9_draw_needs_choice(q)) {
            self.t9.deferred.push_back(q);
            self.t9.w4bugs2_marks.push_back(t9::W4Bugs2DrawMark::default());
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
}
