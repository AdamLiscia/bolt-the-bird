//! Push 4, lane bugs87: older rules faults found by the reviews.
//!
//! - "If this is the second time this ability has resolved this turn" (`Object::resolved_this_turn`)
//!   counts for the object that has the ability. CR 400.7: "An object that moves from one zone to another
//!   becomes a new object with no memory of, or relation to, its previous existence." So the count is
//!   cleared as a permanent leaves, and what it had left on the stack goes on counting for itself.
//! - "Until your next turn" of a player who has left the game. CR 800.4m: such effects "will last until
//!   that turn would have begun. They neither expire immediately nor last indefinitely." Avatar's Wrath
//!   and Karn, the Great Creator's +1 never ended, "becomes a copy ... until your next turn" (lane C)
//!   ended with any turn. (Lanes untilnext and untilnext2 have the other durations.)
//! - "When this is put into a graveyard from anywhere" is the card's own ability in the graveyard. CR
//!   603.6c: "An ability that triggers when a card is put into a certain zone “from anywhere” is never
//!   treated as a leaves-the-battlefield ability, even if an object is put into that zone from the
//!   battlefield." So it doesn't matter what the permanent was: one that had lost its abilities, was a
//!   copy, transformed or face down has it if its card does, and a copy of such a card doesn't.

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

    /// `p` has left the game, and their next turn would have begun by now (CR 800.4m).
    pub(super) fn w4b87_left_players_turn(&mut self, p: PlayerId) {
        self.lppc.hand_only.retain(|&c| c != p); // Avatar's Wrath
        self.grpd_karn_ends(p); // Karn, the Great Creator
        self.w3cc_next_turn_of(p); // copies
    }

    /// `id` is being put into a graveyard: its "from anywhere" triggers. If it was something else on the
    /// battlefield than its card is, they wait for `w4b87_from_anywhere_late` (true).
    pub(super) fn w4b87_from_anywhere(&mut self, id: ObjId) -> bool {
        let o = self.obj(id);
        let late = o.printed_def.is_some() || o.transformed || o.face_down || self.lpx_is_melded(id);
        if !late {
            self.w4b87_fire_from_anywhere(id);
        }
        late
    }

    /// `id` is only its own card now, if it's still in a graveyard.
    pub(super) fn w4b87_from_anywhere_late(&mut self, id: ObjId) {
        if self.obj(id).zone == Zone::Graveyard {
            self.w4b87_fire_from_anywhere(id);
        }
    }

    fn w4b87_fire_from_anywhere(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        for n in 0..self.def_of(id).triggers.len() {
            if self.def_of(id).triggers[n].when == When::PutIntoGraveyardFromAnywhere {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(id, p)
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::effect::{GrowPdEffect, LpPcEffect, W3cCEffect, W3cObjs, W3cUntil};
    use crate::{CardDef, Color, Keywords};

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const OGRE: usize = 2;
    const RELIC: usize = 3; // a noncreature artifact that costs {3}

    fn game(n: usize) -> Game {
        let mut relic = CardDef::creature("Relic", "{3}", 0, 0, Keywords::NONE);
        (relic.types.creature, relic.types.artifact) = (false, true);
        let defs = vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, Keywords::NONE),
            CardDef::creature("Ogre", "{4}{R}", 5, 5, Keywords::NONE),
            relic,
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

    #[test]
    fn a_departed_players_effects_last_until_their_turn_would_have_begun() {
        // The game is over when one of two players leaves, so with three and four seats.
        for n in [3, 4] {
            for leaves in [true, false] {
                let mut g = game(n);
                let bear = g.add_card(1, BEAR, Zone::Battlefield);
                let [becomes, relic] = [OGRE, RELIC].map(|d| g.add_card(1, d, Zone::Battlefield));
                let item = StackItem {
                    targets: [bear, becomes, relic]
                        .map(|x| Chosen::Object(x, g.obj(x).zcc))
                        .to_vec(),
                    ..Game::casting(relic, 2)
                };
                let copy = W3cCEffect::Become {
                    who: W3cObjs::Slot(0),
                    of: W3cObjs::Slot(1),
                    rider: None,
                    until: W3cUntil::YourNextTurn,
                };
                let hand_only = LpPcEffect::OpponentsCastOnlyFromHandUntilYourNextTurn;
                g.grpd.on = true; // as a card of that lane does
                for e in [
                    Effect::LaneW3cC(copy),
                    Effect::GrowPd(GrowPdEffect::ArtifactBecomesCreatureMv(2)),
                    Effect::LaneLpPc(hand_only),
                ] {
                    g.run_effect(&item, &[true; 3], e);
                }
                if leaves {
                    g.concede(2);
                }
                let on = |g: &Game| {
                    let only_hand = g.lppc_cast_only_from_hand(1);
                    [
                        g.def_of(bear).name == "Ogre",
                        g.types_of(relic).creature,
                        only_hand,
                    ]
                };
                assert_eq!(on(&g), [true; 3]);
                to_main(&mut g, 4);
                assert_eq!((g.active, on(&g)), (1, [true; 3]), "{n} seats, left: {leaves}");
                to_main(&mut g, 5);
                // Seat 2's turn, or the turn of the seat after it.
                assert_eq!(g.active, if leaves { 3 % n } else { 2 });
                assert_eq!(on(&g), [false; 3], "{n} seats, left: {leaves}");
            }
        }
    }
}
