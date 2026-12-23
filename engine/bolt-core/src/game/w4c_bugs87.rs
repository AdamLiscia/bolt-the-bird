//! Push 4, lane bugs87: older rules faults found by the reviews.
//!
//! - "If this is the second time this ability has resolved this turn" (`Object::resolved_this_turn`)
//!   counts for the object that has the ability. CR 400.7: "An object that moves from one zone to another
//!   becomes a new object with no memory of, or relation to, its previous existence." So the count is
//!   cleared as a permanent leaves, and what it had left on the stack goes on counting for itself.

use super::*;

/// Lane bugs87's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs87State {
    /// How often abilities of objects that left the battlefield resolved: (object, its zcc there, turn,
    /// count).
    left: Vec<(ObjId, u32, u32, u32)>,
}

impl Game {
    /// `id` is about to move from `from` (its zcc is still the old one).
    pub(super) fn w4b87_leaving(&mut self, id: ObjId, from: Zone) {
        let zcc = self.obj(id).zcc;
        let (turn, count) = std::mem::take(&mut self.obj_mut(id).resolved_this_turn);
        if from == Zone::Battlefield && turn == self.turn && count > 0 {
            self.w4b87.left.retain(|e| e.2 == turn);
            self.w4b87.left.push((id, zcc, turn, count));
        }
    }

    /// How often the abilities of `item`'s source, the object it was, have resolved this turn.
    pub(super) fn w4b87_resolutions(&mut self, item: &StackItem) -> &mut u32 {
        let (id, turn) = (item.source, self.turn);
        let o = self.obj(id);
        let zcc = item.source_zcc.unwrap_or(o.zcc);
        if zcc == o.zcc && o.zone == Zone::Battlefield {
            let count = &mut self.obj_mut(id).resolved_this_turn;
            if count.0 != turn {
                *count = (turn, 0);
            }
            return &mut count.1;
        }
        // A trigger that was put on the stack only after its source had left has the next zcc.
        let its = |e: &(ObjId, u32, u32, u32)| e.0 == id && e.2 == turn && (e.1 == zcc || e.1 + 1 == zcc);
        let at = match self.w4b87.left.iter().rposition(its) {
            Some(at) => at,
            None => {
                self.w4b87.left.push((id, zcc, turn, 0));
                self.w4b87.left.len() - 1
            }
        };
        &mut self.w4b87.left[at].3
    }

    /// One more resolution of `item`'s ability this turn: the count, this one included.
    pub(super) fn w4b87_resolved(&mut self, item: &StackItem) -> u32 {
        let count = self.w4b87_resolutions(item);
        *count = count.saturating_add(1);
        *count
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{CardDef, Color, Keywords};

    const LAND: usize = 0;
    const BEAR: usize = 1;

    fn game(n: usize) -> Game {
        let defs = vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, Keywords::NONE),
        ];
        let mut g = Game::empty(Arc::new(defs), 1, 0);
        g.n_players = n as u8;
        g.auto_pass = false;
        for p in 0..n {
            for _ in 0..4 {
                g.add_card(p, LAND, Zone::Battlefield);
            }
            for _ in 0..20 {
                g.add_card(p, BEAR, Zone::Library);
            }
        }
        g.start_turn(3, 0);
        to_main(&mut g, 3);
        g
    }

    /// Plays on, doing nothing, to the first main phase of `turn` or later.
    fn to_main(g: &mut Game, turn: u32) {
        while g.turn < turn || g.step != Step::Main1 || !matches!(g.pending, Pending::Priority(_)) {
            let legal = g.legal_actions();
            let a = [Action::PassPriority, Action::FinishAttacks, Action::FinishBlocks]
                .into_iter()
                .find(|a| legal.contains(a))
                .unwrap_or(legal[0]);
            g.apply(a).unwrap();
        }
    }

    #[test]
    fn resolutions_count_for_the_object_that_was_there() {
        for n in [2, 4] {
            let mut g = game(n);
            let x = g.add_card(0, BEAR, Zone::Battlefield);
            let item = |g: &Game| StackItem {
                source_zcc: Some(g.obj(x).zcc),
                ..Game::casting(x, 0)
            };
            let old = item(&g);
            assert_eq!([g.w4b87_resolved(&old), g.w4b87_resolved(&old)], [1, 2]);
            g.move_to(x, Zone::Exile);
            let late = item(&g); // it was put on the stack after `x` had left
            assert_eq!(g.w4b87_resolved(&late), 3);
            g.move_to(x, Zone::Battlefield);
            let new = item(&g);
            assert_eq!([g.w4b87_resolved(&new), g.w4b87_resolved(&old)], [1, 4]);
            assert_eq!([g.w4b87_resolved(&new), g.w4b87_resolved(&late)], [2, 5]);
            g.turn += 1;
            assert_eq!(g.w4b87_resolved(&new), 1, "a new turn");
        }
    }
}
