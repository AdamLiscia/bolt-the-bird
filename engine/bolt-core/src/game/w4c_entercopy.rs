//! Push 4 core, lane entercopy: the "when this enters" triggers of a permanent that is asked what it
//! enters as a copy of only once it's on the battlefield.
//!
//! It enters as the copy (CR 614.12, 707.5), so the copied card's own triggers happen, though the engine
//! sees them only after the answer. They're stopped (Torpor Orb, Elesh Norn, Dress Down) and doubled
//! (Panharmonicon, Yarok) as those of anything else that enters.
//!
//! Known limit, older than this lane: abilities of *other* permanents that watch what enters have
//! looked at the card as it was before the answer (but see `w4c_monarch_entered_as_copy`), and a copied
//! "whenever this or another ... enters" doesn't see its own arrival.

use super::*;

impl Game {
    /// `card`, on the battlefield, has just been given what it entered as a copy of.
    pub(super) fn w4c_entercopy_own_triggers(&mut self, card: ObjId) {
        if self.lpc_dressed_down(card) {
            return; // Dress Down (game/lp_c.rs)
        }
        let controller = self.obj(card).controller;
        let multi = self.n_players() > 2;
        let enters: Vec<usize> = self
            .def_of(card)
            .triggers
            .iter()
            .enumerate()
            .filter(|(_, t)| t.when == When::Enters || (multi && t.when == When::MpPbEnters))
            .map(|(n, _)| n)
            .collect();
        let before = self.triggered.len();
        for n in enters {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(card, controller)
            });
        }
        self.suppress_zone_triggers(before, card, Zone::Stack, Zone::Battlefield);
        self.entering_triggers_again(before, card);
    }
}
