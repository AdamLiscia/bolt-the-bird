//! Push 4, lane bugs3: helpers for rules fixes.
use super::*;
use crate::effect::{GrowPcEffect, SubsystemEffect};

impl Game {
    // ---- Item 1: a spell's mana value ----

    /// The mana value of the spell `item`: X is the value chosen for it (CR 202.3e), a split card
    /// has only the half being cast (CR 709.3b), an Adventure or Omen only that half's cost
    /// (CR 715.3b, 720.3b), and a face-down spell none (CR 708.2a, through `def_of`).
    pub(super) fn w4bugs3_item_mv(&self, item: &StackItem) -> u32 {
        let def = self.def_of(item.source);
        let cost = match &def.omen {
            Some(o) if item.mode == Some(OMEN_MODE) && !def.subsystems.split_card => o.cost,
            _ => self.cast_mana_cost(item),
        };
        cost.mana_value() + cost.x as u32 * item.x as u32
    }

    /// "That spell's mana value": of the spell `spell` on the stack, or as it was cast if it has
    /// left the stack since (last known information, CR 608.2h).
    pub(super) fn w4bugs3_spell_mv(&self, spell: ObjId) -> u32 {
        self.items
            .iter()
            .rfind(|i| i.source == spell && i.kind == StackKind::Spell)
            .map_or(self.obj(spell).w4bugs3_spell_mv, |i| self.w4bugs3_item_mv(i))
    }

    // ---- Item 1b: the mana value of the spell a cascade casts ----

    /// Card `c`, offered in a free-cast window, may only be cast as a spell of mana value at most
    /// `max` (cascade, CR 702.85a: "if the resulting spell's mana value is less"; discover,
    /// CR 701.57a: "N or less").
    pub(super) fn w4bugs3_limit_free_cast(&mut self, c: ObjId, max: u32) {
        self.w4bugs3_free_cast_max.retain(|e| e.0 != c);
        self.w4bugs3_free_cast_max.push((c, max));
    }

    /// Whether casting `c` as `mode` from a free-cast window keeps to its limit: the half of a split
    /// card or the Adventure being cast is the spell that counts (CR 709.3b, 715.3b).
    pub(super) fn w4bugs3_free_cast_ok(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let Some(&(_, max)) = self.w4bugs3_free_cast_max.iter().find(|e| e.0 == c) else {
            return true;
        };
        let item = StackItem {
            x: mode.x,
            kicked: mode.kicked,
            alt: mode.alt,
            mode: mode.mode,
            ..Game::casting(c, p)
        };
        self.w4bugs3_item_mv(&item) <= max
    }

    // ---- Item 3: a player leaves while votes or secret choices are being made ----

