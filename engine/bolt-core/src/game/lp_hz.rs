//! Lane HZ: the pieces Adam's Hazel deck (NL 3546) needs. Each is reached only through its own
//! effect or flag, so every other card plays as before.
//!
//! - Valley Rotcaller's drain ([`LpHzEffect::OpponentsLoseYouGainPerOtherYourSubtypes`]): X is
//!   counted as the trigger resolves (CR 608.2h), each other permanent you control with at least
//!   one of the subtypes once.
//! - Forage named by the player (`LpHzExt::forage_named`, Thornvault Forager). Forage (CR 701.61a)
//!   is "exile three cards from your graveyard or sacrifice a Food", and choosing how to pay a cost
//!   is the player's (CR 601.2h, 602.2b). `Action::ActivateWith` names a Food to sacrifice, or the
//!   first of the three graveyard cards to exile; for a graveyard card `Decision::PayWithObjects`
//!   (`ObjectsCost::Activate`) picks the other two, one at a time (`No`: nothing is paid). Cards
//!   without the flag keep `Game::forage`, the engine's pick.

use super::*;
use crate::effect::LpHzEffect;

impl Game {
    pub(super) fn lphz_effect(&mut self, item: &StackItem, e: LpHzEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpHzEffect::OpponentsLoseYouGainPerOtherYourSubtypes(subs) => {
                let x = self
                    .permanents(p)
                    .filter(|&c| c != src && subs.iter().any(|s| self.has_subtype(c, s)))
                    .count() as i32;
                if x > 0 {
                    for q in self.opponents(p) {
                        self.lose_life(q, x);
                    }
                    self.gain_life(p, x); // "you gain X life" (not X for each opponent)
                }
            }
        }
    }

    /// Whether ability `a` of `id` forages with the player's named objects.
    pub(super) fn lphz_forage_named(&self, id: ObjId, a: &Activated) -> bool {
        a.forage && self.def_of(id).lp_hz.forage_named
    }

    /// The `Action::ActivateWith`s for ability `n` of `id`, a named forage: each Food `p` could
    /// sacrifice, and each graveyard card if there are three to exile.
    pub(super) fn lphz_forage_actions(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        if self.w4c_trig3.on && self.w4c_trig3_exiles_two(id) {
            return self.w4c_trig3_exile_actions(p, id, n); // Varina (game/w4c_trig3.rs)
        }
        // Mines of Moria (lane PD): only the graveyard cards.
        let foods = if self.def_of(id).lp_pd.forage_cards_only {
            Vec::new()
        } else {
            self.forage_foods(p, id)
        };
        let mut v: Vec<Action> = foods
            .into_iter()
            .map(|f| Action::ActivateWith(id, n, f))
            .collect();
        let cards = self.forage_cards(p, id);
        if cards.len() >= 3 {
            v.extend(cards.into_iter().map(|c| Action::ActivateWith(id, n, c)));
        }
        v
    }

    /// Whether `ActivateWith(id, n, victim)` named the first graveyard card of a named forage, so
    /// the other two are picked next (`Decision::PayWithObjects`).
    pub(super) fn lphz_forage_needs_more(&self, id: ObjId, n: usize, victim: ObjId) -> bool {
        let a = self.activated_of(id, n);
        self.lphz_forage_named(id, a) && self.obj(victim).zone == Zone::Graveyard
    }

    /// For `Decision::PayWithObjects` on ability `n` of `source`, a named forage: the graveyard
    /// cards `p` could pick next (not one already `chosen`). `None` for any other ability.
    pub(super) fn lphz_cost_objects(
        &self,
        p: PlayerId,
        source: ObjId,
        n: usize,
        chosen: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        if !self.lphz_forage_named(source, self.activated_of(source, n)) {
            return None;
        }
        Some(
            self.forage_cards(p, source)
                .into_iter()
                .filter(|c| !chosen.contains(c))
                .collect(),
        )
    }

    /// Pays a named forage (CR 701.61a) with `victim`: a Food is sacrificed; a graveyard card is
    /// exiled with the two others picked (`S16State::cost_extra`).
    pub(super) fn lphz_pay_forage(&mut self, p: PlayerId, victim: Option<ObjId>) {
        let extra = std::mem::take(&mut self.s16.cost_extra);
        let Some(v) = victim else {
            return;
        };
        match self.obj(v).zone {
            Zone::Battlefield => {
                self.move_to(v, Zone::Graveyard);
                self.sacrificed(v, p);
            }
            Zone::Graveyard => {
                for c in std::iter::once(v).chain(extra) {
                    if self.obj(c).zone == Zone::Graveyard {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            _ => {}
        }
    }
}
