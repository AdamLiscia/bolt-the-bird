//! Pool-grow round 7, lane PC: the engine pieces for the cards of `grow_rounds.json[6]` (scripts:
//! bolt-cards/src/scripts/pg_grow_r7_pc.rs; tests: bolt-cards/tests/pg_grow_r7_pc.rs). The state
//! lives on `GrowPcState` (game/gr_pc.rs). Each hook in game.rs runs only while
//! `GrowPcState::on` (a card with a `GrowPcExt` piece has been in this game) or while its own
//! pending state is set, so games without these cards play exactly as before.

use super::s16::ObjectsCost;
use super::*;
use crate::effect::{GrowPcEffect, SearchFor, SearchTo};

impl Game {
    pub(super) fn grpc7_effect(&mut self, item: &StackItem, legal: &[bool], e: GrowPcEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            GrowPcEffect::AfterlifeYourCreaturesEot { trigger } => {
                // CR 611.2c: the creatures you control as it resolves.
                let turn = self.turn;
                self.grpc.afterlife.retain(|e| e.2 == turn);
                for c in self.creatures(p).collect::<Vec<_>>() {
                    let zcc = self.obj(c).zcc;
                    self.grpc.afterlife.push((c, zcc, turn, src, trigger as usize, p));
                }
            }
            GrowPcEffect::GrantCreatureTokensEot(keywords) => {
                for c in self.creatures(p).collect::<Vec<_>>() {
                    if self.is_token(c) {
                        let zcc = self.obj(c).zcc;
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords,
                            dies: None,
                        });
                    }
                }
            }
            GrowPcEffect::TokenWithCountersPerLibraryCard { def } => {
                let n = self.players[p].library.len() as i32;
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    if n > 0 {
                        self.add_counters(t, n);
                    }
                }
            }
            GrowPcEffect::TokensPerCreatureTargetPlayersControl { def } => {
                let mut n = 0;
                for (k, t) in item.targets.iter().enumerate() {
                    if let (Chosen::Player(q), true) = (*t, legal.get(k).copied().unwrap_or(false)) {
                        n += self.creatures(q).count();
                    }
                }
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            GrowPcEffect::ExileNamesakesForDragon => {
                let name = self.def_of(src).name.clone();
                let others = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| c != src && self.def_of(c).name == name)
                    .count();
                // A copy can be exiled too, and then ceases to exist (the card's ruling, 2021-04-16);
                // `src` is the spell it copied, wherever that is.
                let copy = item.kind == StackKind::SpellCopy;
                if (copy || self.obj(src).zone == Zone::Stack) && others >= 4 {
                    self.grpc.approach = Some((src, copy));
                    self.ask(p, Decision::May);
                }
            }
            GrowPcEffect::TokensPerSpellManaValue { def } => {
                let x = item.extra.map_or(0, |c| self.def_of(c).cost.mana_value());
                for _ in 0..x {
                    self.create_token(p, def);
                }
            }
            GrowPcEffect::ReturnTappedWithCounter(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        let owner = self.obj(c).owner;
                        self.move_to_under(c, owner);
                        if self.obj(c).zone == Zone::Battlefield {
                            self.obj_mut(c).tapped = true;
                            self.add_counters(c, 1);
                        }
                    }
                }
            }
            GrowPcEffect::EachPlayerSacrificesKind(kind) => {
                self.grpc.sac_kind = kind;
                let a = self.active;
                let next = self.chain_begin(a);
                self.sacrifice_nontoken_next(a, next);
                if self.decision.is_none() {
                    self.grpc.sac_kind = 0;
                }
            }
            GrowPcEffect::IndoraptorEnrage => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                if opponents.is_empty() {
                    return;
                }
                let q = opponents[self.rng.below(opponents.len())];
                let amount = if self.obj(src).zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                }
                .max(0);
                if self.grpc7_nontoken_creatures(q).is_empty() {
                    if amount > 0 {
                        self.deal_damage(src, Target::Player(q), amount);
                    }
                    return;
                }
                self.grpc.indoraptor = Some((src, amount));
                self.ask(
                    q,
                    Decision::LoseUnless {
                        life: amount,
                        sacrifice: true,
                        next: None,
                    },
                );
            }
            GrowPcEffect::MillThenTokensPerManaValue { def } => {
                // "At the beginning of each player's upkeep, that player mills a card."
                let a = self.active;
                let milled = self.mill(a, 1);
                let x = milled.first().map_or(0, |&c| self.def_of(c).cost.mana_value());
                for _ in 0..x {
                    self.create_token(a, def);
                }
            }
            GrowPcEffect::DiscardHandDrawDamageToSlot(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .first()
                    .copied()
                else {
                    return;
                };
                let (t, total) = self.damage_to_player_turn[q];
                let n = if t == self.turn { total.max(0) } else { 0 };
                self.grpc.knollspine = Some(n);
                self.ask(p, Decision::May);
            }
            GrowPcEffect::EachPlayerSacrificesSourceX => {
                // CR 107.3m: the X it was cast with.
                let x = self.obj(src).x;
                let a = self.active;
                let next = self.chain_begin(a);
                self.sacrifice_x_creatures_next(a, x, x, next, src);
            }
            GrowPcEffect::MeathookYours => {
                let Some(c) = item.extra else { return };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                if self.players[p].life >= 3 {
                    self.grpc.meathook = Some((c, p, true));
                    self.ask(p, Decision::MayPayLife { life: 3 });
                }
            }
            GrowPcEffect::MeathookTheirs => {
                let Some(c) = item.extra else { return };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                let q = item.about.unwrap_or_else(|| self.obj(c).owner);
                if self.players[q].life >= 3 {
                    self.grpc.meathook = Some((c, p, false));
                    self.ask(q, Decision::MayPayLife { life: 3 });
                } else {
                    self.grpc7_return_finality(c, p);
                }
            }
            GrowPcEffect::ReanimateMvAtMostLifeGained(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let gained = self.life_gained_this_turn[p].max(0) as u32;
                    if self.obj(c).zone == Zone::Graveyard && self.def_of(c).cost.mana_value() <= gained {
                        self.move_to_under(c, p);
                    }
                }
            }
            GrowPcEffect::OmenpathSearch => {
                self.grpc.omenpath = Some(src);
                let d = Decision::SearchDifferentNames {
                    source: src,
                    found: Vec::new(),
                    max: 5,
                    exactly: false,
                    picks: 0,
                    picked_to_hand: false,
                };
                self.search_different_names_next(p, d);
                if self.decision.is_none() {
                    self.grpc.omenpath = None;
                }
            }
            GrowPcEffect::OmenpathPut => {
                let zcc = self.obj(src).zcc;
                let cards: Vec<ObjId> = self
                    .grpc
                    .omenpath_cards
                    .iter()
                    .filter(|e| {
                        e.0 == src
                            && e.1 == zcc
                            && self.obj(e.2).zcc == e.3
                            && self.obj(e.2).zone == Zone::Exile
                    })
                    .map(|e| e.2)
                    .collect();
                if cards.is_empty() {
                    return;
                }
                let c = cards[self.rng.below(cards.len())];
                self.grpc.omenpath_cards.retain(|e| e.2 != c);
                self.move_to_under(c, p);
                if self.obj(c).zone == Zone::Battlefield {
                    self.obj_mut(c).tapped = true;
                }
            }
            GrowPcEffect::BounceNonlandTargetPlayerControls(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    let theirs: Vec<ObjId> = self.permanents(q).filter(|&x| !self.types_of(x).land).collect();
                    for x in theirs {
                        if self.obj(x).zone == Zone::Battlefield {
                            self.move_to(x, Zone::Hand);
                        }
                    }
                }
            }
            GrowPcEffect::CasualtyCopy => {
                let Some(spell) = item.extra else { return };
                let snap = self
                    .cast_snapshots
                    .iter()
                    .rev()
                    .find(|s| s.source == spell)
                    .cloned();
                if let Some(snap) = snap {
                    let copy = StackItem {
                        kind: StackKind::SpellCopy,
                        controller: p,
                        ..snap.clone()
                    };
                    // "You may choose new targets for the copy" (CR 707.10c).
                    self.pending_copies.push(copy);
                    self.copied_or_cast_instant_sorcery(p, snap.source);
                }
            }
            GrowPcEffect::TemporalExtortion => {
                let spell = item.extra.unwrap_or(src);
                if self.obj(spell).zone != Zone::Stack {
                    return;
                }
                let order: Vec<PlayerId> = self.apnap().collect();
                self.grpc.extortion = Some((spell, order));
                self.grpc7_extortion_next();
            }
            GrowPcEffect::CastFromGraveyardAnyMana(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let d = self.def_of(c);
                    if self.obj(c).zone == Zone::Graveyard && d.types.is_permanent() && !d.types.land {
                        // Cast as the ability resolves (CR 608.2g), paying its costs; "mana of any
                        // type can be spent" (`Object::stash`, read by `Game::spell_cost`).
                        self.obj_mut(c).stash = true;
                        self.grpc.tinybones.push(c);
                        self.free_casts.push(c);
                        self.free_casts_one = true;
                        self.free_caster = p;
                    }
                }
            }
            GrowPcEffect::HandToBottomDrawPlusOne => {
                if self.players[p].hand.is_empty() {
                    self.draw(p);
                } else {
                    self.grpc.awakening = Some(0);
                    self.ask(p, Decision::HandToBottom { n: 0 });
                }
            }
            GrowPcEffect::ValakutCheck => {
                // CR 603.4: "if you control at least five other Mountains", checked again.
                let mountain = item.extra;
                let n = self
                    .permanents(p)
                    .filter(|&x| Some(x) != mountain && self.has_subtype(x, "Mountain"))
                    .count();
                if n < 5 {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            GrowPcEffect::VeilstoneShield => {
                let turn = self.turn;
                self.grpc.veilstone.retain(|e| e.1 == turn);
                self.grpc.veilstone.push((p, turn));
            }
            GrowPcEffect::EachPlayerSearchTwoBasics(k) => {
                if k as usize >= self.n_players() {
                    return;
                }
                let mut q = self.active;
                for _ in 0..k {
                    q = self.next_seat(q);
                }
                self.ask(
                    q,
                    Decision::Search {
                        what: SearchFor::BasicLand,
                        to: SearchTo::Battlefield { tapped: false },
                        left: 2,
                    },
                );
            }
            GrowPcEffect::ZodiarkSacrificeHalf => {
                self.grpc.zodiark = Some(src);
                let a = self.active;
                let next = self.chain_begin(a);
                let k = self.grpc7_zodiark_half(a);
                self.sacrifice_x_creatures_next(a, k, k, next, src);
            }
            GrowPcEffect::AltarSacrificeDrawMill => {
                if !self.grpc7_nontoken_creatures(p).is_empty() {
                    self.grpc.altar = Some(src);
                    self.ask(p, Decision::SacrificeAnother { source: src });
                }
            }
            GrowPcEffect::CraftReturnTransformed => {
                if self.obj(src).zone != Zone::Exile || self.defs[self.obj(src).def].back.is_none() {
                    return;
                }
                let paid = self.grpc.craft_paid.iter().rposition(|e| e.0 == src);
                let (power, keywords) = paid.map_or((0, Keywords::NONE), |i| {
                    let e = self.grpc.craft_paid.remove(i);
                    (e.1, e.2)
                });
                self.obj_mut(src).transformed = true;
                let owner = self.obj(src).owner;
                self.move_to_under(src, owner);
                if self.obj(src).zone == Zone::Battlefield {
                    // CR 702.167c: the exiled cards' total power; their keywords.
                    self.obj_mut(src).copy_base_pt = Some((power, power));
                    let zcc = self.obj(src).zcc;
                    self.grpc.crafted.retain(|e| e.0 != src);
                    self.grpc.crafted.push((src, zcc, keywords));
                } else {
                    self.obj_mut(src).transformed = false;
                }
            }
            _ => {}
        }
    }

    fn grpc7_nontoken_creatures(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&c| !self.is_token(c) && !self.cant_be_sacrificed(c))
            .collect()
    }

    /// Zodiark: half the non-God creatures `p` controls, rounded down.
    fn grpc7_zodiark_half(&self, p: PlayerId) -> u8 {
        let n = self.creatures(p).filter(|&c| !self.has_subtype(c, "God")).count();
        (n / 2).min(255) as u8
    }

    /// Meathook Massacre II: the card returns under `p`'s control with a finality counter.
    fn grpc7_return_finality(&mut self, c: ObjId, p: PlayerId) {
        if self.obj(c).zone != Zone::Graveyard {
            return;
        }
        self.obj_mut(c).enters_with_finality = true;
        self.move_to_under(c, p);
        if self.obj(c).zone == Zone::Battlefield {
            self.obj_mut(c).finality = true;
        } else {
            self.obj_mut(c).enters_with_finality = false;
        }
    }

    /// Temporal Extortion: asks the next player who can pay half their life, rounded up.
    fn grpc7_extortion_next(&mut self) {
        loop {
            let Some((spell, left)) = self.grpc.extortion.clone() else {
                return;
            };
            if left.is_empty() || self.obj(spell).zone != Zone::Stack {
                self.grpc.extortion = None;
                return;
            }
            let q = left[0];
            self.grpc.extortion = Some((spell, left[1..].to_vec()));
            let life = self.players[q].life;
            if life > 0 {
                let half = (life + 1) / 2;
                self.ask(q, Decision::MayPayLife { life: half });
                return;
            }
        }
    }

    // ---------------------------------------------------------------- decisions

    /// A decision answered while one of round 7's choices is in progress: true if it was this
    /// round's (the caller then continues resolving).
    pub(super) fn grpc7_decide(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        match d {
            Decision::May if self.grpc.approach.is_some() => {
                let (spell, copy) = self.grpc.approach.take().expect("approach");
                if a == Action::Yes && (copy || self.obj(spell).zone == Zone::Stack) {
                    let name = self.def_of(spell).name.clone();
                    let four: Vec<ObjId> = self.players[p]
                        .graveyard
                        .iter()
                        .copied()
                        .filter(|&c| c != spell && self.def_of(c).name == name)
                        .take(4)
                        .collect();
                    if four.len() == 4 {
                        if !copy {
                            self.move_to(spell, Zone::Exile);
                        }
                        for c in four {
                            self.move_to(c, Zone::Exile);
                        }
                        self.ask(
                            p,
                            Decision::Search {
                                what: SearchFor::GrPcCreatureSubtype("Dragon"),
                                to: SearchTo::Battlefield { tapped: false },
                                left: 1,
                            },
                        );
                    }
                }
                true
            }
            Decision::May if self.grpc.knollspine.is_some() => {
                let n = self.grpc.knollspine.take().expect("knollspine");
                if a == Action::Yes {
                    for c in self.players[p].hand.clone() {
                        self.move_to(c, Zone::Graveyard); // discarded
                    }
                    for _ in 0..n {
                        self.draw(p);
                    }
                }
                true
            }
            Decision::MayPayLife { life } if self.grpc.meathook.is_some() => {
                let (c, to, paying_returns) = self.grpc.meathook.take().expect("meathook");
                let paid = a == Action::Yes;
                if paid {
                    self.pay_life(p, *life);
                }
                if paid == paying_returns {
                    self.grpc7_return_finality(c, to);
                }
                true
            }
            Decision::MayPayLife { life } if self.grpc.extortion.is_some() => {
                if a == Action::Yes {
                    self.pay_life(p, *life);
                    let (spell, _) = self.grpc.extortion.take().expect("extortion");
                    if self.obj(spell).zone == Zone::Stack {
                        self.counter_from(spell);
                    }
                } else {
                    self.grpc7_extortion_next();
                }
                true
            }
            Decision::LoseUnless { .. } if self.grpc.indoraptor.is_some() => {
                let (src, amount) = self.grpc.indoraptor.take().expect("indoraptor");
                match a {
                    Action::Pick(c) => {
                        self.move_to(c, Zone::Graveyard);
                        self.sacrificed(c, p);
                    }
                    _ if amount > 0 => self.deal_damage(src, Target::Player(p), amount),
                    _ => {}
                }
                true
            }
            Decision::HandToBottom { n } if self.grpc.awakening.is_some() => {
                match a {
                    Action::Pick(c) => {
                        self.put_on_bottom(c);
                        let n = n + 1;
                        if self.players[p].hand.is_empty() {
                            self.grpc.awakening = None;
                            for _ in 0..=n {
                                self.draw(p);
                            }
                        } else {
                            self.grpc.awakening = Some(n);
                            self.ask(p, Decision::HandToBottom { n });
                        }
                    }
                    _ => {
                        self.grpc.awakening = None;
                        for _ in 0..=*n {
                            self.draw(p);
                        }
                    }
                }
                true
            }
            Decision::SacrificeAnother { .. } if self.grpc.altar.is_some() => {
                self.grpc.altar = None;
                if let Action::Pick(c) = a {
                    let x = self.power(c).max(0) as usize;
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                    for _ in 0..x {
                        self.draw(p);
                    }
                    self.mill(p, x);
                }
                true
            }
            _ => false,
        }
    }

    /// The answers for one of round 7's decisions, if `d` is one of them now.
    pub(super) fn grpc7_decision_actions(&self, p: PlayerId, d: &Decision) -> Option<Vec<Action>> {
        match d {
            Decision::LoseUnless { .. } if self.grpc.indoraptor.is_some() => {
                let mut v: Vec<Action> = self
                    .grpc7_nontoken_creatures(p)
                    .into_iter()
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                Some(v)
            }
            Decision::HandToBottom { .. } if self.grpc.awakening.is_some() => {
                let mut v: Vec<Action> = self.players[p].hand.iter().copied().map(Action::Pick).collect();
                v.push(Action::No);
                Some(v)
            }
            Decision::SacrificeAnother { .. } if self.grpc.altar.is_some() => {
                let mut v: Vec<Action> = self
                    .grpc7_nontoken_creatures(p)
                    .into_iter()
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                Some(v)
            }
            Decision::EachSacrificesXCreatures { spell, .. } if self.grpc.zodiark == Some(*spell) => Some(
                self.creatures(p)
                    .filter(|&c| !self.cant_be_sacrificed(c) && !self.has_subtype(c, "God"))
                    .map(Action::Pick)
                    .collect(),
            ),
            _ => None,
        }
    }

    /// Gaius van Baelsar: what `p` may sacrifice instead of a nontoken creature, if Gaius's choice
    /// is in progress.
    pub(super) fn grpc7_sacrifice_kind_options(&self, p: PlayerId) -> Option<Vec<ObjId>> {
        match self.grpc.sac_kind {
            1 => Some(
                self.creatures(p)
                    .filter(|&c| self.is_token(c) && !self.cant_be_sacrificed(c))
                    .collect(),
            ),
            2 => Some(
                self.permanents(p)
                    .filter(|&c| self.types_of(c).enchantment && !self.cant_be_sacrificed(c))
                    .collect(),
            ),
            _ => None,
        }
    }

    /// Zodiark: `p` starts their turn of the chain (`left == x`): the half of their non-God
    /// creatures; and the creatures they may sacrifice.
    pub(super) fn grpc7_zodiark_step(
        &self,
        p: PlayerId,
        spell: ObjId,
        left: u8,
        x: u8,
    ) -> Option<(u8, Vec<ObjId>)> {
        if self.grpc.zodiark != Some(spell) {
            return None;
        }
        let left = if left == x {
            self.grpc7_zodiark_half(p)
        } else {
            left
        };
        let mine = self
            .creatures(p)
            .filter(|&c| !self.cant_be_sacrificed(c) && !self.has_subtype(c, "God"))
            .collect();
        Some((left, mine))
    }

    /// Omenpath Journey: only land cards are found.
    pub(super) fn grpc7_different_names_filter(&self, v: &mut Vec<ObjId>) {
        if self.grpc.omenpath.is_some() {
            v.retain(|&c| self.def_of(c).types.land);
        }
    }

    /// Omenpath Journey: the cards found are exiled with it. True if this search was its.
    pub(super) fn grpc7_different_names_finish(&mut self, p: PlayerId, found: &[ObjId]) -> bool {
        let Some(src) = self.grpc.omenpath.take() else {
            return false;
        };
        let zcc = self.obj(src).zcc;
        for &c in found {
            self.move_to(c, Zone::Exile);
            if self.obj(c).zone == Zone::Exile {
                let czcc = self.obj(c).zcc;
                self.grpc.omenpath_cards.push((src, zcc, c, czcc));
            }
        }
        self.shuffle_library(p);
        true
    }

    /// Tinybones' window closing: cards not cast lose "mana of any type".
    pub(super) fn grpc7_free_casts_closing(&mut self) {
        for c in std::mem::take(&mut self.grpc.tinybones) {
            if self.obj(c).zone != Zone::Stack {
                self.obj_mut(c).stash = false;
            }
        }
    }

    // ---------------------------------------------------------------- statics

    /// Bloodghast, Gisa, The Masamune and a crafted Wretched Bonemass: keywords.
    pub(super) fn grpc7_keywords(&self, id: ObjId, mut k: Keywords) -> Keywords {
        let o = self.obj(id);
        let d = self.def_of(id);
        let n = d.gr_pc.haste_while_opponent_life_at_most;
        if n > 0
            && !self.lost_abilities(id)
            && self
                .opponents(o.controller)
                .any(|q| self.players[q].life <= n as i32)
        {
            k = k.with(Keywords::HASTE);
        }
        if (self.has_subtype(id, "Skeleton") || self.has_subtype(id, "Zombie")) && self.types_of(id).creature
        {
            let gisa = self
                .permanents(o.controller)
                .any(|x| self.def_of(x).gr_pc.skeletons_zombies_lord && !self.lost_abilities(x));
            if gisa {
                k = k.with(Keywords::MENACE);
            }
        }
        if self.grpc7_masamune_on(id) && self.grpc7_attacking(id) {
            k = k.with(Keywords::FIRST_STRIKE);
        }
        for &(x, z, kw) in &self.grpc.crafted {
            if x == id && z == o.zcc {
                k = k.with(kw);
            }
        }
        k
    }

    /// Gisa: +1/+1 for Skeletons and Zombies its controller controls (one bonus per Gisa).
    pub(super) fn grpc7_pt_bonus(&self, id: ObjId) -> i32 {
        if !(self.has_subtype(id, "Skeleton") || self.has_subtype(id, "Zombie")) {
            return 0;
        }
        let c = self.obj(id).controller;
        self.permanents(c)
            .filter(|&x| self.def_of(x).gr_pc.skeletons_zombies_lord && !self.lost_abilities(x))
            .count() as i32
    }

    fn grpc7_attacking(&self, id: ObjId) -> bool {
        self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
    }

    /// The number of Masamunes attached to `id`.
    fn grpc7_masamunes(&self, id: ObjId) -> usize {
        self.battlefield
            .iter()
            .filter(|&&e| {
                self.def_of(e).gr_pc.masamune
                    && self.obj(e).attached_to.is_some_and(|(c, _)| c == id)
                    && !self.lost_abilities(e)
            })
            .count()
    }

    fn grpc7_masamune_on(&self, id: ObjId) -> bool {
        self.grpc7_masamunes(id) > 0
    }

    /// The Masamune: an attacking creature it equips must be blocked if able.
    pub(super) fn grpc7_lured(&self, a: ObjId) -> bool {
        self.grpc7_masamune_on(a)
    }

    /// Veilstone Amulet: `x` can't be the target of `controller`'s spells and abilities.
    pub(super) fn grpc7_shielded(&self, x: ObjId, controller: PlayerId) -> bool {
        let o = self.obj(x);
        o.controller != controller
            && self.types_of(x).creature
            && self
                .grpc
                .veilstone
                .iter()
                .any(|&(q, t)| q == o.controller && t == self.turn)
    }

    /// Moseo, Tinybones: extra target restrictions on a graveyard card `x` for `item`.
    pub(super) fn grpc7_slot_ok(&self, item: &StackItem, x: ObjId) -> bool {
        let g = self.def_of(item.source).gr_pc;
        let o = self.obj(x);
        if o.zone != Zone::Graveyard {
            return true;
        }
        if g.target_mv_at_most_life_gained {
            let gained = self.life_gained_this_turn[item.controller].max(0) as u32;
            if self.def_of(x).cost.mana_value() > gained {
                return false;
            }
        }
        if g.targets_hit_players_graveyard && self.n_players() > 2 {
            if let Some(q) = self.mppc_that_player(item) {
                return o.owner == q;
            }
        }
        true
    }

    // ---------------------------------------------------------------- costs

    /// Locket of Yesterdays and Semblance Anvil: the generic mana `p` saves on spell `c`.
    pub(super) fn grpc7_discount(&self, p: PlayerId, c: ObjId) -> u8 {
        let mut n: usize = 0;
        let name = &self.def_of(c).name;
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let g = self.def_of(x).gr_pc;
            if g.namesake_graveyard_discount {
                n += self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&g| g != c && &self.def_of(g).name == name)
                    .count();
            }
            if g.imprint_type_discount > 0 {
                if let Some(i) = self.obj(x).hideaway {
                    let a = self.def_of(i).types;
                    let b = self.def_of(c).types;
                    let share = (a.artifact && b.artifact)
                        || (a.creature && b.creature)
                        || (a.enchantment && b.enchantment)
                        || (a.instant && b.instant)
                        || (a.sorcery && b.sorcery)
                        || (a.planeswalker && b.planeswalker)
                        || (a.battle && b.battle)
                        || (a.land && b.land)
                        || (self.def_of(i).lp_pa.kindred && self.def_of(c).lp_pa.kindred);
                    if share && self.obj(i).zone == Zone::Exile {
                        n += g.imprint_type_discount as usize;
                    }
                }
            }
        }
        n.min(255) as u8
    }

    /// Semblance Anvil imprints any nonland card.
    pub(super) fn grpc7_imprintable(&self, source: ObjId, x: ObjId) -> Option<bool> {
        (self.def_of(source).gr_pc.imprint_type_discount > 0).then(|| !self.def_of(x).types.land)
    }

    /// Silverquill: casualty 1 for `p`'s instant and sorcery spell `c` with no other additional
    /// cost: the creatures it may be cast "with".
    pub(super) fn grpc7_casualty_modes(&self, p: PlayerId, c: ObjId) -> Vec<(Action, CastMode)> {
        let d = self.def_of(c);
        if !(d.types.instant || d.types.sorcery)
            || d.extra_cost.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.pitch_not_your_turn.is_some()
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some()
        {
            return Vec::new();
        }
        let n = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| self.def_of(x).gr_pc.instants_sorceries_casualty)
            .max()
            .unwrap_or(0);
        if n == 0 {
            return Vec::new();
        }
        self.creatures(p)
            .filter(|&x| x != c && self.power(x) >= n as i32 && !self.cant_be_sacrificed(x))
            .map(|x| (Action::CastWith(c, x), CastMode::with(x)))
            .collect()
    }

    /// Silverquill: spell `card` was just cast with a creature sacrificed for casualty: "When you
    /// do, copy the spell" (a reflexive trigger of the Silverquill).
    /// `item` is the spell as it's cast, not yet on the stack.
    pub(super) fn grpc7_cast(&mut self, item: &StackItem) {
        let card = item.source;
        if item.kind != StackKind::Spell || item.flashback || item.alt {
            return;
        }
        let Some(x) = item.extra else { return };
        let p = item.controller;
        let d = self.def_of(card);
        let plain = (d.types.instant || d.types.sorcery)
            && d.extra_cost.is_none()
            && d.mana_ext.pitch_with_life.is_none()
            && d.pitch_not_your_turn.is_none()
            && d.mana_ext.alt_sacrifice_nontoken_color.is_none()
            && self.def_of(x).types.creature
            && self.obj(x).zone != Zone::Battlefield;
        if !plain {
            return;
        }
        let quill = self
            .permanents(p)
            .find(|&s| self.def_of(s).gr_pc.instants_sorceries_casualty > 0 && !self.lost_abilities(s));
        if let Some(s) = quill {
            if let Some(n) = self.def_of(s).triggers.iter().position(|t| t.when == When::Never) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    ..Game::casting(s, p)
                });
            }
        }
    }

    /// Gisa: "Ward—{2}, Pay 2 life." Yes is offered only if both parts can be paid.
    pub(super) fn grpc7_ward_life(&self) -> Option<i32> {
        let r = self
            .resolving
            .as_ref()
            .filter(|r| matches!(r.item.kind, StackKind::Ward { .. }))?;
        let n = self.def_of(r.item.source).gr_pc.ward_also_life;
        (n > 0).then_some(n as i32)
    }

    // ---------------------------------------------------------------- craft

    /// Altar of the Wretched: whether ability `n` of `id` is its craft.
    pub(super) fn grpc7_is_craft(&self, id: ObjId, n: usize) -> bool {
        self.def_of(id).gr_pc.craft_with_creatures == Some(n as u8)
    }

    /// Craft: the creatures `p` controls (other than the source) and creature cards in their
    /// graveyard not yet chosen.
    pub(super) fn grpc7_craft_materials(&self, p: PlayerId, source: ObjId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&c| c != source)
            .chain(
                self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.creature),
            )
            .filter(|c| !chosen.contains(c))
            .collect()
    }

    /// Craft: the activation choices (the first material named).
    pub(super) fn grpc7_craft_actions(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        self.grpc7_craft_materials(p, id, &[])
            .into_iter()
            .map(|c| Action::ActivateWith(id, n, c))
            .collect()
    }

    /// Craft's `Decision::PayWithObjects`: the materials left, and `Yes` (done) once one is chosen.
    pub(super) fn grpc7_craft_cost(&self, source: ObjId, cost: ObjectsCost) -> bool {
        matches!(cost, ObjectsCost::Activate(n) if self.grpc7_is_craft(source, n))
    }

    /// Craft paid (CR 702.167a): exile the source and the chosen materials; remember their total
    /// power and keywords for the face it returns as.
    pub(super) fn grpc7_pay_craft(&mut self, p: PlayerId, id: ObjId, n: usize, victim: Option<ObjId>) {
        if !self.grpc7_is_craft(id, n) {
            return;
        }
        let extra = std::mem::take(&mut self.s16.cost_extra);
        let mut power = 0;
        let mut keywords = Keywords::NONE;
        self.move_to(id, Zone::Exile);
        for c in victim.into_iter().chain(extra) {
            let from = self.obj(c).zone;
            if !matches!(from, Zone::Battlefield | Zone::Graveyard) {
                continue;
            }
            self.move_to(c, Zone::Exile);
            if self.obj(c).zone == Zone::Exile && !self.obj(c).copy_token && !self.is_token(c) {
                // An exiled card's characteristics are its printed ones.
                let d = self.def_of(c);
                power += d.power;
                keywords = keywords.with(d.keywords);
            }
        }
        let _ = p;
        self.grpc.craft_paid.push((id, power, keywords));
    }

    // ---------------------------------------------------------------- triggers

    /// A creature `id` (controlled by `last`) just died: afterlife, Nether Traitor, Meathook
    /// Massacre II, The Skullspore Nexus.
    pub(super) fn grpc7_creature_died(&mut self, id: ObjId, last: PlayerId) {
        let was = self.obj(id).zcc - 1;
        let turn = self.turn;
        let grants: Vec<(ObjId, usize, PlayerId)> = self
            .grpc
            .afterlife
            .iter()
            .filter(|e| e.0 == id && e.1 == was && e.2 == turn)
            .map(|e| (e.3, e.4, e.5))
            .collect();
        for (card, n, controller) in grants {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(card, controller)
            });
        }
        // Nether Traitor: "another creature is put into your graveyard from the battlefield".
        let owner = self.obj(id).owner;
        if self.obj(id).zone == Zone::Graveyard {
            self.grpc7_fire_graveyard(owner, When::GrPcGraveyardAnotherCreatureToYourGraveyard, Some(id));
        }
        let token = self.obj(id).copy_token || self.def_of(id).token;
        let power = self.obj(id).last_power; // as it last existed (CR 608.2h)
        for x in self.battlefield.clone() {
            if self.lost_abilities(x) {
                continue;
            }
            let g = self.def_of(x).gr_pc;
            let c = self.obj(x).controller;
            if g.meathook {
                let n = if c == last { 1 } else { 2 };
                let trig = self
                    .def_of(x)
                    .triggers
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.when == When::Never)
                    .nth(n - 1)
                    .map(|(i, _)| i);
                if let Some(t) = trig {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(t),
                        extra: Some(id),
                        about: Some(last),
                        ..Game::casting(x, c)
                    });
                }
            }
            if g.nontoken_deaths_total_power && c == last && !token {
                let trig = self
                    .def_of(x)
                    .triggers
                    .iter()
                    .position(|t| t.when == When::GrPcNontokenCreaturesYouControlDie);
                if let Some(t) = trig {
                    if let Some(e) = self
                        .triggered
                        .iter_mut()
                        .find(|e| e.source == x && e.kind == StackKind::Trigger(t) && e.controller == c)
                    {
                        e.amount += power;
                    } else {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(t),
                            amount: power,
                            ..Game::casting(x, c)
                        });
                    }
                }
            }
        }
    }

    /// The Masamune: the triggers since `before` that creature `id` dying caused, of a creature
    /// it equips (or of an emblem its controller owns), trigger an additional time per Masamune. Only
    /// the original instances (`before..end`) are copied, not another doubler's copies.
    pub(super) fn grpc7_dying_triggers_again(&mut self, before: usize, end: usize) {
        let mut extra = Vec::new();
        for t in &self.triggered[before..end] {
            if !matches!(t.kind, StackKind::Trigger(_)) {
                continue;
            }
            let s = t.source;
            let k = self.grpc7_masamunes(s);
            let creature = self.types_of(s).creature || self.def_of(s).types.creature;
            if k > 0 && creature {
                for _ in 0..k {
                    extra.push(t.clone());
                }
            }
        }
        self.triggered.extend(extra);
    }

    /// Fires `when` for `p`'s graveyard cards whose triggers work from there (not `except`).
    pub(super) fn grpc7_fire_graveyard(&mut self, p: PlayerId, when: When, except: Option<ObjId>) {
        for g in self.players[p].graveyard.clone() {
            if Some(g) == except || !self.def_of(g).gr_pc.graveyard_triggers {
                continue;
            }
            let whens: Vec<When> = self.def_of(g).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == when {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(g, p)
                    });
                }
            }
        }
    }

    /// Land `id` entered under `p`'s control: Bloodghast's landfall from the graveyard; Valakut.
    pub(super) fn grpc7_land_entered(&mut self, p: PlayerId, id: ObjId) {
        self.grpc7_fire_graveyard(p, When::GrPcGraveyardLandYouControlEnters, None);
        if !self.has_subtype(id, "Mountain") {
            return;
        }
        let others = self
            .permanents(p)
            .filter(|&x| x != id && self.has_subtype(x, "Mountain"))
            .count();
        for v in self.permanents(p).collect::<Vec<_>>() {
            if !self.def_of(v).gr_pc.mountain_enters_five_others || self.lost_abilities(v) {
                continue;
            }
            // CR 603.4: "if you control at least five other Mountains" as it triggers.
            if others < 5 {
                continue;
            }
            if let Some(n) = self
                .def_of(v)
                .triggers
                .iter()
                .position(|t| t.when == When::GrPcMountainYouControlEnters)
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    ..Game::casting(v, p)
                });
            }
        }
    }

    /// Attackers were just declared by `p`: Ainok Strike Leader's "this creature and/or your
    /// commander".
    pub(super) fn grpc7_attacked(&mut self, p: PlayerId, attackers: &[ObjId]) {
        let commander = attackers
            .iter()
            .any(|&a| self.is_commander(a) && self.obj(a).owner == p);
        for x in self.permanents(p).collect::<Vec<_>>() {
            if !self.def_of(x).gr_pc.attack_with_this_or_commander || self.lost_abilities(x) {
                continue;
            }
            if !(attackers.contains(&x) || commander) {
                continue;
            }
            if let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|t| t.when == When::GrPcYouAttackWithThisOrCommander)
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Creature `id` was sacrificed: Zodiark's "Whenever a player sacrifices another creature".
    pub(super) fn grpc7_sacrificed(&mut self, id: ObjId) {
        if !self.types_of(id).creature && !self.def_of(id).types.creature {
            return;
        }
        for z in self.battlefield.clone() {
            if z == id || self.lost_abilities(z) {
                continue;
            }
            if let Some(n) = self
                .def_of(z)
                .triggers
                .iter()
                .position(|t| t.when == When::GrPcPlayerSacrificesAnotherCreature)
            {
                let c = self.obj(z).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(z, c)
                });
            }
        }
    }

    /// Endrek Sahr's state trigger (CR 603.8): seven or more Thrulls, unless it's waiting or on the
    /// stack already.
    pub(super) fn grpc7_state_triggers(&mut self) {
        for x in self.battlefield.clone() {
            if !self.def_of(x).gr_pc.sacrifice_at_seven_thrulls || self.lost_abilities(x) {
                continue;
            }
            let c = self.obj(x).controller;
            if self
                .permanents(c)
                .filter(|&t| self.has_subtype(t, "Thrull"))
                .count()
                < 7
            {
                continue;
            }
            let Some(n) = self.def_of(x).triggers.iter().position(|t| t.when == When::Never) else {
                continue;
            };
            let waiting = self
                .triggered
                .iter()
                .chain(self.items.iter())
                .any(|t| t.source == x && t.kind == StackKind::Trigger(n));
            if !waiting {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, c)
                });
            }
        }
    }

    /// Indoraptor: bloodthirst X as it enters.
    pub(super) fn grpc7_entered(&mut self, id: ObjId) {
        if !self.def_of(id).gr_pc.bloodthirst_x {
            return;
        }
        let p = self.obj(id).controller;
        let turn = self.turn;
        let x: i32 = self
            .opponents(p)
            .map(|q| {
                let (t, total) = self.damage_to_player_turn[q];
                if t == turn {
                    total.max(0)
                } else {
                    0
                }
            })
            .sum();
        if x > 0 {
            self.add_counters(id, x);
        }
    }
}
