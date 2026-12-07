//! Seats (multiplayer phase 1a, ~/bolt-handoff/merger/mp_phase0_design.md §1): how many players a
//! game seats, and the helpers new code uses instead of `opponent(p)`. Every game is still a
//! two-player game in 1a, so each helper returns exactly what `opponent(p)` / "active, then the
//! other one" gives today; phase 1b gives them their N-player meaning (players who left are
//! skipped, turn order is seat order).
//!
//! New code: "each opponent" → `opponents(p)`, "the player it's attacking" → `defending_player(a)`,
//! "the next player" → `next_seat(p)`, "each player in turn order" → `apnap()`.

use super::*;

impl Game {
    /// How many players this game seats (2 until phase 1b).
    pub fn n_players(&self) -> usize {
        self.n_players as usize
    }

    /// The seats in use, in seat order: `0..n_players`.
    pub fn seats(&self) -> std::ops::Range<PlayerId> {
        0..self.n_players()
    }

    /// The players still in the game.
    pub fn live_players(&self) -> usize {
        self.n_players()
    }

    /// `p`'s opponents, in turn order starting after `p`.
    pub fn opponents(&self, p: PlayerId) -> impl Iterator<Item = PlayerId> + '_ {
        let n = self.n_players();
        (1..n).map(move |k| (p + k) % n)
    }

    /// The next player after `p` in turn order.
    pub fn next_seat(&self, p: PlayerId) -> PlayerId {
        (p + 1) % self.n_players()
    }

    /// Every player in APNAP order (CR 101.4): the active player, then the others in turn order.
    pub fn apnap(&self) -> impl Iterator<Item = PlayerId> + '_ {
        let (n, a) = (self.n_players(), self.active);
        (0..n).map(move |k| (a + k) % n)
    }

    /// The player `attacker` is attacking, or who controls the planeswalker or protects the
    /// battle it's attacking. Two players: its controller's opponent.
    pub fn defending_player(&self, attacker: ObjId) -> PlayerId {
        self.next_seat(self.obj(attacker).controller)
    }
}
