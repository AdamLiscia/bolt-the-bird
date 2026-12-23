//! Push 4, lane untilnext: effects that counted one or two turns on, which is a player's next (or last)
//! turn only with two players and no extra turns. They are kept per player, as lane bugs21 keeps "until
//! your next turn" (game/w4c_bugs21.rs), so extra turns, a reversed turn order and players leaving
//! count, also those that come after the effect:
//! - "Until the end of your next turn, you may play that card": `Object::playable`'s turn number is
//!   the expected one; as each turn begins it's put right (see `w4c_untilnext_turn_began`).
//! - Single Combat: "until the end of your next turn" for its caster, the same way.
//! - Echo: "since the beginning of your last upkeep".
//! - A permanent's "when this leaves the battlefield" / "is put into a graveyard from the
//!   battlefield" is its last controller's ability, not its owner's.
use super::*;

/// What waits for a player's next turn.
#[derive(Clone, Debug, Default)]
pub struct W4cUntilnextState {
    /// Cards a player may play until the end of their next turn, which hasn't begun: (the card, its
    /// zcc, the player).
    pub plays: Vec<(ObjId, u32, PlayerId)>,
    /// This player's Single Combat waits for their next turn.
    pub locks: Seats<bool>,
    /// The number of each player's last turn before the current or latest one (0: none).
    pub last_turn: Seats<u32>,
    /// During extra turns, and until the turn after them begins: whose turn the last one in the normal
    /// order was, and whether the order was reversed then (`Game::normal_next` is counted from it).
    pub normal_from: Option<(PlayerId, bool)>,
}

impl Game {
    /// `p` may play `c`, just exiled, until the end of their next turn (CR 611.2c).
    pub(super) fn w4c_untilnext_play(&mut self, c: ObjId, p: PlayerId) {
        if self.has_left(p) {
            return; // `next_turn_of` looks for a turn they'll take
        }
        let until = self.next_turn_of(p);
        let o = self.obj_mut(c);
        o.playable = Some((p, until));
        let entry = (c, o.zcc, p);
        self.w4cuntilnext.plays.push(entry);
    }

    /// Single Combat of `p`: no creature or planeswalker spells until the end of their next turn.
    pub(super) fn w4c_untilnext_lock_spells(&mut self, p: PlayerId) {
        // A caster who has left takes no turn: put right as each turn begins, until it would have.
        let until = if self.has_left(p) {
            self.turn
        } else {
            self.next_turn_of(p)
        };
        self.creature_walker_spells_locked_until = until.max(self.creature_walker_spells_locked_until);
        self.w4cuntilnext.locks[p] = true;
    }

    /// `active`'s turn begins (`LpUState::turn_began` still has their last one). What waited for it
    /// ends with it; what waits for another player's lasts through it at least.
    pub(super) fn w4c_untilnext_turn_began(&mut self, active: PlayerId) {
        let turn = self.turn;
        self.w4cuntilnext.last_turn[active] = self.lpu.turn_began[active];
        if !self.w4cuntilnext.plays.is_empty() {
            let mut plays = std::mem::take(&mut self.w4cuntilnext.plays);
            plays.retain(|&(c, zcc, p)| {
                let o = self.obj_mut(c);
                let Some((q, until)) = o.playable else {
                    return false;
                };
                if o.zcc != zcc || q != p || until == u32::MAX {
                    return false; // gone, or another permission by now
                }
                let last = if p == active { turn } else { until.max(turn) };
                o.playable = Some((p, last));
                p != active
            });
            self.w4cuntilnext.plays = plays;
        }
        if std::mem::take(&mut self.w4cuntilnext.locks[active]) {
            self.creature_walker_spells_locked_until = turn;
        }
        if self.w4cuntilnext.locks.contains(&true) {
            let until = &mut self.creature_walker_spells_locked_until;
            *until = turn.max(*until);
        }
    }

    /// `p` left the game, and their next turn would have begun by now (CR 800.4m).
    pub(super) fn w4c_untilnext_left(&mut self, p: PlayerId) {
        self.w4cuntilnext.plays.retain(|e| e.2 != p);
        if std::mem::take(&mut self.w4cuntilnext.locks[p]) {
            // Another player's that still waits is put right as the turn begins, just after this.
            self.creature_walker_spells_locked_until = self.turn - 1;
        }
    }

    /// `id` just left the battlefield: its own `when` triggers are its last controller's
    /// (CR 603.10a), not its owner's, whose it is again by now.
    pub(super) fn w4c_untilnext_fire_left(&mut self, id: ObjId, when: When, last_controller: PlayerId) {
        let before = self.triggered.len();
        self.fire_source(id, when);
        for t in &mut self.triggered[before..] {
            t.controller = last_controller;
        }
    }
}
