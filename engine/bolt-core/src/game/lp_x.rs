//! Lane X, meld (CR 701.42, 712.4, 712.8g): Gisela, the Broken Blade and Bruna, the Fading Light
//! into Brisela, Voice of Nightmares; Titania, Voice of Gaea and Argoth, Sanctum of Nature into
//! Titania, Gaea Incarnate. Reached only by these cards' scripts (`Effect::LaneLpX`,
//! `Condition::LpXMeldReady`, `CardDef::lp_x`) and by the hooks below, each of which does nothing
//! while no melded permanent exists (`LpXState::melded` is empty), so no other card's behaviour
//! depends on them.
//!
//! A melded permanent is one object made of two cards. The engine keeps it as the "host" card's
//! object (the meld trigger's source, or the other card if only that one is a commander) with its
//! definition swapped for the meld result's; the other card waits in `Zone::Gone`, listed in
//! `Game::gone`, so nothing can see or move it. When the permanent leaves the battlefield the
//! host gets its own definition back and the other card is moved to the same zone (`move_to`'s
//! hook, `Game::lpx_left_battlefield`), each with its own replacement effects: a commander card goes
//! to the command zone and the other card where the permanent was going (CR 903.9, 712.4c).
//!
//! - Its mana value is the sum of its halves' (CR 712.8g): the meld result's script gives it that
//!   as generic mana cost (Brisela 11, Titania 3); it can't be cast (`LpXExt::meld_result`).
//! - Its triggered abilities on the stack keep resolving as the melded permanent's once it's left
//!   (`push_item` snapshots them, like a copy's); leave triggers it collected while leaving are
//!   dropped as the host turns back into its own card (as a copy's or a transformed card's).
//! - Put into a library, the other card joins it there at the next state-based check
//!   (`LpXState::library_follow`), beneath it: on top, on the bottom, or wherever the effect put it.
//! - Brisela's "Your opponents can't cast spells with mana value 3 or less." is
//!   `LpXExt::opponents_cant_cast_mv_at_most` (`Game::lpx_mv_locked`), checked where Void
//!   Winnower's lock is.
//! - Titania, Gaea Incarnate's activated ability is `LpXEffect::AwakenLandHaste`.

use super::*;
use crate::effect::LpXEffect;

/// One melded permanent: the host object on the battlefield, its own card's definition, and the
/// other card (in `Zone::Gone` meanwhile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Melded {
    pub host: ObjId,
    pub host_def: usize,
    pub other: ObjId,
}

/// Lane X's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpXState {
    /// The melded permanents (CR 712.4); empty in almost every game, which every hook checks first.
    pub melded: Vec<Melded>,
    /// Melded permanents put into a library, waiting for their other card: (host, the host's zcc
    /// in the library, other card). The other card is placed next to the host once the effect that
    /// moved it is done (top, bottom or wherever it put the host), at the next state-based check.
    pub library_follow: Vec<(ObjId, u32, ObjId)>,
}