    /// `p` just left the game. If a vote or a secret choice was being made: when it was the spell
    /// or ability of `p`, it has left the stack, so nothing more of it happens (CR 800.4a);
    /// otherwise `p` isn't asked and the others still are. Votes `p` had cast stay votes; what
    /// `p` had chosen for "each player/opponent chooses" isn't revealed, as `p` is no longer one of
    /// them. Returns whether the game already goes on (a new question, or the rest of the turn), so
    /// that `after_concede` has nothing left to do.
    pub(super) fn w4bugs3_voter_left(&mut self, p: PlayerId) -> bool {
        let Some(caster) = self.resolving.as_ref().map(|r| r.item.controller) else {
            return false;
        };
        let open = self.mpmd.vote.is_some()
            || self.lppb.pd_vote.is_some()
            || self.lppb.numbers.is_some()
            || !self.lpo.dilemma.is_empty()
            || !self.mppb.votes.is_empty();
        if !open {
            return false;
        }
        if caster == p {
            self.mpmd.vote = None;
            self.lppb.pd_vote = None;
            self.lppb.numbers = None;
            self.lpo.dilemma.clear();
            self.mppb.votes.clear();
            self.chosen_player = None;
            self.decision = None;
            let (source, kind) = {
                let r = self.resolving.as_mut().expect("resolving");
                r.remaining.clear();
                r.acts = false;
                (r.item.source, r.item.kind)
            };
            if kind == StackKind::Spell && self.obj(source).zone == Zone::Stack {
                self.move_to(source, Zone::Exile); // another player's card (CR 800.4a)
            }
            self.continue_resolving();
            if self.pending.player().is_some_and(|x| self.has_left(x)) {
                self.give_priority(p);
            }
            return true;
        }
        let asked = self.pending == Pending::Decide(p);
        let was = if asked { self.decision.take() } else { None };
        let vote = self.lppb.pd_vote.is_some() || !self.mppb.votes.is_empty();
        if let Some(v) = self.mpmd.vote.as_mut() {
            // Who has voted stays listed with their vote; who hadn't is no longer waited for.
            let voted = vote && v.choices.iter().any(|e| e.0 == p);
            if !voted {
                v.voters.retain(|&q| q != p);
                v.choices.retain(|e| e.0 != p);
            }
        }
        if let Some(v) = self.lppb.pd_vote.as_mut() {
            v.left.retain(|&q| q != p);
            if let Some(Decision::LpPbAsk { why, .. }) = was {
                self.pdv_ask_next(why);
            }
        } else if let Some(r) = self.lppb.numbers.as_mut() {
            r.left.retain(|&q| q != p);
            r.chosen.retain(|e| e.0 != p);
            if asked {
                self.lppb_number_next();
            }
        } else if let Some(Decision::SecretlyChooseCreature { .. }) = was {
            self.mpmd_close(); // Malik: the creatures left with their controller
        } else {
            self.lpo.dilemma.retain(|e| e.0 != p);
            if let Some(Decision::LpOSilenceOrSnitch { caster, card }) = was {
                match self.chain_after(p) {
                    Some(n) => self.ask(n, Decision::LpOSilenceOrSnitch { caster, card }),
                    None => self.w4bugs3_dilemma_count(card),
                }
            }
        }
        // Mob Verdict: the effect runs again (it waits in `remaining`) and asks the next voter.
        if !asked {
            // Malik: `p`'s creatures are gone, so there is nothing for the caster to choose.
            if let Some(Decision::SecretlyChooseCreature { victim, .. }) = self.decision {
                if victim == p {
                    self.mpmd_close();
                    self.decision = None;
                    self.continue_resolving();
                }
            }
            return true; // the player being asked is still here
        }
        self.decision.is_some()
    }

    /// Mob Verdict: the first player of `order` who hasn't voted.
    pub(super) fn w4bugs3_next_voter(&self, order: &[PlayerId]) -> Option<PlayerId> {
        let voted = |q: PlayerId| self.mppb.votes.iter().any(|v| v.0 == q);
        order.iter().copied().find(|&q| !voted(q))
    }

    /// Prisoner's Dilemma, more than two players: every choice is made, so they're revealed and
    /// counted. All silence: 4 to each; all snitch: 8 to each; else 12 to each who chose silence.
    pub(super) fn w4bugs3_dilemma_count(&mut self, card: ObjId) {
        self.mpmd_reveal();
        let all = std::mem::take(&mut self.lpo.dilemma);
        let silent = all.iter().filter(|e| e.1).count();
        for (q, s) in all.iter().copied() {
            let n = if silent == all.len() {
                4
            } else if silent == 0 {
                8
            } else if s {
                12
            } else {
                0
            };
            if n > 0 && !self.has_left(q) {
                self.deal_damage(card, Target::Player(q), n);
            }
        }
    }

    // ---- Items 5 and 6: untapping during another player's untap step ----

    /// Whether `id` can't untap at all (Blossombind's "can't become untapped"). "Doesn't untap
    /// during its controller's untap step" (its own, an Aura's or Intruder Alarm's) says nothing
    /// about another player's untap step (CR 502.3).
    pub(super) fn w4bugs3_cant_become_untapped(&self, id: ObjId) -> bool {
        self.attached_aura_has(id, |d| d.enchanted_cant_become_untapped)
    }

    // ---- Item 15: damage dealt in the form of -1/-1 counters ----

    /// Creature `id` was dealt `amount` damage by a source with infect: the counters are the result
    /// of damage that was dealt (CR 120.3d, 702.90c), so what looks at damage dealt to a creature
    /// sees it, in `deal_damage`'s order.
    pub(super) fn w4bugs3_dealt_as_counters(&mut self, source: ObjId, id: ObjId, amount: i32) {
        if amount <= 0 {
            return;
        }
        let (by, turn) = (self.obj(source).controller, self.turn);
        let o = self.obj_mut(id);
        if o.damage_by.0 != turn {
            o.damage_by = (turn, [0; MAX_SEATS]);
        }
        o.damage_by.1[by] += amount;
        let hit = (id, o.zcc);
        if self.keywords(source).has(Keywords::DEATHTOUCH) {
            self.w4bugs3_deathtouched.push(hit); // no damage is marked (CR 702.90c, 704.5h)
        }
        if self.grpd.on {
            self.grpd_creature_dealt_damage(id, amount); // She-Hulk (game/gr_pd.rs)
        }
        let before = self.triggered.len();
        self.fire_source(id, When::DealtDamage);
        for t in &mut self.triggered[before..] {
            t.amount = amount;
            t.extra = t.extra.or(Some(source));
        }
        if !self.lppa.watch.is_empty() {
            self.lppa_dealt_damage(id, amount); // Wrathful Red Dragon (game/lp_pa.rs)
        }
        if self.lppb.g5.damage_seen {
            self.g5_damaged(id, amount); // Smaug (game/grow5.rs)
        }
    }

