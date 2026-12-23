//! Push 3 core lane B: branches on resolution ([`Effect::LaneW3cB`]).
//!
//! - "If X, do A. Otherwise, do B." ([`W3cBEffect::If`]), with a negated condition
//!   ([`W3cBCond::Not`]) for "unless" and "if not".
//! - "<player> may <do or pay Y>. If they do, A. If they don't, B." ([`W3cBEffect::May`]), and so
//!   "unless <player> pays/does Y, B" (A empty).
//! - "<do Y>. If you do, A." with no choice whether ([`W3cBEffect::Must`]).
//!
//! The branch taken is pushed to the front of the resolving ability's remaining effects, so it
//! runs next, in order, with the same targets (CR 608.2c). Whether to pay or do Y is always the
//! player's own choice: `Decision::May`, or `Decision::MayPay` for mana; a sacrifice or a discard
//! then picks with `Decision::SacrificeOneOf` / `Decision::Discard`. Nothing here runs unless a
//! card's script uses `Effect::LaneW3cB`, and [`W3cBState::pending`] is set only by it, so every
//! other card and game plays exactly as before.

use super::*;
use crate::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};

/// Lane B's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cBState {
    /// The "may" being asked: its answer picks the branch.
    pub pending: Option<W3cBPending>,
}

/// A [`W3cBEffect::May`] waiting on `player`'s answer to `decision`.
#[derive(Clone, Debug)]
pub struct W3cBPending {
    pub player: PlayerId,
    pub decision: Decision,
    pub act: W3cBAct,
    pub then: &'static [Effect],
    pub otherwise: &'static [Effect],
}

