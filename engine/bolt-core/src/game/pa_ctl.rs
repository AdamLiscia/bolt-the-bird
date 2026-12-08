//! Lane PA on lane PC's turn control (CR 722): Mindslaver and Emrakul, the Promised End. The
//! controlled turn itself (`Game::chooser`, `LpPcState::control_next`, `turn_controlled`) is
//! game/lp_pc_l.rs; this adds the one-sided "you control target player during that player's next
//! turn" and Emrakul's extra turn after it. Both cards turn on the per-game `chaos_game` gate
//! (`ChaosHook::TurnControl`).

use super::*;

impl Game {
    /// "You control target player [slot 0] during that player's next turn." With `extra_turn`
    /// (Emrakul): "After that turn, that player takes an extra turn."
    pub(super) fn pa_control_next_turn(&mut self, item: &StackItem, legal: &[bool], extra_turn: bool) {
        let Some(q) = self
            .players_for(item, legal, Who::TargetPlayer(0))
            .into_iter()
            .next()
        else {
            return;
        };
        let p = item.controller;
        if q != p {
            // Controlling yourself changes nothing (CR 722.1 needs another player).
            self.lppc.control_next.push((q, p));
        }
        if extra_turn {
            self.lppc.pa_extra_after_control.push(q);
        }
    }

    /// `active`'s turn began: if Emrakul waits on it, this is the turn after which they take an
    /// extra turn (queued now, so it comes straight after this one).
    #[cold]
    #[inline(never)]
    pub(super) fn pa_extra_turn_after_control(&mut self, active: PlayerId) {
        if let Some(i) = self.lppc.pa_extra_after_control.iter().position(|&q| q == active) {
            self.lppc.pa_extra_after_control.remove(i);
            self.extra_turns.push(active);
        }
    }
}