    // ---- Item 14: one search for two cards that go to different places ----

    /// Whether the search that just ended is the first part of one search whose other part is next:
    /// "Search your library for up to two basic land cards, ... put one onto the battlefield tapped
    /// and the other into your hand, then shuffle" (Cultivate) is written as two `Effect::Search` in
    /// a row, but the library is searched once and shuffled once (CR 701.23, 608.2c). Only within
    /// one ability as written, so a mode with a search chosen twice stays two searches.
    pub(super) fn w4bugs3_search_goes_on(&self) -> bool {
        let Some(r) = self.resolving.as_ref() else {
            return false;
        };
        matches!(r.remaining.front(), Some(Effect::Search { .. }))
            && self
                .ability_of(&r.item)
                .effects
                .windows(2)
                .any(|w| matches!(w, [Effect::Search { .. }, Effect::Search { .. }]))
    }

    // ---- Item 17b: mana that paid for a Signet isn't spent on the spell ----

    /// What was spent on the spell itself of a payment through Signets and the like (`paid_mana_plan`:
    /// `used`, the whole `bill`, `all` the mana, `paid` the ones that paid): the part of `cost` that
    /// mana paid, and that mana. The rest paid for the Signets' own abilities (CR 605.3a), so its
    /// colors don't count for converge. Which mana did which is the player's choice: the one that
    /// leaves the most colors, as in `mana::spent_colors`.
    pub(super) fn w4bugs3_paid_mana_spent(
        &mut self,
        (p, spell): (PlayerId, PayFor),
        cost: &ManaCost,
        (used, bill): (&[ObjId], ManaCost),
        all: &[(Option<ObjId>, ManaSource)],
        paid: &[usize],
    ) -> (ManaCost, Vec<ManaSource>) {
        let made = self.w4bugs3_signets_make(p, used);
        let snow = |id: ObjId| self.types_of(id).snow;
        let mut at = all.len() - made.iter().map(|m| m.1).sum::<usize>();
        let (mut own, mut convoked) = (Vec::new(), Vec::new());
        for &i in paid.iter().filter(|&&i| i < at) {
            if self.w4bugs3_convokes(p, spell, all[i].0, &all[i].1) {
                convoked.push(all[i].1.colors);
            } else {
                own.push((all[i].1, all[i].0.is_some_and(snow)));
            }
        }
        let mut filters: Vec<(ManaCost, Vec<Unit>)> = Vec::new();
        for ((input, n), &f) in made.into_iter().zip(used) {
            let mine = (at..at + n).filter(|i| paid.contains(i));
            filters.push((input, mine.map(|i| (all[i].1, snow(f))).collect()));
            at += n;
        }
        self.w4bugs3_convoked_now.extend(convoked.iter().copied());
        self.w4bugs3_spent_through(*cost, own, convoked, filters)
            .unwrap_or_else(|| (bill, paid.iter().map(|&i| all[i].1).collect()))
    }

    /// What was spent on the spell of a payment through Signets or a Devotee (`W4Bugs3Through`), which
    /// is remembered, and the most {C} and {S} it can have been. `None`: they can't pay.
    fn w4bugs3_spent_through(
        &mut self,
        cost: ManaCost,
        own: Vec<Unit>,
        convoked: Vec<[bool; 5]>,
        filters: Vec<(ManaCost, Vec<Unit>)>,
    ) -> Option<(ManaCost, Vec<ManaSource>)> {
        let through = W4Bugs3Through {
            payment: self.spent_mana_now.0.len(),
            cost,
            own,
            convoked,
            filters,
        };
        let most = |want: &dyn Fn(&Unit) -> bool| {
            let best = through.best(&|rest, units| w4bugs3_most(rest, units, want));
            best.map_or(0, |b| b.0)
        };
        self.colorless_paid += most(&|u| Game::only_colorless(&u.0));
        self.snow_paid += most(&|u| u.1);
        let colors = through.best(&|rest, units| {
            let units: Vec<ManaSource> = units.iter().map(|u| u.0).collect();
            mana::pay(rest, &units).map(|_| mana::spent_colors(rest, &units).count_ones())
        });
        self.w4bugs3_through_now = Some(through);
        colors.map(|(_, rest, units)| (rest, units.into_iter().map(|u| u.0).collect()))
    }

