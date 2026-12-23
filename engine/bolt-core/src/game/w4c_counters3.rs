//! Cards push 4, core lane counters3: permanents that enter with counters somebody else gives them,
//! state triggers on counters, and "for each kind of counter".
//!
//! Counters go on through `Game::w3ch_put` (game/w3c_h.rs), which asks game/w4c_doublers.rs how many,
//! or, for the +1/+1 counters a creature enters with, through the one event game.rs adds up. Choices
//! are `Decision::LpPbAsk` with `LpPbWhy::W4cCounters3`. A game without a card using this lane runs
//! as before (`W4cCounters3State::on`).
//!
//! Known limit: two differently named own kinds (`Object::kind_counters`) are told apart where they
//! are, but add up on a permanent that gets both.
//!
//! Known limit, yes/no storage after doubling: keyword, finality and decayed counters are counters
//! (CR 122.1b, 122.1h), so a doubler puts two of them, but an object only holds whether it has one.
//! How many were put is reported right; removing one of the two then takes the last one away.

use super::*;
use crate::effect::{T8Effect, W3cHKinds};

const OWN: u8 = 9;
// Counters an object only has or hasn't, as `Game::w3ch_counters` numbers them.
pub(super) const FINALITY: u8 = 20;
pub(super) const DECAYED: u8 = 21;
const KEYWORD: u8 = 32;

/// The kinds of keyword counter (CR 122.1b) for each of `keywords`.
pub(super) fn keyword_kinds(keywords: Keywords) -> Vec<u8> {
    (0..Keywords::ALL.len())
        .filter(|&i| keywords.has(Keywords::ALL[i].0))
        .map(|i| KEYWORD + i as u8)
        .collect()
}

/// A card's static text in this lane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCounters3Ext {
    /// Turns the lane's hooks on; every card using the lane sets it.
    pub on: bool,
    /// "Enters with a number of [its own kind of] counters on it equal to the greatest number of
    /// creatures a player controls."
    pub enters_with_greatest_creatures: bool,
    /// "Colorless creatures you control enter with N additional +1/+1 counters on them."
    pub colorless_enter_plus: u8,
    /// "As long as this is in your graveyard, each [subtype] creature you control enters with an
    /// additional +1/+1 counter on it."
    pub graveyard_enter_plus: Option<&'static str>,
    /// "You gain life rather than lose life from radiation."
    pub radiation_heals: bool,
    /// "If damage would be dealt to this while it has a +1/+1 counter on it, prevent that damage,
    /// remove that many +1/+1 counters from it, then give each player a rad counter for each +1/+1
    /// counter removed this way." The card also has the rad trigger (`T8Effect::RadMill`).
    pub damage_becomes_rad: bool,
}

/// This lane's triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters3When {
    /// "When this has no [its own kind of] counters on it": a state trigger (CR 603.8).
    HasNoOwnCounters,
}

/// This lane's effects (`Effect::LaneW4cCounters3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters3Effect {
    /// "Sacrifice this. If you do, create" a `def` token.
    SacrificeSourceThenToken { def: usize },
    /// "Manifest dread." (CR 701.62)
    ManifestDread,
    /// "For each kind of counter on target permanent or player, give that permanent or player another
    /// counter of that kind."
    AnotherOfEachKind { slot: u8 },
    /// "Create two `def` tokens. Then for each kind of counter among creatures you control, put a
    /// counter of that kind on either of those tokens."
    TwoTokensShareKinds { def: usize },
    /// "Create three tapped X/X `def` tokens, where X is the amount of life you gained this turn. Put a
    /// [keyword] counter on each of them."
    ThreeTappedLifeGainedTokens { def: usize, counter: Keywords },
}

/// What `LpPbWhy::W4cCounters3` asks, with what each answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters3Ask {
    /// `Pick` the token that gets the counter of this kind (`Game::w3ch_counters`' numbers).
    TokenForKind(u8),
}

