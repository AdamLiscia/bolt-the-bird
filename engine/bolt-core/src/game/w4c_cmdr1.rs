//! Push 4 core, lane cmdr1: what the commanders of eleven precons need that nothing else had.
//!
//! - **Yennett, Cryptic Sovereign**: the top card is offered in a one-spell free-cast window, as Rashmi's
//!   is (game/lp_pc.rs). If it closes with the card not cast, the ability goes on resolving with a
//!   plain "draw a card" ([`Game::w4cmdr1_window_closed`]), so everything that replaces a draw applies.
//! - **Teferi, Temporal Archmage**: `EmblemKind::W4cCmdr1LoyaltyAnyTime`, read in `Game::loyalty_actions`.
//! - **Commodore Guff**: a loyalty counter on a target; mana for planeswalker spells
//!   (`LpPbManaUse::W4cCmdr1PlaneswalkerSpells`).
//! - **Gimbal, Gremlin Prodigy**: a token with a +1/+1 counter for each differently named artifact token.
//! - **Arahbo, Roar of the World**: eminence at the beginning of combat ([`W4cCmdr1When`]), and "+X/+X,
//!   where X is its power" for the attacking Cat.
//!
//! The hooks are behind [`W4cCmdr1State::on`], set by a card with one of [`W4cCmdr1When`]'s triggers, or
//! read state only this lane's effects and emblem set, so any other game runs as before.

use super::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use super::*;
use crate::effect::Who;

/// The artifact tokens you control, by name (a token with no name has none to count).
const ARTIFACT_TOKEN_NAMES: W3cACount = W3cACount::DistinctNames(
    W3cAWho::You,
    W3cAWhat {
        token: true,
        ..W3cAWhat::ARTIFACT
    },
);

/// This lane's trigger conditions ([`When::W4cCmdr1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr1When {
    /// "Eminence — At the beginning of combat on your turn, if [this] is in the command zone or on
    /// the battlefield".
    EminenceBeginCombat,
    /// "Whenever another [subtype] you control attacks"; slot 0 (if `triggering`) is the attacker.
    AnotherSubtypeYouControlAttacks(&'static str),
}

/// This lane's effects ([`Effect::LaneW4cCmdr1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr1Effect {
    /// "Reveal the top card of your library. You may cast it without paying its mana cost if its mana
    /// value is odd. If you don't cast it, draw a card."
    RevealTopCastFreeIfOddElseDraw,
    /// "Put a loyalty counter on [the planeswalker in this slot]."
    LoyaltyCounter(u8),
    /// "Create a [token]. Put X +1/+1 counters on it, where X is the number of differently named artifact
    /// tokens you control", the new one included.
    TokenCountersPerArtifactTokenName { def: usize },
    /// Eminence's effect: +`n`/+`n` until end of turn for the creature in `slot`, if the source is still in
    /// the command zone or on the battlefield (CR 603.4).
    EminencePump { slot: u8, n: i32 },
    /// "It gains trample and gets +X/+X until end of turn, where X is its power", the creature in this
    /// slot, X taken once as this resolves (CR 608.2h).
    TrampleAndPumpByItsPower(u8),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCmdr1State {
    /// A card with one of this lane's triggers has been in the game (never cleared).
    pub on: bool,
    /// Yennett's ability with its free-cast window open: the ability, the card, the card's zone-change
    /// count in the library.
    pub odd_card: Option<(Box<StackItem>, ObjId, u32)>,
}