    /// The same for a payment without Signets: `units` (from `ids`) paid `fixed`, which is `cost`, or
    /// `cost` with the pip that a Devotee's mana pays ("{1}: Add {W}, {B}, or {G}.") turned into its
    /// {1}.
    pub(super) fn w4bugs3_direct_spent(
        &mut self,
        (p, spell): (PlayerId, PayFor),
        cost: &ManaCost,
        fixed: &ManaCost,
        ids: &[Option<ObjId>],
        units: Vec<ManaSource>,
    ) -> (ManaCost, Vec<ManaSource>) {
        let devotee = (0..5).find(|&c| cost.colored[c] > fixed.colored[c]);
        let convokes: Vec<bool> = ids
            .iter()
            .zip(&units)
            .map(|(&id, m)| self.w4bugs3_convokes(p, spell, id, m))
            .collect();
        if devotee.is_none() && !convokes.contains(&true) {
            return (*fixed, units);
        }
        let (mut own, mut convoked) = (Vec::new(), Vec::new());
        for ((&id, m), &c) in ids.iter().zip(&units).zip(&convokes) {
            if c {
                convoked.push(m.colors);
            } else {
                own.push((*m, id.is_some_and(|x| self.types_of(x).snow)));
            }
        }
        self.w4bugs3_convoked_now.extend(convoked.iter().copied());
        let Some(c) = devotee else {
            let own: Vec<ManaSource> = own.iter().map(|u: &Unit| u.0).collect();
            return w4bugs3_spent_by_mana(cost, &own, &convoked).unwrap_or((*fixed, units));
        };
        let input = ManaCost {
            generic: 1,
            ..ManaCost::default()
        };
        let made = (ManaSource::of(&[crate::Color::ALL[c]]), false);
        self.w4bugs3_spent_through(*cost, own, convoked, vec![(input, vec![made])])
            .unwrap_or((*fixed, units))
    }

    /// Whether `id` paid by convoking, not with mana: "you may tap an untapped creature you control
    /// rather than pay that mana" (CR 702.51a), so its color isn't one of the mana spent. Improvise
    /// says the same of an artifact (CR 702.126a).
    pub(super) fn w4bugs3_convokes(
        &self,
        p: PlayerId,
        spell: PayFor,
        id: Option<ObjId>,
        m: &ManaSource,
    ) -> bool {
        id.is_some_and(|x| {
            let sources = self.convoke_sources(p, None, spell);
            sources.iter().any(|s| (s.0, &s.1) == (x, m))
        })
    }

    // ---- Item 17d: no mana was spent on a copy ----

    /// Converge: the colors of mana spent to cast the spell that's resolving. A copy isn't cast
    /// (CR 707.10), so none (the rulings of 2015-08-25: "If a spell with a converge ability is
    /// copied, no mana was spent to cast the copy").
    pub(super) fn w4bugs3_converge(&self, item: &StackItem) -> u32 {
        if item.kind == StackKind::SpellCopy {
            0
        } else {
            self.lppa_converge(item.source)
        }
    }

    // ---- Items 17d, 23: a condition about how the source was cast ----

    /// `condition_holds` for `ability`, `item`'s, with the conditions that ask how its source was cast.
    pub(super) fn w4bugs3_condition_holds(&self, ability: &Ability, item: &StackItem) -> bool {
        match ability.condition {
            Some(Condition::ColorlessSpentAtLeast(n)) if item.kind == StackKind::SpellCopy => n == 0,
            Some(Condition::XAtLeast(n)) => self.w4bugs3_source_x(item) >= n,
            _ => self.condition_holds(ability, item.controller, item.source),
        }
    }

    // ---- Item 23: the X of a source that has left ----

    /// The X that `item`'s source was cast with (CR 107.3m): as it last was on the battlefield if it
    /// has left since (CR 608.2h), even if it's back as a new object.
    pub(super) fn w4bugs3_source_x(&self, item: &StackItem) -> u8 {
        let o = self.obj(item.source);
        let at = item.source_zcc.unwrap_or(o.zcc);
        if at == o.zcc && matches!(o.zone, Zone::Battlefield | Zone::Stack) {
            return o.x;
        }
        // (`zcc + 1`: it left before its trigger was put on the stack.)
        let (zcc, x) = o.w4bugs3_last_x;
        if zcc == at || (at == o.zcc && zcc.checked_add(1) == Some(at)) {
            x
        } else {
            o.x
        }
    }

