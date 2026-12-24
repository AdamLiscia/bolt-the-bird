//! Opposition Agent (lane BX): "You control your opponents while they're searching their
//! libraries. While an opponent is searching their library, they exile each card they find. You
//! may play those cards for as long as they remain exiled, and you may spend mana as though it
//! were mana of any type to cast them."
//!
//! - Control (CR 722.2): every library-search decision a player is asked about their own
//!   library (`Game::lppb_censor_search`, the list Aven Mindcensor and Leonin Arbiter share) is
//!   answered by the controller of an Opposition Agent one of their opponents controls:
//!   `Game::chooser` returns that player, so the service routes the decision to that seat and Bolt
//!   answers it with the rules player (as a Cruel Entertainment turn). The engine never picks: the
//!   decision, its answers and "find nothing" are the searcher's, only who answers moves.
//!   Choosing whether to search at all ("you may search") is made before the search starts, so it
//!   stays the searcher's.
//! - Several Agents among the searcher's opponents: our choice is the one with the latest timestamp
//!   (CR 613.7: later effects win, as for other control-changing effects), i.e. the last in
//!   battlefield order (a control change doesn't re-timestamp it here).
//! - Exile (CR 406, 701.19): while that decision is answered, a card leaving the searcher's library
//!   for anywhere but the stack (a Panglacial Wurm cast during the search) or the library is
//!   exiled instead, and the Agent's controller may play it while it stays there, spending mana as
//!   any type (`Obj::playable`, `Obj::any_color_mana`). A card picked in such a search that the
//!   same resolving spell or ability moves later (Realms Uncharted's opponent splitting what was
//!   found) is exiled the same way when it leaves the library. Cards that only move within the
//!   library (a card found "on top") aren't caught here; `Decision::Search` handles its own.

use super::*;

/// Opposition Agent's state between a search decision being asked and answered.
#[derive(Clone, Debug, Default)]
pub struct OaState {
    /// (searcher, Agent controller): the pending decision is the searcher's search of their own
    /// library, answered by the Agent's controller. Set by `ask`, taken when it's answered.
    pub control: Option<(PlayerId, PlayerId)>,
    /// (searcher, Agent controller) while that answer is being carried out.
    pub exiling: Option<(PlayerId, PlayerId)>,
    /// Cards picked in controlled searches, still to be exiled if they leave the library while
    /// the same spell or ability (`found_by`: its source, searcher, Agent controller) resolves.
    pub found: Vec<ObjId>,
    pub found_by: Option<(ObjId, PlayerId, PlayerId)>,
}

impl Game {
    /// The controller of the Opposition Agent that controls `p`'s searches: the latest one (last in
    /// battlefield order) among those `p`'s opponents control with their abilities.
    pub(crate) fn oa_controller_for(&self, p: PlayerId) -> Option<PlayerId> {
        self.opponents_permanents(p)
            .filter(|&x| self.def_of(x).opponents_searches_exiled_for_you && !self.lost_abilities(x))
            .last()
            .map(|x| self.obj(x).controller)
    }

    /// `ask` just asked `p` the decision `d`: note whether an Agent's controller answers it.
    pub(super) fn oa_note_ask(&mut self, p: PlayerId) {
        self.oa.control = None;
        let search = self
            .decision
            .as_ref()
            .is_some_and(|d| self.lppb_censor_search(p, d));
        if search {
            self.oa.control = self.oa_controller_for(p).map(|k| (p, k));
        }
    }

    /// Who answers `p`'s pending decision because of an Agent, if anyone (`Game::chooser`).
    #[inline]
    pub(super) fn oa_chooser_for(&self, p: PlayerId) -> Option<PlayerId> {
        match self.oa.control {
            Some((s, k)) if s == p && matches!(self.pending, Pending::Decide(q) if q == p) => Some(k),
            _ => None,
        }
    }

    /// Before `p`'s pending decision is answered: while an Agent controls it, cards leaving `p`'s
    /// library are exiled for the Agent's controller. Returns what to restore afterwards.
    pub(super) fn oa_begin_answer(&mut self, p: PlayerId, a: Action) -> Option<(PlayerId, PlayerId)> {
        let control = self.oa.control.take().filter(|&(s, _)| s == p);
        let before = self.oa.exiling;
        if let Some((s, k)) = control {
            self.oa.exiling = control;
            if let (Action::Pick(c), Some(r)) = (a, self.resolving.as_ref()) {
                if self.players[s].library.contains(&c) {
                    let by = (r.item.source, s, k);
                    if self.oa.found_by != Some(by) {
                        self.oa.found.clear();
                        self.oa.found_by = Some(by);
                    }
                    self.oa.found.push(c);
                }
            }
        }
        before
    }

    pub(super) fn oa_end_answer(&mut self, before: Option<(PlayerId, PlayerId)>) {
        self.oa.exiling = before;
    }

    /// `move_to`: while an Agent's controller answers `s`'s search, a card leaving `s`'s library
    /// (not to the stack or the library) is exiled instead, playable by them. Returns whether it
    /// handled the move.
    #[cold]
    pub(super) fn oa_redirect(&mut self, id: ObjId, to: Zone) -> bool {
        if matches!(to, Zone::Stack | Zone::Library) || self.obj(id).zone != Zone::Library {
            return false;
        }
        let found = match self.oa.found_by {
            Some((src, s, k))
                if self.oa.found.contains(&id)
                    && self.resolving.as_ref().is_some_and(|r| r.item.source == src) =>
            {
                Some((s, k))
            }
            _ => None,
        };
        let Some((s, k)) = self.oa.exiling.or(found) else {
            return false;
        };
        if !self.players[s].library.contains(&id) {
            return false;
        }
        self.oa.found.retain(|&x| x != id);
        let (exiling, found) = (self.oa.exiling.take(), std::mem::take(&mut self.oa.found));
        self.move_to(id, Zone::Exile);
        (self.oa.exiling, self.oa.found) = (exiling, found);
        if self.obj(id).zone == Zone::Exile {
            self.w4fc_allow(&[id], FreeLimit::ANY);
            let o = self.obj_mut(id);
            o.playable = Some((k, u32::MAX));
            o.any_color_mana = true;
        }
        true
    }

    /// `p` plays a land card another player owns from exile, where `p` may play it (an Agent's
    /// find): it enters under `p`'s control (CR 110.2a, 305.1).
    pub(super) fn oa_land_played_under_you(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        o.owner != p && o.zone == Zone::Exile && o.playable.is_some_and(|(q, _)| q == p)
    }
}
