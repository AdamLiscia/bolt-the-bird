//! Push 4 core, lane bugs100: a player leaves the game while Jinnie Fay's question (game/lp_jn.rs) is open
//! or waits. Their held tokens left with them (CR 800.4a) and nobody can answer for those; what was to
//! follow the question still does.

use super::*;

impl Game {
    /// `Game::remove_left_players`' hook: no question waits for tokens or players that are gone.
    pub(super) fn w4cb100_players_left(&mut self) {
        if self.lpjn.held.is_empty() && self.lpjn.stashed.is_empty() {
            return;
        }
        let mut held = std::mem::take(&mut self.lpjn.held);
        held.retain(|h| {
            let o = self.obj(h.0);
            o.zone == Zone::Battlefield && !self.has_left(o.controller)
        });
        self.lpjn.held = held;
        let mut stashed = std::mem::take(&mut self.lpjn.stashed);
        stashed.retain(|s| !self.has_left(s.0));
        self.lpjn.stashed = stashed;
    }

    /// `q`, whom Jinnie Fay's question was put to, has left: on as after an answer (`lpjn_decide`).
    pub(super) fn w4cb100_fay_unanswered(&mut self, q: PlayerId) {
        if self.lpjn_ask() {
            return; // another player's tokens
        }
        if !self.lpjn.stashed.is_empty() {
            let (r, d) = self.lpjn.stashed.remove(0);
            return self.ask(r, d);
        }
        match self.lpjn.then.take() {
            Some(p) => self.give_priority(p),
            None if self.resolving.is_some() => {
                self.continue_resolving();
                if self.pending.player().is_some_and(|x| self.has_left(x)) {
                    self.give_priority(q);
                }
            }
            None => self.give_priority(q),
        }
    }
}
