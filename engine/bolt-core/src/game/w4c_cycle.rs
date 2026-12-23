//! Push 4 core, lane cycle: "whenever a player cycles a card" and what else counts cycling.
//!
//! - Cycling is discarding the card to pay for its cycling or typecycling ability (CR 702.29a,
//!   702.29e), told from channel and the like by `W3cDAbilityCost::is_cycling`. The triggers fire
//!   as that cost is paid (`Game::pay_activation`), so they go on the stack above the cycling
//!   ability and resolve before its draw (CR 702.29c).
//! - `When::W4cCycle`: a permanent's trigger on you, or any player, cycling a card. The cycled card
//!   was in a hand, so for a permanent it's always "another card"; "when you cycle this card" is
//!   the older `When::YouCycleThis`.
//! - What each player cycled is noted (for "for the first time each turn" and "cycled a card named
//!   ... this game") only behind [`W4cCycleState::on`], set by a card definition with one of this
//!   lane's pieces, so a game without one runs exactly as before.

use super::w3c_d::W3cDAbilityCost;
use super::*;

/// A permanent's cycling trigger ([`When::W4cCycle`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCycleWhen {
    /// "Whenever you cycle a card", "whenever you cycle another card".
    You,
    /// "Whenever you cycle another card for the first time each turn": the first card you cycle in
    /// a turn, whether or not this was on the battlefield then.
    YouFirstEachTurn,
    /// "Whenever a player cycles a card".
    AnyPlayer,
}

/// Lane cycle's effects ([`Effect::LaneW4cCycle`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCycleEffect {
    /// Return every legal target from your graveyard to the battlefield, together (Herald of the
    /// Forgotten). An Aura's owner first chooses what it enters attached to
    /// (`Decision::GraveyardAuraEntersAttachedTo`, CR 303.4f).
    ReturnTargetsTogether,
    /// "Shuffle it into your library from your graveyard. If you've cycled a card named [its name]
    /// this many or more times this game, put it onto the battlefield from your graveyard instead."
    /// (Yidaro, Wandering Monster) The library is shuffled even if the card is gone (its ruling).
    ShuffleSourceInOrPutOntoBattlefieldAfter(u8),
}

/// One card cycled: who, on which turn, its definition, and the object after the discard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cycled {
    by: PlayerId,
    turn: u32,
    def: usize,
    card: ObjId,
    zcc: u32,
}

#[derive(Clone, Debug, Default)]
pub struct W4cCycleState {
    pub on: bool,
    /// Every card cycled this game.
    cycled: Vec<Cycled>,
}

impl Game {
    pub(super) fn w4c_cycle_note_def(&mut self, def: usize) {
        if self.w4c_cycle.on {
            return;
        }
        let d = &self.defs[def];
        self.w4c_cycle.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers.iter().any(|t| {
                matches!(t.when, When::W4cCycle(_))
                    || t.ability
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::LaneW4cCycle(_)))
            })
        });
    }

    /// `p` discarded `card` to pay for its ability `a`: the triggers, if that was cycling it.
    pub(super) fn w4c_cycle_discarded(&mut self, p: PlayerId, card: ObjId, a: &Activated) {
        if !W3cDAbilityCost::is_cycling(self.def_of(card), a) {
            return;
        }
        let o = self.obj(card);
        let entry = Cycled {
            by: p,
            turn: self.turn,
            def: o.def,
            card,
            zcc: o.zcc,
        };
        self.w4c_cycle.cycled.push(entry);
        self.fire(p, When::W4cCycle(W4cCycleWhen::You), None);
        let this_turn = |c: &&Cycled| c.by == p && c.turn == entry.turn;
        if self.w4c_cycle.cycled.iter().filter(this_turn).count() == 1 {
            self.fire(p, When::W4cCycle(W4cCycleWhen::YouFirstEachTurn), None);
        }
        for q in self.seats() {
            self.fire(q, When::W4cCycle(W4cCycleWhen::AnyPlayer), None);
        }
    }

    /// How many cards with a cycling ability are in `p`'s graveyard (Zenith Flare).
    pub(super) fn w4c_cycle_in_graveyard(&self, p: PlayerId) -> i32 {
        self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.w3ce_target_ok(w3c_e::W3cECards::Cycling, c))
            .count() as i32
    }

    pub(super) fn w4c_cycle_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCycleEffect) {
        let p = item.controller;
        match e {
            W4cCycleEffect::ReturnTargetsTogether => {
                let cards: Vec<ObjId> = (0..item.targets.len())
                    .filter_map(|n| Game::slot_object(item, legal, n as u8))
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                let (auras, others): (Vec<ObjId>, Vec<ObjId>) =
                    cards.into_iter().partition(|&c| self.def_of(c).aura);
                self.lpt_graveyard_permanents_enter(auras, others, Vec::new(), false);
            }
            W4cCycleEffect::ShuffleSourceInOrPutOntoBattlefieldAfter(times) => {
                let src = item.source;
                // It's the card that was cycled only while it hasn't changed zones since.
                let last = self.w4c_cycle.cycled.iter().rev().find(|c| c.card == src);
                let here =
                    self.obj(src).zone == Zone::Graveyard && last.is_none_or(|c| c.zcc == self.obj(src).zcc);
                let name = &self.def_of(src).name;
                let count = self
                    .w4c_cycle
                    .cycled
                    .iter()
                    .filter(|c| c.by == p && self.defs[c.def].name == *name)
                    .count();
                if count >= times as usize {
                    if here {
                        self.move_to_under(src, p);
                    }
                    return;
                }
                if here {
                    self.move_to(src, Zone::Library);
                }
                self.shuffle_library(p);
            }
        }
    }
}