    // ---- Item A: a Signet's cost isn't paid with its own mana ----

    /// What each of `used` costs and how many mana it makes. (`paid_mana_plan` puts their mana at the
    /// end of its sources, in this order.)
    fn w4bugs3_signets_make(&self, p: PlayerId, used: &[ObjId]) -> Vec<(ManaCost, usize)> {
        used.iter()
            .map(|&f| {
                let d = self.def_of(f);
                let (input, mut outputs) = d.paid_mana.expect("a two-mana source");
                if self.grpd.on && d.gr_pd.commander_identity_mana {
                    outputs = [self.grpd_palace_output(p), ManaSource::default()];
                    // Opal Palace
                }
                let n = outputs.iter().filter(|m| m.colorless || m.colors.contains(&true));
                (input, n.count())
            })
            .collect()
    }

    /// Which of `all` pay `cost` and the costs of the Signets `used` (together, `bill`), each Signet's
    /// with mana that's there before it makes its own: a cost is paid before the ability it's for
    /// resolves (CR 602.2b, 601.2h), a mana ability's too (CR 605.3a), so no Signet, and no ring of
    /// them, pays for itself. `None`: they can't. The payer's own choice stands when it's one of
    /// those.
    pub(super) fn w4bugs3_fair_payment(
        &self,
        (p, spell): (PlayerId, PayFor),
        cost: &ManaCost,
        (used, bill): (&[ObjId], &ManaCost),
        all: &[(Option<ObjId>, ManaSource)],
    ) -> Option<Vec<usize>> {
        let plain: Vec<ManaSource> = all.iter().map(|s| s.1).collect();
        let paid = mana::pay(bill, &plain)?;
        let made = self.w4bugs3_signets_make(p, used);
        let own = all.len() - made.iter().map(|m| m.1).sum::<usize>();
        let mut at = own;
        let filters: Vec<(ManaCost, Vec<usize>)> = made
            .into_iter()
            .map(|(input, n)| {
                at += n;
                (input, (at - n..at).collect())
            })
            .collect();
        // A convoking creature pays for the spell only (CR 702.51a).
        let feeds: Vec<bool> = all
            .iter()
            .map(|s| !self.w4bugs3_convokes(p, spell, s.0, &s.1))
            .collect();
        let mine: Vec<usize> = (0..own).filter(|i| paid.contains(i)).collect();
        let its: Vec<(ManaCost, Vec<usize>)> = filters
            .iter()
            .map(|(k, v)| (*k, v.iter().copied().filter(|i| paid.contains(i)).collect()))
            .collect();
        if w4bugs3_fair(cost, &plain, &feeds, &its, mine).is_some() {
            return Some(paid);
        }
        w4bugs3_fair(cost, &plain, &feeds, &filters, (0..own).collect())
    }

    // ---- Item B: what was convoked isn't mana spent ----

    /// The amount of mana spent to cast `card` for `cost`: all of it but what creatures convoked and
    /// artifacts improvised, one mana each ("rather than pay that mana", CR 702.51a, 702.126a), and
    /// each {B} paid with life (K'rrik: "you may pay 2 life rather than pay that mana").
    /// Remembers them for `w4bugs3_convoked_could_include`.
    pub(super) fn w4bugs3_mana_spent(&mut self, card: ObjId, cost: &ManaCost) -> u32 {
        self.w4bugs3_through.retain(|e| e.0 != card);
        if let Some(t) = self.w4bugs3_through_now.take() {
            self.w4bugs3_through.push((card, t));
        }
        self.w4bugs3_convoked.retain(|e| e.0 != card);
        let convoked = std::mem::take(&mut self.w4bugs3_convoked_now);
        let life = std::mem::take(&mut self.w4bugs3_life_now);
        let n = convoked.len() as u32 + u32::from(life);
        if n > 0 {
            let mut by_mana = *cost;
            by_mana.colored[2] = by_mana.colored[2].saturating_sub(life);
            self.w4bugs3_convoked.push((card, by_mana, convoked));
        }
        cost.mana_value().saturating_sub(n)
    }