/// A question of this lane in progress.
#[derive(Clone, Debug)]
pub enum W4cCounters3Pick {
    /// The first of `kinds` is asked about now.
    Tokens {
        player: PlayerId,
        src: ObjId,
        tokens: Vec<ObjId>,
        kinds: Vec<u8>,
        chosen: Vec<(ObjId, u8)>,
    },
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCounters3State {
    /// A card using this lane was added to the game.
    pub on: bool,
    pub pick: Option<W4cCounters3Pick>,
    /// Permanents whose damage became rad counters in the combat damage being dealt: all of that
    /// damage is prevented, not only what comes before the last counter is gone.
    combat_prevented: Vec<(ObjId, u32)>,
}

impl Game {
    /// Turns the lane's hooks on for a game with a card that uses it (`Game::note_def_gates`).
    pub(super) fn w4c_counters3_note(&mut self, def: usize) {
        let d = &self.defs[def];
        let on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w4c_counters3.on || f.triggers.iter().any(|t| matches!(t.when, When::W4cCounters3(_)))
        });
        self.w4cc3.on |= on;
    }

    // ---- counters an object only has or hasn't ----

    /// `by` puts a counter of each of `kinds` (finality, decayed, keyword counters) on `id` by an
    /// effect, all at once: how many that are, after the doublers and halvers. Reports nothing.
    pub(super) fn w4c_counters3_mark(&mut self, by: PlayerId, id: ObjId, kinds: &[u8]) -> i32 {
        if self.obj(id).zone != Zone::Battlefield || self.cant_have_counters(id) {
            return 0;
        }
        let n = self.w4c_doublers_effect_puts(by, id, 1);
        if n <= 0 {
            return 0; // half of one is none (an opponent's Vorinclex, Monstrous Raider)
        }
        for &k in kinds {
            if self.w4cc2.on {
                self.w4c_counters2_put_again(by, id, k, n);
            }
            let o = self.obj_mut(id);
            match k {
                FINALITY => o.finality = true,
                DECAYED => o.decayed = true,
                _ => {
                    let w = Keywords::ALL[(k - KEYWORD) as usize].0;
                    o.keyword_counters = o.keyword_counters.with(w);
                }
            }
        }
        n * kinds.len() as i32
    }

    /// `w4c_counters3_mark`, seen by "whenever you put counters" and "whenever counters are put on".
    pub(super) fn w4c_counters3_put_marks(&mut self, by: PlayerId, id: ObjId, kinds: &[u8]) -> i32 {
        let n = self.w4c_counters3_mark(by, id, kinds);
        if n > 0 {
            self.counters_placed(by, n);
            self.counter_put_on(id);
        }
        n
    }

    // ---- entering ----

    /// `id` enters under `p`: its own counters of this lane go on, and how many +1/+1 counters it
    /// enters with besides (CR 614.1c), before any replacement of those.
    pub(super) fn w4c_counters3_enters(&mut self, id: ObjId, p: PlayerId) -> i32 {
        if self.def_of(id).lp_pb.w4c_counters3.enters_with_greatest_creatures {
            let most = self.seats().map(|q| self.creatures(q).count()).max();
            self.w3ch_put(p, id, OWN, most.unwrap_or(0) as i32);
        }
        if !self.types_of(id).creature {
            return 0;
        }
        let colorless = self.colors_of(id) == [false; 5];
        let here: i32 = self
            .permanents(p)
            .filter(|&x| x != id && colorless && !self.lost_abilities(x))
            .map(|x| i32::from(self.def_of(x).lp_pb.w4c_counters3.colorless_enter_plus))
            .sum();
        let there = self.players[p]
            .graveyard
            .iter()
            .filter_map(|&x| self.def_of(x).lp_pb.w4c_counters3.graveyard_enter_plus)
            .filter(|&sub| self.has_subtype(id, sub))
            .count() as i32;
        here + there
    }

    // ---- state triggers ----

    /// This lane's state triggers (CR 603.8): each triggers while its state is true, unless it's
    /// already waiting or on the stack.
    pub(super) fn w4c_counters3_state_triggers(&mut self) {
        let when = When::W4cCounters3(W4cCounters3When::HasNoOwnCounters);
        for x in self.battlefield.clone() {
            if self.obj(x).kind_counters > 0 {
                continue;
            }
            let Some(n) = self.def_of(x).triggers.iter().position(|t| t.when == when) else {
                continue;
            };
            let waiting = self
                .triggered
                .iter()
                .chain(self.items.iter())
                .any(|t| t.source == x && t.kind == StackKind::Trigger(n));
            if !waiting && !self.lost_abilities(x) {
                self.fire_source(x, when);
            }
        }
    }

    // ---- damage ----

    /// Combat damage is about to be dealt.
    pub(super) fn w4c_counters3_combat_damage(&mut self) {
        self.w4cc3.combat_prevented.clear();
    }

    /// Damage would be dealt to `id`: if it becomes rad counters, whether it's prevented. Damage that
    /// can't be prevented still takes the counters (CR 615.12).
    pub(super) fn w4c_counters3_damage(&mut self, id: ObjId, amount: i32) -> bool {
        if !self.def_of(id).lp_pb.w4c_counters3.damage_becomes_rad
            || self.obj(id).zone != Zone::Battlefield
            || self.lost_abilities(id)
        {
            return false;
        }
        let mill = Effect::LaneT8(T8Effect::RadMill);
        let trigger = self
            .def_of(id)
            .triggers
            .iter()
            .position(|t| t.ability.effects.contains(&mill));
        let key = (id, self.obj(id).zcc);
        let removed = self.w3ch_remove(id, 0, amount);
        if removed == 0 {
            return self.in_combat_damage && self.w4cc3.combat_prevented.contains(&key);
        }
        if self.in_combat_damage {
            self.w4cc3.combat_prevented.push(key);
        }
        let by = self.obj(id).controller;
        let n = self.vorinclex_scale(by, removed);
        if n > 0 {
            for q in self.apnap().collect::<Vec<_>>() {
                let r = &mut self.t8.rad[q];
                r.0 += n;
                if let Some(t) = trigger {
                    r.1 = Some((id, t));
                }
                self.w4c_doublers_report(by, n);
            }
        }
        true
    }

    /// Whether `p` gains the life radiation would have them lose.
    pub(super) fn w4c_counters3_radiation_heals(&self, p: PlayerId) -> bool {
        self.w4cc3.on
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_pb.w4c_counters3.radiation_heals && !self.lost_abilities(x))
    }

    // ---- effects ----

    /// Whether the item's source is still the permanent whose ability this is (CR 400.7).
    fn w4c_counters3_source_here(&self, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc)
    }

    /// `n` separate `def` tokens for `p`, each perhaps doubled: all that were created.
    fn w4c_counters3_tokens(&mut self, p: PlayerId, def: usize, n: usize) -> Vec<ObjId> {
        let mut made = Vec::new();
        for _ in 0..n {
            self.create_token(p, def);
            made.extend(self.last_created.iter().copied());
        }
        self.last_created = made.clone();
        made
    }

    /// Each kind of counter among `from` once, with its number and, for a card's own kind, its name.
    pub(super) fn w4c_counters3_kinds_among(&self, from: &[ObjId]) -> Vec<(u8, String)> {
        let mut kinds: Vec<(u8, String)> = Vec::new();
        for &x in from {
            for (k, _) in self.w3ch_counters(x) {
                let name = if k == OWN {
                    self.w4c_counters2_label(x)
                } else {
                    String::new()
                };
                let kind = (k, name);
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
        }
        kinds
    }

    pub(super) fn w4c_counters3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCounters3Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCounters3Effect::SacrificeSourceThenToken { def } => {
                // Only its controller can sacrifice it (CR 701.21a).
                if self.w4c_counters3_source_here(item) && self.obj(src).controller == p {
                    self.run_effect(item, legal, Effect::SacrificeSource);
                    if self.obj(src).zone != Zone::Battlefield {
                        self.create_token(p, def);
                    }
                }
            }
            W4cCounters3Effect::ManifestDread => {
                let cards: Vec<ObjId> = self.players[p].library.iter().rev().take(2).copied().collect();
                match cards[..] {
                    [] => {}
                    [c] => self.manifest(p, c),
                    _ => self.ask(p, Decision::ManifestDread { cards }),
                }
            }
            W4cCounters3Effect::AnotherOfEachKind { slot } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    for (k, _) in self.w3ch_counters(x) {
                        self.w3ch_put(p, x, k, 1);
                    }
                } else {
                    for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                        self.w4c_counters3_another_for_player(p, q, src);
                    }
                }
            }
            W4cCounters3Effect::TwoTokensShareKinds { def } => {
                let tokens = self.w4c_counters3_tokens(p, def, 2);
                let yours: Vec<ObjId> = self.creatures(p).collect();
                let kinds = self.w4c_counters3_kinds_among(&yours);
                self.w4cc3.pick = Some(W4cCounters3Pick::Tokens {
                    player: p,
                    src,
                    tokens,
                    kinds: kinds.into_iter().map(|k| k.0).collect(),
                    chosen: Vec::new(),
                });
                self.w4c_counters3_next();
            }
            W4cCounters3Effect::ThreeTappedLifeGainedTokens { def, counter } => {
                let x = self.life_gained_this_turn[p].max(0);
                let made = self.w4c_counters3_tokens(p, def, 3);
                for &t in &made {
                    let o = self.obj_mut(t);
                    o.copy_base_pt = Some((x, x));
                    o.tapped = true;
                }
                if let Some(k) = W3cHKinds::Keyword(counter).code() {
                    for t in made {
                        self.w3ch_put(p, t, k, 1);
                    }
                }
            }
        }
    }

    /// `by` gives the player `q` another counter of each kind they have.
    fn w4c_counters3_another_for_player(&mut self, by: PlayerId, q: PlayerId, src: ObjId) {
        let n = self.vorinclex_scale(by, 1);
        let put = self.w4c_counters3_more_of_each(q, n, Some(src));
        self.w4c_doublers_report(by, put);
    }

    /// The player `q` gets `n` more counters (already doubled or halved) of each kind they have (CR
    /// 122.1): poison, energy, experience, rad. How many that were in all; reports nothing.
    pub(super) fn w4c_counters3_more_of_each(&mut self, q: PlayerId, n: i32, src: Option<ObjId>) -> i32 {
        let mut put = 0;
        if n <= 0 {
            return put;
        }
        if self.players[q].poison > 0 {
            let had = self.players[q].poison;
            self.gain_poison(q, n, src);
            put += self.players[q].poison - had; // none for a player who can't get them
        }
        if self.players[q].energy > 0 {
            self.players[q].energy += n as u32;
            put += n;
        }
        if self.grpd.experience[q] > 0 {
            self.grpd.experience[q] += n as u32;
            put += n;
        }
        if self.t8.rad[q].0 > 0 {
            self.t8.rad[q].0 += n;
            put += n;
        }
        put
    }

    // ---- the questions ----

    /// Asks about the next kind, or puts every counter chosen, all at once.
    fn w4c_counters3_next(&mut self) {
        let Some(W4cCounters3Pick::Tokens {
            player,
            src,
            tokens,
            kinds,
            chosen,
        }) = self.w4cc3.pick.clone()
        else {
            return;
        };
        if let (Some(&k), false) = (kinds.first(), tokens.is_empty()) {
            let d = Decision::LpPbAsk {
                source: src,
                player,
                why: LpPbWhy::W4cCounters3(W4cCounters3Ask::TokenForKind(k)),
            };
            self.ask(player, d);
            return;
        }
        self.w4cc3.pick = None;
        for (x, k) in chosen {
            self.w3ch_put(player, x, k, 1);
        }
    }

    /// `LpPbWhy::W4cCounters3`'s answers.
    pub(super) fn w4c_counters3_legal(&self) -> Vec<Action> {
        match self.w4cc3.pick.as_ref() {
            Some(W4cCounters3Pick::Tokens { tokens, .. }) => {
                tokens.iter().map(|&x| Action::Pick(x)).collect()
            }
            None => vec![Action::No],
        }
    }

    pub(super) fn w4c_counters3_decide(&mut self, a: Action) {
        if let (Some(W4cCounters3Pick::Tokens { kinds, chosen, .. }), Action::Pick(x)) =
            (self.w4cc3.pick.as_mut(), a)
        {
            if !kinds.is_empty() {
                chosen.push((x, kinds.remove(0)));
            }
        }
        self.w4c_counters3_next();
    }
}
