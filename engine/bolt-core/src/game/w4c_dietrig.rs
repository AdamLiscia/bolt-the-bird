//! Cards push 4, core lane dietrig: more triggers on dying and leaving, on top of
//! lane p1's (game/w4c_p1.rs, which remembers each permanent as it last was). Here: that permanent's
//! counters, counters of two named kinds, the card a permanent became wherever it went, and "a land
//! card is put into your graveyard from anywhere". Scripts in bolt-cards/src/scripts/w4_c_dietrig.rs,
//! tests in bolt-cards/tests/w4_c_dietrig.rs.
//!
//! Every hook in the rest of the engine sits behind [`W4cDrState::on`], set only when a card that
//! uses this lane is added to the game (it also turns lane p1's on).

use super::w4c_p1::{
    W4cP1Amount, W4cP1Event, W4cP1Return, W4cP1Seen, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose,
};
use super::*;
use crate::effect::W3cHKinds;

/// Coin counters (Athreos, Shroud-Veiled). `Game::counter_kinds_on` leaves both kinds out until Adam decides.
pub const W4CDR_COIN: u8 = 15;
/// Bounty counters (Bounty Board).
pub const W4CDR_BOUNTY: u8 = 16;

/// Lane dietrig's effects ([`Effect::LaneW4cDr`]), for a [`When::LaneW4cP1`] trigger. "That card"
/// is `StackItem::extra`, the object it became as the permanent left (`W4cP1Amount::ItsZoneChange`):
/// if it moved again since, it isn't found (CR 400.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDrEffect {
    /// "Return that card to the battlefield under your control", from the graveyard or exile.
    ReturnThatCard,
    /// "Exile it", from the graveyard.
    ExileThatCard,
    /// "Put those counters on" the object in this slot: the counters the permanent had.
    PutItsCounters(u8),
    /// "Each of its controller's opponents draws a card" (`W4cP1Amount::ItsController`).
    ItsControllersOpponentsDraw,
    /// "Each of its controller's opponents gains N life".
    ItsControllersOpponentsGain(i32),
    /// "Return each card put into a graveyard this way to the battlefield", all at once: this way is
    /// `W4cP1Effect::DestroyTargets`' or `DestroyEach`'s.
    ReturnEachThisWay(W4cP1Return),
}

/// Lane dietrig's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDrState {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// One of them asks about counters.
    counters: bool,
    /// One of them asks about keywords.
    keywords: bool,
    /// The counters permanents had as they left this turn: (permanent, its zone-change count after,
    /// the turn, (kind, how many)).
    #[allow(clippy::type_complexity)]
    had: Vec<(ObjId, u32, u32, Vec<(u8, i32)>)>,
    /// Cards put into graveyards by the event under way, each with the permanents of its owner that
    /// were there to see it (their zone-change counts).
    to_graveyard: Vec<(ObjId, Vec<(ObjId, u32)>)>,
}

fn uses_lane(e: &Effect) -> bool {
    matches!(e, Effect::LaneW4cDr(_))
}

fn loyalty_uses_lane(e: &Effect) -> bool {
    uses_lane(e) || matches!(e, Effect::Emblem(EmblemKind::W4cDrPlusPower(_)))
}

fn asks_counters(w: &W4cP1When) -> bool {
    w.amount == W4cP1Amount::CountersOnIt || w.was.iter().any(|k| matches!(k, W4cP1Was::HadCounters(_)))
}

fn asks_keywords(w: &W4cP1When) -> bool {
    w.was.iter().any(|k| matches!(k, W4cP1Was::HadKeywords(_)))
}

fn when_uses_lane(w: &W4cP1When) -> bool {
    w.event == W4cP1Event::DiesOrExiled
        || w.who == W4cP1Who::NotAttached
        || w.whose == W4cP1Whose::EnchantedPlayer
        || matches!(w.amount, W4cP1Amount::ItsZoneChange | W4cP1Amount::ItsController)
        || asks_counters(w)
        || asks_keywords(w)
}