    /// `spent_could_include` for a spell that was partly convoked, or paid for through Signets or a
    /// Devotee: whether the mana spent on the spell itself could have made the colored pips that the
    /// creatures left, plus `extra`. `None`: it wasn't.
    pub(super) fn w4bugs3_convoked_could_include(&self, card: ObjId, extra: [u8; 5]) -> Option<bool> {
        let entry = self.w4bugs3_convoked.iter().find(|e| e.0 == card);
        let through = self.w4bugs3_through.iter().find(|e| e.0 == card).map(|e| &e.1);
        if entry.is_none() && through.is_none() {
            return None;
        }
        let (_, (pays, _)) = self.spent_mana.iter().find(|e| e.0 == card)?;
        let (_, _, pips) = self.spent_sources.iter().find(|e| e.0 == card)?;
        let (cost, convoked) = match entry {
            Some((_, cost, convoked)) => (*cost, convoked.as_slice()),
            None => {
                let cost = ManaCost {
                    colored: *pips,
                    ..ManaCost::default()
                };
                (cost, &[][..])
            }
        };
        let needs: Vec<ManaCost> = w3c_p::convoke_ways(&cost, convoked)
            .iter()
            .map(|(left, _)| ManaCost {
                colored: std::array::from_fn(|c| left.colored[c] + extra[c]),
                ..ManaCost::default()
            })
            .collect();
        let enough = |units: &[ManaSource]| needs.iter().any(|k| mana::pay(k, units).is_some());
        // The payments but the one through Signets.
        let others = pays.iter().enumerate();
        let others = others.filter(|(i, _)| through.is_none_or(|t| t.payment != *i));
        let others: Vec<ManaSource> = others.flat_map(|(_, (_, u))| u.iter().copied()).collect();
        let Some(t) = through else {
            return Some(enough(&others));
        };
        let best = t.best(&|rest, units| {
            let mut units: Vec<ManaSource> = units.iter().map(|u| u.0).collect();
            mana::pay(rest, &units)?;
            units.extend(others.iter().copied());
            enough(&units).then_some(1)
        });
        Some(best.is_some())
    }

    // ---- Devotion: a back face without a mana cost ----

    /// Whether permanent `id` shows the back face of a transforming card. It has the front's mana
    /// value (CR 202.3b), for which its `cost` is the front's, but no mana cost, so no mana symbols
    /// (CR 202.1b, 700.5). A modal card's back face has its own cost.
    pub(super) fn w4bugs3_back_without_cost(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.transformed && !o.face_down && {
            let d = self.w4bugs3_both_faces(id);
            d.back.is_some() && !d.modal_back
        }
    }

    // ---- Deathtouch counts until state-based actions are checked ----

    /// State-based actions have looked at the damage dealt by sources with deathtouch: a creature that
    /// wasn't destroyed (it's indestructible, or regenerated) isn't later, unless it's dealt more
    /// (CR 702.2b, 704.5h). Phased-out ones too.
    pub(super) fn w4bugs3_deathtouch_checked(&mut self) {
        for k in 0..self.battlefield.len() {
            let id = self.battlefield[k];
            self.obj_mut(id).deathtouched = false;
        }
        for k in 0..self.phased_out.len() {
            let id = self.phased_out[k].0;
            self.obj_mut(id).deathtouched = false;
        }
    }

    // ---- The same card cast again while a trigger about its first cast waits ----

    /// `card` is being cast. Triggers still waiting about "that spell" it was before (it was returned
    /// to its owner's hand in response, say) keep what that spell was, a different object
    /// (CR 400.7, 608.2h): its mana value or the mana spent on it, as `amount` -1 - n, which no other
    /// trigger of these effects uses.
    pub(super) fn w4bugs3_cast_again(&mut self, card: ObjId) {
        let o = self.obj(card);
        let (mv, spent) = (o.w4bugs3_spell_mv, o.mana_spent);
        let was = |i: &StackItem| {
            let trigger = matches!(i.kind, StackKind::Trigger(_));
            if !trigger || i.extra != Some(card) || i.amount < 0 {
                return None;
            }
            self.ability_of(i).effects.iter().find_map(|e| match e {
                Effect::Cascade
                | Effect::RevealTopMvMayCastOneFree
                | Effect::SearchCreatureLesserManaValue
                | Effect::CreateTokenXxTriggeringSpellManaValue { .. }
                | Effect::GrowPc(
                    GrowPcEffect::DiscoverSpellManaValue | GrowPcEffect::TokensPerSpellManaValue { .. },
                ) => Some(mv),
                Effect::IncrementSelf | Effect::Subsystem(SubsystemEffect::DamageManaSpentOnThatSpell(_)) => {
                    Some(spent)
                }
                _ => None,
            })
        };
        let on_stack: Vec<Option<u32>> = self.items.iter().map(was).collect();
        let waiting: Vec<Option<u32>> = self.triggered.iter().map(was).collect();
        for (i, n) in self.items.iter_mut().zip(on_stack) {
            i.amount = n.map_or(i.amount, |n| -1 - n as i32);
        }
        for (i, n) in self.triggered.iter_mut().zip(waiting) {
            i.amount = n.map_or(i.amount, |n| -1 - n as i32);
        }
    }

