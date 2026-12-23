//! Pool-grow round 6, lane PC: the engine pieces for the cards of `grow_rounds.json[5]` (scripts:
//! bolt-cards/src/scripts/pg_grow_r6_pc.rs). The state lives on `GrowPcState` (game/gr_pc.rs); each
//! hook in game.rs runs only while `GrowPcState::on` (a card with a round 2 or round 6 piece has
//! been in this game) or while its own pending state is set.

use super::*;
use crate::effect::GrowPcEffect;

impl Game {
    pub(super) fn grpc6_effect(&mut self, item: &StackItem, legal: &[bool], e: GrowPcEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            GrowPcEffect::AddGreenPerCreatureYouControl => {
                let n = self.creatures(p).count();
                for _ in 0..n {
                    self.players[p].pool.push(ManaSource::of(&[crate::Color::Green]));
                }
            }
            GrowPcEffect::PitExile => {
                let zcc = self.obj(src).zcc;
                let there = self.w4bugs28_source_there(item); // not a new one (lane bugs60)
                for slot in 0..item.targets.len() as u8 {
                    let Some(c) = Game::slot_object(item, legal, slot) else {
                        continue;
                    };
                    if self.obj(c).zone != Zone::Graveyard {
                        continue;
                    }
                    self.move_to(c, Zone::Exile);
                    if there && self.obj(c).zone == Zone::Exile {
                        let czcc = self.obj(c).zcc;
                        self.grpc.pit.push((src, zcc, c, czcc));
                    }
                }
            }
            GrowPcEffect::RedPerNamesakeInGraveyards => {
                let name = self.def_of(src).name.clone();
                let n = self
                    .seats()
                    .flat_map(|q| self.players[q].graveyard.iter())
                    .filter(|&&c| self.def_of(c).name == name)
                    .count();
                for _ in 0..n {
                    self.players[p].pool.push(ManaSource::of(&[crate::Color::Red]));
                }
            }
            GrowPcEffect::ManaPerSacrificedMv { red_too } => {
                // The sacrificed creature's mana value as it last existed (CR 608.2h).
                let x = item.extra.map_or(0, |c| self.def_of(c).cost.mana_value());
                let colors: &[crate::Color] = if red_too {
                    &[crate::Color::Black, crate::Color::Red]
                } else {
                    &[crate::Color::Black]
                };
                // Each mana's color among `colors` is chosen as it's spent ("in any combination").
                for _ in 0..x {
                    self.players[p].pool.push(ManaSource::of(colors));
                }
            }
            GrowPcEffect::TokensPerCounterOnSource { def } => {
                // "For each counter on this creature": every kind, as it last existed (it was
                // sacrificed to pay the cost).
                let n = if self.w4bugs28_source_there(item) {
                    self.counter_total(src)
                } else {
                    let o = self.obj(src);
                    let (plus, stun, _) = o.last_counters;
                    plus.abs() + stun.max(0) + o.kind_counters.max(0)
                };
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            GrowPcEffect::LoseKeywordsEot { slot, keywords } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.grpc.on = true; // the keyword hook reads it from now on
                        let zcc = self.obj(x).zcc;
                        let turn = self.turn;
                        self.grpc.lost.push((x, zcc, turn, keywords));
                    }
                }
            }
            GrowPcEffect::MaySacrificePermanent => {
                if self.permanents(p).next().is_some() {
                    self.grpc.sacrifice_any = true;
                    self.ask(p, Decision::SacrificeNonland);
                } else {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            GrowPcEffect::ShallowGrave => {
                // "The top creature card of your graveyard" (its newest card is on top).
                let top = self.players[p]
                    .graveyard
                    .iter()
                    .rev()
                    .copied()
                    .find(|&c| self.def_of(c).types.creature);
                if let Some(c) = top {
                    let one = StackItem {
                        targets: vec![Chosen::Object(c, self.obj(c).zcc)],
                        ..item.clone()
                    };
                    self.run_effect(&one, &[true], Effect::ReanimateHasteExileAtEnd(0));
                }
            }
            GrowPcEffect::StingingStudy => {
                let mine = self.grpc_study_commanders(p);
                let distinct: Vec<u32> = {
                    let mut v: Vec<u32> = mine.iter().map(|&c| self.def_of(c).cost.mana_value()).collect();
                    v.sort();
                    v.dedup();
                    v
                };
                match distinct.len() {
                    0 => {}
                    1 => self.grpc_study(p, distinct[0]),
                    _ => {
                        // Two commanders with different mana values: you choose one.
                        self.grpc.study = true;
                        self.ask(
                            p,
                            Decision::PickOneOf {
                                cards: mine,
                                to_hand: false,
                            },
                        );
                    }
                }
            }
            GrowPcEffect::AnimistsAwakening => {
                let x = item.x as usize;
                let mut lands = Vec::new();
                let mut rest = Vec::new();
                for _ in 0..x {
                    let Some(c) = self.players[p].library.pop() else {
                        break;
                    };
                    if self.def_of(c).types.land {
                        lands.push(c);
                    } else {
                        rest.push(c);
                    }
                }
                let mastery = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| {
                        let t = self.def_of(c).types;
                        t.instant || t.sorcery
                    })
                    .count()
                    >= 2;
                for &c in &lands {
                    self.players[p].library.push(c);
                    self.move_to(c, Zone::Battlefield);
                    self.w4bugs16_put_tapped(c);
                    if mastery {
                        self.obj_mut(c).tapped = false; // spell mastery: "untap those lands"
                    }
                }
                self.rng.shuffle(&mut rest);
                for c in rest {
                    self.players[p].library.insert(0, c);
                }
            }
            GrowPcEffect::PermanentFromHandMvAtMostLandsTapped => {
                let lands = self.permanents(p).filter(|&x| self.types_of(x).land).count() as u32;
                let any = self.players[p].hand.iter().any(|&c| {
                    self.def_of(c).types.is_permanent() && self.def_of(c).cost.mana_value() <= lands
                });
                if any {
                    self.grpc.hand_mv_cap = Some(lands);
                    self.ask(p, Decision::PermanentsFromHandUpTo { left: 1 });
                }
            }
            GrowPcEffect::GreenCreatureFromHand => {
                let any = self.players[p]
                    .hand
                    .iter()
                    .any(|&c| self.def_of(c).types.creature && self.def_of(c).colors[4]);
                if any {
                    self.grpc.green_only = true;
                    self.ask(p, Decision::MayCreatureFromHand);
                }
            }
            GrowPcEffect::CountersOnYourCreaturesSourcePower => {
                // X is the source's power as the ability resolves (as it last existed, CR 608.2h).
                let x = self.w4bugs39_source_power(item);
                if x > 0 {
                    for c in self.creatures(p).collect::<Vec<_>>() {
                        self.add_counters(c, x);
                    }
                }
            }
            GrowPcEffect::DamageOpponentsAndTheirPlaneswalkersPerLandCard => {
                let x = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.land)
                    .count() as i32;
                if x <= 0 {
                    return;
                }
                for q in self.opponents(p).collect::<Vec<_>>() {
                    self.deal_damage(src, Target::Player(q), x);
                    let walkers: Vec<ObjId> = self
                        .permanents(q)
                        .filter(|&w| self.types_of(w).planeswalker)
                        .collect();
                    for w in walkers {
                        self.deal_damage(src, Target::Object(w), x);
                    }
                }
            }
            GrowPcEffect::CodieNextSpell => {
                self.grpc.on = true;
                let turn = self.turn;
                self.grpc.codie.retain(|e| e.2 == turn);
                self.grpc.codie.push((p, src, turn));
            }
            GrowPcEffect::CodieExileUntilLesser => {
                // "Exile cards from the top of your library until you exile an instant or sorcery
                // card with lesser mana value" than the spell (its mana value as it was cast).
                let mv = item.amount.max(0) as u32;
                let mut rest = Vec::new();
                let mut found = None;
                while let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Exile);
                    let d = self.def_of(c);
                    if (d.types.instant || d.types.sorcery) && d.cost.mana_value() < mv {
                        found = Some(c);
                        break;
                    }
                    rest.push(c);
                }
                if let Some(c) = found {
                    let turn = self.turn;
                    let o = self.obj_mut(c);
                    o.playable = Some((p, turn));
                    o.cast_free = true;
                }
                self.rng.shuffle(&mut rest);
                for c in rest {
                    if self.obj(c).zone == Zone::Exile {
                        self.put_on_bottom(c);
                    }
                }
            }
            GrowPcEffect::RevealCreatureFromHandOrTop => {
                // The player reveals any card from their hand or the top card of their library; only
                // a creature card does anything.
                let mut cards = self.players[p].hand.clone();
                if let Some(&top) = self.players[p].library.last() {
                    cards.push(top);
                }
                if cards.iter().any(|&c| self.def_of(c).types.creature) {
                    self.grpc.korvecdal = true;
                    self.ask(
                        p,
                        Decision::PickOneOf {
                            cards,
                            to_hand: false,
                        },
                    );
                }
            }
            GrowPcEffect::FinaleCast => {
                let copies = item.x >= 10;
                for slot in 0..item.targets.len() as u8 {
                    let Some(c) = Game::slot_object(item, legal, slot) else {
                        continue;
                    };
                    if self.obj(c).zone != Zone::Graveyard {
                        continue;
                    }
                    let zcc = self.obj(c).zcc;
                    self.lpp.exile_casts.push((c, zcc)); // exiled instead of a graveyard (game/lp_p.rs)
                    self.obj_mut(c).cast_free = true;
                    self.free_casts.push(c);
                    self.free_caster = p;
                    self.grpc.on = true;
                    self.grpc.finale_window = true;
                    if copies {
                        self.grpc.on = true;
                        self.grpc.finale_copy.push(c);
                    }
                }
            }
            GrowPcEffect::PrepareSourceWhenSlotHitsPlayer(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield && self.obj(src).zone == Zone::Battlefield {
                        self.prepare.on = true;
                        self.prepare_mark_on_hit(c, src);
                    }
                }
            }
            _ => unreachable!("not a round 6 effect: {e:?}"),
        }
    }

    /// Stinging Study: the commanders `p` owns on the battlefield or in the command zone.
    fn grpc_study_commanders(&self, p: PlayerId) -> Vec<ObjId> {
        [self.commanders[p], self.partners[p]]
            .into_iter()
            .flatten()
            .filter(|&c| self.obj(c).owner == p)
            .filter(|&c| matches!(self.obj(c).zone, Zone::Battlefield | Zone::Command))
            .collect()
    }

    fn grpc_study(&mut self, p: PlayerId, x: u32) {
        for _ in 0..x {
            self.draw(p);
        }
        self.lose_life(p, x as i32);
    }

    /// Stinging Study: `p` chose commander `c`; X is its mana value.
    pub(super) fn grpc_study_picked(&mut self, p: PlayerId, c: ObjId) {
        self.grpc.study = false;
        let x = self.def_of(c).cost.mana_value();
        self.grpc_study(p, x);
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }

    /// The Turbulent lands: `id` entering under `p` enters tapped unless `p`'s opponents control
    /// N or more lands together.
    pub(super) fn grpc_enters_tapped(&self, id: ObjId, p: PlayerId) -> bool {
        let n = self.def_of(id).gr_pc.enters_tapped_unless_opponents_lands;
        n > 0 && {
            let lands: usize = self
                .opponents(p)
                .map(|q| self.permanents(q).filter(|&x| self.types_of(x).land).count())
                .sum();
            lands < n as usize
        }
    }

    /// Pit of Offerings: {C}, or one mana of any of the exiled cards' colors.
    pub(super) fn grpc_pit_mana(&self, id: ObjId) -> ManaSource {
        let zcc = self.obj(id).zcc;
        let mut m = ManaSource {
            colorless: true,
            ..ManaSource::default()
        };
        for &(pit, z, c, cz) in &self.grpc.pit {
            if pit == id && z == zcc && self.obj(c).zcc == cz && self.obj(c).zone == Zone::Exile {
                for (k, has) in self.def_of(c).colors.iter().enumerate() {
                    m.colors[k] |= *has;
                }
            }
        }
        m
    }

    /// The `When::YouCast` triggers from `before` for `card`: Archmage of Echoes triggers only for
    /// a Faerie or Wizard permanent spell (checked as it's cast, CR 603.2).
    pub(super) fn grpc_cast_triggers(&mut self, before: usize, card: ObjId) {
        if !self.grpc.codie.is_empty() {
            self.grpc_codie_cast(card); // Codie's "When you next cast a spell this turn"
        }
        let fits = self.def_of(card).types.is_permanent()
            && (self.has_subtype(card, "Faerie") || self.has_subtype(card, "Wizard"));
        let mut i = before;
        while i < self.triggered.len() {
            let archmage = self
                .def_of(self.triggered[i].source)
                .gr_pc
                .copies_faerie_or_wizard_permanent_spells
                && matches!(self.triggered[i].kind, StackKind::Trigger(_));
            if archmage && !fits {
                self.triggered.remove(i);
                continue;
            }
            i += 1;
        }
    }

    /// `p` casts `card` from the top of their library: with Thundermane Dragon's permission (a
    /// creature spell with power 4 or greater), it gains haste until end of turn as it enters.
    pub(super) fn grpc_cast_from_library(&mut self, p: PlayerId, card: ObjId) {
        let d = self.def_of(card);
        let thundermane = d.types.creature
            && d.power >= 4
            && self
                .permanents(p)
                .any(|x| self.def_of(x).gr_pc.top_creatures_power_four_haste && !self.lost_abilities(x));
        if thundermane {
            let zcc = self.obj(card).zcc;
            let turn = self.turn;
            self.grpc.haste_cast.push((card, zcc, turn));
        }
    }

    /// A permanent entered: Thundermane Dragon's haste for the spell it became.
    pub(super) fn grpc6_entered(&mut self, id: ObjId) {
        if self.grpc.haste_cast.is_empty() {
            return;
        }
        let turn = self.turn;
        let before = self.grpc.haste_cast.len();
        self.grpc.haste_cast.retain(|&(c, _, t)| !(c == id && t == turn));
        if self.grpc.haste_cast.len() < before {
            let zcc = self.obj(id).zcc;
            self.grpc.haste.retain(|&(_, _, t)| t == turn);
            self.grpc.haste.push((id, zcc, turn));
        }
        self.grpc.haste_cast.retain(|&(_, _, t)| t == turn);
    }

    /// Keywords from round 6 pieces: Eladamri, Lord of Leaves' forestwalk and shroud for other
    /// Elves, then keywords lost until end of turn (Emerald Charm).
    pub(super) fn grpc_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return k;
        }
        let mut k = k;
        if self.has_subtype(id, "Elf") {
            let eladamri = self.battlefield.iter().any(|&x| {
                x != id && self.def_of(x).gr_pc.other_elves_forestwalk_shroud && !self.lost_abilities(x)
            });
            if eladamri {
                k = k.with(Keywords::SHROUD);
                if self.types_of(id).creature {
                    k = k.with(Keywords::FORESTWALK);
                }
            }
        }
        if self
            .grpc
            .haste
            .iter()
            .any(|&(x, z, t)| x == id && z == o.zcc && t == self.turn)
        {
            k = k.with(Keywords::HASTE); // Thundermane Dragon: until end of turn
        }
        for &(x, z, t, lost) in &self.grpc.lost {
            if x == id && z == o.zcc && t == self.turn {
                k = k.without(lost);
            }
        }
        self.grpc7_keywords(id, k) // round 7 (game/gr_pc7.rs)
    }

    /// Norwood Priestess: "Activate only during your turn, before attackers are declared."
    pub(super) fn grpc_activation_window_ok(&self, id: ObjId) -> bool {
        if !self.def_of(id).gr_pc.activate_before_attackers {
            return true;
        }
        matches!(
            self.step,
            Step::Untap | Step::Upkeep | Step::Draw | Step::Main1 | Step::BeginCombat
        ) && self.grpc.attackers_declared_turn != self.turn
    }

    /// Eladamri, Korvecdal: `c` revealed; a creature card onto the battlefield.
    pub(super) fn grpc_korvecdal_picked(&mut self, c: ObjId) {
        self.grpc.korvecdal = false;
        if self.def_of(c).types.creature && matches!(self.obj(c).zone, Zone::Hand | Zone::Library) {
            self.move_to(c, Zone::Battlefield);
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }

    /// Codie, Vociferous Codex: "You can't cast permanent spells." An Omen, Adventure or prepare
    /// half (`Action::CastOmen`) is the spell half, not a permanent spell.
    pub(super) fn grpc_cast_locked(&self, p: PlayerId, a: Action) -> bool {
        let c = match a {
            Action::CastOmen(_) => return false,
            Action::Cast(c)
            | Action::CastKicked(c)
            | Action::CastWith(c, _)
            | Action::CastFlashback(c)
            | Action::CastModal(c, _)
            | Action::CastAlternative(c)
            | Action::CastX(c, _)
            | Action::CastFromGraveyard(c)
            | Action::CastFromGraveyardAs(c, _)
            | Action::CastHarmonize(c, _) => c,
            _ => return false,
        };
        self.def_of(c).types.is_permanent()
            && self
                .permanents(p)
                .any(|x| self.def_of(x).gr_pc.cant_cast_permanent_spells && !self.lost_abilities(x))
    }

    /// Finale of Promise: the second target is of the other card type than the first.
    pub(super) fn grpc_other_spell_type_ok(&self, item: &StackItem, x: ObjId) -> bool {
        let t = self.def_of(x).types;
        if !(t.instant || t.sorcery) {
            return false;
        }
        match item.targets.first() {
            Some(&Chosen::Object(f, _)) if f != x => {
                let ft = self.def_of(f).types;
                (t.instant && !ft.instant) || (t.sorcery && !ft.sorcery)
            }
            _ => true,
        }
    }

    /// Codie's delayed triggers for `card`, the next spell its controller casts this turn.
    fn grpc_codie_cast(&mut self, card: ObjId) {
        let p = self.obj(card).controller;
        let turn = self.turn;
        let mine: Vec<ObjId> = self
            .grpc
            .codie
            .iter()
            .filter(|e| e.0 == p && e.2 == turn)
            .map(|e| e.1)
            .collect();
        if mine.is_empty() {
            return;
        }
        self.grpc.codie.retain(|e| !(e.0 == p && e.2 == turn));
        let d = self.def_of(card);
        let mv = d.cost.mana_value() + self.obj(card).x as u32 * d.cost.x as u32;
        for codie in mine {
            let Some(n) = self
                .def_of(codie)
                .triggers
                .iter()
                .position(|t| t.when == When::Never)
            else {
                continue;
            };
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                amount: mv as i32,
                extra: Some(card),
                ..Game::casting(codie, p)
            });
        }
    }
}