impl Game {
    /// Card `def` is in the game (`Game::w4cp1_note_def`); whether it uses this lane.
    pub(super) fn w4cdr_note_def(&mut self, def: usize) -> bool {
        let d = &self.defs[def];
        let (mut on, mut counters, mut keywords) = (false, false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            // Its loyalty abilities, which `w4cp1_note_def` doesn't look at.
            on |= f
                .loyalty_abilities
                .iter()
                .any(|(_, a)| a.effects.iter().any(loyalty_uses_lane));
            for t in &f.triggers {
                on |= t.when == When::W4cDrLandCardToYourGraveyard || t.ability.effects.iter().any(uses_lane);
                if let When::LaneW4cP1(w) = &t.when {
                    on |= when_uses_lane(w);
                    counters |= asks_counters(w);
                    keywords |= asks_keywords(w);
                }
            }
        }
        self.w4dr.on |= on;
        self.w4dr.counters |= counters;
        self.w4dr.keywords |= keywords;
        on
    }

    /// `id`'s counters, if a card in the game asks about them (`Game::w4cp1_look`).
    pub(super) fn w4cdr_counters(&self, id: ObjId) -> Vec<(u8, i32)> {
        if self.w4dr.counters {
            self.w3ch_counters(id)
        } else {
            Vec::new()
        }
    }

    /// `id`'s keywords, if a card in the game asks about them (`Game::w4cp1_look`).
    pub(super) fn w4cdr_keywords(&self, id: ObjId) -> Keywords {
        if self.w4dr.keywords {
            self.keywords(id)
        } else {
            Keywords::NONE
        }
    }

    /// "Creatures you control get +N/+0" from its controller's emblems, each one (CR 114.4).
    pub(super) fn w4cdr_emblem_power(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        if self.emblems.is_empty() || o.zone != Zone::Battlefield || !self.types_of(id).creature {
            return 0;
        }
        self.emblems
            .iter()
            .filter(|e| e.0 == o.controller)
            .map(|e| match e.1 {
                EmblemKind::W4cDrPlusPower(n) => n,
                _ => 0,
            })
            .sum()
    }

    /// `v` left the battlefield and something triggered on it: its counters, for that trigger.
    pub(super) fn w4cdr_remember(&mut self, v: &W4cP1Seen) {
        if v.counters.is_empty() {
            return;
        }
        let (turn, zcc) = (self.turn, self.obj(v.id).zcc);
        self.w4dr.had.retain(|e| e.2 == turn);
        if !self.w4dr.had.iter().any(|e| e.0 == v.id && e.1 == zcc) {
            self.w4dr.had.push((v.id, zcc, turn, v.counters.clone()));
        }
    }

    /// `id` left the battlefield: its named counters cease to exist (CR 122.2).
    pub(super) fn w4cdr_left(&mut self, id: ObjId) {
        let had = self.w4cdr_named(id);
        let o = self.obj_mut(id);
        o.w4cdr_last_counters = had;
        o.w4cdr_counters = [0; 2];
    }

    /// How many coin and bounty counters are on `id`.
    pub(super) fn w4cdr_named(&self, id: ObjId) -> i32 {
        self.obj(id).w4cdr_counters.iter().map(|&n| i32::from(n)).sum()
    }

    /// Doubles the coin counters and the bounty counters on `id`; how many were added.
    pub(super) fn w4cdr_double(&mut self, id: ObjId) -> i32 {
        let had = self.w4cdr_named(id);
        for n in &mut self.obj_mut(id).w4cdr_counters {
            *n = n.saturating_mul(2);
        }
        self.w4cdr_named(id) - had
    }

    /// The card `id` was put into its owner's graveyard from anywhere (`Game::move_to`, before `id`'s
    /// zone changes).
    pub(super) fn w4cdr_card_to_graveyard(&mut self, id: ObjId, from: Zone) {
        use crate::card::Suppression::CreaturesEnteringOrDying;
        // Hushbringer: "Creatures entering or dying don't cause abilities to trigger."
        // (`Game::suppress_zone_triggers` can't see a trigger that waits for the event's end.)
        let hushed = from == Zone::Battlefield
            && self.types_of(id).creature
            && self.battlefield.iter().any(|&x| {
                self.def_of(x).suppresses_triggers == Some(CreaturesEnteringOrDying)
                    && !self.lost_abilities(x)
            });
        if hushed {
            return;
        }
        let there = self
            .permanents(self.obj(id).owner)
            .filter(|&x| {
                let mut triggers = self.def_of(x).triggers.iter();
                triggers.any(|t| t.when == When::W4cDrLandCardToYourGraveyard)
            })
            .map(|x| (x, self.obj(x).zcc))
            .collect();
        self.w4dr.to_graveyard.push((id, there));
    }

