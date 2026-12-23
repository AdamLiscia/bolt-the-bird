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
//! - Each target a different player (`LpPbExt::distinct_player_targets`): `trigger_can_target` no
//!   longer passes a "target player" word with fewer legal players than slots, so a mode or a
//!   mode set needing more different players than there are is not offered (Vindictive Lich,
//!   Call the Coppercoats).
//! - `W3cKEffect::AttachAnyNumberToSource`: Heavenly Blademaster's enters trigger attaches to the
//!   source itself, which no target slot can name.

use super::*;
use crate::effect::W3cKEffect;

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

    /// Whether every player target of `item` must be a different player, so a word of N player
    /// slots needs N legal players (`LpPbExt::distinct_player_targets`, game/lp_pb.rs).
    pub(super) fn w3ck_players_must_differ(&self, item: &StackItem) -> bool {
        self.def_of(item.source).lp_pb.distinct_player_targets
    }

    /// Lane K's effects, from `run_effect`.
    pub(super) fn w3ck_effect(&mut self, item: &StackItem, e: W3cKEffect) {
        let p = item.controller;
        match e {
            W3cKEffect::AttachAnyNumberToSource => {
                let src = item.source;
                let o = self.obj(src);
                if o.zone != Zone::Battlefield || o.controller != p {
                    return;
                }
                let to = Chosen::Object(src, o.zcc);
                if !self.lpf_attach_any_options(p, to).is_empty() {
                    self.ask(p, Decision::LpFAttachAnyNumber { to });
                }
            }
        }
    }
}
