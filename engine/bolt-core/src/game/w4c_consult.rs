//! Push 4 core, lane consult: the names Demonic Consultation offers.
//!
//! They were the cards of the library themselves. `Game::determinize` leaves a hidden card a player may
//! pick where it is, so the computer player knew what was on top as it chose. Now each name is offered by a
//! stand-in, an object of zone `Gone` that has only the card's definition.
//!
//! The names are still those in the library (CR 201.4; any other name is `Action::No`), and those of the
//! player's own cards they can't see now, face down for example: a name missing from the list would tell
//! what such a card is. The list is worked out each time it's asked for, so it fits a library dealt anew.

use super::*;

/// Lane consult's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cConsultState {
    /// The stand-ins made so far, of every player.
    stand_ins: Vec<ObjId>,
}

impl Game {
    /// Makes the stand-ins `p`'s question may need, for whoever imagines `p`'s hidden cards: one for each
    /// card of theirs in a library, a hand or exile, or face down.
    pub(super) fn w4c_consult_prepare(&mut self, p: PlayerId) {
        let own = self.objects.iter().filter(|o| {
            let hidden = matches!(o.zone, Zone::Library | Zone::Hand | Zone::Exile)
                || (o.face_down && matches!(o.zone, Zone::Battlefield | Zone::Stack));
            o.owner == p && hidden && !self.is_token(o.id)
        });
        let mut defs: Vec<usize> = own.map(|o| o.printed_def.unwrap_or(o.def)).collect();
        defs.sort_unstable();
        defs.dedup();
        for def in defs {
            let there = |&c: &ObjId| self.obj(c).def == def && self.obj(c).owner == p;
            if !self.w4c_consult.stand_ins.iter().any(there) {
                let c = self.add_card(p, def, Zone::Gone);
                self.w4c_consult.stand_ins.push(c);
            }
        }
    }

    /// What `p` may name now: a stand-in for each name, by name (not in the library's order).
    pub(super) fn w4c_consult_names(&self, p: PlayerId) -> Vec<ObjId> {
        let unseen = self.hidden_face_down(p).into_iter().map(|(c, _)| c);
        let unseen = unseen.filter(|&c| self.obj(c).owner == p && !self.is_token(c));
        let cards = self.players[p].library.iter().copied().chain(unseen);
        let defs: Vec<usize> = cards
            .map(|c| self.obj(c).printed_def.unwrap_or(self.obj(c).def))
            .collect();
        let stand_ins = self.w4c_consult.stand_ins.iter().copied();
        let mut v: Vec<ObjId> = stand_ins
            .filter(|&c| self.obj(c).owner == p && defs.contains(&self.obj(c).def))
            .collect();
        v.sort_by(|&a, &b| self.def_of(a).name.cmp(&self.def_of(b).name));
        v.dedup_by(|a, b| self.def_of(*a).name == self.def_of(*b).name);
        v
    }
}
