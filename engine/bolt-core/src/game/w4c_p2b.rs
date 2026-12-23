//! Push 4 core, lane p2b: cards that need only what lane p2 gives ([`crate::W4cP2Grant`], game/w4c_p2.rs)
//! and other lanes' triggers.
//!
//! Lanes p1 and atktrig look at their triggers only once a card in the game has one. A trigger that a
//! card gives to others isn't among its own, so it's looked for here.

use super::*;
use crate::W4cP2Gives;

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`): switches on the lanes whose triggers it gives.
    pub(super) fn w4cp2b_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut attacks, mut dies) = (false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let ext = &f.mana_ext.w4c_p2;
            let given = ext.grants.iter().map(|g| &g.gives);
            for g in given.chain(ext.gifts.iter().map(|g| &g.1)) {
                if let W4cP2Gives::Trigger(t) = &**g {
                    attacks |= matches!(t.when, When::W4cAtktrig(_));
                    dies |= matches!(t.when, When::LaneW4cP1(_));
                }
            }
        }
        self.w4cat.on |= attacks;
        self.w4p1.on |= dies;
    }
}
