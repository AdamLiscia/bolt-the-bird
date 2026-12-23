//! Push 4 core, lane alms: Alms Collector, "If an opponent would draw two or more cards, instead you
//! and that player each draw a card."
//!
//! It replaces the instruction to draw, before anything looks at the single draws (CR 121.2a,
//! 616.1g), so before dredge and Notion Thief. The engine draws card by card. But while an Alms
//! Collector would apply to a player's draws, each of them waits in the queue of game/t9.rs, which
//! runs before the resolution's next effect. There the waiting draws of one instruction
//! ([`W4cAlmsMark::instruction`]) are counted. Two or more become one for the drawing player and one
//! for the Collector's controller, the active player's first (CR 121.2c). A lone draw goes on as ever.
//!
//! - **Doublers** (Thought Reflection, Alhammarret's Archive): what they make of one draw is an
//!   instruction to draw two (CR 616.1f), so each applies on its own here. After a Collector applied,
//!   a doubler can still double the card left, and that Collector doesn't apply again (CR 614.5).
//! - **Several Collectors** under two of the drawing player's opponents: that player chooses
//!   (CR 616.1), `LpPbWhy::W4cAlmsWhich`.
//! - **The draw step** is one draw, so only a doubler makes it two. Then the queue runs there too
//!   ([`W4cAlmsState::step`]).
//!
//! Everything is behind [`W4cAlmsState::on`], which only a game with the card sets.

use super::*;

/// What a queued draw carries for this lane (`t9::W4Bugs2DrawMark`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct W4cAlmsMark {
    /// The Collectors that already applied to it, with their zone-change count.
    pub by: Vec<(ObjId, u32)>,
    /// Draws with the same number come from one instruction.
    pub instruction: u32,
    /// The first card of the player's draw step.
    pub first: bool,
    /// Its instruction has been looked at: from here it's a single draw.
    pub single: bool,
}

/// Lane alms's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cAlmsState {
    /// Alms Collector is in the game (never cleared).
    pub on: bool,
    /// The draw step's draws are in the queue; its triggers and priority come after them.
    pub step: bool,
    /// The Collectors that applied to the draw happening now.
    by: Vec<(ObjId, u32)>,
    /// The number of the instruction being followed.
    instruction: u32,
    /// The draws `draws_with_dredge` gets next are the rest of an instruction already looked at.
    rest: bool,
    /// Braids, Arisen Nightmare: the cards its controller draws once every opponent has been asked. Used
    /// without Alms Collector too (`Game::braids_next`).
    pub(super) braids: u8,
    /// The question which Collector applies: the drawing player, what the draws carry, and how many.
    asked: Option<(PlayerId, t9::W4Bugs2DrawMark, u32)>,
}

