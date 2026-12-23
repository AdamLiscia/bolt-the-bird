//! Push 4, lane bugs11b: a player leaves the game (conceding, or losing to an effect) while players
//! choose in turn. A player who left makes no choice (CR 800.4a), but the players after them still
//! do: [`Game::w4c_bugs11b_passed_over`] takes an effect past the question nobody answers. It's
//! called for the question a player was looking at as they left (`Game::after_concede`) and for one
//! about to be asked of a player who left earlier (`Game::ask`). Never in a two-player game, which
//! ends when a player leaves it.
//!
//! Where a round finds its next player by counting, [`Game::w4c_bugs11b_seat`] counts seats and not
//! the players still in the game, so nobody is skipped or asked twice when one leaves.
use super::grow13::G13PickKind;
use super::grow5::G5PickKind;
use super::w3c_f::W3cFPickKind;
use super::*;

impl Game {
    /// The player `k` seats after `start` in turn order, if they're still in the game.
    pub(super) fn w4c_bugs11b_seat(&self, start: PlayerId, k: usize) -> Option<PlayerId> {
        (0..self.n_players()).find(|&q| self.turn_dist(start, q) == k && !self.has_left(q))
    }

    /// How many players come after `q` in a round that `start` began.
    pub(super) fn w4c_bugs11b_still_to_go(&self, start: PlayerId, q: PlayerId) -> u8 {
        let at = self.turn_dist(start, q);
        self.seats().filter(|&x| self.turn_dist(start, x) > at).count() as u8
    }