impl Game {
    pub(super) fn w3cb_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cBEffect) {
        match e {
            W3cBEffect::If {
                cond,
                then,
                otherwise,
            } => {
                let branch = if self.w3cb_holds(item, legal, cond) {
                    then
                } else {
                    otherwise
                };
                self.w3cb_push(branch);
            }
            W3cBEffect::May {
                who,
                act,
                then,
                otherwise,
            } => {
                let Some(p) = self.w3cb_who(item, legal, who) else {
                    return self.w3cb_push(otherwise);
                };
                if !self.w3cb_can(item, legal, p, act) {
                    return self.w3cb_push(otherwise);
                }
                let decision = match self.w3cb_mana(item, legal, act) {
                    Some(cost) => Decision::MayPay { cost },
                    None => Decision::May,
                };
                self.w3cb.pending = Some(W3cBPending {
                    player: p,
                    decision: decision.clone(),
                    act,
                    then,
                    otherwise,
                });
                self.ask(p, decision);
                if self.decision.is_none() && self.w3cb.pending.is_some() {
                    // The player left the game (CR 800.4a) or the question was held for later
                    // (`Game::ask`'s stashes): only the first leaves nothing asked for good.
                    if self.has_left(p) {
                        self.w3cb.pending = None;
                        self.w3cb_push(otherwise);
                    }
                }
            }
            W3cBEffect::Must {
                who,
                act,
                then,
                otherwise,
            } => {
                let Some(p) = self.w3cb_who(item, legal, who) else {
                    return self.w3cb_push(otherwise);
                };
                if !self.w3cb_can(item, legal, p, act) {
                    return self.w3cb_push(otherwise);
                }
                self.w3cb_push(then);
                self.w3cb_do(item, legal, p, act);
            }
            W3cBEffect::CountersX(slot) => {
                let n = item.x as i32;
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::Counters { slot, n });
                }
            }
        }
    }

    /// The answer to a lane-B "may": `true` if it was ours (the branch is pushed, and anything
    /// the act still needs is asked).
    pub(super) fn w3cb_decide(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        match &self.w3cb.pending {
            Some(w) if w.player == p && w.decision == *d => {}
            _ => return false,
        }
        let w = self.w3cb.pending.take().expect("pending");
        let Some(r) = self.resolving.as_ref() else {
            return true;
        };
        let (item, legal) = (r.item.clone(), r.legal.clone());
        if a == Action::Yes {
            if let Decision::MayPay { cost } = w.decision {
                self.pay_mana(p, &cost, None);
            }
            self.w3cb_push(w.then);
            self.w3cb_do(&item, &legal, p, w.act);
        } else {
            self.w3cb_push(w.otherwise);
        }
        true
    }

    /// Runs `effects` next, in order, before the rest of the resolving ability.
    fn w3cb_push(&mut self, effects: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    fn w3cb_who(&self, item: &StackItem, legal: &[bool], who: W3cBWho) -> Option<PlayerId> {
        match who {
            W3cBWho::You => Some(item.controller),
            W3cBWho::ControllerOfSlot(s) => {
                Game::slot_object(item, legal, s).map(|id| self.obj(id).controller)
            }
            W3cBWho::ThatPlayer => Some(self.that_player(item)),
            W3cBWho::ActivePlayer => Some(self.active),
            W3cBWho::TargetPlayer(s) => match item.targets.get(s as usize) {
                Some(&Chosen::Player(q)) if legal.get(s as usize).copied().unwrap_or(false) => Some(q),
                _ => None,
            },
        }
        .filter(|&q| !self.has_left(q))
    }

    fn w3cb_holds(&self, item: &StackItem, legal: &[bool], cond: &W3cBCond) -> bool {
        let p = item.controller;
        match cond {
            W3cBCond::Holds(c) => {
                let ability = Ability {
                    condition: Some(c.clone()),
                    ..Ability::default()
                };
                self.condition_holds(&ability, p, item.source)
            }
            W3cBCond::Not(c) => !self.w3cb_holds(item, legal, c),
            W3cBCond::YouAreMonarch => self.monarch.is_some_and(|(q, _)| q == p),
            W3cBCond::SlotHasSubtype { slot, sub } => {
                Game::slot_object(item, legal, *slot).is_some_and(|id| self.has_subtype(id, sub))
            }
            W3cBCond::SlotIsCreature(slot) => {
                Game::slot_object(item, legal, *slot).is_some_and(|id| self.types_of(id).creature)
            }
            W3cBCond::SlotIsLand(slot) => {
                Game::slot_object(item, legal, *slot).is_some_and(|id| self.types_of(id).land)
            }
            W3cBCond::TopOfLibraryHasSubtype(sub) => self.players[p]
                .library
                .last()
                .is_some_and(|&c| self.has_subtype(c, sub)),
            W3cBCond::GraveyardSubtypeAtLeast { sub, n } => {
                let k = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.has_subtype(c, sub))
                    .count();
                k >= *n as usize
            }
        }
    }

    /// The mana `act` costs, if it's a mana payment.
    fn w3cb_mana(&self, item: &StackItem, legal: &[bool], act: W3cBAct) -> Option<ManaCost> {
        let generic = |n: i32| ManaCost {
            generic: n.clamp(0, 255) as u8,
            ..ManaCost::default()
        };
        match act {
            W3cBAct::PayMana(cost) => Some(cost),
            W3cBAct::PayGenericGreatestPowerYouControl => Some(generic(
                self.creatures(item.controller)
                    .map(|c| self.power(c))
                    .max()
                    .unwrap_or(0),
            )),
            W3cBAct::PayGenericActivePlayersHand => {
                Some(generic(self.players[self.active].hand.len() as i32))
            }
            W3cBAct::PayGenericActivePlayersArtifacts => Some(generic(
                self.permanents(self.active)
                    .filter(|&x| self.types_of(x).artifact)
                    .count() as i32,
            )),
            W3cBAct::PayGenericSlotManaValue(s) => Game::slot_object(item, legal, s)
                .map(|id| generic(self.def_of(id).cost.mana_value().min(255) as i32)),
            _ => None,
        }
    }

    /// The creatures (with subtype `sub`, if any) `p` could sacrifice.
    fn w3cb_sacrificeable_creatures(&self, p: PlayerId, sub: Option<&str>) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&c| !self.cant_be_sacrificed_by(c, p))
            .filter(|&c| sub.is_none_or(|s| self.has_subtype(c, s)))
            .collect()
    }

    /// Whether `p` can `act` now. Mana is checked by `Decision::MayPay`'s own `Yes`.
    fn w3cb_can(&self, item: &StackItem, legal: &[bool], p: PlayerId, act: W3cBAct) -> bool {
        let sacrificeable = |id: ObjId| {
            self.obj(id).zone == Zone::Battlefield
                && self.obj(id).controller == p
                && !self.cant_be_sacrificed_by(id, p)
        };
        match act {
            W3cBAct::Choose => true,
            W3cBAct::PayMana(_) | W3cBAct::PayGenericGreatestPowerYouControl => true,
            W3cBAct::PayGenericActivePlayersHand | W3cBAct::PayGenericActivePlayersArtifacts => true,
            W3cBAct::PayGenericSlotManaValue(s) => Game::slot_object(item, legal, s).is_some(),
            W3cBAct::PayLife(n) => self.players[p].life >= n,
            W3cBAct::SacrificeSource => sacrificeable(item.source),
            W3cBAct::SacrificeSlot(s) => Game::slot_object(item, legal, s).is_some_and(sacrificeable),
            W3cBAct::SacrificeCreature(sub) => !self.w3cb_sacrificeable_creatures(p, sub).is_empty(),
            W3cBAct::Discard(n) => self.players[p].hand.len() >= n as usize,
        }
    }

    /// Does `act` for `p` (mana was paid with the `MayPay` answer). A sacrifice or discard of the
    /// player's choice is asked; the branch already pushed runs once it's done.
    fn w3cb_do(&mut self, item: &StackItem, legal: &[bool], p: PlayerId, act: W3cBAct) {
        match act {
            W3cBAct::Choose
            | W3cBAct::PayMana(_)
            | W3cBAct::PayGenericGreatestPowerYouControl
            | W3cBAct::PayGenericSlotManaValue(_) => {}
            W3cBAct::PayGenericActivePlayersHand | W3cBAct::PayGenericActivePlayersArtifacts => {}
            W3cBAct::PayLife(n) => self.lose_life(p, n),
            W3cBAct::SacrificeSource => {
                let id = item.source;
                self.move_to(id, Zone::Graveyard);
                self.sacrificed(id, p);
            }
            W3cBAct::SacrificeSlot(s) => {
                if let Some(id) = Game::slot_object(item, legal, s) {
                    self.move_to(id, Zone::Graveyard);
                    self.sacrificed(id, p);
                }
            }
            W3cBAct::SacrificeCreature(sub) => {
                let cards = self.w3cb_sacrificeable_creatures(p, sub);
                self.ask(p, Decision::SacrificeOneOf { cards });
            }
            W3cBAct::Discard(n) => {
                self.ask(
                    p,
                    Decision::Discard {
                        left: n,
                        optional: false,
                        then_draw: 0,
                    },
                );
            }
        }
    }
}
