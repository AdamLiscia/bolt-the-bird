//! Lane K, Kynaios and Tiro: the pieces Bribery and Selvala's Stampede need. Reached only by these
//! cards' scripts (`Effect::LaneLpK`) and the two decisions they ask, so no other card's behaviour
//! depends on them.
//!
//! - Bribery: searching an opponent's library (`LpKEffect::SearchTargetOpponentCreatureOntoBattlefield`,
//!   `Decision::SearchOpponentLibraryCreature`). The caster picks a creature card or finds nothing
//!   (CR 701.19b); it enters under the caster's control, still owned by the opponent, who then
//!   shuffles.
//! - Selvala's Stampede: council's dilemma, wild or free (`LpKEffect::WildOrFreeVote`,
//!   `Decision::WildOrFreeVote`, wired as Expropriate's `Decision::ExpropriateVote`); the free
//!   votes reuse `Decision::PermanentsFromHandUpTo` (Ugin, the Spirit Dragon's −10).

use super::*;
use crate::effect::LpKEffect;

impl Game {
    pub(super) fn lpk_effect(&mut self, item: &StackItem, legal: &[bool], e: LpKEffect) {
        let p = item.controller;
        match e {
            LpKEffect::SearchTargetOpponentCreatureOntoBattlefield => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(0))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                if self.lpk_library_creatures(q).is_empty() {
                    self.lpk_bribery_found(p, q, None);
                } else {
                    self.ask(p, Decision::SearchOpponentLibraryCreature { opponent: q });
                }
            }
            LpKEffect::WildOrFreeVote => {
                let next = self.chain_begin(p); // each player votes, you first (CR 701.38a)
                self.ask(
                    p,
                    Decision::WildOrFreeVote {
                        voter: p,
                        next,
                        wild: 0,
                        free: 0,
                    },
                )
            }
        }
    }

    /// The creature cards in `q`'s library (Bribery's choices).
    pub(super) fn lpk_library_creatures(&self, q: PlayerId) -> Vec<ObjId> {
        self.players[q]
            .library
            .iter()
            .copied()
            .filter(|&c| self.types_of(c).creature)
            .collect()
    }

    /// Bribery once the search is over: `found` (if any, still a creature card in `q`'s library)
    /// enters under `p`'s control; then `q` shuffles.
    pub(super) fn lpk_bribery_found(&mut self, p: PlayerId, q: PlayerId, found: Option<ObjId>) {
        if let Some(c) = found {
            if self.obj(c).zone == Zone::Library && self.obj(c).owner == q && self.types_of(c).creature {
                self.move_to_under(c, p);
            }
        }
        self.shuffle_library(q);
    }

    /// One wild-or-free vote cast (`wild_vote`: wild, else free): the next voter votes, or, after
    /// the last vote, the spell's effects happen for its controller (as Expropriate's vote, the
    /// controller voted first, so it is the voter when `next` is set).
    pub(super) fn lpk_wild_or_free_voted(
        &mut self,
        voter: PlayerId,
        next: Option<PlayerId>,
        mut wild: u8,
        mut free: u8,
        wild_vote: bool,
    ) {
        self.w4cct_voted(voter, SecretChoice::Word(if wild_vote { "wild" } else { "free" }));
        if wild_vote {
            wild += 1;
        } else {
            free += 1;
        }
        let again = Decision::WildOrFreeVote {
            voter,
            next,
            wild,
            free,
        };
        if !self.w4dc_more_votes(voter, again) {
            self.lpk_wild_or_free_go_on(voter, next, wild, free);
        }
    }

    /// `voter` has no more votes to cast.
    pub(super) fn lpk_wild_or_free_go_on(
        &mut self,
        voter: PlayerId,
        next: Option<PlayerId>,
        wild: u8,
        free: u8,
    ) {
        let next = self.w4dc_next_voter(next); // game/w4c_dmgchange.rs
        let caster = if self.n_players() > 2 {
            self.chain_start
        } else if next.is_some() {
            voter
        } else {
            self.the_opponent(voter)
        };
        if let Some(q) = next {
            self.ask(
                q,
                Decision::WildOrFreeVote {
                    voter: q,
                    next: self.chain_after(q),
                    wild,
                    free,
                },
            );
            return;
        }
        // Erestor, Model of Unity (game/w4c_ctype.rs).
        self.w4cct_finished();
        // Wild: reveal from the top until `wild` creature cards (or the library runs out), put
        // them onto the battlefield together, then shuffle the rest (still in the library) in.
        if wild > 0 {
            let mut creatures = Vec::new();
            for &c in self.players[caster].library.iter().rev() {
                if creatures.len() == wild as usize {
                    break;
                }
                if self.types_of(c).creature {
                    creatures.push(c);
                }
            }
            for &c in &creatures {
                self.move_to(c, Zone::Battlefield);
            }
            self.entered_together(&creatures);
            self.shuffle_library(caster);
        }
        // Free: "You may put a permanent card from your hand onto the battlefield for each free vote."
        let any = self.players[caster]
            .hand
            .iter()
            .any(|&x| self.def_of(x).types.is_permanent());
        if free > 0 && any {
            self.ask(caster, Decision::PermanentsFromHandUpTo { left: free });
        }
    }
}
