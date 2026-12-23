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

//!
//! Lane entercopy2: the older cards that enter as a copy (Phantasmal Image, Body Double, The Mimeoplasm)
//! were asked only as they resolved. Put onto the battlefield without being cast they're asked now too,
//! by the way of the newer ones (`Game::w3cc_note_entered`): before state-based actions and anything
//! else. And nothing copies what entered at the same time as it.

use super::*;

/// Whether `d` is a card of the older kind that may enter as a copy. (Vesuva and Echoing Deeps have
/// their own way for every entry, `Object::land_copy_pending`.)
pub(super) fn older(d: &CardDef) -> bool {
    !d.zones.enters_as_land_copy_tapped
        && (d.enter_as_copy
            || d.lp_p.enters_as_copy_of_graveyard_creature
            || d.gr_pd.enter_as_copy_of_died_this_turn
            || d.zones.enters_as_copy_of_exiled_graveyard_creature)
}

impl Game {
    /// Whether `card`, which entered without being cast, may be a copy of something now. (Not if it's
    /// face down, or was put onto the battlefield as a copy of something else.)
    pub(super) fn w4c_entercopy_asks(&mut self, card: ObjId) -> bool {
        if self.lpc_dressed_down(card) {
            return false; // no such ability as it entered (CR 614.12)
        }
        if self.w3cc_enter_of(card).is_some() {
            return !self.w3cc_enter_options(card).is_empty();
        }
        if !older(self.def_of(card)) {
            return false;
        }
        if self.def_of(card).zones.copy_mv_at_most_spent {
            self.obj_mut(card).mana_spent = 0; // Mockingbird: none for this object
        }
        self.lpp_body_double_asks(card)
            || self.grpd_sleeper_asks(card)
            || self.s13_mimeoplasm_asks(card)
            || (self.def_of(card).enter_as_copy
                && self
                    .battlefield
                    .iter()
                    .any(|&x| x != card && self.copy_option(card, x)))
    }

    /// `cards` entered at the same time: noted if one of them is still to be asked what it copies.
    pub(super) fn w4c_entercopy_together(&mut self, cards: &[ObjId]) {
        if self.w3cc.entering.iter().any(|e| cards.contains(&e.0)) {
            let all = cards.iter().map(|&c| (c, self.obj(c).zcc)).collect();
            self.w3cc.together.push(all);
        }
    }

    /// Whether `x` entered at the same time as `card`, which so can't enter as a copy of it (CR 614.12:
    /// the choice is made before either is on the battlefield).
    pub(super) fn w4c_entercopy_with(&self, card: ObjId, x: ObjId) -> bool {
        let now = |c: ObjId| (c, self.obj(c).zcc);
        let mut lots = self.w3cc.together.iter();
        lots.any(|l| l.contains(&now(card)) && l.contains(&now(x)))
    }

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
