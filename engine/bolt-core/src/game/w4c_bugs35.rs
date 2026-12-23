//! Push 4, lane bugs35: rules fixes. A spell cast from a graveyard (or exile) with another card's
//! permission has its own additional costs too (CR 118.8, 601.2b, 601.2f): Muldrotha, Karador, Kess,
//! Yawgmoth's Will, Rivaz, Serra Paragon, The Tomb of Aclazotz, Dawnhand Dissident, Underworld Breach.
//! How they are asked for and paid is lane bugs' (`w4bugs_extra_ways`, `w4bugs_cast_with_extras`).
use super::*;

/// `Permission::tag` for Underworld Breach's escape, which has an action of its own.
pub(super) const BREACH_ESCAPE: u8 = 255;

/// A spell being cast with a permission: from its action until it's on the stack.
#[derive(Clone, Copy, Debug)]
pub struct Permission {
    card: ObjId,
    /// Its zone-change count before the cast.
    zcc: u32,
    /// `Action::CastFromGraveyardAs`'s second number, or `BREACH_ESCAPE`.
    tag: u8,
}

/// Lane bugs35's own state.
#[derive(Clone, Debug, Default)]
pub struct W4Bugs35State {
    pub using: Option<Permission>,
}

impl Game {
    /// Whether `p` could pay for `c`, cast for its mana cost with a permission, and for its
    /// additional costs as well.
    pub(super) fn w4b35_affordable(&self, p: PlayerId, c: ObjId) -> bool {
        let base = CastMode::default();
        if self.w4b35_asks(p, c) {
            !self.w4bugs_extra_ways(p, c, base).is_empty()
        } else {
            self.mode_affordable(p, c, base)
        }
    }

    /// `w4b35_affordable` with Underworld Breach's escape, which exiles `n` other cards first: a
    /// forage from the graveyard needs three more.
    pub(super) fn w4b35_escape_affordable(&self, p: PlayerId, c: ObjId, n: u8) -> bool {
        if !self.w4b35_asks(p, c) {
            return self.mode_affordable(p, c, CastMode::default());
        }
        let others = self.players[p].graveyard.iter().filter(|&&x| x != c).count();
        let from_graveyard = |m: &CastMode| m.extra.is_some_and(|x| self.obj(x).zone == Zone::Graveyard);
        self.w4bugs_extra_ways(p, c, CastMode::default())
            .iter()
            .any(|m| !from_graveyard(m) || others >= n as usize + 3)
    }

    /// Whether `c` has additional costs to ask about. A modal spell's actions name its own, and an
    /// {X} spell's X isn't chosen with these permissions.
    fn w4b35_asks(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        let reshape = matches!(d.extra_cost, Some(ExtraCost::LpPaSacrificeArtifactX));
        d.modes.is_empty() && (d.cost.x == 0 || reshape) && self.w4bugs_has_extras(p, c)
    }

    /// `c` is cast as `base` with the permission `tag`: its additional costs are asked for, then paid.
    pub(super) fn w4b35_cast(&mut self, p: PlayerId, c: ObjId, tag: u8, base: CastMode) {
        self.w4b35.using = Some(Permission {
            card: c,
            zcc: self.obj(c).zcc,
            tag,
        });
        if self.w4b35_asks(p, c) && !self.w4bugs_extra_ways(p, c, base).is_empty() {
            self.w4bugs_cast_with_extras(p, c, base);
        } else {
            self.cast(p, c, base);
        }
    }

    /// Whether `c` is being cast with a permission that has been used already: that isn't undone.
    pub(super) fn w4b35_committed(&self, c: ObjId) -> bool {
        self.w4b35
            .using
            .is_some_and(|u| u.card == c && u.zcc == self.obj(c).zcc)
    }

    /// `c` is on the stack: what the permission it was cast with gives it.
    pub(super) fn w4b35_cast_begun(&mut self, p: PlayerId, c: ObjId) {
        let Some(u) = self.w4b35.using.take() else {
            return;
        };
        let zcc = self.obj(c).zcc;
        if u.card != c || u.zcc + 1 != zcc {
            return;
        }
        match u.tag {
            TOMB_CAST => self.obj_mut(c).enters_with_finality = true, // The Tomb of Aclazotz
            RIVAZ_CAST => self.lppa_rivaz_note(p, c),                 // Rivaz of the Claw
            _ => {}
        }
    }

    /// The permanent `extra` named for a spell's additional cost, if it's sacrificed for its own mana
    /// (a Treasure). Mana abilities come before costs (CR 601.2g, 601.2h), so one that made mana is
    /// gone and can't be sacrificed for the cost: one sacrificed for the cost makes none.
    pub(super) fn w4b35_treasure_named(&self, extra: Option<ObjId>) -> Option<ObjId> {
        extra.filter(|&x| self.obj(x).zone == Zone::Battlefield && self.sacs_for_mana(x))
    }
}