    /// The mana value of `spell`, which the trigger `item` is about (`w4bugs3_cast_again`).
    pub(super) fn w4bugs3_trigger_mv(&self, item: &StackItem, spell: ObjId) -> u32 {
        if item.amount < 0 {
            return (-1 - item.amount) as u32;
        }
        self.w4bugs3_spell_mv(spell)
    }

    /// The mana spent on `spell`, which the trigger `item` is about (`w4bugs3_cast_again`).
    pub(super) fn w4bugs3_trigger_spent(&self, item: &StackItem, spell: ObjId) -> u32 {
        if item.amount < 0 {
            return (-1 - item.amount) as u32;
        }
        self.obj(spell).mana_spent
    }
}

/// A unit of mana that paid, and whether a snow source made it.
type Unit = (ManaSource, bool);

/// A payment through Signets, filter lands or a Devotee: `convoked` creatures (their colors) pay their
/// part of `cost`, and the rest is paid with `own` and with what `filters` made (what each costs, and
/// its mana), once each filter's cost is paid with mana made before it. It's `Game::spent_mana_now`'s
/// payment number `payment`. (Items 17a, 17b, B)
#[derive(Clone, Debug)]
pub struct W4Bugs3Through {
    payment: usize,
    cost: ManaCost,
    own: Vec<Unit>,
    convoked: Vec<[bool; 5]>,
    filters: Vec<(ManaCost, Vec<Unit>)>,
}

/// How good a payment is: of what mana paid of the cost, and the mana that was there for it. `None`:
/// it doesn't pay.
type Score<'a> = dyn Fn(&ManaCost, &[Unit]) -> Option<u32> + 'a;

impl W4Bugs3Through {
    /// Of all the ways to pay, the one with the best `score`: that score, what mana paid of the cost,
    /// and that mana. Which mana paid for which is the player's choice, so the best one for them counts.
    fn best(&self, score: &Score) -> Option<(u32, ManaCost, Vec<Unit>)> {
        let code = |(m, snow): &Unit| {
            let colors = (0..5).filter(|&c| m.colors[c]).fold(0u8, |a, c| a | 1 << c);
            colors | u8::from(m.colorless) << 5 | u8::from(*snow) << 6
        };
        let costs = w3c_p::convoke_ways(&self.cost, &self.convoked);
        let mut best: Option<(u32, ManaCost, Vec<Unit>)> = None;
        let mut seen: Vec<(u32, Vec<u8>)> = Vec::new();
        let mut open = vec![((1u32 << self.filters.len()) - 1, self.own.clone())];
        while let Some((left, mut units)) = open.pop() {
            units.sort_by_key(code);
            let key = (left, units.iter().map(code).collect());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            if left == 0 {
                for (rest, _) in &costs {
                    if let Some(n) = score(rest, &units) {
                        if best.as_ref().is_none_or(|b| n > b.0) {
                            best = Some((n, *rest, units.clone()));
                        }
                    }
                }
                continue;
            }
            for (f, (input, outputs)) in self.filters.iter().enumerate() {
                if left >> f & 1 == 0 {
                    continue;
                }
                // Each way to take the mana that pays its cost: (what's taken, what's left).
                let mut ways: Vec<(Vec<Unit>, Vec<Unit>)> = vec![(Vec::new(), units.clone())];
                for _ in 0..input.mana_value() {
                    let mut next = Vec::new();
                    for (taken, rest) in &ways {
                        for i in (0..rest.len()).filter(|&i| i == 0 || rest[i] != rest[i - 1]) {
                            let (mut taken, mut rest) = (taken.clone(), rest.clone());
                            taken.push(rest.remove(i));
                            next.push((taken, rest));
                        }
                    }
                    ways = next;
                }
                for (taken, mut rest) in ways {
                    let plain: Vec<ManaSource> = taken.iter().map(|u| u.0).collect();
                    if mana::pay(input, &plain).is_some() {
                        rest.extend(outputs.iter().copied());
                        open.push((left & !(1 << f), rest));
                    }
                }
            }
        }
        best
    }
}