    /// `q` has left the game and doesn't answer `d`: what the effect does next, up to the next
    /// question. The caller goes on with the resolution if nobody is asked.
    pub(super) fn w4c_bugs11b_passed_over(&mut self, q: PlayerId, d: Decision) {
        match d {
            // Each player in turn, the rest of the round in the question itself.
            Decision::MayDrawGainOne { next: Some(r) } => {
                let next = self.chain_after(r);
                self.ask(r, Decision::MayDrawGainOne { next });
            }
            Decision::LoseUnless {
                life,
                sacrifice,
                next: Some(r),
            } => {
                let after = self.apnap_after(r);
                self.lose_unless_ask(r, life, sacrifice, after);
            }
            Decision::LoseUnless { .. } => self.grpc.indoraptor = None, // the last, or Indoraptor's
            Decision::SacrificeNontokenCreatureEach { next } => {
                if let Some(r) = next {
                    let after = self.chain_after(r);
                    self.sacrifice_nontoken_next(r, after);
                }
                if self.decision.is_none() {
                    self.grpc.sac_kind = 0; // Gaius's choice done (game/gr_pc7.rs)
                }
            }
            Decision::EachSacrificesCreatureOrPlaneswalker { next: Some(r) } => {
                let after = self.chain_after(r);
                self.sacrifice_creature_or_walker_next(r, after);
            }
            Decision::EachSacrificesXCreatures {
                n,
                next: Some(r),
                spell,
                ..
            } => {
                let after = self.chain_after(r);
                self.sacrifice_x_creatures_next(r, n, n, after, spell);
            }
            Decision::BasicsTappedUpTo { next, .. } => {
                let queued = !self.basics_queue.is_empty();
                let next = next.or_else(|| queued.then(|| self.basics_queue.remove(0)));
                if let Some((r, left)) = next {
                    self.ask(r, Decision::BasicsTappedUpTo { left, next: None });
                }
            }
            Decision::LpOPutTwoCounters {
                controller,
                next: Some(r),
                goad,
                ..
            } => {
                let after = self.chain_after(r);
                self.lpo_ask_counters(controller, r, after, goad);
            }
            Decision::BraidsOpponent { controller, types } => {
                let next = self.w4c_bugs11_after(controller, q);
                self.braids_next(controller, next, types);
            }
            // The choices so far are kept in the question: the last player's ends the effect.
            Decision::KeepNonlandOfType { kept, last, .. } => {
                self.next_keep_nonland(q, 4, kept, last); // past their last type
            }
            Decision::VowCreature { caster, kept, last } => self.vow_after(q, caster, kept, last),
            Decision::KeepOne {
                caster,
                kept,
                last,
                bounce,
            } => self.keep_one_after(q, caster, kept, last, bounce),
            Decision::SacrificeCreatureOrPlaneswalkerEach { caster, yours } => {
                self.brew_chosen(caster, q, yours, None);
            }
            Decision::ExhumePick { me, chosen, .. } => {
                let left = self.w4c_bugs11b_still_to_go(me, q);
                self.exhume(me, chosen, left);
            }
            d @ Decision::PayAnyAmountForTokens { .. } => {
                self.decision = Some(d);
                self.decide(q, Action::Amount(0)); // paying nothing
            }
            // Votes: one fewer.
            Decision::ExpropriateVote {
                next, time, money, ..
            } => self.w4c_bugs11b_expropriate(next, time, money),
            Decision::WildOrFreeVote {
                next: Some(r),
                wild,
                free,
                ..
            } => {
                let next = self.chain_after(r);
                self.ask(
                    r,
                    Decision::WildOrFreeVote {
                        voter: r,
                        next,
                        wild,
                        free,
                    },
                );
            }
            Decision::WildOrFreeVote {
                voter, wild, free, ..
            } => {
                // The last voter: count the vote before again, in place of theirs.
                if free > 0 {
                    self.lpk_wild_or_free_voted(voter, None, wild, free - 1, false);
                } else if wild > 0 {
                    self.lpk_wild_or_free_voted(voter, None, wild - 1, free, true);
                }
            }
            d @ Decision::LpOSilenceOrSnitch { .. } => self.lpo_decide(q, d, Action::No),
            // The rest of the round in the lane's state.
            Decision::LpPbAsk { source, why, .. } => self.w4c_bugs11b_passed_over_ask(q, source, why),
            Decision::ChooseNumber { card, .. } => {
                if self.lppb.assist_pending.is_some_and(|e| e.1 == card) {
                    self.lppb_number_answered(card, q, 0); // no help with the cost
                } else {
                    self.lppb_number_next();
                }
            }
            Decision::PayUpkeep { .. } => self.lppd_kataki_next(),
            Decision::Dredge { more, draw_step, .. }
            | Decision::ReturnCreatureInsteadOfDraw { more, draw_step, .. }
            | Decision::MaNotionThief { more, draw_step, .. } => {
                let more = more.into_iter().filter(|e| !self.has_left(e.0)).collect();
                self.draws_with_dredge(more, draw_step);
            }
            // "If they don't": a cost they don't pay (CR 118.12, 800.4f).
            Decision::PatronOfChaosSacrifice { controller, .. } => {
                self.patron_of_chaos_decide(q, controller, None, Action::No);
            }
            Decision::MayTapElseOpponentToken { def, .. } => {
                if let Some(you) = self.resolving.as_ref().map(|r| r.item.controller) {
                    self.create_token(you, def);
                }
            }
            // Malik: a secret choice nobody finishes is over, unrevealed (game/mp_md.rs).
            Decision::SecretlyChooseCreature { .. } => self.mpmd_close(),
            Decision::LpJnTokensInstead { tokens, .. } => self.w4c_bugs11b_tokens_gone(&tokens),
            // Not done. What waited for the answer mustn't take the next one for it.
            d @ (Decision::May
            | Decision::MayPay { .. }
            | Decision::MayPayLife { .. }
            | Decision::MayDiscardOrStop
            | Decision::MaySacrificeLand { .. }
            | Decision::MaySacrificeArtifactOrCreature { .. }
            | Decision::SacrificeNonland
            | Decision::SacrificeAnother { .. }
            | Decision::SacrificeToken
            | Decision::BlightCreature { .. }
            | Decision::ExileFromGraveyard { .. }) => self.w4c_bugs11b_declined(q, &d),
            Decision::ChooseOpponent { .. } | Decision::ChoosePlayer { .. } => self.after_choice = None,
            // Winnowing among them, and Mythos of Snapdax below (`KeepNonlandOfTypeFor`): the one
            // who chooses for everybody is the spell's controller. CR 800.4g has the controller pick
            // someone else to choose, so with them gone it says nothing; no rule covers it. The
            // effect ends, and nobody sacrifices.
            Decision::PickOneOf { .. } => {
                self.lppc.risky_pick = None;
                self.grpc.winnow = None;
                self.grpc.korvecdal = false;
                self.grpc.study = false;
            }
            d => self.w4c_bugs11c_another_chooses(d),
        }
    }

