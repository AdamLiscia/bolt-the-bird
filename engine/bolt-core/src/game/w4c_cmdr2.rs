//! Cards push 4, core lane cmdr2: precon commanders whose text needed one more piece. Scripts in
//! bolt-cards/src/scripts/w4_c_cmdr2.rs, tests in bolt-cards/tests/w4_c_cmdr2.rs.
//!
//! Every hook in the rest of the engine reads [`crate::card::LpPbExt::w4c_cmdr2`], which only this
//! lane's cards set, so a game without them runs exactly as before. Choices are
//! `Decision::LpPbAsk` with `LpPbWhy::W4cCmdr2`.

use super::*;
use crate::card::LpGuCost;

/// A card's static text and costs that only this lane reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCmdr2Ext {
    /// "You may cast [these] spells from the top of your library." (Nalia de'Arnise)
    pub top_spells: &'static [&'static str],
    /// Activated abilities that share a cost paid with named objects, one ability per mode
    /// (Breya): (ability number, cost).
    pub costs: &'static [(usize, LpGuCost)],
}

impl W4cCmdr2Ext {
    pub const NONE: W4cCmdr2Ext = W4cCmdr2Ext {
        top_spells: &[],
        costs: &[],
    };
}

/// This lane's effects ([`Effect::LaneW4cCmdr2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr2Effect {
    /// "Mill N cards. You may put an artifact creature card or Vehicle card from among the cards
    /// milled this way into your hand." (Szarekh)
    MillMayTakeArtifactCreatureOrVehicle(u8),
    /// "Create a [def] token if an opponent lost N or more life this turn." (Davros)
    TokenIfOpponentLostLife { n: i32, def: usize },
    /// "Each opponent who lost N or more life this turn faces a villainous choice — You draw a
    /// card, or that player discards a card." (Davros)
    WoundedOpponentsDrawOrDiscard(i32),
    /// The next of those opponents faces it (CR 701.55: one player finishes before the next).
    NextFaces,
    /// "If [this] is your Ring-bearer and the Ring has tempted you N or more times this game, draw a
    /// card." (Frodo)
    DrawIfRingBearer { tempted: u32 },
}

/// What `LpPbWhy::W4cCmdr2` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr2Ask {
    /// `Pick` the milled card to put into your hand; `No`: none.
    TakeMilled,
    /// Davros's villainous choice: `Yes`, Davros's controller draws a card; `No`, you discard one.
    DrawOrDiscard,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCmdr2State {
    /// The cards on offer.
    pub offered: Vec<ObjId>,
    /// The opponents still to face the villainous choice, and who draws.
    pub facing: Vec<PlayerId>,
    pub drawer: PlayerId,
}

impl Game {
    // ---- hooks ----

    /// Whether `x` lets its controller cast `c` from the top of their library.
    pub(super) fn w4c_cmdr2_top_ok(&self, x: ObjId, c: ObjId) -> bool {
        self.def_of(x)
            .lp_pb
            .w4c_cmdr2
            .is_some_and(|e| e.top_spells.iter().any(|s| self.has_subtype(c, s)))
    }

    /// The named cost of ability `n` of `id`, for a card whose abilities share one.
    pub(super) fn w4c_cmdr2_cost(&self, id: ObjId, n: usize) -> Option<LpGuCost> {
        let e = self.def_of(id).lp_pb.w4c_cmdr2?;
        e.costs.iter().find(|c| c.0 == n).map(|c| c.1)
    }

    // ---- effects ----

    pub(super) fn w4c_cmdr2_effect(&mut self, item: &StackItem, e: W4cCmdr2Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCmdr2Effect::MillMayTakeArtifactCreatureOrVehicle(n) => {
                // CR 701.17c: a milled card is found in whichever public zone it went to.
                let milled = self.mill(p, n as usize);
                self.w4c_cmdr2.offered = milled
                    .into_iter()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile)
                            && ((d.types.artifact && d.types.creature)
                                || d.subtypes.iter().any(|s| s == "Vehicle"))
                    })
                    .collect();
                if !self.w4c_cmdr2.offered.is_empty() {
                    self.w4c_cmdr2_ask(src, p, W4cCmdr2Ask::TakeMilled);
                }
            }
            W4cCmdr2Effect::TokenIfOpponentLostLife { n, def } => {
                if self.opponents(p).any(|q| self.life_lost_now(q) >= n) {
                    self.create_token(p, def);
                }
            }
            W4cCmdr2Effect::WoundedOpponentsDrawOrDiscard(n) => {
                self.w4c_cmdr2.facing = self
                    .opponents(p)
                    .filter(|&q| self.life_lost_now(q) >= n)
                    .collect();
                self.w4c_cmdr2.drawer = p;
                self.w4c_cmdr2_next_faces(src);
            }
            W4cCmdr2Effect::NextFaces => self.w4c_cmdr2_next_faces(src),
            W4cCmdr2Effect::DrawIfRingBearer { tempted } => {
                let mine = self.obj(src).controller == p && self.is_ring_bearer(src);
                if mine && self.ring_tempted[p] >= tempted {
                    self.draw(p);
                }
            }
        }
    }

    fn w4c_cmdr2_next_faces(&mut self, src: ObjId) {
        while !self.w4c_cmdr2.facing.is_empty() {
            let q = self.w4c_cmdr2.facing.remove(0);
            if !self.players[q].lost {
                return self.w4c_cmdr2_ask(src, q, W4cCmdr2Ask::DrawOrDiscard);
            }
        }
    }

    // ---- choices ----

    fn w4c_cmdr2_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cCmdr2Ask) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cCmdr2(ask),
            },
        );
    }

    pub(super) fn w4c_cmdr2_legal(&self, ask: W4cCmdr2Ask) -> Vec<Action> {
        match ask {
            W4cCmdr2Ask::TakeMilled => self
                .w4c_cmdr2
                .offered
                .iter()
                .map(|&c| Action::Pick(c))
                .chain(std::iter::once(Action::No))
                .collect(),
            // Either may be chosen, a discard with an empty hand too (CR 701.55b).
            W4cCmdr2Ask::DrawOrDiscard => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w4c_cmdr2_decide(&mut self, player: PlayerId, ask: W4cCmdr2Ask, a: Action) {
        match ask {
            W4cCmdr2Ask::TakeMilled => {
                self.w4c_cmdr2.offered.clear();
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cCmdr2Ask::DrawOrDiscard => {
                if !self.w4c_cmdr2.facing.is_empty() {
                    // After this one's draw or discard, with whatever that asks.
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining
                            .push_front(Effect::LaneW4cCmdr2(W4cCmdr2Effect::NextFaces));
                    }
                }
                if a == Action::Yes {
                    self.draw(self.w4c_cmdr2.drawer);
                } else if !self.players[player].hand.is_empty() {
                    self.ask(
                        player,
                        Decision::Discard {
                            left: 1,
                            optional: false,
                            then_draw: 0,
                        },
                    );
                }
            }
        }
    }
}
