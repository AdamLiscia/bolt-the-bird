//! Push 4 core, lane fill10: The Girl in the Fireplace's third chapter, "Whenever a creature you
//! control deals combat damage to a player this turn, time travel": a delayed triggered ability (CR
//! 603.7) kept in `Game::delayed_this_turn`. The ability is lane suspend's
//! [`W4cSuspendTrigger::Travel`] and not a trigger of the source's card, since the Saga has left the
//! battlefield by then and may have been a copy, which is another card there.

use super::w4c_suspend::W4cSuspendTrigger;
use super::*;

impl Game {
    /// The attacking creature `a` just dealt combat damage to a player.
    pub(super) fn w4c_fill10_hit(&mut self, a: ObjId) {
        if self.delayed_this_turn.is_empty() {
            return;
        }
        let (by, turn) = (self.obj(a).controller, self.turn);
        for &(w, src, _, who, t) in &self.delayed_this_turn {
            if w == When::W4cFill10YoursHitsAPlayerThisTurn && who == by && t == turn {
                self.triggered.push(StackItem {
                    kind: StackKind::W4cSuspend(W4cSuspendTrigger::Travel),
                    extra: Some(a),
                    ..Game::casting(src, who)
                });
            }
        }
    }
}