impl Game {
    pub(super) fn w4calms_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4calms.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w4c_alms);
    }

    /// The Collectors that would replace two or more draws of `p`: one for each opponent who has any.
    fn w4calms_options(&self, p: PlayerId) -> Vec<ObjId> {
        self.opponents(p)
            .filter(|&q| !self.players[q].lost)
            .filter_map(|q| {
                self.permanents(q).find(|&x| {
                    self.def_of(x).lp_pb.w4c_alms
                        && !self.w4calms.by.contains(&(x, self.obj(x).zcc))
                        && !self.lost_abilities(x)
                })
            })
            .collect()
    }

    /// Whether `p`'s draws wait to be counted (`t9_draw_needs_choice`).
    pub(super) fn w4calms_waits(&self, p: PlayerId) -> bool {
        self.w4calms.on && !self.w4calms_options(p).is_empty()
    }

    /// The draws from here on are another instruction's.
    pub(super) fn w4calms_new_instruction(&mut self) {
        if self.w4calms.on {
            self.w4calms.instruction = self.w4calms.instruction.wrapping_add(1);
        }
    }

    /// What a draw queued now carries.
    pub(super) fn w4calms_mark(&self) -> W4cAlmsMark {
        W4cAlmsMark {
            by: self.w4calms.by.clone(),
            instruction: self.w4calms.instruction,
            first: false,
            single: false,
        }
    }

    /// The draw happening now carries `mark` (`w4bugs2_mark_draw`).
    pub(super) fn w4calms_mark_draw(&mut self, mark: W4cAlmsMark) {
        self.w4calms.by = mark.by;
    }

    /// Queues `p`'s draw as part of what's being replaced now.
    fn w4calms_queue(&mut self, p: PlayerId, first: bool) {
        self.t9_queue_draw(p);
        let running = self.t9.w4bugs2_running;
        let marks = &mut self.t9.w4bugs2_marks;
        let mark = if running {
            marks.front_mut()
        } else {
            marks.back_mut()
        };
        if let Some(m) = mark {
            m.w4calms.first = first;
        }
    }

    /// `p`'s draw taken from the queue goes back in front, not to be counted again.
    pub(super) fn w4calms_queue_again(&mut self, p: PlayerId, first: bool) {
        self.w4calms_queue(p, first);
        if let Some(m) = self.t9.w4bugs2_marks.front_mut() {
            m.w4calms.single = true;
        }
    }

    /// `draws_with_dredge` is told to draw `draws`, one instruction each: queued if a Collector would
    /// apply to one of the players. `Some`: taken care of; `Some(true)`: a decision is pending.
    pub(super) fn w4calms_takes(&mut self, draws: &[(PlayerId, u32)], draw_step: bool) -> Option<bool> {
        let rest = std::mem::take(&mut self.w4calms.rest);
        if rest || self.t9.w4bugs2_running || self.t9.no_defer > 0 {
            return None;
        }
        if draw_step {
            let p = draws.first()?.0;
            if !self.w4calms_waits(p) || self.w4calms_doubler(p).is_none() {
                return None;
            }
            self.w4calms.step = true;
            self.w4calms_new_instruction();
            self.w4calms_queue(p, true);
            let asks = self.t9_run_deferred();
            self.w4calms.step = asks;
            return Some(asks);
        }
        let outside = self.resolving.is_none() && self.t9.w4bugs2_then.is_none();
        if outside || !draws.iter().any(|&(p, n)| n > 0 && self.w4calms_waits(p)) {
            return None;
        }
        for &(p, n) in draws {
            self.w4calms_new_instruction();
            for _ in 0..n {
                self.w4calms_queue(p, false);
            }
        }
        Some(false)
    }

    /// The rest of an instruction already looked at goes to `draws_with_dredge`.
    pub(super) fn w4calms_rest_follows(&mut self) {
        self.w4calms.rest = self.w4calms.on;
    }

    /// `p`'s draw with `mark` is next in the queue. With others of its instruction, a Collector
    /// replaces them all. `Some`: it does; `Some(true)`: `p` is asked which.
    pub(super) fn w4calms_instruction(&mut self, p: PlayerId, mark: &t9::W4Bugs2DrawMark) -> Option<bool> {
        if !self.w4calms.on {
            return None;
        }
        if self.has_left(p) {
            return Some(false); // their draws don't happen, so nothing replaces them
        }
        if mark.w4calms.single {
            return None;
        }
        let same = |m: &t9::W4Bugs2DrawMark| {
            m.doubled_by == mark.doubled_by
                && m.thief_chain == mark.thief_chain
                && m.w4calms.by == mark.w4calms.by
                && m.w4calms.instruction == mark.w4calms.instruction
                && !m.w4calms.single
        };
        let others: Vec<usize> = (0..self.t9.deferred.len())
            .filter(|&i| self.t9.deferred[i] == p && self.t9.w4bugs2_marks.get(i).is_some_and(same))
            .collect();
        if others.is_empty() {
            return None; // one card
        }
        let which = self.w4calms_options(p);
        // Narset doesn't matter here: she looks at each single draw, later (CR 121.2a, 121.2b).
        if which.is_empty() {
            for i in others {
                self.t9.w4bugs2_marks[i].w4calms.single = true;
            }
            return None;
        }
        let mut mark = mark.clone();
        for &i in others.iter().rev() {
            self.t9.deferred.remove(i);
            if let Some(m) = self.t9.w4bugs2_marks.remove(i) {
                mark.w4calms.first |= m.w4calms.first;
            }
        }
        if which.len() == 1 {
            self.w4calms_apply(p, mark, which[0]);
            return Some(false);
        }
        self.w4calms.asked = Some((p, mark, others.len() as u32 + 1));
        let (source, player, why) = (which[0], p, LpPbWhy::W4cAlmsWhich);
        self.ask(p, Decision::LpPbAsk { source, player, why });
        Some(true)
    }

    /// `alms`'s controller and `p` each draw a card instead: next in the queue.
    fn w4calms_apply(&mut self, p: PlayerId, mut mark: t9::W4Bugs2DrawMark, alms: ObjId) {
        let q = self.obj(alms).controller;
        mark.w4calms.by.push((alms, self.obj(alms).zcc));
        self.w4calms_new_instruction();
        mark.w4calms.instruction = self.w4calms.instruction;
        let mut theirs = mark.clone();
        theirs.w4calms.first = false;
        let a = self.active;
        let first = std::iter::once(a)
            .chain(self.opponents(a))
            .find(|&s| s == p || s == q);
        // The last one pushed comes first.
        let both = if first == Some(q) {
            [(p, mark), (q, theirs)]
        } else {
            [(q, theirs), (p, mark)]
        };
        for (who, m) in both {
            self.t9.deferred.push_front(who);
            self.t9.w4bugs2_marks.push_front(m);
        }
    }

    pub(super) fn w4calms_legal(&self, p: PlayerId) -> Vec<Action> {
        let v: Vec<Action> = self.w4calms_options(p).into_iter().map(Action::Pick).collect();
        if v.is_empty() {
            return vec![Action::No]; // their controllers have left the game since
        }
        v
    }

    /// `LpPbWhy::W4cAlmsWhich` answered.
    pub(super) fn w4calms_answer(&mut self, a: Action) {
        let Some((p, mark, n)) = self.w4calms.asked.take() else {
            return;
        };
        if let Action::Pick(x) = a {
            self.w4calms_apply(p, mark, x);
        } else {
            // No Collector is left: the draws happen one by one.
            for i in (0..n).rev() {
                let mut m = mark.clone();
                m.w4calms.single = true;
                m.w4calms.first &= i == 0;
                self.t9.deferred.push_front(p);
                self.t9.w4bugs2_marks.push_front(m);
            }
        }
        // Nothing is left of the replaced draws; the queue goes on.
        self.after_draw_replacement(p, 1, Vec::new(), false);
    }

    /// The player asked about a draw left the game (`after_concede`): that draw is done with. In the
    /// draw step's queue, the others and then the step go on: true if that took care of it.
    pub(super) fn w4calms_asked_left(&mut self) -> bool {
        if self.t9.w4bugs2_running {
            self.w4bugs2_mark_draw(t9::W4Bugs2DrawMark::default());
        }
        if !self.w4calms.step {
            return false;
        }
        if self.t9_run_deferred() {
            return true; // another question: `after_draw_replacement` goes on
        }
        self.w4calms.step = false;
        let a = self.active;
        if !self.has_left(a) {
            self.fire(a, When::EachDrawStep, None);
            self.fire_opponents_of(a, When::EachDrawStep, None);
        }
        self.give_priority(a);
        true
    }

    // ---- doublers

    /// `p`'s "draw two cards instead" (Thought Reflection) that hasn't applied to the draw happening now.
    fn w4calms_doubler(&self, p: PlayerId) -> Option<ObjId> {
        self.permanents(p).find(|&x| {
            self.def_of(x).zones.w3c_n.draw_two_instead
                && !self.t9.w4bugs2_doubled_by.contains(&(x, self.obj(x).zcc))
                && !self.lost_abilities(x)
        })
    }

    /// `w3cn_draws_two`'s hook: with a Collector to face, one Thought Reflection at a time makes `p`'s
    /// draw two. `first`: it is the first card of their draw step, and the first of the two still is.
    pub(super) fn w4calms_draws_two(&mut self, p: PlayerId, first: bool) -> bool {
        if !self.w4calms_waits(p) {
            return false;
        }
        let Some(x) = self.w4calms_doubler(p) else {
            return false;
        };
        self.w4calms_doubles(p, x, first && self.w4calms.step);
        true
    }

    /// `x` doubles `p`'s draw: an instruction to draw two, which waits to be counted.
    pub(super) fn w4calms_doubles(&mut self, p: PlayerId, x: ObjId, first: bool) {
        self.w4calms_new_instruction();
        let zcc = self.obj(x).zcc;
        self.t9.w4bugs2_doubled_by.push((x, zcc));
        for _ in 0..2 {
            self.w4calms_queue(p, first);
        }
        self.t9.w4bugs2_doubled_by.pop();
        if first {
            // Only the one that comes first is.
            if let Some(m) = self.t9.w4bugs2_marks.get_mut(1) {
                m.w4calms.first = false;
            }
            self.lp_c.draw_step_first_turn = 0; // it's still to be drawn (Notion Thief)
        }
    }
}
