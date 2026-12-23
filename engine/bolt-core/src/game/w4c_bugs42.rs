//! Push 4 core, lane bugs42: a granted alternative cost isn't one of the card's own (CR 118.9a).
//!
//! `CastMode::alt` (and `StackItem::alt`) says that the card's *own* alternative cost was paid: the
//! spell is overloaded, evoked, dashed, face down, and so on. A spell cast for a cost another object
//! grants is cast with `alt` off, and its cost is known from here:
//! - **Lorehold's miracle {2}**: in its window (`Game::g5_miracle_cast`) the card is cast as it would
//!   be from the hand at any other time, additional costs and modes included (CR 118.9d, 601.2b), for
//!   {2} rather than its mana cost.
//! - **Web-slinging** (Amazing Spider-Man, game/gr_pd.rs) and **eight {E}** (Nissa, Worldsoul
//!   Speaker): [`W4cBugs42State::granted`], from the moment the player chose it.

use super::*;

/// Lane bugs42's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs42State {
    /// A scratch copy that lists a granted miracle's ways of casting (`w4b42_miracle_modes`).
    pub listing: bool,
    /// The card last cast for a granted cost, its zone-change count before the cast, and the cost.
    pub granted: Option<(ObjId, u32, W4cBugs42Cost)>,
    /// A scratch copy that prices this card for web-slinging (`grpd_web_actions`).
    pub web_price: Option<ObjId>,
}

/// An alternative cost another object grants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBugs42Cost {
    /// {G}{W}{U}, and a tapped creature returned (CR 702.188a).
    Web,
    /// The energy this permanent asks for.
    Energy(ObjId),
}

impl Game {
    // ---- Lorehold ----

    /// Whether `c` is being offered, or cast, for Lorehold's miracle {2}.
    pub(super) fn g5_miracle_cast(&self, c: ObjId) -> bool {
        self.lppb.g5.miracle_seen && self.lpns.miracle_casts.contains(&c) && {
            let d = self.def_of(c);
            d.lp_ns.miracle.is_none() && (d.types.instant || d.types.sorcery)
        }
    }

    /// The ways to cast it: those of casting it for its mana cost, but none for another alternative
    /// cost (CR 118.9a), and only with X 0 (CR 107.3b). The plain cast keeps the miracle's action,
    /// `Action::CastAlternative` (see `w4b42_miracle_action`).
    pub(super) fn w4b42_miracle_modes(&self, p: PlayerId, c: ObjId) -> Vec<(Action, CastMode)> {
        let mut g = self.clone();
        g.w4b42.listing = true;
        let d = self.def_of(c);
        if d.zones.no_mana_cost {
            g.obj_mut(c).cast_free = true; // {2} can be paid all the same (CR 118.6a)
        }
        // Redirect Lightning: its `alt` is the life of an additional cost.
        let life = d.gr_pc.life_or_generic.is_some();
        // An alternative cost whose objects the action names (Force of Will's kind).
        let pitch = d.pitch_not_your_turn.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.gr_pc.pitch_blue > 0
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some();
        let mut v = g.cast_modes_base(p, c, false);
        v.retain(|(a, m)| {
            (!m.alt || life) && !(d.cost.x > 0 && m.x > 0) && !(pitch && matches!(a, Action::CastWith(..)))
        });
        if v.is_empty() {
            return v; // something stops it from being cast
        }
        if let Some(o) = &d.omen {
            // A split card's right half; an aftermath half is cast only from a graveyard.
            if d.subsystems.split_card
                && !d.aftermath
                && self.trigger_can_target(&Game::casting(c, p), &o.spell)
            {
                let right = CastMode {
                    mode: Some(OMEN_MODE),
                    ..CastMode::default()
                };
                v.push((Action::CastOmen(c), right));
            }
        }
        if !life {
            for (a, _) in &mut v {
                if *a == Action::Cast(c) {
                    *a = Action::CastAlternative(c);
                }
            }
        }
        v
    }

    /// The miracle's plain cast, `Action::CastAlternative`, goes on as an ordinary cast.
    pub(super) fn w4b42_miracle_action(&self, action: Action) -> Action {
        match action {
            Action::CastAlternative(c)
                if self.g5_miracle_cast(c) && self.def_of(c).gr_pc.life_or_generic.is_none() =>
            {
                Action::Cast(c)
            }
            a => a,
        }
    }

    /// The biggest X `p` may choose for `c`: `max`, but 0 when no {X} is paid for (CR 107.3b).
    pub(super) fn w4b42_x_max(&self, c: ObjId, max: u8) -> u8 {
        if self.g5_miracle_cast(c) {
            0
        } else {
            max
        }
    }

    // ---- the granted costs ----

    /// `Game::spell_cost`'s base for a granted cost paid rather than the mana cost.
    pub(super) fn w4b42_granted_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        if self.g5_miracle_cast(c) && !mode.flashback {
            return Some(ManaCost {
                generic: 2,
                ..ManaCost::default()
            });
        }
        if mode.alt || mode.flashback {
            return None;
        }
        if self.w4b42.web_price == Some(c) {
            return Some(gr_pd::WEB_SLINGING);
        }
        self.w4b42_granted(c).map(|k| match k {
            W4cBugs42Cost::Web => gr_pd::WEB_SLINGING,
            W4cBugs42Cost::Energy(_) => ManaCost::default(),
        })
    }

    /// The granted cost `c` is being cast for: while the cast is made (no longer holding priority), then
    /// on the stack.
    pub(super) fn w4b42_granted(&self, c: ObjId) -> Option<W4cBugs42Cost> {
        let (_, zcc, cost) = self.w4b42.granted.filter(|e| e.0 == c)?;
        let o = self.obj(c);
        let now = if o.zone == Zone::Stack {
            o.zcc == zcc + 1
        } else {
            o.zcc == zcc && !matches!(self.pending, Pending::Priority(_) | Pending::FreeCast(_))
        };
        now.then_some(cost)
    }

    /// `p` casts `c` for `cost`.
    pub(super) fn w4b42_cast_for(&mut self, p: PlayerId, c: ObjId, cost: W4cBugs42Cost) {
        self.w4b42.granted = Some((c, self.obj(c).zcc, cost));
        self.pending = Pending::Decide(p); // casting it, no longer holding priority
        self.cast(p, c, CastMode::default());
    }

    /// Whether `mode` is the offer to pay Nissa's energy (`Action::CastWith` her).
    pub(super) fn w4b42_energy_offer(&self, mode: CastMode) -> bool {
        mode.alt
            && mode
                .extra
                .is_some_and(|x| self.def_of(x).permanents_for_energy > 0)
    }
}