impl Game {
    pub(super) fn lpx_effect(&mut self, item: &StackItem, legal: &[bool], e: LpXEffect) {
        let p = item.controller;
        match e {
            LpXEffect::Meld {
                partner,
                partner_land,
                into,
            } => {
                let src = item.source;
                if !self.still_same_source(item) || !self.lpx_owns_and_controls(p, src) {
                    return;
                }
                if let Some(other) = self.lpx_meld_partner(p, src, partner, partner_land) {
                    self.lpx_meld(p, src, other, into);
                }
            }
            LpXEffect::AwakenLandHaste { slot, counters } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Battlefield {
                    return;
                }
                self.add_counters(id, counters);
                let o = self.obj_mut(id);
                o.animated = Some((0, 0));
                o.granted = o.granted.with(Keywords::HASTE);
                if !o.extra_subtypes.contains(&"Elemental") {
                    o.extra_subtypes.push("Elemental");
                }
            }
        }
    }

    /// `p` both owns and controls `x`, a permanent on the battlefield.
    fn lpx_owns_and_controls(&self, p: PlayerId, x: ObjId) -> bool {
        let o = self.obj(x);
        o.zone == Zone::Battlefield && o.owner == p && o.controller == p && self.battlefield.contains(&x)
    }

    /// A creature (or land, with `land`) named `name` other than `src` that `p` owns and controls.
    fn lpx_meld_partner(&self, p: PlayerId, src: ObjId, name: &str, land: bool) -> Option<ObjId> {
        self.permanents(p).find(|&x| {
            let t = self.types_of(x);
            x != src
                && self.obj(x).owner == p
                && self.name_of(x) == name
                && if land { t.land } else { t.creature }
        })
    }

    /// `Condition::LpXMeldReady`: at least `graveyard_lands` land cards in `p`'s graveyard, and `p`
    /// owns and controls both `src` and its meld partner.
    pub(super) fn lpx_meld_ready(
        &self,
        p: PlayerId,
        src: ObjId,
        partner: &str,
        partner_land: bool,
        graveyard_lands: u8,
    ) -> bool {
        let lands = self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.def_of(c).types.land)
            .count();
        lands >= graveyard_lands as usize
            && self.lpx_owns_and_controls(p, src)
            && self.lpx_meld_partner(p, src, partner, partner_land).is_some()
    }

    /// "Exile them, then meld them into `into`" (CR 701.42): both cards are exiled; if both are
    /// (a commander may have gone to the command zone instead), they become one permanent under
    /// `p`'s control, with `into`'s characteristics. A pool without `into` melds nothing.
    pub(super) fn lpx_meld(&mut self, p: PlayerId, a: ObjId, b: ObjId, into: &str) {
        let Some(def) = self.defs.iter().position(|d| d.name == into) else {
            return;
        };
        self.move_to(a, Zone::Exile);
        self.move_to(b, Zone::Exile);
        if self.obj(a).zone != Zone::Exile || self.obj(b).zone != Zone::Exile {
            return; // CR 701.42c: the one that was exiled stays there
        }
        // The commander card is the host, so the melded permanent is a commander (CR 903.3).
        let (host, other) = if self.is_commander(b) && !self.is_commander(a) {
            (b, a)
        } else {
            (a, b)
        };
        self.exile.retain(|&x| x != other);
        self.gone.push(other);
        let o = self.obj_mut(other);
        o.zone = Zone::Gone;
        o.zcc += 1;
        o.commander_choice_pending = false;
        o.playable = None;
        let host_def = self.obj(host).def;
        self.note_def_gates(def); // the lanes' O(1) gates
        let o = self.obj_mut(host);
        o.commander_choice_pending = false;
        o.def = def;
        self.lpx.melded.push(Melded {
            host,
            host_def,
            other,
        });
        self.move_to_under(host, p);
        if self.obj(host).zone != Zone::Battlefield {
            // It didn't enter (Containment Priest exiled it instead): two cards where it is.
            let z = self.obj(host).zone;
            self.lpx_split(host, z);
        }
    }

    /// Whether `id` is a melded permanent.
    pub(super) fn lpx_is_melded(&self, id: ObjId) -> bool {
        !self.lpx.melded.is_empty() && self.lpx.melded.iter().any(|m| m.host == id)
    }

    /// `move_to`'s hook: `id` just left the battlefield; if it was a melded permanent, it's its own
    /// card again, and its other card follows it to `to`.
    pub(super) fn lpx_left_battlefield(&mut self, id: ObjId, to: Zone) {
        if !self.lpx_is_melded(id) {
            return;
        }
        // Lane p1's waiting triggers have their abilities kept, so they stay (game/w4c_p1.rs).
        let w4cp1 = self.w4cp1_melded(id);
        // Leave triggers collected from the meld result would point at the card's own abilities.
        self.triggered
            .retain(|t| !(t.source == id && matches!(t.kind, StackKind::Trigger(_))));
        self.triggered.extend(w4cp1);
        self.lpx_split(id, to);
    }

    /// The melded permanent `host` is two cards again: its own definition back, the other card
    /// moved to `to` (with its own replacements, CR 903.9).
    fn lpx_split(&mut self, host: ObjId, to: Zone) {
        let Some(i) = self.lpx.melded.iter().position(|m| m.host == host) else {
            return;
        };
        let m = self.lpx.melded.remove(i);
        self.obj_mut(host).def = m.host_def;
        let to = if matches!(to, Zone::Gone | Zone::Stack | Zone::Battlefield) {
            Zone::Exile // never: a permanent goes to one of the other zones
        } else {
            to
        };
        if to == Zone::Library {
            // Effects reorder the library after `move_to` (to the bottom: Condemn): the other card
            // joins the host once they're done (`lpx_library_follow`).
            let zcc = self.obj(host).zcc;
            self.lpx.library_follow.push((host, zcc, m.other));
            return;
        }
        self.move_to(m.other, to);
        if self.obj(m.other).zone == Zone::Graveyard {
            self.obj_mut(m.other).graveyard_from_battlefield = true;
        }
    }

    /// `state_based_actions`' hook: each melded permanent's other card put into a library goes just
    /// beneath its host card there (both on top, both on the bottom), or on top if the host has
    /// moved on since.
    pub(super) fn lpx_library_follow(&mut self) {
        for (host, zcc, other) in std::mem::take(&mut self.lpx.library_follow) {
            self.move_to(other, Zone::Library);
            let h = self.obj(host);
            let owner = self.obj(other).owner;
            if self.obj(other).zone != Zone::Library
                || h.zone != Zone::Library
                || h.zcc != zcc
                || h.owner != owner
            {
                continue;
            }
            let lib = &mut self.players[owner].library;
            lib.retain(|&x| x != other);
            if let Some(i) = lib.iter().position(|&x| x == host) {
                lib.insert(i, other);
            }
        }
    }

    /// Brisela: whether `p`'s opponent controls a permanent saying "Your opponents can't cast
    /// spells with mana value N or less" with `mv` at most N.
    pub(super) fn lpx_mv_locked(&self, p: PlayerId, mv: u32) -> bool {
        !self.lpx.melded.is_empty()
            && self.opponents_permanents(p).any(|x| {
                self.def_of(x)
                    .lp_x
                    .opponents_cant_cast_mv_at_most
                    .is_some_and(|n| mv <= n)
                    && !self.lost_abilities(x)
            })
    }
}