    /// The event is over: "whenever a land card is put into your graveyard from anywhere" triggers
    /// once for each. It isn't a leaves-the-battlefield trigger, so it doesn't look back in time (CR
    /// 603.10a): only permanents still there after the event trigger, and only those that were there as
    /// the card was put there (one effect may mill and then put a card onto the battlefield).
    pub(super) fn w4cdr_event_over(&mut self) {
        for (c, there) in std::mem::take(&mut self.w4dr.to_graveyard) {
            if !self.def_of(c).types.land {
                continue;
            }
            let owner = self.obj(c).owner;
            for x in self.permanents(owner).collect::<Vec<_>>() {
                if !there.contains(&(x, self.obj(x).zcc)) || self.lost_abilities(x) {
                    continue;
                }
                let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    if w == When::W4cDrLandCardToYourGraveyard {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            ..Game::casting(x, owner)
                        });
                    }
                }
            }
        }
    }

    /// The card the permanent `item` is about became, if it's still that object in `zones`.
    fn w4cdr_that_card(&self, item: &StackItem, zones: &[Zone]) -> Option<ObjId> {
        let c = item.extra?;
        let o = self.obj(c);
        (o.zcc as i32 == item.amount && zones.contains(&o.zone) && !self.is_token(c)).then_some(c)
    }

    /// The opponents of the player who controlled the permanent `item` is about, in turn order from
    /// the active player (CR 101.4).
    fn w4cdr_its_opponents(&self, item: &StackItem) -> Vec<PlayerId> {
        let (seats, active) = (self.n_players(), self.active);
        let mut who: Vec<PlayerId> = self.opponents(item.amount as PlayerId).collect();
        who.sort_by_key(|&q| (q + seats - active) % seats);
        who
    }

    pub(super) fn w4cdr_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDrEffect) {
        let p = item.controller;
        match e {
            W4cDrEffect::ReturnThatCard => {
                if let Some(c) = self.w4cdr_that_card(item, &[Zone::Graveyard, Zone::Exile]) {
                    self.move_to_under(c, p);
                }
            }
            W4cDrEffect::ExileThatCard => {
                if let Some(c) = self.w4cdr_that_card(item, &[Zone::Graveyard]) {
                    self.move_to(c, Zone::Exile);
                }
            }
            W4cDrEffect::PutItsCounters(slot) => {
                let Some(t) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let had = self
                    .w4dr
                    .had
                    .iter()
                    .find(|h| Some(h.0) == item.extra && h.1 as i32 == item.amount);
                for (k, n) in had.map_or(Vec::new(), |h| h.3.clone()) {
                    self.w3ch_put(p, t, k, n);
                }
            }
            W4cDrEffect::ItsControllersOpponentsDraw => {
                let who = self.w4cdr_its_opponents(item);
                self.draws_with_dredge(who.into_iter().map(|q| (q, 1)).collect(), false);
            }
            W4cDrEffect::ItsControllersOpponentsGain(n) => {
                for q in self.w4cdr_its_opponents(item) {
                    self.gain_life(q, n);
                }
            }
            W4cDrEffect::ReturnEachThisWay(how) => {
                let gone = self.w4p1.this_way.clone();
                let cards: Vec<ObjId> = gone
                    .iter()
                    .filter(|g| self.obj(g.id).zone == Zone::Graveyard && self.obj(g.id).zcc == g.zcc)
                    .map(|g| g.id)
                    .collect();
                for &c in &cards {
                    self.w4cp1_return(c, p, how);
                }
                self.entered_together(&cards);
            }
        }
    }
}

impl W4cP1Seen {
    /// Whether it had at least one counter of these kinds.
    pub(super) fn had(&self, kinds: W3cHKinds) -> bool {
        self.counters
            .iter()
            .any(|(k, n)| *n > 0 && kinds.code().is_none_or(|c| c == *k))
    }

    /// How many counters it had, of every kind.
    pub(super) fn all_counters(&self) -> i32 {
        self.counters.iter().map(|(_, n)| (*n).max(0)).sum()
    }
}
