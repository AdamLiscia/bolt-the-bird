//! Push 4, lane bugs97: casting a card face down with morph (CR 702.37), told apart from other ways to
//! cast it, priced as the face-down spell it is, and offered from wherever that spell could be cast.
use super::*;

impl Game {
    /// Whether casting `c` in `mode` uses its morph ability: `alt` with Nissa's energy is another
    /// alternative cost, and only one can apply (CR 118.9a). `c` isn't face down yet.
    pub(super) fn w4b97_morphs(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        let energy = |x: ObjId| self.def_of(x).permanents_for_energy > 0;
        mode.alt && d.morph.is_some() && d.alt_cost.is_none() && !mode.extra.is_some_and(energy)
    }

    /// The cost `c` has cast face down before anything changes it: {3} (CR 702.37a).
    pub(super) fn w4b97_morph_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        let o = self.obj(c);
        (mode.alt && o.face_down && self.defs[o.def].morph.is_some()).then(|| ManaCost {
            generic: 3,
            ..ManaCost::default()
        })
    }

    /// Sets which cards `p` may cast face down now. A card with morph can be, from any zone it could be
    /// cast from (CR 702.37a), and what allows, limits or times spells looks at the face-down one: a
    /// creature spell with no name, no color and mana value 0 (CR 702.37c, 708.2a). `v` has those from
    /// hand already, judged by their faces; land cards and other zones are added at the end.
    pub(super) fn w4b97_morph_actions(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        if self.w3ce_in_trial() {
            return; // the window such a way opens (game/w3c_e.rs) doesn't offer morph
        }
        let mode = CastMode {
            alt: true,
            ..CastMode::default()
        };
        let mut cards = self.players[p].hand.clone();
        cards.extend(self.players[p].library.last());
        cards.extend(self.command.iter().filter(|&&c| self.obj(c).owner == p));
        cards.extend(&self.exile);
        for q in self.seats() {
            cards.extend(&self.players[q].graveyard);
        }
        for c in cards {
            let Some(h) = self.w4bugs_cast_face_down(c, mode) else {
                continue;
            };
            let cast = Action::CastAlternative(c);
            let ok = h.w4b97_may_cast(p, c)
                && (sorcery_timing || h.w4b97_flash(p, c))
                && !h.w4b97_locked(p, c)
                && self.mode_affordable(p, c, mode);
            let listed = v.contains(&cast);
            if ok && !listed {
                v.push(cast);
            } else if !ok && listed && !self.w4bugs_alt_begins(p, c) {
                v.retain(|a| *a != cast); // unless it stands for a granted cost (game/w4c_bugs.rs)
            }
        }
    }

    /// Whether something lets `p` cast `c`, face down already here, from the zone it's in for a cost of
    /// `p`'s choice. What sets the cost itself (Bolas's Citadel, plot, foretell) doesn't go with morph
    /// (CR 118.9a).
    fn w4b97_may_cast(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        let ways = || self.w3ce.on && self.w3ce_candidates(p).contains(&c);
        match o.zone {
            Zone::Hand | Zone::Command => true,
            Zone::Library => self.permanents(p).filter(|&x| !self.lost_abilities(x)).any(|x| {
                let s = self.def_of(x);
                self.top_cards_after_a_spell(p, x)
                    || s.top_spells_min_mana_value == Some(0)
                    || s.top_spells_creatures
                    || (s.lp_pb.g9_coven_top_creatures && self.g9_coven(p))
                    || s.zones.top_spells_artifact_or_colorless
            }),
            Zone::Exile => {
                let priced = o.cast_free || self.foretold_cast(c) || self.lppc_airbend_cost(c).is_some();
                let stashed = o.stash
                    && o.owner != p
                    && self.active == p
                    && self.permanents(p).any(|x| self.def_of(x).stash_player);
                let playable = o.playable.is_some_and(|(q, until)| q == p && self.turn <= until);
                !priced
                    && (stashed
                        || (playable && self.lppa_maralen_allows(p, c))
                        || self.lpd_theater_playable(p, c)
                        || (self.lppc.chaos_game && self.lppc_exile_playable(p, c))
                        || ways())
            }
            Zone::Graveyard => {
                let own = o.owner == p
                    && (self.yawgmoth_now(p)
                        || self.graveyard_cast_permitted(p, c, self.spells_cast[p] == 0));
                !o.cast_free && (own || ways())
            }
            _ => false,
        }
    }

    /// Whether `p` may cast `c`, face down already here, as though it had flash.
    fn w4b97_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let colorless = |x| self.def_of(x).mana_ext.colorless_spells_flash && !self.lost_abilities(x);
        self.flash_all(p)
            || self.permanents(p).any(colorless)
            || self.colorless_or_artifact_flash(p, c)
            || (self.grpc.on && self.grpc_flash(c))
            || (self.lppb.g9.flash_seen && self.g9_flash(p, c))
    }

    /// Whether something forbids `p` to cast `c`, face down already here, from where it is.
    fn w4b97_locked(&self, p: PlayerId, c: ObjId) -> bool {
        let cast = Action::CastAlternative(c);
        self.cant_cast_now(p)
            || self.lppd_cant_cast_creatures(p)
            || self.even_locked(p)
            || self.lpx_mv_locked(p, 0)
            || self.cast_zone_blocked(p, self.obj(c).zone)
            || self.lppb_offer_locked(p, &cast)
            || self.creature_walker_spell_locked(c)
            || self.lppd_jailer_blocks_cast(c)
            || (self.grpc.on && self.grpc_cast_locked(p, cast))
    }
}
