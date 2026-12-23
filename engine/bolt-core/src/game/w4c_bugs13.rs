//! Push 4 core, lane bugs13: rules fixes. Tests: bolt-cards/tests/w4_c_bugs13.rs.

use super::*;

impl Game {
    /// The power of `item`'s source: now, or as it last existed on the battlefield once it has left
    /// (CR 608.2h), also when the card has come back as another object (CR 400.7).
    pub(super) fn w4bugs13_source_power(&self, item: &StackItem) -> i32 {
        let o = self.obj(item.source);
        if o.zone == Zone::Battlefield && self.still_same_source(item) {
            self.power(item.source)
        } else {
            o.last_power
        }
    }
    /// `id` moved: what entered and left the battlefield under each player's control this turn
    /// (celebration, revolt, "an artifact entered"). Noted in every game, not only once a card that
    /// asks has been seen: a token that asks can be made after the event.
    pub(super) fn w4bugs13_note_moved(&mut self, id: ObjId, from: Zone, to: Zone, last_controller: PlayerId) {
        let turn = self.turn;
        if to == Zone::Battlefield && from != Zone::Battlefield {
            let (p, types) = (self.obj(id).controller, self.types_of(id));
            if types.artifact {
                self.w3cf.artifact_entered[p] = turn; // an artifact land too
            }
            if !types.land {
                let e = &mut self.w3cf.entered[p];
                *e = (turn, if e.0 == turn { e.1 + 1 } else { 1 });
            }
        }
        if from == Zone::Battlefield && to != Zone::Battlefield {
            self.w3cf.left[last_controller] = turn;
        }
    }

    /// `item` was cast: whether from anywhere other than its caster's hand (The Twelfth Doctor), in
    /// every game as above.
    pub(super) fn w4bugs13_note_cast(&mut self, item: &StackItem) {
        if !self.obj(item.source).from_hand {
            self.w3cf.cast_elsewhere[item.controller] = self.turn;
        }
    }
}
