//! Lane T, round 9: deferred draws, so any draw can stop for a replacement the player chooses
//! (dredge, CR 702.52; Out of the Tombs), and Out of the Tombs itself.
//!
//! A draw that faces a replacement with a choice can't stop in the middle of the code that asked
//! for it. So during a resolution (`Game::resolving`), `Game::draw` queues it instead
//! ([`T9State::deferred`]); later draws in the same effect queue behind it, so the order holds. Before
//! the next effect of the resolution runs, `continue_resolving` runs the queue
//! ([`Game::t9_run_deferred`]): each draw goes through `draws_with_dredge`, which asks
//! `Decision::Dredge` or `Decision::ReturnCreatureInsteadOfDraw` when one applies, or draws. A
//! decision the effect itself asks after its draws (connive's discard, Sylvan Library's pick) waits
//! until the queued draws are done ([`T9State::stashed`]), so it sees the cards drawn.
//!
//! With no replacement that needs a choice, nothing is queued and every draw is exactly as before.
//! Draws outside a resolution keep their old path: the draw step (`draws_with_dredge`, which asks
//! itself), mulligans, and Arcane Denial's upkeep draw.

use super::*;
use std::collections::VecDeque;

/// Lane T's round-9 state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct T9State {
    /// Draws queued during the current resolution, in order: one entry per card.
    pub deferred: VecDeque<PlayerId>,
    /// A decision asked while draws were queued: asked once they're done.
    pub stashed: Option<(PlayerId, Decision)>,
    /// While above 0, draws aren't queued (effects that read the drawn cards right away).
    pub no_defer: u32,
}

impl Game {
    /// Out of the Tombs applies to `p`'s next draw: `p`'s library is empty and `p` controls one
    /// (with its abilities).
    pub(super) fn t9_out_of_the_tombs(&self, p: PlayerId) -> bool {
        self.players[p].library.is_empty()
            && self.permanents(p).any(|x| {
                !self.lost_abilities(x) && self.def_of(x).mana_ext.empty_library_draw_returns_creature
            })
    }

    /// The creature cards in `p`'s graveyard Out of the Tombs may return.
    pub(super) fn t9_returnable_creatures(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.creature)
            .collect()
    }

    /// Whether `p`'s next draw faces a replacement that needs `p`'s choice (or Out of the Tombs'
    /// loss): dredge, or Out of the Tombs.
    pub(super) fn t9_draw_needs_choice(&self, p: PlayerId) -> bool {
        self.t9_out_of_the_tombs(p)
            || !self.dredge_options(p).is_empty()
            || !self.mpma_thief_options(p, false).is_empty() // Notion Thieves (game/mp_ma.rs)
    }

    /// `Game::draw`'s hook: queue this draw (returns true) when it's during a resolution and either
    /// draws are already queued (so the order holds) or it needs a choice.
    pub(super) fn t9_defers_draw(&mut self, p: PlayerId) -> bool {
        if self.resolving.is_none() || self.t9.no_defer > 0 {
            return false;
        }
        if self.cmdhand_waits() && !self.draw_replacing {
            self.t9.deferred.push_back(p); // after its owner has answered (game/w4c_cmdhand.rs)
            return true;
        }
        if self.t9.deferred.is_empty() && !self.t9_draw_needs_choice(p) {
            return false;
        }
        self.t9.deferred.push_back(p);
        true
    }

    /// `draws_with_dredge`'s hook while a commander waits for its owner's choice (game/w4c_cmdhand.rs):
    /// during a resolution, these draws queue (returns true).
    pub(super) fn t9_queue_draws(&mut self, draws: &[(PlayerId, u32)]) -> bool {
        if self.resolving.is_none() || self.t9.no_defer > 0 {
            return false;
        }
        for &(p, n) in draws {
            for _ in 0..n {
                self.t9.deferred.push_back(p);
            }
        }
        true
    }

    /// `Game::ask`'s hook: while draws are queued, a decision other than a draw replacement waits
    /// for them (returns true: stashed).
    pub(super) fn t9_stashes(&mut self, p: PlayerId, d: &Decision) -> bool {
        if self.t9.deferred.is_empty()
            || matches!(
                d,
                Decision::Dredge { .. }
                    | Decision::ReturnCreatureInsteadOfDraw { .. }
                    | Decision::MaNotionThief { .. }
            )
        {
            return false;
        }
        self.t9.stashed = Some((p, d.clone()));
        true
    }

    /// Runs the queued draws (`continue_resolving`, before each effect). Returns true if a decision
    /// is now pending: a draw replacement, or the stashed decision once the queue is empty.
    pub(super) fn t9_run_deferred(&mut self) -> bool {
        if self.t9.deferred.is_empty() && self.t9.stashed.is_none() {
            return false;
        }
        while let Some(p) = self.t9.deferred.pop_front() {
            if self.draws_with_dredge(vec![(p, 1)], false) {
                return true;
            }
            if self.is_over() {
                return true;
            }
            if self.cmdhand_waits() {
                return true; // the commander was drawn: its owner is asked first (game/w4c_cmdhand.rs)
            }
        }
        if let Some((p, d)) = self.t9.stashed.take() {
            self.ask(p, d);
            return true;
        }
        false
    }

    /// Out of the Tombs replaces `p`'s draw: `Decision::ReturnCreatureInsteadOfDraw`, or if there's
    /// no creature card to return, `p` loses the game (CR 104.3a, unless they can't lose). Returns
    /// true if a decision is now pending.
    pub(super) fn t9_ask_out_of_the_tombs(
        &mut self,
        p: PlayerId,
        left: u32,
        more: Vec<(PlayerId, u32)>,
        draw_step: bool,
    ) -> bool {
        if self.t9_returnable_creatures(p).is_empty() {
            if !self.g5_cant_lose(p) {
                self.players[p].lost = true;
            }
            return false;
        }
        self.ask(
            p,
            Decision::ReturnCreatureInsteadOfDraw {
                player: p,
                left,
                more,
                draw_step,
            },
        );
        true
    }

    /// `Decision::ReturnCreatureInsteadOfDraw` answered: `c` returns to the battlefield (not a
    /// draw).
    pub(super) fn t9_return_instead_of_draw(&mut self, c: ObjId) {
        self.move_to(c, Zone::Battlefield);
    }

    /// Mill cards equal to the source's kind counters (Out of the Tombs' eon counters).
    pub(super) fn t9_mill_per_kind_counter(&mut self, p: PlayerId, src: ObjId) {
        let n = self.obj(src).kind_counters.max(0);
        self.mill(p, n as usize); // game/lp_mill.rs
    }
}