    /// The same for `Decision::LpPbAsk`.
    fn w4c_bugs11b_passed_over_ask(&mut self, q: PlayerId, source: ObjId, why: LpPbWhy) {
        match why {
            LpPbWhy::VillainousChoice => self.lppb_villain_next(source),
            LpPbWhy::VoteRedhornOrMoria | LpPbWhy::SecretVotePlayer => self.pdv_ask_next(why),
            LpPbWhy::GrPdMayDraw => self.grpd_next_may_draw(),
            LpPbWhy::GrPdMoney | LpPbWhy::GrPdFriends => {
                if let Some(g) = self.grpd.ask.as_mut() {
                    g.picks.pop(); // theirs, noted as they were asked
                }
                self.grpd_next_ceremony();
            }
            LpPbWhy::GrPdEvidence | LpPbWhy::GrPdVoteAgain => {
                if let Some(g) = self.grpd.ask.as_mut() {
                    g.left.retain(|&x| x != q);
                }
                self.grpd_next_vote();
            }
            LpPbWhy::GrPdGluntchCreature => {
                if let Some(p) = self.grpd.ask.as_ref().map(|g| g.controller) {
                    self.grpd_ask(p, LpPbWhy::GrPdGluntchDraw);
                }
            }
            LpPbWhy::GrPdEachSacrifice => self.grpd_next_each_sacrifice(),
            LpPbWhy::GrPdRecruitDiscard => self.grpd12_next_discard(),
            LpPbWhy::GrPdCourtDiscard => self.grpd12_next_court(),
            LpPbWhy::GrPdKillingWave => self.grpd12_next_wave(),
            LpPbWhy::G5Pick => match self.lppb.g5.pick.as_ref().map(|k| k.kind) {
                Some(G5PickKind::ShowAndTell | G5PickKind::InquisitorExile) => self.g5_show_advance(),
                Some(G5PickKind::WarOrPeace | G5PickKind::ChooseType) => self.g5_round_advance(),
                // Their card left with them: on to the next owner's.
                Some(G5PickKind::TopOrBottom) => self.g5_decide(source, q, Action::Yes),
                Some(G5PickKind::IntuitionGive) => self.w4c_bugs11c_intuition_again(),
                _ => {}
            },
            LpPbWhy::G13Pick => {
                let kind = self.lppb.g13.pick.as_ref().map(|k| k.kind);
                if kind == Some(G13PickKind::PayLife) {
                    self.g13_plague_next();
                }
            }
            LpPbWhy::W3cFPick(W3cFPickKind::Waste) => {
                let chosen = self.w3cf.pick.take().map_or(Vec::new(), |k| k.rest);
                let you = self.resolving.as_ref().map_or(q, |r| r.item.controller);
                self.w3cf_waste_next(source, you, chosen);
            }
            _ => {}
        }
    }

    /// Expropriate without the vote of a player who left: the next voter, or the result.
    fn w4c_bugs11b_expropriate(&mut self, next: Option<PlayerId>, time: u8, money: Vec<PlayerId>) {
        if let Some(r) = next {
            let next = self.chain_after(r);
            return self.ask(
                r,
                Decision::ExpropriateVote {
                    voter: r,
                    next,
                    time,
                    money,
                },
            );
        }
        let caster = self.chain_start;
        for _ in 0..time {
            self.extra_turns.push(caster);
        }
        self.expropriate_next_pick(caster, money);
    }

    /// A "may" or a cost nobody answers isn't done, as with `No`.
    fn w4c_bugs11b_declined(&mut self, q: PlayerId, d: &Decision) {
        if self.w3cb.pending.is_some() {
            self.w3cb_decide(q, d, Action::No); // on with its other branch (game/w3c_b.rs)
            self.w3cb.pending = None;
            return;
        }
        if self.grpc.on && self.grpc7_decide(q, d, Action::No) {
            return; // Temporal Extortion asks the next player (game/gr_pc7.rs)
        }
        if *d != Decision::May {
            // A cost: it isn't paid (CR 800.4f), so nothing that depends on it happens.
            self.grpc.sacrifice_any = false;
            self.lppa.sac_creature_or_walker = false;
            if matches!(d, Decision::MayPay { .. }) && self.lppd_arbiter_answered(false) {
                return; // Leonin Arbiter: only the search doesn't happen (game/lp_pd.rs)
            }
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.clear();
            }
            return;
        }
        let a = &mut self.lppa;
        let theirs = a.perplex.take().is_some()
            | a.ripple.take().is_some()
            | a.top_look.take().is_some()
            | a.choosing.take().is_some()
            | std::mem::take(&mut a.copy_tokens_ask)
            | std::mem::take(&mut a.may_end_turn);
        if !theirs && !self.lppc_may_answered(false) {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.clear();
            }
        }
    }

    /// Jinnie Fay's controller left, and `tokens` with them: the next player's held tokens, or the
    /// question that waited (game/lp_jn.rs).
    fn w4c_bugs11b_tokens_gone(&mut self, tokens: &[ObjId]) {
        self.lpjn.held.retain(|h| !tokens.contains(&h.0));
        if !self.lpjn.held.is_empty() {
            self.lpjn_ask();
        } else if !self.lpjn.stashed.is_empty() {
            let (r, d) = self.lpjn.stashed.remove(0);
            self.ask(r, d);
        } else {
            self.lpjn.then = None;
        }
    }
}
