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
    pub(super) fn w4b35_affordable(&self, p: PlayerId, c: ObjId, tag: u8) -> bool {
        let base = CastMode::default();
        if self.w4b46_chooses_x(c) {
            return self.w4b46_some_x(p, c, tag); // game/w4c_bugs46.rs
        }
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
            return self.w4b35_affordable(p, c, BREACH_ESCAPE);
        }
        let others = self.players[p].graveyard.iter().filter(|&&x| x != c).count();
        let from_graveyard = |m: &CastMode| m.extra.is_some_and(|x| self.obj(x).zone == Zone::Graveyard);
        self.w4bugs_extra_ways(p, c, CastMode::default())
            .iter()
            .any(|m| !from_graveyard(m) || others >= n as usize + 3)
    }

    /// Whether `c` has additional costs to ask about at once. A modal spell's actions name its own, and
    /// an {X} spell's are asked for after X (game/w4c_bugs46.rs).
    fn w4b35_asks(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.modes.is_empty() && d.cost.x == 0 && self.w4bugs_has_extras(p, c)
    }

    /// `c` is cast as `base` with the permission `tag`: its additional costs are asked for, then paid.
    pub(super) fn w4b35_cast(&mut self, p: PlayerId, c: ObjId, tag: u8, base: CastMode) {
        self.w4b35.using = Some(Permission {
            card: c,
            zcc: self.obj(c).zcc,
            tag,
        });
        if self.w4b46_chooses_x(c) {
            let (card, mode, max) = (c, base, self.w4b46_x_max(p, c));
            return self.ask(p, Decision::ChooseCastX { card, mode, max });
        }
        if self.w4b35_asks(p, c) && !self.w4bugs_extra_ways(p, c, base).is_empty() {
            self.w4bugs_cast_with_extras(p, c, base);
        } else {
            self.cast(p, c, base);
        }
    }

    /// Whether `c` is being cast with a permission that has been used already: that isn't undone.
    pub(super) fn w4b35_committed(&self, c: ObjId) -> bool {
        self.w4b35_tag(c).is_some()
    }

    /// The `Permission::tag` `c` is being cast with.
    pub(super) fn w4b35_tag(&self, c: ObjId) -> Option<u8> {
        let using = self.w4b35.using?;
        (using.card == c && using.zcc == self.obj(c).zcc).then_some(using.tag)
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

    // -------------------------------------------- "X target ..." and multikicker's targets (CR 601.2c)

    /// How many different targets `item` could choose for `f`.
    fn w4b35_legal(&self, item: &StackItem, f: &Filter) -> usize {
        let all = self.candidates(f, item.controller);
        all.into_iter().filter(|&t| self.slot_ok(item, f, t)).count()
    }

    /// Whether there are X different targets for `item`, if its ability has exactly X.
    pub(super) fn w4b35_x_targets(&self, item: &StackItem, ability: &Ability) -> bool {
        let x = item.x as usize;
        match ability.targets.first() {
            Some(f) if ability.targets_exactly_x && x > 0 => {
                x <= ability.targets.len() && self.w4b35_legal(item, f) >= x
            }
            _ => true,
        }
    }

    /// `w4b35_x_targets` for the nonmodal spell `c` cast with this X.
    pub(super) fn w4b35_x_spell_targets(&self, p: PlayerId, c: ObjId, x: u8) -> bool {
        let item = StackItem {
            x,
            ..Game::casting(c, p)
        };
        let spell = self.def_of(c).spell.as_ref();
        spell.is_none_or(|a| self.w4b35_x_targets(&item, a))
    }

    /// The most times `c` can be kicked: "another target for each time" needs that many (Comet Storm).
    pub(super) fn w4b35_kick_limit(&self, p: PlayerId, c: ObjId, mode: CastMode) -> u8 {
        const MOST: usize = 30;
        let spell = self.def_of(c).spell.as_ref();
        let Some(a) = spell.filter(|a| a.targets_one_plus_kicks) else {
            return MOST as u8;
        };
        let item = StackItem {
            x: mode.x,
            ..Game::casting(c, p)
        };
        let legal = a.targets.first().map_or(0, |f| self.w4b35_legal(&item, f));
        legal.min(a.targets.len()).saturating_sub(1).min(MOST) as u8
    }

    // ------------------------------------------------------------ Silverquill's casualty (CR 702.153a)

    /// The ways to cast `c` as `base` that sacrifice a creature for the casualty Silverquill, the
    /// Disputant gives it. Lane PC's copy is made only for a spell cast for its mana cost.
    pub(super) fn w4b35_casualty_ways(&self, p: PlayerId, c: ObjId, base: CastMode) -> Vec<CastMode> {
        if !self.grpc.on || base.alt || base.flashback || base.extra.is_some() {
            return Vec::new();
        }
        let with = |(_, way): (Action, CastMode)| CastMode {
            extra: way.extra,
            ..base
        };
        self.grpc7_casualty_modes(p, c).into_iter().map(with).collect()
    }

    /// Casts `c`, whose X or mode is chosen, as `base`: if it has casualty from Silverquill, whether
    /// a creature is sacrificed for it is asked first (`Mode(0)`: no; `Mode(1)`, then the creature).
    /// So is an {X} spell's buyback or offspring (`Mode(2)`). With nothing to choose it's cast at once.
    pub(super) fn w4b35_cast_asking_casualty(&mut self, p: PlayerId, c: ObjId, base: CastMode) {
        let kicked = self.w4b46_kicked_way(p, c, base); // an {X} spell (game/w4c_bugs46.rs)
        if kicked.is_none() && self.w4b35_casualty_ways(p, c, base).is_empty() {
            return self.cast(p, c, base);
        }
        self.w4bugs.paying = Some((c, base));
        if self.w4bugs_extra_kinds(p).len() > 1 {
            return self.w4bugs_alt_ask(p, c, w4c_bugs::ASK_EXTRA);
        }
        self.w4bugs.paying = None;
        self.cast(p, c, base);
    }
}
