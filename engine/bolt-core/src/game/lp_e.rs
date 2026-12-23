//! Lane E (Light-Paws, NL 160): three engine-wide rules, each reached only through these cards'
//! flags and state, so every other card plays as before.
//!
//! - Damage redirection (CR 614.1a, "is dealt to [X] instead"): Pariah
//!   (`ZonesExt::damage_to_you_to_enchanted`) and Saving Grace (`LpEEffect::
//!   RedirectToEnchantedThisTurn`, `LpEState::redirect_this_turn`). `deal_damage` and
//!   `combat_damage` replace the recipient first; the damage keeps its source, so lifelink,
//!   deathtouch, infect and prevention follow the new recipient, and combat damage redirected away
//!   from a player is no longer combat damage to a player (no commander damage, no "deals combat
//!   damage to a player" triggers). With the creature gone, nothing is redirected.
//! - Combat damage by toughness (CR 510.1a's exception): Solid Footing
//!   (`ZonesExt::vigilant_enchanted_assigns_by_toughness`), read by `combat_damage_amount`.
//! - Protection removes Auras and Equipment (CR 702.16d, state-based per CR 704.5m-n), except what
//!   a chosen-color protection Aura says it doesn't remove
//!   (`ZonesExt::enchanted_protection_from_chosen_color`): the Aura itself (Cho-Manno's Blessing,
//!   Flickering Ward, Ward of Lights), or your Auras and Equipment already attached when it began
//!   (Benevolent Blessing, remembered in `LpEState::spared`). Only those grants are set aside;
//!   any other protection still removes them.

use super::*;
use crate::card::ProtectionSpares;
use crate::effect::LpEEffect;

/// Lane E's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpEState {
    /// Saving Grace: (the player, the creature, its zcc, the turn): damage that would be dealt that
    /// turn to the player or a permanent they control is dealt to the creature instead.
    pub redirect_this_turn: Vec<(PlayerId, ObjId, u32, u32)>,
    /// Benevolent Blessing: (the Blessing, its zcc, an Aura or Equipment attached to the same
    /// permanent when the Blessing's protection began, its zcc).
    pub spared: Vec<(ObjId, u32, ObjId, u32)>,
}

impl Game {
    pub(super) fn lp_e_effect(&mut self, item: &StackItem, e: LpEEffect) {
        match e {
            LpEEffect::RedirectToEnchantedThisTurn => {
                let src = item.source;
                let o = self.obj(src);
                if o.zone != Zone::Battlefield {
                    return;
                }
                if let Some((c, z)) = o.attached_to {
                    if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == z {
                        let turn = self.turn;
                        self.lp_e.redirect_this_turn.retain(|r| r.3 == turn);
                        self.lp_e.redirect_this_turn.push((item.controller, c, z, turn));
                    }
                }
            }
        }
    }

    /// A creature that is still the same object on the battlefield.
    fn lp_e_live_creature(&self, c: ObjId, z: u32) -> bool {
        let o = self.obj(c);
        o.zone == Zone::Battlefield && o.zcc == z && self.types_of(c).creature
    }

    /// One redirection of damage that would be dealt to `target`, if any applies.
    fn lp_e_redirect_once(&self, target: Target) -> Option<Target> {
        if let Target::Player(p) = target {
            // Pariah: "All damage that would be dealt to you is dealt to enchanted creature instead."
            for &a in &self.battlefield {
                let o = self.obj(a);
                if o.controller != p
                    || !self.def_of(a).zones.damage_to_you_to_enchanted
                    || self.lost_abilities(a)
                {
                    continue;
                }
                if let Some((c, z)) = o.attached_to {
                    if self.lp_e_live_creature(c, z) {
                        return Some(Target::Object(c));
                    }
                }
            }
        }
        // Saving Grace: "to you and permanents you control".
        let (who, already) = match target {
            Target::Player(p) => (p, None),
            Target::Object(id) => {
                if self.obj(id).zone != Zone::Battlefield {
                    return None;
                }
                (self.obj(id).controller, Some(id))
            }
        };
        let turn = self.turn;
        self.lp_e
            .redirect_this_turn
            .iter()
            .find(|r| r.0 == who && r.3 == turn && Some(r.1) != already && self.lp_e_live_creature(r.1, r.2))
            .map(|r| Target::Object(r.1))
    }

