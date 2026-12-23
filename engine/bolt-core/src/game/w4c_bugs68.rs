//! Push 4 core, lane bugs68: what stays secret of a player who has left the game.
//!
//! Everything they own leaves the game (CR 800.4a). Of that only this is shown, CR 702.143f: "If a player
//! leaves the game, all face-down foretold cards that player owns must be revealed to all players." So any
//! other card of theirs that nobody could see where it was, in exile face down (CR 406.3) or back in a hand or
//! library, goes on unnamed in the log (`Game::secret_moves`).

use super::*;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs68State {
    /// Cards once exiled face down that left the game with their owner without having been shown.
    left_unseen: Vec<ObjId>,
}

impl Game {
    /// `x` is about to leave the game with its owner.
    pub(super) fn w4c_bugs68_leaving(&mut self, x: ObjId) {
        if !self.w4bugs.face_down.iter().any(|e| e.card == x) {
            return; // the log has nothing to hide of it
        }
        let o = self.obj(x);
        let unseen = match o.zone {
            Zone::Hand | Zone::Library => true,
            Zone::Exile => self.exiled_face_down(x) && !self.foretold.contains(&(x, o.zcc)),
            _ => false,
        };
        if unseen {
            self.w4c_bugs68.left_unseen.push(x);
        }
    }

    /// Whether `x`, which left the game with its owner, was never shown.
    pub(super) fn w4c_bugs68_left_unseen(&self, x: ObjId) -> bool {
        self.w4c_bugs68.left_unseen.contains(&x)
    }
}
