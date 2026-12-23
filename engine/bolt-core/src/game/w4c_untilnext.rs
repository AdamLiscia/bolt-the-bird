//! Push 4, lane untilnext: effects that counted one or two turns on, which is a player's next (or last)
//! turn only with two players. With more, they are kept per player, as lane bugs21 keeps "until your
//! next turn" (game/w4c_bugs21.rs), so extra turns, a reversed turn order and players leaving all
//! count, also those that come after the effect:
//! - "Until the end of your next turn, you may play that card": `Object::playable` holds
//!   [`NEXT_TURN`] until that player's next turn begins, then that turn's number.
//! - Single Combat: "until the end of your next turn" for its caster.
//! - Echo: "since the beginning of your last upkeep".
//!
//! Two players: the old turn numbers, unchanged.
use super::*;

/// `Object::playable`'s turn while the player's next turn hasn't begun. (`u32::MAX`: for as long as
/// the card stays exiled.)
pub const NEXT_TURN: u32 = u32::MAX - 1;

/// Games with more than two players only.
#[derive(Clone, Debug, Default)]
pub struct W4cUntilnextState {
    /// Some card may be playable by this player until the end of their next turn ([`NEXT_TURN`]).
    pub plays: Seats<bool>,
    /// This player's Single Combat waits for their next turn.
    pub locks: Seats<bool>,
    /// The number of each player's last turn before the current or latest one (0: none).
    pub last_turn: Seats<u32>,
}

impl Game {
    /// The turn for `Object::playable` of a card `p` may play until the end of their next turn
    /// (CR 611.2c), to be stored right away.
    pub(super) fn w4c_untilnext_last_turn(&mut self, p: PlayerId) -> u32 {
        if self.n_players() > 2 {
            self.w4cuntilnext.plays[p] = true;
            NEXT_TURN
        } else if self.active == p {
            self.turn + 2
        } else {
            self.turn + 1
        }
    }

    /// Single Combat of `p`: no creature or planeswalker spells until the end of their next turn.
    pub(super) fn w4c_untilnext_lock_spells(&mut self, p: PlayerId) {
        if self.n_players() > 2 {
            self.w4cuntilnext.locks[p] = true;
        } else {
            let ahead = if self.active == p { 2 } else { 1 };
            self.creature_walker_spells_locked_until = self.turn + ahead;
        }
    }

    /// Whether a Single Combat waits for its caster's next turn to begin.
    pub(super) fn w4c_untilnext_spells_locked(&self) -> bool {
        self.w4cuntilnext.locks.contains(&true)
    }

    /// Echo in `p`'s upkeep: whether turn `since` is no earlier than `p`'s last turn before this one.
    pub(super) fn w4c_untilnext_since_last_upkeep(&self, p: PlayerId, since: u32) -> bool {
        if self.n_players() > 2 {
            since >= self.w4cuntilnext.last_turn[p]
        } else {
            since + 2 >= self.turn
        }
    }

    /// `p`'s turn begins (`LpUState::turn_began` still has their last one): what waited for it now
    /// lasts through this turn.
    pub(super) fn w4c_untilnext_turn_began(&mut self, p: PlayerId) {
        if self.n_players() <= 2 {
            return;
        }
        let turn = self.turn;
        self.w4cuntilnext.last_turn[p] = self.lpu.turn_began[p];
        if std::mem::take(&mut self.w4cuntilnext.plays[p]) {
            for o in &mut self.objects {
                if o.playable == Some((p, NEXT_TURN)) {
                    o.playable = Some((p, turn));
                }
            }
        }
        if std::mem::take(&mut self.w4cuntilnext.locks[p]) {
            self.creature_walker_spells_locked_until = turn;
        }
    }

    /// `p` left the game, and their next turn would have begun by now (CR 800.4m).
    pub(super) fn w4c_untilnext_left(&mut self, p: PlayerId) {
        self.w4cuntilnext.plays[p] = false;
        self.w4cuntilnext.locks[p] = false;
    }
}
