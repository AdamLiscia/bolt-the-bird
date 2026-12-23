//! Push 4, lane bugs21: fixes in older pieces.
//! - "Until your next turn" for power and toughness (`Game::next_turn_pt`) is kept per player, not as
//!   a turn number: it ends as that player's next turn begins, whichever turns come before.
use super::*;

impl Game {
    /// `p`'s turn begins, or would have if they hadn't left the game (CR 800.4m): what lasts until
    /// their next turn ends.
    pub(super) fn w4c_bugs21_turn_began(&mut self, p: PlayerId) {
        self.next_turn_pt.retain(|e| e.4 != p);
    }
}
