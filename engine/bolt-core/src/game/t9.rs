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
    /// Lane bugs2: beside `deferred`, what has already replaced each queued draw.
    pub w4bugs2_marks: VecDeque<W4Bugs2DrawMark>,
    /// Lane bugs2: the permanents (with their zone-change count) that have doubled the draw
    /// happening now: Alhammarret's Archive, Teferi's Ageless Insight.
    pub w4bugs2_doubled_by: Vec<(ObjId, u32)>,
    /// Lane bugs2: draws queued outside a resolution (combat damage prevented by Sokrates's
    /// ability) are being done: who gets priority after them.
    pub w4bugs2_then: Option<PlayerId>,
    /// Lane bugs2: a draw from the queue is happening, or a decision about it is pending: what
    /// replaces it comes before the rest of the queue.
    pub w4bugs2_running: bool,
    /// Lane bugs2, `W4Bugs2AfterDraws::CountDrawn`: the counters so far, and each player whose draw
    /// waited with their `draws_this_turn` before it.
    pub w4bugs2_count: (i32, Vec<(PlayerId, u32)>),
    /// Lane bugs2, `W4Bugs2AfterDraws::CastOneFree`: `Game::drawn_this_turn` before the draws.
    pub w4bugs2_drawn_before: Vec<(ObjId, u32, u32)>,
    /// Lane bugs47: players told to draw, each with their `draws_this_turn` before it.
    pub w4c_bugs47_before: Vec<(PlayerId, u32)>,
    /// Lane bugs47b: someone was told to draw a card since `W4Bugs2AfterDraws::CountFromHere` (not when
    /// the number was 0: "you may draw cards equal to its power").
    pub w4c_bugs47_told: bool,
}

/// Lane bugs2: the replacement effects that already applied to one queued draw, so they don't
/// apply to it again when it happens (CR 614.5).
#[derive(Clone, Debug, Default)]
pub struct W4Bugs2DrawMark {
    /// Alhammarret's Archive and Teferi's Ageless Insight (`T9State::w4bugs2_doubled_by`).
    pub doubled_by: Vec<(ObjId, u32)>,
    /// The players whose Notion Thief did (`lp_c.thief_chain`).
    pub thief_chain: Vec<PlayerId>,
    /// Alms Collector, and the instruction it belongs to (game/w4c_alms.rs).
    pub w4calms: w4c_alms::W4cAlmsMark,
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
            || (self.w4r.on && self.w4r_draw_asks(p)) // Abundance (game/w4c_replace.rs)
            || (self.w4cg6.on && self.w4cg6_draw_asks(p, false)) // Thought Reflection
            || self.w4calms_waits(p) // Alms Collector (game/w4c_alms.rs)
    }

    /// `Game::draw`'s hook: queue this draw (returns true) when it's during a resolution and either
    /// draws are already queued (so the order holds) or it needs a choice.
    pub(super) fn t9_defers_draw(&mut self, p: PlayerId) -> bool {
        let outside = self.resolving.is_none() && self.t9.w4bugs2_then.is_none() && !self.w4calms.step;
        if outside || self.t9.no_defer > 0 {
            return false;
        }
        if self.t9.deferred.is_empty() && !self.t9_draw_needs_choice(p) {
            return false;
        }
        self.t9_queue_draw(p);
        true
    }

    /// `p`'s draw waits, with what has already replaced it.
    pub(super) fn t9_queue_draw(&mut self, p: PlayerId) {
        let mark = W4Bugs2DrawMark {
            doubled_by: self.t9.w4bugs2_doubled_by.clone(),
            thief_chain: self.lp_c.thief_chain.clone(),
            w4calms: self.w4calms_mark(),
        };
        if self.t9.w4bugs2_running {
            // What one draw became happens before the draws that waited behind it (CR 121.2).
            self.t9.deferred.push_front(p);
            self.t9.w4bugs2_marks.push_front(mark);
        } else {
            self.t9.deferred.push_back(p);
            self.t9.w4bugs2_marks.push_back(mark);
        }
    }

    /// Lane bugs2: the draw that's about to happen, or that a decision is pending for, has been
    /// replaced by what `mark` says. The default when it's done.
    pub(super) fn w4bugs2_mark_draw(&mut self, mark: W4Bugs2DrawMark) {
        self.t9.w4bugs2_doubled_by = mark.doubled_by;
        self.lp_c.thief_chain = mark.thief_chain;
        self.w4calms_mark_draw(mark.w4calms);
        self.t9.w4bugs2_running = false;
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
                    | Decision::LpPbAsk {
                        why: LpPbWhy::W4cGaps6DrawTwoFirst | LpPbWhy::W4cAlmsWhich,
                        ..
                    }
                    | Decision::LpPbAsk {
                        why: LpPbWhy::W4cReplacePick(
                            w4c_replace::W4cReplaceAsk::Draw | w4c_replace::W4cReplaceAsk::Bottom
                        ),
                        ..
                    }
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
            // Kept while a decision about this draw is pending (`after_draw_replacement` ends it).
            let mark = self.t9.w4bugs2_marks.pop_front().unwrap_or_default();
            let first = mark.w4calms.first;
            self.w4bugs2_mark_draw(mark.clone());
            self.t9.w4bugs2_running = true;
            let asks = match self.w4calms_instruction(p, &mark) {
                Some(asks) => asks, // Alms Collector replaced it (game/w4c_alms.rs)
                None => self.draws_with_dredge(vec![(p, 1)], first),
            };
            if asks {
                return true;
            }
            self.w4bugs2_mark_draw(W4Bugs2DrawMark::default());
            if self.is_over() {
                return true;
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
                if self.w4r.on {
                    self.w4r_lose_instead(p); // game/w4c_replace.rs
                }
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
    pub(super) fn t9_mill_per_kind_counter(&mut self, p: PlayerId, item: &StackItem) {
        let n = self.w4bugs2_kind_counters(item).max(0);
        self.mill(p, n as usize); // game/lp_mill.rs
    }
}
