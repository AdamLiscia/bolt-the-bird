//! Pool-grow round 11 (lane PC, scripted by lane PE): the engine pieces for the cards of
//! `grow_rounds.json[10]` (scripts: bolt-cards/src/scripts/pg_grow_r11_pc.rs; tests:
//! bolt-cards/tests/pg_grow_r11_pc.rs). The state lives on `GrowPcState` (game/gr_pc.rs). Each
//! hook in game.rs runs only while `GrowPcState::on` (a card with a `GrowPcExt` piece has been in
//! this game), and each decision intercept also needs its own `GrowPcState::ask`, so games without
//! these cards play exactly as before. No Decision variant is added: the choices reuse existing
//! decisions (May, PickOneOf, ChooseNumber, Discard, DiscardReflexive, PermanentFromHandMvAtMost,
//! ChooseNewTarget, Tuck, Search), each answered by the player it belongs to.

use super::gr_pc::Ask11;
use super::*;
use crate::effect::{GrowPcEffect, SearchFor, SearchTo};

impl Game {
    pub(super) fn grpc11_effect(&mut self, item: &StackItem, legal: &[bool], e: GrowPcEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            GrowPcEffect::DrawFourKeepX => {
                // Breakthrough: X is the spell's X (CR 107.3a); the rest are discarded together.
                for _ in 0..4 {
                    self.draw(p);
                }
                let keep = item.x as usize;
                let n = self.players[p].hand.len().saturating_sub(keep);
                if n > 0 {
                    let left = n.min(255) as u8;
                    self.ask(
                        p,
                        Decision::Discard {
                            left,
                            optional: false,
                            then_draw: 0,
                        },
                    );
                }
            }
            GrowPcEffect::DrawXPutPermanentTapped => {
                let x = item.x as u32;
                for _ in 0..x {
                    self.draw(p);
                }
                if !self.hand_cards_mv_at_most(p, x, false).is_empty() {
                    self.grpc.ask = Some(Ask11::MindIntoMatter);
                    self.ask(p, Decision::PermanentFromHandMvAtMost { max: x });
                }
            }
            GrowPcEffect::ExtraTurnThenLose { trigger } => {
                // CR 500.7: the most recently created extra turn is taken first; this one is
                // remembered by its place in `extra_turns`.
                self.extra_turns.push(p);
                let at = self.extra_turns.len() - 1;
                self.grpc.doomed_extra.retain(|e| e.0 != at);
                self.grpc.doomed_extra.push((at, p, src, trigger));
            }
            GrowPcEffect::AppleExileHand(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .first()
                    .copied()
                else {
                    return;
                };
                let turn = self.turn;
                for c in self.players[q].hand.clone() {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        // "Face down": hidden from the other players, which the engine's exile
                        // doesn't model (its face isn't turned down, so it isn't a 2/2).
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        let o = self.obj_mut(c);
                        o.playable = Some((p, turn));
                        o.stash = true; // "mana of any type can be spent" (`Game::spell_cost`)
                        let zcc = o.zcc;
                        self.grpc.apple.push((c, zcc, src, p));
                    }
                }
                // "At the beginning of the next end step" (CR 603.7): its trigger 1, put on the
                // stack by `grpc11_end_step`.
            }
            GrowPcEffect::AppleOwnerDraws => {
                if let Some(c) = item.extra {
                    let owner = self.obj(c).owner;
                    self.draw(owner);
                }
            }
            GrowPcEffect::AppleReturn => {
                let mine: Vec<(ObjId, u32)> = self
                    .grpc
                    .apple
                    .iter()
                    .filter(|e| e.2 == src)
                    .map(|e| (e.0, e.1))
                    .collect();
                self.grpc.apple.retain(|e| e.2 != src);
                for (c, zcc) in mine {
                    if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            GrowPcEffect::GainControlOfSpell(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(i) = self.targeted_item(id) else { return };
                if self.items[i].controller != p {
                    self.grpc11_give_spell(i, p);
                }
                // "You may choose new targets for it": `Action::No` keeps each one.
                self.ask_new_target(p, i, 0);
            }
            GrowPcEffect::ExchangeSpellAndCreature => {
                let (Some(s), Some(c)) = (
                    Game::slot_object(item, legal, 0),
                    Game::slot_object(item, legal, 1),
                ) else {
                    return;
                };
                let Some(i) = self.targeted_item(s) else { return };
                let (a, b) = (self.items[i].controller, self.obj(c).controller);
                if a == b || self.obj(c).zone != Zone::Battlefield {
                    return; // CR 701.12b: nothing is exchanged
                }
                self.grpc11_give_spell(i, b);
                self.lppd_give_control(c, a);
                // "Then the spell's controller may choose new targets for it."
                self.ask_new_target(b, i, 0);
            }
            GrowPcEffect::CounterToHand(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(i) = self.targeted_item(id) else { return };
                if self.grpc11_nothing_countered() || self.uncounterable(id) {
                    return;
                }
                if self.items[i].kind != StackKind::Spell {
                    self.counter_from(id); // a copy ceases to exist (CR 707.10a)
                    return;
                }
                let removed = self.items.remove(i);
                self.events.push(Event::Fizzled { source: id });
                if removed.flashback {
                    self.leave_stack(id, true); // flashback's exile replaces the hand (CR 702.34a)
                } else {
                    self.move_to(id, Zone::Hand);
                }
            }
            GrowPcEffect::CounterIfManaValueX(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                // X is the pitched card's mana value, or the X paid (CR 107.3).
                let x = match item.extra {
                    Some(c) => self.def_of(c).cost.mana_value(),
                    None => item.x as u32,
                };
                let mv = self.def_of(id).cost.with_x(self.obj(id).x).mana_value();
                if mv == x {
                    self.counter_from(id);
                }
            }
            GrowPcEffect::TuckSpell(slot) => {
                // Not a counter: an uncounterable spell goes too.
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(i) = self.targeted_item(id) else { return };
                let removed = self.items.remove(i);
                if removed.kind != StackKind::Spell {
                    return; // a copy ceases to exist
                }
                let owner = self.obj(id).owner;
                self.ask(owner, Decision::Tuck { card: id });
            }
            GrowPcEffect::TidebinderCounter(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(i) = self.ability_on_stack(id) else {
                    return;
                };
                if self.grpc11_nothing_countered() {
                    return;
                }
                self.items.remove(i);
                self.events.push(Event::Fizzled { source: id });
                let t = self.types_of(id);
                if self.obj(id).zone == Zone::Battlefield
                    && (t.artifact || t.creature || t.planeswalker)
                    && self.obj(src).zone == Zone::Battlefield
                {
                    let (zcc, szcc) = (self.obj(id).zcc, self.obj(src).zcc);
                    self.grpc.tidebound.push((id, zcc, src, szcc));
                    self.landtypes_loss_seen = true; // game/w4c_landtypes.rs
                }
            }
            GrowPcEffect::StormdrakeExchange(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(src).zone != Zone::Battlefield || !self.lppd_exchange_control(src, c) {
                    return;
                }
                self.players[p].energy += 4;
                let mv = self.def_of(c).cost.mana_value();
                if self.players[p].energy >= mv {
                    self.grpc.ask = Some(Ask11::StormdrakeEnergy(c, mv));
                    self.ask(p, Decision::May);
                } else {
                    self.grpc11_sacrifice(c, p);
                }
            }
            GrowPcEffect::MayTapOrUntap(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.grpc.ask = Some(Ask11::TapOrUntap(id));
                    self.ask(p, Decision::May);
                }
            }
            GrowPcEffect::PumpPerDiscardDrawOnHit { slot, trigger } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let zcc = self.obj(c).zcc;
                self.until_eot.push(Modifier {
                    obj: c,
                    zcc,
                    power: 2 * item.amount.max(1),
                    toughness: 0,
                    keywords: Keywords::NONE,
                    dies: None,
                });
                let turn = self.turn;
                self.chosen_combat_damage
                    .push((c, zcc, src, trigger as usize, p, turn));
            }
            GrowPcEffect::MayDiscardReflexive { trigger } => {
                if !self.players[p].hand.is_empty() {
                    self.grpc.ask = Some(Ask11::IntiDiscard);
                    self.ask(
                        p,
                        Decision::DiscardReflexive {
                            source: src,
                            trigger: trigger as usize,
                        },
                    );
                }
            }
            GrowPcEffect::ExileTopPlayableUntilNextEndStep => {
                if let Some(&c) = self.players[p].library.last() {
                    let until = self.next_end_step_turn(p);
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        self.obj_mut(c).playable = Some((p, until));
                    }
                }
            }
            GrowPcEffect::DemonOrDeliriumAny => {
                let what = if self.graveyard_card_types(p) >= 4 {
                    SearchFor::Any
                } else {
                    SearchFor::Subtype("Demon")
                };
                self.ask(
                    p,
                    Decision::Search {
                        what,
                        to: SearchTo::Hand,
                        left: 1,
                    },
                );
            }
            GrowPcEffect::PraetorsGrasp(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .first()
                    .copied()
                else {
                    return;
                };
                let cards = self.players[q].library.clone();
                if cards.is_empty() {
                    self.shuffle_library(q);
                    return;
                }
                self.grpc.ask = Some(Ask11::Grasp(q));
                self.ask(
                    p,
                    Decision::PickOneOf {
                        cards,
                        to_hand: false,
                    },
                );
            }
            GrowPcEffect::PayAnyLifeDraw => {
                let life = self.players[p].life;
                if life > 0 {
                    self.grpc.ask = Some(Ask11::NecroLife);
                    let max = life.min(255) as u8;
                    self.ask(
                        p,
                        Decision::ChooseNumber {
                            card: src,
                            min: 0,
                            max,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    /// The spell `items[i]` (and the card) is now controlled by `q` (CR 110.2a: a permanent spell
    /// resolves under its controller).
    fn grpc11_give_spell(&mut self, i: usize, q: PlayerId) {
        self.items[i].controller = q;
        let id = self.items[i].source;
        self.obj_mut(id).controller = q;
    }

    fn grpc11_sacrifice(&mut self, c: ObjId, p: PlayerId) {
        if self.obj(c).zone == Zone::Battlefield && !self.cant_be_sacrificed(c) {
            self.move_to(c, Zone::Graveyard);
            self.sacrificed(c, p);
        }
    }

    // ---------------------------------------------------------------- decisions

    /// A decision answered while one of round 11's choices is in progress: true if it was this
    /// round's (the caller then continues resolving).
    pub(super) fn grpc11_decide(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        let Some(ask) = self.grpc.ask.clone() else {
            return false;
        };
        match (ask, d) {
            (Ask11::MindIntoMatter, Decision::PermanentFromHandMvAtMost { .. }) => {
                self.grpc.ask = None;
                if let Action::Pick(c) = a {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                    }
                }
                true
            }
            (Ask11::TapOrUntap(id), Decision::May) => {
                self.grpc.ask = None;
                if a == Action::Yes && self.obj(id).zone == Zone::Battlefield {
                    if self.obj(id).tapped {
                        self.untap_by_effect(id);
                    } else {
                        self.become_tapped(id);
                    }
                }
                true
            }
            (Ask11::StormdrakeEnergy(c, mv), Decision::May) => {
                self.grpc.ask = None;
                if a == Action::Yes && self.players[p].energy >= mv {
                    self.players[p].energy -= mv;
                } else {
                    self.grpc11_sacrifice(c, p);
                }
                true
            }
            (Ask11::IntiDiscard, Decision::DiscardReflexive { source, trigger }) => {
                // Inti: any card ("When you do"), a reflexive trigger (CR 603.12).
                self.grpc.ask = None;
                if let Action::Discard(c) = a {
                    self.move_to(c, Zone::Graveyard);
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(*trigger),
                        ..Game::casting(*source, p)
                    });
                }
                true
            }
            (Ask11::Grasp(q), Decision::PickOneOf { .. }) => {
                self.grpc.ask = None;
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        // As Apple of Eden's, "face down" only hides it (not a 2/2 face-down card).
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        self.obj_mut(c).playable = Some((p, u32::MAX)); // "for as long as it remains exiled"
                    }
                }
                self.shuffle_library(q);
                true
            }
            (Ask11::NecroLife, Decision::ChooseNumber { .. }) => {
                self.grpc.ask = None;
                if let Action::Amount(n) = a {
                    if n > 0 {
                        self.pay_life(p, n as i32);
                        for _ in 0..n {
                            self.draw(p);
                        }
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// The answers for one of round 11's decisions, if `d` is one of them now.
    pub(super) fn grpc11_decision_actions(&self, p: PlayerId, d: &Decision) -> Option<Vec<Action>> {
        match (self.grpc.ask.as_ref()?, d) {
            (Ask11::IntiDiscard, Decision::DiscardReflexive { .. }) => {
                let mut v: Vec<Action> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .map(Action::Discard)
                    .collect();
                v.push(Action::No);
                Some(v)
            }
            (Ask11::SecondBlue(card), Decision::PickOneOf { .. }) => {
                // Not the first pitched card again (it's exiled as the spell is cast).
                let first = self.grpc.pending_cast.and_then(|(_, m)| m.extra);
                Some(
                    self.grpc11_blue_in_hand(p, *card)
                        .into_iter()
                        .filter(|&x| Some(x) != first)
                        .map(Action::Pick)
                        .collect(),
                )
            }
            (Ask11::FirestormDiscard(card, _), Decision::PickOneOf { .. }) => Some(
                self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| c != *card)
                    .map(Action::Pick)
                    .collect(),
            ),
            _ => None,
        }
    }

    // ---------------------------------------------------------------- casting

    fn grpc11_blue_in_hand(&self, p: PlayerId, card: ObjId) -> Vec<ObjId> {
        // Soul Spike, Nourishing Shoal: another color (game/w5c_mod3.rs).
        let color = if self.w5cmod3.on {
            self.w5cmod3_pitch_color(card)
        } else {
            1
        };
        self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&x| x != card && self.def_of(x).colors[color])
            .collect()
    }

    /// Extra ways to cast `c`: Commandeer's two blue cards (the first named here), Firestorm's X
    /// (the cards to discard). `None`: the usual ways.
    pub(super) fn grpc11_cast_modes(
        &self,
        p: PlayerId,
        c: ObjId,
        from_graveyard: bool,
    ) -> Option<Vec<(Action, CastMode)>> {
        let g = self.def_of(c).gr_pc;
        if let (Some((life, _)), false) = (g.life_or_generic, from_graveyard) {
            // "Pay N life or pay {M}" (CR 601.2b): the caster's choice, life only if they have it
            // (CR 119.4).
            let mut v = vec![(Action::Cast(c), CastMode::default())];
            if self.players[p].life >= life as i32 {
                let alt = CastMode {
                    alt: true,
                    ..CastMode::default()
                };
                v.push((Action::CastAlternative(c), alt));
            }
            return Some(v);
        }
        if g.x_is_discard_count && !from_graveyard {
            // "As an additional cost to cast this spell, discard X cards." (CR 601.2b, 601.2h)
            let others = self.players[p].hand.iter().filter(|&&x| x != c).count();
            let max = others.min(12) as u8;
            return Some(
                (0..=max)
                    .map(|x| {
                        (
                            Action::CastX(c, x),
                            CastMode {
                                x,
                                ..CastMode::default()
                            },
                        )
                    })
                    .collect(),
            );
        }
        None
    }

    /// Redirect Lightning: the mana it costs cast each way (its life is paid as it's cast, with the
    /// alternative-mode payments in `Game::cast_now`).
    pub(super) fn grpc11_cost(&self, c: ObjId, mode: CastMode, cost: ManaCost) -> ManaCost {
        match self.def_of(c).gr_pc.life_or_generic {
            Some(_) if mode.alt => self.def_of(c).cost,
            Some((_, n)) => ManaCost {
                generic: cost.generic.saturating_add(n),
                ..cost
            },
            None => cost,
        }
    }

    /// Commandeer: its alternative cost, one `CastWith` per first blue card (another must remain).
    pub(super) fn grpc11_pitch_modes(&self, p: PlayerId, c: ObjId) -> Vec<(Action, CastMode)> {
        if self.def_of(c).gr_pc.pitch_mv_is_x {
            // Disrupting Shoal (an {X} spell, so not offered with Force of Will's): any blue card;
            // its mana value is X (`GrowPcEffect::CounterIfManaValueX`).
            if self.obj(c).zone != Zone::Hand {
                return Vec::new();
            }
            return self
                .grpc11_blue_in_hand(p, c)
                .into_iter()
                .map(|x| (Action::CastWith(c, x), CastMode::with(x)))
                .collect();
        }
        let n = self.def_of(c).gr_pc.pitch_blue as usize;
        if n == 0 || self.obj(c).zone != Zone::Hand {
            return Vec::new();
        }
        let blue = self.grpc11_blue_in_hand(p, c);
        if blue.len() < n {
            return Vec::new();
        }
        blue.into_iter()
            .map(|x| {
                (
                    Action::CastWith(c, x),
                    CastMode {
                        alt: true,
                        extra: Some(x),
                        ..CastMode::default()
                    },
                )
            })
            .collect()
    }

    /// As `card` is cast with `mode`: the rest of its costs' choices (Commandeer's second blue card,
    /// Firestorm's discards), asked before it's cast (returns true: asked).
    pub(super) fn grpc11_offer(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        let g = self.def_of(card).gr_pc;
        if g.pitch_blue > 1 && mode.extra.is_some() && !mode.flashback {
            self.grpc.pending_cast = Some((card, mode));
            self.grpc.ask = Some(Ask11::SecondBlue(card));
            let cards = self.grpc11_blue_in_hand(p, card);
            let cards = cards.into_iter().filter(|&x| Some(x) != mode.extra).collect();
            self.ask(
                p,
                Decision::PickOneOf {
                    cards,
                    to_hand: false,
                },
            );
            return true;
        }
        if g.x_is_discard_count && mode.x > 0 {
            self.grpc.pending_cast = Some((card, mode));
            self.grpc.ask = Some(Ask11::FirestormDiscard(card, mode.x));
            let cards = self.players[p]
                .hand
                .iter()
                .copied()
                .filter(|&x| x != card)
                .collect();
            self.ask(
                p,
                Decision::PickOneOf {
                    cards,
                    to_hand: false,
                },
            );
            return true;
        }
        false
    }

    /// The answer to a choice `grpc11_offer` asked (returns true: it was one of them).
    pub(super) fn grpc11_cast_decided(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        let (Some(ask), Decision::PickOneOf { .. }) = (self.grpc.ask.clone(), d) else {
            return false;
        };
        let Some((card, mode)) = self.grpc.pending_cast else {
            return false;
        };
        let Action::Pick(x) = a else { return false };
        match ask {
            Ask11::SecondBlue(_) => {
                self.grpc.ask = None;
                self.grpc.pending_cast = None;
                self.move_to(x, Zone::Exile); // the first is exiled as the spell is cast
                self.cast_now(p, card, mode);
                true
            }
            Ask11::FirestormDiscard(_, left) => {
                self.move_to(x, Zone::Graveyard); // discarded (CR 701.9)
                if left > 1 && self.players[p].hand.iter().any(|&c| c != card) {
                    self.grpc.ask = Some(Ask11::FirestormDiscard(card, left - 1));
                    let cards = self.players[p]
                        .hand
                        .iter()
                        .copied()
                        .filter(|&c| c != card)
                        .collect();
                    self.ask(
                        p,
                        Decision::PickOneOf {
                            cards,
                            to_hand: false,
                        },
                    );
                } else {
                    self.grpc.ask = None;
                    self.grpc.pending_cast = None;
                    self.cast_now(p, card, mode);
                }
                true
            }
            _ => false,
        }
    }

    /// The pitched card of a round 11 alternative cost is exiled (Commandeer), not discarded.
    pub(super) fn grpc11_pitch_exiles(&self, card: ObjId) -> bool {
        self.def_of(card).gr_pc.pitch_blue > 0
    }

    /// Defense Grid: "Each spell costs {3} more to cast except during its controller's turn."
    pub(super) fn grpc11_tax(&self, p: PlayerId) -> u8 {
        if p == self.active {
            return 0;
        }
        let n = self
            .battlefield
            .iter()
            .filter(|&&x| self.def_of(x).gr_pc.defense_grid && !self.lost_abilities(x))
            .count();
        (3 * n).min(255) as u8
    }

    // ---------------------------------------------------------------- statics

    /// Spider-Punk: "Spells and abilities can't be countered."
    pub(super) fn grpc11_nothing_countered(&self) -> bool {
        self.grpc.on
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).gr_pc.nothing_countered && !self.lost_abilities(x))
    }

    /// Tishana's Tidebinder: `id` lost all abilities while the Tidebinder that countered one remains.
    pub(super) fn grpc11_tidebound(&self, id: ObjId) -> bool {
        !self.grpc.tidebound.is_empty()
            && self.grpc.tidebound.iter().any(|&(x, zcc, tb, tbz)| {
                x == id
                    && self.obj(x).zcc == zcc
                    && self.obj(tb).zone == Zone::Battlefield
                    && self.obj(tb).zcc == tbz
            })
    }

    /// Target legality for round 11: Volatile Stormdrake's hexproof from activated and triggered
    /// abilities (CR 702.11d: those an opponent controls), and Flash Photography's flash.
    pub(super) fn grpc11_slot_ok(&self, item: &StackItem, x: ObjId) -> bool {
        let o = self.obj(x);
        if o.zone == Zone::Battlefield
            && self.def_of(x).gr_pc.hexproof_from_abilities
            && !self.lost_abilities(x)
            && matches!(item.kind, StackKind::Trigger(_) | StackKind::Activated(_))
            && item.controller != o.controller
        {
            return false;
        }
        if self
            .def_of(item.source)
            .gr_pc
            .target_creature_or_planeswalker_spell
        {
            let t = self.types_of(x);
            if !(t.creature || t.planeswalker) {
                return false;
            }
        }
        if self.def_of(item.source).gr_pc.flash_if_targets_yours && item.kind == StackKind::Spell {
            let sorcery_timing = self.active == item.controller
                && matches!(self.step, Step::Main1 | Step::Main2)
                && self.items.iter().all(|i| i.source == item.source);
            return sorcery_timing || o.controller == item.controller;
        }
        true
    }

    /// Flash Photography: castable as though it had flash (its target must then be yours).
    pub(super) fn grpc11_flash(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).gr_pc.flash_if_targets_yours && self.permanents(p).next().is_some()
    }

    /// Glint-Horn Buccaneer: ability `n` of `id` only while it's attacking.
    pub(super) fn grpc11_activation_blocked(&self, id: ObjId, n: usize) -> bool {
        self.def_of(id).gr_pc.activate_only_attacking == Some(n as u8)
            && !self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
    }

    /// Rielle: +1/+0 for each instant and sorcery card in its controller's graveyard.
    pub(super) fn grpc11_power_bonus(&self, id: ObjId) -> i32 {
        if !self.def_of(id).gr_pc.power_per_instant_sorcery || self.lost_abilities(id) {
            return 0;
        }
        let p = self.obj(id).controller;
        self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| {
                let t = self.types_of(c);
                t.instant || t.sorcery
            })
            .count() as i32
    }

    /// Necrodominance: "Your maximum hand size is five."
    pub(super) fn grpc11_max_hand(&self, p: PlayerId) -> Option<usize> {
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| self.def_of(x).gr_pc.max_hand_size)
            .filter(|&n| n > 0)
            .min()
            .map(|n| n as usize)
    }

    /// Necrodominance: a card or token of `owner`'s would go to their graveyard: exiled instead.
    pub(super) fn grpc11_exiled_instead(&self, owner: PlayerId) -> bool {
        self.permanents(owner)
            .any(|x| self.def_of(x).gr_pc.own_graveyard_exiled && !self.lost_abilities(x))
    }

    /// Paradise Mantle: creature `id` is equipped with one ("{T}: Add one mana of any color.").
    pub(super) fn grpc11_mantled(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.battlefield.iter().any(|&x| {
            self.def_of(x).gr_pc.equipped_taps_any_color
                && !self.lost_abilities(x)
                && self.obj(x).attached_to == Some((id, zcc))
        })
    }

    /// Tarnished Citadel: the damage its colored mana deals (a pain land's 1 otherwise).
    pub(super) fn grpc11_pain(&self, land: ObjId) -> i32 {
        match self.def_of(land).gr_pc.pain_damage {
            0 => 1,
            n => n as i32,
        }
    }

    // ---------------------------------------------------------------- events

    /// A permanent just entered: Spider-Punk's riot, for itself and other Spiders its controller
    /// controls (CR 702.136, asked at the next priority as Rhythm of the Wild's is).
    pub(super) fn grpc11_entered(&mut self, id: ObjId) {
        let d = self.def_of(id);
        if !d.types.creature {
            return;
        }
        let zcc = self.obj(id).zcc;
        let c = self.obj(id).controller;
        if d.gr_pc.riot {
            self.riot_pending.push((id, zcc));
        }
        if self.has_subtype(id, "Spider")
            && self
                .permanents(c)
                .any(|x| x != id && self.def_of(x).gr_pc.other_spiders_riot && !self.lost_abilities(x))
        {
            self.riot_pending.push((id, zcc));
        }
    }

    /// Clone `card` (printed card `printed`) just became a copy: Flesh Duplicate's vanishing 3 if
    /// the copied creature has no vanishing; Imposter Mech's Vehicle.
    pub(super) fn grpc11_copied(&mut self, card: ObjId, printed: usize) {
        let g = self.defs[printed].gr_pc;
        let zcc = self.obj(card).zcc;
        if g.copy_vanishing > 0 && self.def_of(card).vanishing == 0 {
            self.obj_mut(card).kind_counters += g.copy_vanishing as i32;
            self.grpc.vanishing.push((card, zcc));
        }
        if g.copy_as_vehicle_crew > 0 {
            self.grpc.mechs.push((card, zcc, g.copy_as_vehicle_crew));
        }
    }

    /// `p` just discarded a card (it's in the graveyard): Rielle's "for the first time each turn",
    /// batched as `When::YouDiscardOneOrMore` is.
    pub(super) fn grpc11_discarded(&mut self, p: PlayerId) {
        let (t, n) = self.discarded_turn[p];
        for x in self.permanents(p).collect::<Vec<_>>() {
            let Some(k) = self.def_of(x).gr_pc.first_discard_each_turn else {
                continue;
            };
            if self.lost_abilities(x) {
                continue;
            }
            let queued = self
                .triggered
                .iter()
                .any(|i| i.source == x && i.kind == StackKind::Trigger(k as usize));
            if (t == self.turn && n == 1) || queued {
                self.batch_trigger(x, k as usize, p);
            }
        }
    }

    /// A new turn began (after `extra_turns` was popped; `from` its length before): Final
    /// Fortune's doomed extra turn.
    pub(super) fn grpc11_turn_began(&mut self, from: usize, extra: bool) {
        if extra && from > 0 {
            let at = from - 1;
            let turn = self.turn;
            let active = self.active;
            if let Some(i) = self
                .grpc
                .doomed_extra
                .iter()
                .position(|e| e.0 == at && e.1 == active)
            {
                let (_, q, card, n) = self.grpc.doomed_extra.remove(i);
                self.grpc.doomed_turn.push((turn, q, card, n));
            }
        }
        let len = self.extra_turns.len();
        self.grpc.doomed_extra.retain(|e| e.0 < len);
    }

    /// The beginning of the end step: Final Fortune's "you lose the game" and Apple of Eden's
    /// return (delayed triggers, CR 603.7).
    pub(super) fn grpc11_end_step(&mut self) {
        let turn = self.turn;
        for (_, q, card, n) in self
            .grpc
            .doomed_turn
            .iter()
            .filter(|e| e.0 == turn)
            .copied()
            .collect::<Vec<_>>()
        {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                ..Game::casting(card, q)
            });
        }
        self.grpc.doomed_turn.retain(|e| e.0 > turn);
        let mut apples: Vec<(ObjId, PlayerId)> = Vec::new();
        for e in &self.grpc.apple {
            if !apples.iter().any(|a| a.0 == e.2) {
                apples.push((e.2, e.3));
            }
        }
        for (apple, p) in apples {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(1),
                ..Game::casting(apple, p)
            });
        }
    }

    /// `p` played land `c` or cast spell `c` from exile: Apple of Eden's "its owner draws a card".
    pub(super) fn grpc11_played(&mut self, p: PlayerId, c: ObjId) {
        if let Some(i) = self.grpc.apple.iter().position(|e| e.0 == c && e.3 == p) {
            let (_, _, apple, _) = self.grpc.apple.remove(i);
            // You play it, so you control it (CR 305.1, 110.2).
            self.obj_mut(c).controller = p;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(0),
                extra: Some(c),
                ..Game::casting(apple, p)
            });
        }
    }

    /// The untap step of another player: Bender's Waterskin untaps.
    pub(super) fn grpc11_untap_others(&mut self) {
        let active = self.active;
        for x in self.battlefield.clone() {
            if self.obj(x).controller != active
                && self.obj(x).tapped
                && self.def_of(x).gr_pc.untaps_self_on_others_untap
                && !self.lost_abilities(x)
            {
                self.obj_mut(x).tapped = false;
            }
        }
    }

    /// The upkeep of `p`: Flesh Duplicate's vanishing (CR 702.63a): remove a time counter; when the
    /// last is removed, sacrifice it.
    pub(super) fn grpc11_upkeep(&mut self, p: PlayerId) {
        for (x, zcc) in self.grpc.vanishing.clone() {
            let o = self.obj(x);
            if o.zcc != zcc || o.zone != Zone::Battlefield {
                continue;
            }
            if o.controller != p || o.kind_counters <= 0 {
                continue;
            }
            self.obj_mut(x).kind_counters -= 1;
            if self.obj(x).kind_counters == 0 {
                self.grpc11_sacrifice(x, p);
            }
        }
        self.grpc
            .vanishing
            .retain(|&(x, zcc)| self.objects[x.0 as usize].zcc == zcc);
    }

    /// Imposter Mech's copy: a Vehicle artifact (and a creature only while crewed), crew N.
    pub(super) fn grpc11_mech(&self, id: ObjId) -> Option<u8> {
        let o = self.obj(id);
        self.grpc
            .mechs
            .iter()
            .find(|e| e.0 == id && e.1 == o.zcc)
            .map(|e| e.2)
    }
}
