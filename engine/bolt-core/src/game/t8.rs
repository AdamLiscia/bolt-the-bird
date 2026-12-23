//! Lane T, round 8: the pieces The Mimeoplasm (NL 49) needs, lane T's half.
//!
//! - Six's "During your turn, nonland permanent cards in your graveyard have retrace"
//!   ([`Game::t8_has_retrace`], where printed retrace was checked).
//! - Descend N as an attack/block restriction (The Ancient One, [`Game::t8_descend_ok`]).
//! - "Discard a card. When you discard a card this way, ... its mana value" (The Ancient One):
//!   [`T8Effect::DiscardOneRemembered`] then [`T8Effect::ReflexiveWithDiscardedManaValue`].
//! - Angel of Suffering's replacement: damage to you is prevented and you mill twice that many
//!   ([`Game::t8_damage_becomes_mill`], in `deal_damage`).
//! - Rad counters (Nuclear Fallout): [`T8State::rad`], and the rad trigger at the
//!   beginning of its player's precombat main phase ([`Game::t8_rad_trigger`]).
//! - "Up to N creature and/or land cards from among the milled cards into your hand" (Smuggler's
//!   Surprise): `Decision::GraveyardToHand` limited to those cards ([`T8State::to_hand_only`]).
//! - Likeness Looter's copy, Dreamborn Muse's mill, Ukkima's leave trigger.
//!
//! The hooks in game.rs call the functions here; each is one line where it sits.

use super::*;
use crate::effect::T8Effect;

/// Lane T's round-8 state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct T8State {
    /// The card most recently discarded (moved from a hand to a graveyard): set in
    /// `zone_triggers_once`, cleared by [`T8Effect::DiscardOneRemembered`] before it asks.
    pub last_discarded: Option<ObjId>,
    /// Each player's rad counters, and the card whose rad trigger (its trigger number)
    /// goes on the stack for them: the last card that gave them rad counters.
    pub rad: Seats<(i32, Option<(ObjId, usize)>)>,
    /// While `Some`, `Decision::GraveyardToHand` may pick only these cards (Smuggler's Surprise:
    /// the milled creature and land cards), not any permanent card.
    pub to_hand_only: Option<Vec<ObjId>>,
}

impl Game {
    /// Whether `c`, in `p`'s graveyard, has retrace (CR 702.81): printed, or a nonland permanent card
    /// `p` owns during `p`'s turn while `p` controls Six (with its abilities). Cards with an
    /// additional cost of their own or another graveyard cast keep only that.
    pub(super) fn t8_has_retrace(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        if d.mana_ext.retrace {
            return true;
        }
        p == self.active
            && self.obj(c).owner == p
            && d.types.is_permanent()
            && !d.types.land
            && d.extra_cost.is_none()
            && d.flashback.is_none()
            && d.mana_ext.escape.is_none()
            && self.permanents(p).any(|x| {
                !self.lost_abilities(x) && self.def_of(x).mana_ext.your_turn_graveyard_permanents_retrace
            })
    }

