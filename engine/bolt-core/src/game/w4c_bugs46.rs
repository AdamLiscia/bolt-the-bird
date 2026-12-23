//! Push 4, lane bugs46: a nonmodal {X} spell cast with another card's permission (the ones of
//! game/w4c_bugs35.rs) has its X chosen (CR 107.3a, 601.2b: `Decision::ChooseCastX`), then how its
//! additional costs are paid. Before, X was 0 and they weren't paid. Cast from hand, where the action
//! names X, it's asked for buyback or offspring next, if it has that and it can be paid.
use super::*;

impl Game {
    /// Whether `c` cast with a permission asks for X: a modal spell's X is asked for by its own action.
    pub(super) fn w4b46_chooses_x(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.cost.x > 0 && d.modes.is_empty()
    }

    /// The largest X to consider for `c`: as from hand (`cast_modes_base`), with convoke's
    /// creatures, blue cards to exile and the like.
    pub(super) fn w4b46_x_max(&self, p: PlayerId, c: ObjId) -> u8 {
        let max = self.cast_x_max(p) as usize
            + self.convoke_sources(p, None, PayFor::Spell(c)).len()
            + self.lpc_blue_discount_available(p, c) as usize;
        self.w3cd_x_max(p, c, max.min(30) as u8)
    }

    /// Whether `p` can cast `c` as `mode`, its X included, with the permission `tag`: the X is
    /// allowed, there are targets for it, and it can be paid for together with the additional costs.
    fn w4b46_x_ok(&self, p: PlayerId, c: ObjId, tag: u8, mode: CastMode) -> bool {
        let d = self.def_of(c);
        if (mode.x == 0 && d.zones.lpn_x_cant_be_zero) || self.lppd_prelate_forbids(c, mode.x) {
            return false;
        }
        // Serra Paragon: "with mana value 3 or less", which counts the X chosen (CR 202.3e).
        let value = d.cost.mana_value() + u32::from(d.cost.x) * u32::from(mode.x);
        if tag == PARAGON_CAST && value > 3 {
            return false;
        }
        if self.w4bugs_has_extras(p, c) {
            return !self.w4bugs_extra_ways(p, c, mode).is_empty();
        }
        self.mode_can_target(p, c, mode) && self.mode_affordable(p, c, mode)
    }

    /// Whether there is an X with which `p` can cast `c` with the permission `tag`.
    pub(super) fn w4b46_some_x(&self, p: PlayerId, c: ObjId, tag: u8) -> bool {
        (0..=self.w4b46_x_max(p, c)).any(|x| {
            let mode = CastMode {
                x,
                ..CastMode::default()
            };
            self.w4b46_x_ok(p, c, tag, mode)
        })
    }

    /// `x_castable` for the spell being cast with a permission; `None` if `c` isn't one that chooses X,
    /// or is cast as its other half (lane bugs45's window), whose cost isn't the card's.
    pub(super) fn w4b46_x_castable(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Option<bool> {
        let tag = self.w4b35_tag(c)?;
        let asks = mode.mode.is_none() && self.w4b46_chooses_x(c);
        asks.then(|| self.w4b46_x_ok(p, c, tag, mode))
    }

    /// Whether `c` has the targets it needs to be cast with a permission. An {X} spell's depend on X:
    /// `w4b46_x_ok` checks them.
    pub(super) fn w4b46_has_targets(&self, p: PlayerId, c: ObjId) -> bool {
        self.w4b46_chooses_x(c)
            || self
                .def_of(c)
                .spell
                .as_ref()
                .is_none_or(|a| self.trigger_can_target(&Game::casting(c, p), a))
    }

    /// Whether Sanctum Prelate forbids `c` cast with the permission `tag`: an {X} spell's action is
    /// there only if some X is allowed.
    pub(super) fn w4b46_prelate_forbids(&self, c: ObjId, tag: u8) -> bool {
        let asks = tag != DISTURB_CAST && (tag < W3CE_WAY || tag == w4c_bugs35::BREACH_ESCAPE);
        !(asks && self.w4b46_chooses_x(c)) && self.lppd_prelate_forbids(c, 0)
    }

    /// The {X} spell `c` cast as `base`, kicked: its buyback or offspring paid too. (`cast_modes_base`
    /// has only `Action::CastX` for one, which can't say so.)
    pub(super) fn w4b46_kicked_way(&self, p: PlayerId, c: ObjId, base: CastMode) -> Option<CastMode> {
        let d = self.def_of(c);
        if !self.w4b46_chooses_x(c) || base.alt || base.flashback || base.mode.is_some() {
            return None;
        }
        let kicker = (d.kicker.is_some() && !d.lp_pc.fuse) || self.offspring_cost(p, c).is_some();
        kicker.then_some(CastMode { kicked: true, ..base })
    }

    /// X was chosen for `c`, cast as `mode`: next its kicks or its additional costs, then the cast.
    pub(super) fn w4b46_x_chosen(&mut self, p: PlayerId, c: ObjId, mode: CastMode) {
        if !(self.w4b35_committed(c) && mode.mode.is_none() && self.w4b46_chooses_x(c)) {
            return self.w4b35_cast_asking_casualty(p, c, mode);
        }
        if self.def_of(c).mana_ext.multikicker.is_some() {
            // Comet Storm, as from hand.
            self.kick_counts.retain(|e| e.0 != c);
            let max = self.max_kicks(p, c, mode);
            return self.ask(p, Decision::ChooseKickCount { card: c, mode, max });
        }
        if self.w4bugs_has_extras(p, c) {
            return self.w4bugs_cast_with_extras(p, c, mode);
        }
        self.w4b35_cast_asking_casualty(p, c, mode)
    }
}