    /// Where damage that would be dealt to `target` is dealt (CR 614.1a): `target` itself unless a
    /// redirection applies. Applied until none changes it (Pariah, then Saving Grace: at most two
    /// steps; the bound only guards against a loop).
    pub(super) fn lp_e_redirect(&self, target: Target) -> Target {
        if self.lp_e.redirect_this_turn.is_empty() && !matches!(target, Target::Player(_)) {
            return target; // the common case: no Saving Grace, and Pariah only covers players
        }
        let mut t = target;
        for _ in 0..3 {
            match self.lp_e_redirect_once(t) {
                Some(n) if n != t => t = n,
                _ => break,
            }
        }
        t
    }

    /// The combat damage creature `a` assigns (CR 510.1a): its power, or its toughness while Solid
    /// Footing enchants it and it has vigilance.
    pub(super) fn combat_damage_amount(&self, a: ObjId) -> i32 {
        if self.lppc_no_combat_damage(a) {
            return 0; // Woolly Razorback's ice (game/lp_pc.rs)
        }
        let zcc = self.obj(a).zcc;
        let by_toughness = self.battlefield.iter().any(|&x| {
            self.obj(x).attached_to == Some((a, zcc))
                && self.def_of(x).zones.vigilant_enchanted_assigns_by_toughness
                && !self.lost_abilities(x)
        }) && self.keywords(a).has(Keywords::VIGILANCE);
        let by_toughness = by_toughness || self.lpb_assigns_by_toughness(a); // Gauntlets of Light
        let by_toughness = by_toughness || (self.w4c_dmgmod.on && self.w4c_dmgmod_by_toughness(a)); // Felothar
        let by_toughness = by_toughness || (self.w4rs.on && self.w4rs2_by_toughness(a)); // Walking Bulwark
        if by_toughness {
            self.toughness(a)
        } else {
            self.power(a)
        }
    }

    /// Colors `id` has protection from through chosen-color protection Auras attached to it,
    /// leaving out the grants that don't remove `spare` (an Aura or Equipment on `id`).
    pub(super) fn lp_e_protection(&self, id: ObjId, spare: Option<ObjId>) -> [bool; 5] {
        let mut p = [false; 5];
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return p;
        }
        let zcc = o.zcc;
        for &x in &self.battlefield {
            let a = self.obj(x);
            if a.attached_to != Some((id, zcc)) {
                continue;
            }
            let Some(spares) = self.def_of(x).zones.enchanted_protection_from_chosen_color else {
                continue;
            };
            let Some(c) = a.chosen_color else { continue };
            if self.lost_abilities(x) {
                continue;
            }
            if let Some(s) = spare {
                let spared = match spares {
                    ProtectionSpares::ThisAura => s == x,
                    ProtectionSpares::YoursAlreadyAttached => {
                        let (xz, sz) = (a.zcc, self.obj(s).zcc);
                        self.obj(s).controller == a.controller
                            && self
                                .lp_e
                                .spared
                                .iter()
                                .any(|e| e.0 == x && e.1 == xz && e.2 == s && e.3 == sz)
                    }
                };
                if spared {
                    continue;
                }
            }
            p[c as usize] = true;
        }
        p
    }

    /// Benevolent Blessing: remembers what was attached to its permanent when its protection began
    /// (the first state-based check it's on the battlefield with a color), and forgets Blessings
    /// that left.
    pub(super) fn lp_e_note_spared(&mut self) {
        if !self.lp_e.spared.is_empty() {
            let spared = std::mem::take(&mut self.lp_e.spared);
            self.lp_e.spared = spared
                .into_iter()
                .filter(|e| self.obj(e.0).zone == Zone::Battlefield && self.obj(e.0).zcc == e.1)
                .collect();
        }
        let blessings: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                self.def_of(x).zones.enchanted_protection_from_chosen_color
                    == Some(ProtectionSpares::YoursAlreadyAttached)
                    && self.obj(x).chosen_color.is_some()
                    && self.obj(x).attached_to.is_some()
            })
            .collect();
        for x in blessings {
            let xz = self.obj(x).zcc;
            if self.lp_e.spared.iter().any(|e| e.0 == x && e.1 == xz) {
                continue;
            }
            let host = self.obj(x).attached_to;
            let on: Vec<(ObjId, u32)> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&a| self.obj(a).attached_to == host)
                .map(|a| (a, self.obj(a).zcc))
                .collect();
            // Itself included, so an entry always marks the Blessing as noted.
            for (a, az) in on {
                self.lp_e.spared.push((x, xz, a, az));
            }
        }
    }
}