    /// Descend N (The Ancient One): `id` can attack or block only with N or more permanent cards
    /// in its controller's graveyard.
    pub(super) fn t8_descend_ok(&self, id: ObjId) -> bool {
        let n = self.def_of(id).mana_ext.fights_only_with_descend;
        if n == 0 || self.lost_abilities(id) {
            return true;
        }
        let p = self.obj(id).controller;
        self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.def_of(c).types.is_permanent())
            .count()
            >= n as usize
    }

    /// A card was discarded (`zone_triggers_once`).
    pub(super) fn t8_discarded(&mut self, id: ObjId) {
        self.t8.last_discarded = Some(id);
    }

    /// Angel of Suffering: "If damage would be dealt to you, prevent that damage and mill twice that
    /// many cards." `amount` is what's left after the other replacements; returns whether it
    /// replaced the damage (one Angel does it: the damage is gone after the first).
    pub(super) fn t8_damage_becomes_mill(
        &mut self,
        target: Target,
        amount: i32,
        unpreventable: bool,
    ) -> bool {
        let Target::Player(p) = target else {
            return false;
        };
        if unpreventable || amount <= 0 {
            return false;
        }
        let angel = self
            .permanents(p)
            .any(|x| !self.lost_abilities(x) && self.def_of(x).mana_ext.damage_to_you_becomes_double_mill);
        if !angel {
            return false;
        }
        self.t8_mill(p, (2 * amount).min(10_000) as usize);
        true
    }

    /// `p` mills `n` (CR 701.13); the cards that reached the graveyard.
    fn t8_mill(&mut self, p: PlayerId, n: usize) -> Vec<ObjId> {
        let mut milled = self.mill(p, n); // game/lp_mill.rs
        milled.retain(|&c| self.obj(c).zone == Zone::Graveyard);
        milled
    }

    /// The rad trigger ("At the beginning of your precombat main phase, if you have one
    /// or more rad counters, mill that many cards. For each nonland card milled this way, you lose 1
    /// life and a rad counter."), for the active player `a` as their precombat main phase begins.
    pub(super) fn t8_rad_trigger(&mut self, a: PlayerId) {
        if let (n, Some((source, trigger))) = self.t8.rad[a] {
            if n > 0 {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(trigger),
                    ..Game::casting(source, a)
                });
            }
        }
    }

    /// `Decision::GraveyardToHand` may pick `c` (a permanent card, or one of `to_hand_only`).
    pub(super) fn t8_graveyard_to_hand_ok(&self, c: ObjId) -> bool {
        match &self.t8.to_hand_only {
            Some(cards) => cards.contains(&c),
            None => self.def_of(c).types.is_permanent(),
        }
    }

    /// `Decision::GraveyardToHand` is over: no more picks asked.
    pub(super) fn t8_graveyard_to_hand_done(&mut self) {
        self.t8.to_hand_only = None;
    }

    pub(super) fn t8_effect(&mut self, item: &StackItem, legal: &[bool], e: T8Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            T8Effect::DiscardOneRemembered => {
                self.t8.last_discarded = None;
                if !self.players[p].hand.is_empty() {
                    self.ask(
                        p,
                        Decision::Discard {
                            left: 1,
                            optional: false,
                            then_draw: 0,
                        },
                    );
                }
            }
            T8Effect::ReflexiveWithDiscardedManaValue(n) => {
                let Some(c) = self.t8.last_discarded.take() else {
                    return; // nothing was discarded this way
                };
                if self.obj(c).owner != p {
                    return;
                }
                let mv = self.def_of(c).cost.mana_value() as i32;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(c),
                    amount: mv,
                    ..Game::casting(src, p)
                });
            }
            T8Effect::ActivePlayerMillsHandSize => {
                let a = self.active;
                let n = self.players[a].hand.len();
                self.t8_mill(a, n);
            }
            T8Effect::DamageTargetPlayerAndGainSourcePower(slot) => {
                let power = if self.obj(src).zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                if power <= 0 {
                    return;
                }
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    self.deal_damage(src, Target::Player(q), power);
                }
                self.gain_life(p, power);
            }
            T8Effect::BecomeCopyOfSlotWithFlying(slot) => {
                let Some(t) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                self.source_becomes_copy_of_slot(item, legal, slot, true);
                if self.obj(src).def == self.obj(t).def {
                    let o = self.obj_mut(src);
                    o.granted = o.granted.with(Keywords::FLYING);
                }
            }
            T8Effect::EachPlayerGetsXRad { trigger } => {
                for q in self.seats() {
                    let x = self.w4c_doublers_player_puts(p, q, item.x as i32);
                    if x > 0 {
                        let r = &mut self.t8.rad[q];
                        r.0 += x;
                        r.1 = Some((src, trigger));
                        self.counters_placed(p, x);
                    }
                }
            }
            T8Effect::RadMill => {
                let n = self.t8.rad[p].0.max(0) as usize;
                let milled = self.t8_mill(p, n);
                let nonland = milled.iter().filter(|&&c| !self.def_of(c).types.land).count() as i32;
                if nonland > 0 {
                    if self.w4c_counters3_radiation_heals(p) {
                        self.gain_life(p, nonland); // Strong, the Brutish Thespian
                    } else {
                        self.lose_life(p, nonland);
                    }
                    self.t8.rad[p].0 = (self.t8.rad[p].0 - nonland).max(0);
                }
            }
            T8Effect::MillPerKindCounter => self.t9_mill_per_kind_counter(p, src),
            T8Effect::MillThenUpToCreaturesOrLandsToHand { n, up_to } => {
                let milled = self.t8_mill(p, n as usize);
                let cards: Vec<ObjId> = milled
                    .into_iter()
                    .filter(|&c| {
                        let t = self.def_of(c).types;
                        t.creature || t.land
                    })
                    .collect();
                if !cards.is_empty() && up_to > 0 {
                    self.t8.to_hand_only = Some(cards);
                    self.ask(p, Decision::GraveyardToHand { left: up_to });
                }
            }
        }
    }
}
