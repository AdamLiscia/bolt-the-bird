//! Lane PD: voting (CR 701.38), asked of each voter as lane PB's `Decision::LpPbAsk`.
//!
//! - Council's dilemma, Travel Through Caradhras: starting with the caster, each player in turn
//!   order votes Redhorn Pass (`Yes`) or Mines of Moria (`No`), `LpPbWhy::VoteRedhornOrMoria`.
//!   The spell's next effects search for a basic land per Redhorn vote and return a card from the
//!   graveyard per Moria vote.
//! - Secret council, Círdan the Shipwright: each player votes for a player (`ChoosePlayer`,
//!   themselves included), `LpPbWhy::SecretVotePlayer`. The votes are kept in lane PB's state, not
//!   in the decision, so a later voter doesn't see the earlier ones; they're counted together once
//!   everyone has voted (CR 701.38c: "secretly vote ... then those votes are revealed").
//!
//! A player who left the game doesn't vote (CR 800.4a). Returning "a card from your graveyard"
//! per Moria vote is asked as `Decision::GraveyardToHand` without its `No`: as many cards as
//! votes (or as the graveyard holds), the player choosing which.

use super::*;
use crate::effect::LpPbEffect;

/// A vote in progress, or the last one's result.
#[derive(Clone, Debug, Default)]
pub struct PdVote {
    pub source: Option<ObjId>,
    /// The spell or ability's controller.
    pub caster: PlayerId,
    /// Voters still to vote, in order.
    pub left: Vec<PlayerId>,
    /// Council's dilemma: Redhorn Pass and Mines of Moria votes.
    pub yes: u8,
    pub no: u8,
    /// Secret council: votes received, per seat.
    pub received: [u8; MAX_SEATS],
}

impl Game {
    /// Every player still in the game, in seat order (the secret council's choices).
    pub(super) fn pdv_players(&self) -> Vec<PlayerId> {
        (0..self.n_players()).filter(|&q| !self.has_left(q)).collect()
    }

    /// The players still in the game in turn order, starting with `p` (CR 101.4).
    fn pdv_from(&self, p: PlayerId) -> Vec<PlayerId> {
        std::iter::once(p).chain(self.opponents(p)).collect()
    }

    pub(super) fn pdv_ask_next(&mut self, why: LpPbWhy) {
        let left: [bool; MAX_SEATS] = std::array::from_fn(|q| self.has_left(q));
        let Some(v) = self.lppb.pd_vote.as_mut() else {
            return;
        };
        v.left.retain(|&q| !left[q]);
        if v.left.is_empty() {
            self.lppb.pd_result = self.lppb.pd_vote.take().expect("vote");
            if why == LpPbWhy::SecretVotePlayer {
                self.mpmd_reveal(); // every secret vote at once (game/mp_md.rs)
            }
            self.w4cct_finished(); // Erestor, Model of Unity (game/w4c_ctype.rs)
            return;
        }
        let q = v.left.remove(0);
        let source = v.source.expect("a vote's source");
        self.ask(
            q,
            Decision::LpPbAsk {
                source,
                player: q,
                why,
            },
        );
    }

    pub(super) fn pdv_effect(&mut self, item: &StackItem, legal: &[bool], e: LpPbEffect) {
        let p = item.controller;
        let start = |g: &Game| PdVote {
            source: Some(item.source),
            caster: p,
            left: g.pdv_from(p),
            ..PdVote::default()
        };
        match e {
            LpPbEffect::PdVoteRedhornOrMoria => {
                self.lppb.pd_vote = Some(start(self));
                self.pdv_ask_next(LpPbWhy::VoteRedhornOrMoria);
            }
            LpPbEffect::PdSecretCouncilVote => {
                let v = start(self);
                self.mpmd_open(item.source, v.left.clone()); // hidden until revealed (game/mp_md.rs)
                self.lppb.pd_vote = Some(v);
                self.pdv_ask_next(LpPbWhy::SecretVotePlayer);
            }
            LpPbEffect::PdRedhornSearch => {
                let n = self.lppb.pd_result.yes;
                if n > 0 {
                    let what = SearchFor::BasicLand;
                    let to = SearchTo::Battlefield { tapped: true };
                    self.run_effect(
                        item,
                        legal,
                        Effect::Search {
                            what,
                            to,
                            n,
                            kicked_n: None,
                        },
                    );
                }
            }
            LpPbEffect::PdMoriaReturn => {
                // "For each Mines of Moria vote, return a card": as many as there are votes and
                // cards, the player choosing which (`pdv_return_is_mandatory`: no stopping early).
                let n = (self.lppb.pd_result.no as usize).min(self.players[p].graveyard.len()) as u8;
                self.lppb.pd_moria = Some(item.source);
                if n > 0 {
                    self.ask(p, Decision::GraveyardToHand { left: n });
                }
            }
            LpPbEffect::PdSecretCouncilDraw => {
                let r = self.lppb.pd_result.received;
                for q in self.pdv_from(p) {
                    for _ in 0..r[q] {
                        self.draw(q);
                    }
                }
            }
            LpPbEffect::PdSecretCouncilPut(n) => {
                let Some(&q) = self.pdv_from(p).get(n as usize) else {
                    return;
                };
                let has = self.players[q]
                    .hand
                    .iter()
                    .any(|&c| self.def_of(c).types.is_permanent());
                if self.lppb.pd_result.received[q] == 0 && has {
                    self.ask(q, Decision::PermanentsFromHandUpTo { left: 1 });
                }
            }
            _ => {}
        }
    }

    /// Whether the `Decision::GraveyardToHand` being asked is Mines of Moria's: every return is
    /// owed, so `No` isn't offered. A cheap check otherwise (no Travel Through Caradhras resolved).
    #[inline]
    pub(super) fn pdv_return_is_mandatory(&self) -> bool {
        self.lppb
            .pd_moria
            .is_some_and(|s| self.resolving.as_ref().is_some_and(|r| r.item.source == s))
    }

    /// `voter` answered `why` for `source`'s vote.
    pub(super) fn pdv_voted(&mut self, source: ObjId, voter: PlayerId, why: LpPbWhy, a: Action) {
        self.w4cct_voted_ask(voter, why, a);
        let Some(v) = self.lppb.pd_vote.as_mut() else {
            return;
        };
        match (why, a) {
            (LpPbWhy::VoteRedhornOrMoria, Action::Yes) => v.yes += 1,
            (LpPbWhy::VoteRedhornOrMoria, _) => v.no += 1,
            (LpPbWhy::SecretVotePlayer, Action::ChoosePlayer(q)) if q < MAX_SEATS => {
                v.received[q] += 1;
                self.mpmd_voted(voter, SecretChoice::Player(q));
            }
            _ => {}
        }
        let player = voter;
        let again = Decision::LpPbAsk { source, player, why };
        if !self.w4dc_more_votes(voter, again) {
            self.pdv_ask_next(why);
        }
    }
}
