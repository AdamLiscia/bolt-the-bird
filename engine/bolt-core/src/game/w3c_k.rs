//! Push 3 core, lane K: bug fixes found by the card lanes. Each fix is reached only by the cards
//! it names, so every other game plays as before.
//!
//! - Alternative costs that cost no life (CR 118.9): `finish_cast` pays 2 life per Phyrexian pip
//!   (or Defiler of Vigor's 2) for any alternative cost it doesn't recognise. Madness, mayhem,
//!   sneak, web-slinging, miracle, Darksteel Monolith's {0} and Commandeer's pitch are named
//!   here, so they no longer pay it.
//! - "Defending player controls more lands than you" (Aerial Surveyor):
//!   `Condition::W3cKDefendingPlayerControlsMoreLands`, the player the source attacks, not any
//!   opponent (`OpponentControlsMoreLands`, which stays "an opponent").

use super::*;

impl Game {
    /// Whether `item`, cast for an alternative cost, used one of the costs `spell_cost` prices
    /// with no life (the arms of its `mode.alt` match ahead of the Phyrexian and Defiler ones).
    pub(super) fn w3ck_alt_costs_no_life(&self, item: &StackItem) -> bool {
        let (p, c) = (item.controller, item.source);
        let d = self.def_of(c);
        // Commandeer: two blue cards exiled rather than its mana cost.
        (d.gr_pc.pitch_blue > 0 && item.extra.is_some() && !item.flashback)
            || d.lp_pb.sneak.is_some()
            || (self.grpd.web && self.grpd_web_cost(p, c).is_some())
            || d.lp_pb.mayhem.is_some()
            || d.mana_ext.madness.is_some()
            || d.lp_ns.miracle.is_some()
            || (Game::phyrexian_pips(d) == 0 && self.monolith_alt(p, c))
    }

    /// `Condition::W3cKDefendingPlayerControlsMoreLands`: the defending player of `source`
    /// controls more lands than `controller`.
    pub(super) fn w3ck_defending_player_more_lands(&self, controller: PlayerId, source: ObjId) -> bool {
        let lands = |q: PlayerId| self.permanents(q).filter(|&x| self.types_of(x).land).count();
        let q = self.defending_player(source);
        q != controller && lands(q) > lands(controller)
    }
}