/// The most of `units` that `want` when they pay `cost`. `None`: they don't.
fn w4bugs3_most(cost: &ManaCost, units: &[Unit], want: &dyn Fn(&Unit) -> bool) -> Option<u32> {
    let pay = |have: &[Unit]| {
        let units: Vec<ManaSource> = have.iter().map(|u| u.0).collect();
        mana::pay(cost, &units)
    };
    pay(units)?;
    let mut have = units.to_vec();
    let mut i = 0;
    while i < have.len() {
        let u = have[i];
        if !want(&u) {
            have.remove(i);
            if pay(&have).is_some() {
                continue; // it can do without this one
            }
            have.insert(i, u);
        }
        i += 1;
    }
    Some(pay(&have)?.into_iter().filter(|&k| want(&have[k])).count() as u32)
}

/// What the mana `own` paid of `cost` when `convoked` creatures (their colors) paid the rest, and that
/// mana, with the most colors. `None`: they can't. (Item 17a)
fn w4bugs3_spent_by_mana(
    cost: &ManaCost,
    own: &[ManaSource],
    convoked: &[[bool; 5]],
) -> Option<(ManaCost, Vec<ManaSource>)> {
    let mut best: Option<(u32, ManaCost)> = None;
    for (rest, _) in w3c_p::convoke_ways(cost, convoked) {
        if mana::pay(&rest, own).is_some() {
            let n = mana::spent_colors(&rest, own).count_ones();
            if best.is_none_or(|b| n > b.0) {
                best = Some((n, rest));
            }
        }
    }
    best.map(|b| (b.1, own.to_vec()))
}

/// What tells units of mana apart in `w4bugs3_fair`: whether it can pay for a filter, its colors, and
/// whether it's colorless.
type Kind = (bool, [bool; 5], bool);

/// Which of `all` (numbers in it) pay `cost` and each of `filters` (what it costs, the mana it makes),
/// each filter's cost with some of `own` or with mana that another made before it. Only the mana in
/// `feeds` can pay for a filter. (Item A)
fn w4bugs3_fair(
    cost: &ManaCost,
    all: &[ManaSource],
    feeds: &[bool],
    filters: &[(ManaCost, Vec<usize>)],
    own: Vec<usize>,
) -> Option<Vec<usize>> {
    let key = |&i: &usize| (feeds[i], all[i].colors, all[i].colorless);
    let breadth = |i: usize| all[i].colors.iter().filter(|&&c| c).count() + usize::from(all[i].colorless);
    let mut seen: Vec<(u32, Vec<Kind>)> = Vec::new();
    let mut open = vec![((1u32 << filters.len()) - 1, own, Vec::new())];
    while let Some((left, mut have, spent)) = open.pop() {
        have.sort_by_key(|i| (std::cmp::Reverse(breadth(*i)), key(i), *i));
        let kinds = (left, have.iter().map(key).collect());
        if seen.contains(&kinds) {
            continue;
        }
        seen.push(kinds);
        if left == 0 {
            let units: Vec<ManaSource> = have.iter().map(|&i| all[i]).collect();
            if let Some(v) = mana::pay(cost, &units) {
                return Some(v.into_iter().map(|k| have[k]).chain(spent).collect());
            }
            continue;
        }
        for (f, (input, makes)) in filters.iter().enumerate() {
            if left >> f & 1 == 0 {
                continue;
            }
            // Each way to take the mana that pays its cost: (what's taken, what's left).
            let mut ways: Vec<(Vec<usize>, Vec<usize>)> = vec![(Vec::new(), have.clone())];
            for _ in 0..input.mana_value() {
                let mut next = Vec::new();
                for (taken, rest) in &ways {
                    for k in 0..rest.len() {
                        if !feeds[rest[k]] || (k > 0 && key(&rest[k]) == key(&rest[k - 1])) {
                            continue;
                        }
                        let (mut taken, mut rest) = (taken.clone(), rest.clone());
                        taken.push(rest.remove(k));
                        next.push((taken, rest));
                    }
                }
                ways = next;
            }
            for (taken, mut rest) in ways {
                let units: Vec<ManaSource> = taken.iter().map(|&i| all[i]).collect();
                if mana::pay(input, &units).is_some() {
                    rest.extend(makes.iter().copied());
                    let spent = spent.iter().copied().chain(taken).collect();
                    open.push((left & !(1 << f), rest, spent));
                }
            }
        }
    }
    None
}