impl Game {
    pub(super) fn w4cmdr1_note_def(&mut self, def: usize) {
        let has = |d: &CardDef| d.triggers.iter().any(|t| matches!(t.when, When::W4cCmdr1(_)));
        let d = &self.defs[def];
        self.w4cmdr1.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// Teferi's emblem: "You may activate loyalty abilities of planeswalkers you control on any player's
    /// turn any time you could cast an instant."
    pub(super) fn w4cmdr1_loyalty_any_time(&self, p: PlayerId) -> bool {
        self.emblems
            .iter()
            .any(|&(q, k, _)| q == p && k == EmblemKind::W4cCmdr1LoyaltyAnyTime)
    }

    /// Combat begins on `a`'s turn: eminence, from the battlefield and from the command zone.
    pub(super) fn w4cmdr1_begin_combat(&mut self, a: PlayerId) {
        let when = When::W4cCmdr1(W4cCmdr1When::EminenceBeginCombat);
        self.fire(a, when, None);
        let commanders: Vec<ObjId> = self
            .command
            .iter()
            .copied()
            .filter(|&x| self.obj(x).owner == a && self.obj(x).zone == Zone::Command)
            .collect();
        for x in commanders {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, _) in whens.into_iter().enumerate().filter(|e| e.1 == when) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, a)
                });
            }
        }
    }

    /// Creature `c` was declared as an attacker.
    pub(super) fn w4cmdr1_attacks(&mut self, c: ObjId) {
        let p = self.obj(c).controller;
        for x in self.permanents(p).collect::<Vec<_>>() {
            if x == c || self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let When::W4cCmdr1(W4cCmdr1When::AnotherSubtypeYouControlAttacks(sub)) = w else {
                    continue;
                };
                if self.has_subtype(c, sub) {
                    let before = self.triggered.len();
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                    self.fill_triggering(before, c);
                }
            }
        }
    }

    /// A free-cast window is closing: Yennett's card, if it wasn't cast, stays on top of the library (it
    /// isn't one of the cards that go to the bottom).
    pub(super) fn w4cmdr1_window_closing(&mut self) {
        if let Some((_, c, _)) = self.w4cmdr1.odd_card {
            self.free_casts.retain(|&x| x != c);
            self.obj_mut(c).cast_free = false;
        }
    }

    /// The window has closed. "If you don't cast it, draw a card": the ability resolves on with that draw,
    /// and gives priority when it's done. True if it does.
    pub(super) fn w4cmdr1_window_closed(&mut self) -> bool {
        let Some((item, c, zcc)) = self.w4cmdr1.odd_card.take() else {
            return false;
        };
        let o = self.obj(c);
        if o.zone != Zone::Library || o.zcc != zcc || self.players[item.controller].lost {
            return false; // it was cast
        }
        self.resolving = Some(Resolving {
            item: *item,
            legal: Vec::new(),
            remaining: VecDeque::from([Effect::Draw { who: Who::You, n: 1 }]),
            acts: true,
        });
        self.continue_resolving();
        true
    }

    pub(super) fn w4cmdr1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCmdr1Effect) {
        let p = item.controller;
        match e {
            W4cCmdr1Effect::RevealTopCastFreeIfOddElseDraw => {
                let Some(&c) = self.players[p].library.last() else {
                    return self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                };
                let d = self.def_of(c); // {X} is 0 in a library, a split card has both halves' (CR 202.3)
                if d.types.land || d.cost.mana_value() % 2 == 0 {
                    return self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                }
                self.w4cmdr1.odd_card = Some((Box::new(item.clone()), c, self.obj(c).zcc));
                self.obj_mut(c).cast_free = true;
                self.free_casts.push(c);
                self.free_caster = p;
                self.free_casts_one = true;
                self.free_casts_from_library = true;
            }
            W4cCmdr1Effect::LoyaltyCounter(slot) => {
                let Some(w) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(w).zone != Zone::Battlefield || self.cant_have_counters(w) {
                    return;
                }
                let n = self.vorinclex_scale(p, self.doubling(self.obj(w).controller));
                self.obj_mut(w).loyalty += n;
                self.counters_placed(p, n);
                self.counter_put_on(w);
            }
            W4cCmdr1Effect::TokenCountersPerArtifactTokenName { def } => {
                self.create_token(p, def);
                let made = self.last_created.clone();
                // Counted for the controller of any permanent of `p`'s; the new token is there by now.
                let x = self.permanents(p).next();
                let n = x.map_or(0, |x| self.w3ca_scale(&ARTIFACT_TOKEN_NAMES, x, x));
                for t in made {
                    self.add_counters(t, n);
                }
            }
            W4cCmdr1Effect::EminencePump { slot, n } => {
                if matches!(self.obj(item.source).zone, Zone::Command | Zone::Battlefield) {
                    self.w4cmdr1_pump(item, legal, slot, |_, _| n, Keywords::NONE);
                }
            }
            W4cCmdr1Effect::TrampleAndPumpByItsPower(slot) => {
                self.w4cmdr1_pump(item, legal, slot, |g, c| g.power(c).max(0), Keywords::TRAMPLE);
            }
        }
    }

    /// The creature in `slot` gets +N/+N and `keywords` until end of turn.
    fn w4cmdr1_pump(
        &mut self,
        item: &StackItem,
        legal: &[bool],
        slot: u8,
        n: impl Fn(&Game, ObjId) -> i32,
        keywords: Keywords,
    ) {
        let Some(c) = Game::slot_object(item, legal, slot) else {
            return;
        };
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
        let (n, zcc) = (n(self, c), self.obj(c).zcc);
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power: n,
            toughness: n,
            keywords,
            dies: None,
        });
    }
}
