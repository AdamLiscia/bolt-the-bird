//! Core push 3, lane I: beam me up. "Beam me up [cost]" means "You may cast this card from your
//! graveyard for [cost] if you also return a creature you control to its owner's hand. Then exile
//! this spell."
//!
//! How a cast goes: `Action::CastFromGraveyardAs(card, BEAM_CAST)` (the printed cost) or
//! `(card, BEAM_SCOTTY_CAST)` (Scotty, Miracle Worker: the spell's own mana cost) is offered from
//! the graveyard while some creature could be returned for it. The player names the creature
//! (`Decision::W3cIBeamCreature`), then, when the spell can be cast in more than one way (a mode, an
//! X, a kicker, an additional cost, a half), which way (`Decision::W3cIBeamWay`, answered with the
//! cast actions a hand offers). From there it is an ordinary cast: targets, then the cost, taxes and
//! reductions included, and the creature goes to its owner's hand as the rest of the cost is paid.
//! The spell is exiled whenever it leaves the stack.
//!
//! Cards set [`W3cIExt`] (`ZonesExt::w3c_i`). `W3cIState::on` says a card with a piece of it is in
//! this game: every hook in game.rs is behind it.

use super::{s16, CastMode, Decision, Game, LpPbWhy, ObjId, PlayerId, Step, Zone, OMEN_MODE};
use crate::card::{Behold, CardDef, ExtraCost};
use crate::mana::ManaCost;
use crate::{Action, Keywords};

/// `Action::CastFromGraveyardAs(card, BEAM_CAST)`: beam me up for the cost printed on the card.
pub const BEAM_CAST: u8 = 24;
/// `Action::CastFromGraveyardAs(card, BEAM_SCOTTY_CAST)`: beam me up for the spell's mana cost, which
/// Scotty, Miracle Worker gives each card in your graveyard during your main phase.
pub const BEAM_SCOTTY_CAST: u8 = 25;

/// A card's beam me up pieces (`ZonesExt::w3c_i`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cIExt {
    /// "Beam me up [cost]", printed on an instant or sorcery.
    pub beam: Option<ManaCost>,
    /// "During your main phase, each card in your graveyard has beam me up. The beam me up cost is
    /// equal to that spell's mana cost. [This] can't be beamed up to cast a spell this way."
    /// (Scotty, Miracle Worker)
    pub grants_beam: bool,
    /// An Aura: "Enchanted permanent can't be beamed up." (Marooned)
    pub cant_beam_enchanted: bool,
}

/// A beam me up cast that has begun and isn't paid yet.
#[derive(Clone, Copy, Debug)]
pub struct BeamCast {
    player: PlayerId,
    card: ObjId,
    /// The card's zone-change count in the graveyard; it's one more on the stack.
    zcc: u32,
    /// The creature to return and its zone-change count, once it's chosen.
    creature: Option<(ObjId, u32)>,
    /// Cast for its mana cost, with Scotty's grant.
    granted: bool,
}

/// Beam me up's state in the game.
#[derive(Clone, Debug, Default)]
pub struct W3cIState {
    /// A card with a [`W3cIExt`] is or was in this game. Never cleared.
    pub on: bool,
    /// The cast in progress; None whenever a player has priority.
    cast: Option<BeamCast>,
    /// The spells cast with beam me up (and their zone-change count on the stack), exiled as they
    /// leave it.
    beamed: Vec<(ObjId, u32)>,
    /// `Game::cast_snapshot` from before the cast, kept over `Decision::W3cIBeamWay`: its answers
    /// are cast actions, for which `Game::apply` takes a snapshot of its own.
    snapshot: Option<(Box<Game>, Action)>,
}

impl Game {
    /// `Game::note_def_gates`: turns the hooks on once a card with a beam me up piece is here.
    pub(super) fn w3ci_note_def(&mut self, def: usize) {
        let has = |d: &CardDef| d.zones.w3c_i != W3cIExt::default();
        let d = &self.defs[def];
        self.w3ci.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// The creatures `p` controls that can be beamed up (not one Marooned enchants).
    fn w3ci_creatures(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&x| !self.attached_aura_has(x, |d| d.zones.w3c_i.cant_beam_enchanted))
            .collect()
    }

    /// The permanents giving `p`'s graveyard beam me up now: each Scotty with its abilities, during
    /// `p`'s main phase (whatever is on the stack).
    fn w3ci_scotties(&self, p: PlayerId) -> Vec<ObjId> {
        if p != self.active || !matches!(self.step, Step::Main1 | Step::Main2) {
            return Vec::new();
        }
        self.permanents(p)
            .filter(|&x| self.def_of(x).zones.w3c_i.grants_beam && !self.lost_abilities(x))
            .collect()
    }

    /// The beam me up casts `p` can begin now, added to the priority actions.
    pub(super) fn w3ci_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        // Only instant and sorcery spells are cast this way, always from the graveyard.
        if self.cant_cast_now(p)
            || self.g9_cant_cast_noncreature(p)
            || self.cast_zone_blocked(p, Zone::Graveyard)
            || (self.lppb.lock_seen && self.lppb_spell_locked_as(p, false))
        {
            return;
        }
        let scotty = !self.w3ci_scotties(p).is_empty();
        let mut casts: Vec<(ObjId, bool)> = Vec::new();
        for &c in &self.players[p].graveyard {
            let d = self.def_of(c);
            if d.zones.w3c_i.beam.is_some() {
                casts.push((c, false));
            }
            let sorcery = |d: &CardDef| d.types.instant || d.types.sorcery;
            if scotty && (sorcery(d) || d.omen.is_some() || d.back.as_deref().is_some_and(sorcery)) {
                casts.push((c, true));
            }
        }
        if casts.is_empty() || self.w3ci_creatures(p).is_empty() {
            return;
        }
        let mut g = self.w3ci_probe();
        for (c, granted) in casts {
            if !g.w3ci_options(p, c, granted).is_empty() {
                let t = if granted { BEAM_SCOTTY_CAST } else { BEAM_CAST };
                v.push(Action::CastFromGraveyardAs(c, t));
            }
        }
    }

    /// A copy of the game to try casts on. Mayhem's permissions are dropped from it: a card cast for
    /// its beam me up cost isn't cast for its mayhem cost (CR 118.9a).
    fn w3ci_probe(&self) -> Game {
        let mut g = self.clone();
        g.lppb.mayhem.clear();
        g
    }

    /// Makes `card`'s beam me up cast by `p` the one in progress, with no creature chosen yet.
    fn w3ci_set(&mut self, p: PlayerId, card: ObjId, granted: bool) {
        self.w3ci.cast = Some(BeamCast {
            player: p,
            card,
            zcc: self.obj(card).zcc,
            creature: None,
            granted,
        });
    }

    /// Sets `x` as the creature the cast in progress returns.
    fn w3ci_reserve(&mut self, x: ObjId) {
        let zcc = self.obj(x).zcc;
        if let Some(b) = &mut self.w3ci.cast {
            b.creature = Some((x, zcc));
        }
    }

    /// The creatures `p` could return to cast `card` with beam me up now: those that leave a way to
    /// cast it. On a scratch copy (`w3ci_probe`).
    fn w3ci_options(&mut self, p: PlayerId, card: ObjId, granted: bool) -> Vec<ObjId> {
        if self.lppd_jailer_blocks_cast(card) {
            return Vec::new(); // Soulless Jailer (game/lp_pd.rs)
        }
        self.obj_mut(card).cast_free = false; // its cost is beam me up's
        self.w3ci_set(p, card, granted);
        if self.w3ci_ways().is_empty() {
            return Vec::new();
        }
        let d = self.def_of(card);
        // A creature that could itself pay for the spell can't both pay and be returned.
        let picky = d.extra_cost.is_some()
            || d.buyback_sacrifice.is_some()
            || d.zones.sacrifice_any_number_for_copies
            || d.back.is_some();
        let scotties = self.w3ci_scotties(p);
        let mut v = Vec::new();
        for x in self.w3ci_creatures(p) {
            // "Scotty can't be beamed up to cast a spell this way."
            if granted && !scotties.iter().any(|&s| s != x) {
                continue;
            }
            if picky || self.sacs_for_mana(x) {
                self.w3ci_reserve(x);
                if self.w3ci_ways().is_empty() {
                    continue;
                }
            }
            v.push(x);
        }
        v
    }

    /// The ways the cast in progress could go on: as from hand, for its beam me up cost, with a legal
    /// choice of targets and the mana for it.
    fn w3ci_ways(&self) -> Vec<Action> {
        let Some(b) = self.w3ci.cast else {
            return Vec::new();
        };
        let (p, c) = (b.player, b.card);
        let mut v = self.w3ci_front_ways(b);
        if !b.granted {
            return v;
        }
        // An Adventure, Omen or other spell half, itself an instant or sorcery.
        let d = self.def_of(c);
        if let Some(o) = d.omen.as_ref().filter(|_| !d.prepare.card && !d.zones.room) {
            let mode = CastMode {
                mode: Some(OMEN_MODE),
                ..CastMode::default()
            };
            let timing = o.instant
                || self.w3ci_sorcery_timing(p)
                || self.flash_all(p)
                || self
                    .permanents(p)
                    .any(|x| self.def_of(x).flash_sorceries_and_dragons);
            if timing
                && !self.lppd_prelate_forbids(c, 0)
                && self.trigger_can_target(&Game::casting(c, p), &o.spell)
                && self.mode_affordable(p, c, mode)
            {
                v.push(Action::CastOmen(c));
            }
        }
        // An instant or sorcery back face of a modal double-faced card (CR 712.11b).
        let back = d.modal_back
            && d.modes.is_empty()
            && !self.obj(c).transformed
            && d.back
                .as_ref()
                .is_some_and(|b| (b.types.instant || b.types.sorcery) && b.spell.is_some() && b.cost.x == 0);
        if back {
            let mut g = self.clone();
            g.obj_mut(c).transformed = true;
            if g.w3ci_front_ways(b).contains(&Action::Cast(c)) {
                v.push(Action::CastModal(c, 1));
            }
        }
        v
    }

    /// Whether `p` could cast a sorcery now.
    fn w3ci_sorcery_timing(&self, p: PlayerId) -> bool {
        p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty()
    }

    /// `w3ci_ways` for the card's face as it is, with the checks `Game::priority_actions` makes for a
    /// card in hand.
    fn w3ci_front_ways(&self, b: BeamCast) -> Vec<Action> {
        let (p, c) = (b.player, b.card);
        let def = self.def_of(c);
        let t = def.types;
        if !(t.instant || t.sorcery) || (def.spell.is_none() && def.modes.is_empty()) {
            return Vec::new();
        }
        let flash_sd = self
            .permanents(p)
            .any(|x| self.def_of(x).flash_sorceries_and_dragons);
        let colorless_flash = !def.colors.iter().any(|&k| k)
            && self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.colorless_spells_flash && !self.lost_abilities(x));
        let graves = def.lp_pd.flash_if_graveyard_mana_values;
        let normal_timing = self.w3ci_sorcery_timing(p)
            || self.flash_all(p)
            || colorless_flash
            || t.instant
            || def.keywords.has(Keywords::FLASH)
            || (flash_sd && t.sorcery)
            || (t.sorcery && self.s13_sorcery_flash(p))
            || self.colorless_or_artifact_flash(p, c)
            || self.lps_flash(p, c)
            || (self.grpc.on && (self.grpc11_flash(p, c) || self.grpc_flash(c)))
            || self.lppd_noncreature_flash(p)
            || (!self.lppa.watch.is_empty() && self.lppa_flash(p, c))
            || (self.lppd.seen2 & super::lp_pd::SEEN2_GANDALF != 0 && self.lppd_gandalf_flash(p, c))
            || (graves > 0 && self.lppd_graveyard_mana_values(p) >= graves)
            || (self.lppb.g9.flash_seen && self.g9_flash(p, c))
            || (self.grpd.on && self.grpd12_flash(p, c));
        // Molten Exhale: as though it had flash, only by beholding.
        let behold_flash = !normal_timing && def.behold == Behold::MayForFlash && self.can_behold(p, c);
        if !normal_timing && !behold_flash {
            return Vec::new();
        }
        let in_combat = matches!(
            self.step,
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstStrikeDamage
                | Step::CombatDamage
                | Step::EndCombat
        );
        let yours = p == self.active;
        let mv = def.cost.mana_value();
        if (def.cast_only_during_your_combat && !(yours && in_combat))
            || (def.lp_o.cast_only_during_opponents_combat && (yours || !in_combat))
            || (def.lp_pd.cast_only_during_combat && !in_combat)
            || (def.cast_only_during_your_end_step && !(yours && self.step == Step::End))
            || (self.grpd.on && def.gr_pd.cast_only_your_turn && !yours)
            || (def.cast_only_during_opponents_declare_blockers
                && (yours || self.step != Step::DeclareBlockers))
            || (mv.is_multiple_of(2) && self.even_locked(p))
            || self.legendary_sorcery_blocked(p, c)
        {
            return Vec::new();
        }
        // CR 601.2a: targets are chosen with the card out of the graveyard (Consuming Aberration).
        if let Some(a) = def.spell.as_ref().filter(|a| !a.targets.is_empty()) {
            if self.obj(c).zone == Zone::Graveyard && def.cost.x == 0 && def.kicked_spell.is_none() {
                let mut after = self.clone();
                after.move_to(c, Zone::Stack);
                if !after.trigger_can_target(&Game::casting(c, p), a) {
                    return Vec::new();
                }
            }
        }
        let life_pips = b.granted && self.w3ci_life_pips(c);
        // Force of Will and the like: exiling a card is an alternative cost, so not with this one.
        let pitches = def.pitch_not_your_turn.is_some()
            || def.mana_ext.pitch_with_life.is_some()
            || def.gr_pc.pitch_blue > 0
            || def.mana_ext.alt_sacrifice_nontoken_color.is_some();
        // The printed cost has no {X} here, so X is 0 (CR 107.3b).
        let x_zero = !b.granted && def.zones.w3c_i.beam.is_none_or(|k| k.x == 0);
        let exiles_beheld = matches!(def.extra_cost, Some(ExtraCost::LpPaBeholdAndExile(_)));
        let mut v = Vec::new();
        for (a, mode) in self.s16_with_conspire(p, c, self.cast_modes_base(p, c, false)) {
            // Only one alternative cost (CR 118.9a). Paying Phyrexian mana with life isn't one.
            if mode.alt && !(life_pips && a == Action::CastAlternative(c)) {
                continue;
            }
            if (pitches && mode.extra.is_some())
                || (behold_flash && !mode.kicked)
                || (x_zero && def.cost.x > 0 && mode.x > 0)
                || (exiles_beheld && mode.extra.is_some() && mode.extra == b.creature.map(|e| e.0))
            {
                continue;
            }
            if self.lpx_mv_locked(p, mv + mode.x as u32 * def.cost.x as u32)
                || self.lppd_prelate_forbids(c, mode.x)
                || (def.mana_ext.cast_only_from_single_color_pool && !self.single_color_pool_pays(p, c, mode))
            {
                continue;
            }
            if self.mode_can_target(p, c, mode) && self.mode_affordable(p, c, mode) && !v.contains(&a) {
                v.push(a);
            }
        }
        v
    }

    /// Whether `CastAlternative(c)` means its Phyrexian mana is paid with life, not another cost.
    fn w3ci_life_pips(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        let m = &d.mana_ext;
        Game::phyrexian_pips(d) > 0
            && d.alt_cost.is_none()
            && d.lp_pb.sneak.is_none()
            && d.lp_pb.mayhem.is_none()
            && d.lp_ns.miracle.is_none()
            && m.alt_cost_ext.is_none()
            && m.escape.is_none()
            && m.madness.is_none()
            && m.cleave.is_none()
            && m.freerunning.is_none()
    }

    /// `Action::CastFromGraveyardAs(c, BEAM_CAST | BEAM_SCOTTY_CAST)`: the player names the creature
    /// to return first.
    pub(super) fn w3ci_begin(&mut self, p: PlayerId, c: ObjId, granted: bool) {
        let options = self.w3ci_probe().w3ci_options(p, c, granted);
        self.obj_mut(c).conduit_turn = 0; // not cast with Conduit of Worlds
        self.w3ci_set(p, c, granted);
        self.ask(p, Decision::W3cIBeamCreature { card: c, options });
    }

    /// Answers this lane's decisions. True when `d` was one of them (or a spell cast with beam me up
    /// is being put into a library, which exiles it), and is done.
    pub(super) fn w3ci_decide(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        match (d, a) {
            (Decision::W3cIBeamCreature { card, .. }, Action::Pick(x)) => {
                let card = *card;
                self.w3ci_reserve(x);
                let mut g = self.w3ci_probe();
                g.obj_mut(card).cast_free = false;
                let ways = g.w3ci_ways();
                if let [way] = ways[..] {
                    self.w3ci_cast(p, card, way);
                } else {
                    self.w3ci.snapshot = self.cast_snapshot.take();
                    self.ask(
                        p,
                        Decision::W3cIBeamWay {
                            card,
                            creature: x,
                            ways,
                        },
                    );
                }
                true
            }
            (Decision::W3cIBeamWay { card, .. }, way) => {
                if let Some(s) = self.w3ci.snapshot.take() {
                    self.cast_snapshot = Some(s); // an unpayable cast rolls back to its beginning
                }
                self.w3ci_cast(p, *card, way);
                true
            }
            (Decision::Tuck { card }, _) if self.w3ci_beamed(*card) => {
                self.move_to(*card, Zone::Exile); // never on top or on the bottom
                if self.decision.is_none() {
                    self.continue_resolving();
                }
                true
            }
            _ => false,
        }
    }

    /// Casts `c`, whose beam me up cast is in progress, the way `way` says: what `Game::apply` does
    /// with that action for a card in hand.
    fn w3ci_cast(&mut self, p: PlayerId, c: ObjId, way: Action) {
        let d = self.def_of(c);
        let x_cost = d.cost.x > 0;
        let discards = match d.extra_cost {
            Some(ExtraCost::DiscardCards(n)) => n,
            _ => 0,
        };
        let plain = CastMode::default();
        match way {
            Action::Cast(_) | Action::CastKicked(_) if discards > 0 => {
                let d = Decision::DiscardCardsForCost {
                    card: c,
                    chosen: Vec::new(),
                    need: discards,
                    kicked: way == Action::CastKicked(c),
                };
                self.ask(p, d);
            }
            Action::Cast(_) if self.lppb_asks_assist(p, c) => {
                let d = Decision::LpPbAsk {
                    source: c,
                    player: p,
                    why: LpPbWhy::AssistWho,
                };
                self.ask(p, d);
            }
            Action::Cast(_) => self.cast(p, c, plain),
            Action::CastKicked(_) => self.cast(
                p,
                c,
                CastMode {
                    kicked: true,
                    ..plain
                },
            ),
            Action::CastAlternative(_) => self.cast(p, c, CastMode { alt: true, ..plain }),
            Action::CastWith(_, x) if d.zones.sacrifice_any_number_for_copies => {
                self.lpw_sacrifice_more(p, c, vec![x]); // Plumb the Forbidden
            }
            Action::CastWith(_, x) if self.s16_conspires(c) => {
                let d = Decision::PayWithObjects {
                    source: c,
                    cost: s16::ObjectsCost::Conspire,
                    chosen: vec![x],
                    need: 2,
                };
                self.ask(p, d);
            }
            Action::CastWith(_, x) => {
                let mode = CastMode {
                    kicked: matches!(
                        d.extra_cost,
                        Some(ExtraCost::LpPaKickerSacrificeCreature | ExtraCost::GrPdKickerTapVampire)
                    ),
                    mode: (d.mana_ext.blight_chooses_last_mode).then(|| (d.modes.len() - 1) as u8),
                    ..CastMode::with(x)
                };
                self.cast(p, c, mode);
            }
            Action::CastX(_, x) if x_cost && d.mana_ext.multikicker.is_some() => {
                let mode = CastMode { x, ..plain }; // Comet Storm: the kick count next
                self.kick_counts.retain(|e| e.0 != c);
                let max = self.max_kicks(p, c, mode);
                self.ask(p, Decision::ChooseKickCount { card: c, mode, max });
            }
            Action::CastX(_, x) if matches!(d.extra_cost, Some(ExtraCost::LpPaSacrificeArtifactX)) => {
                let d = Decision::PayWithObjects {
                    source: c,
                    cost: s16::ObjectsCost::LpPaSacrificeForX(x), // Reshape
                    chosen: Vec::new(),
                    need: 1,
                };
                self.ask(p, d);
            }
            Action::CastX(_, x) => self.cast(p, c, CastMode { x, ..plain }),
            Action::CastModal(_, 1) if d.modes.is_empty() => {
                self.obj_mut(c).transformed = true; // cast as its back face (CR 712.11b)
                self.cast(p, c, plain);
            }
            Action::CastModal(_, m) => {
                let mode = CastMode {
                    mode: Some(m),
                    ..plain
                };
                // The printed cost has no {X}: only a mana cost's is chosen (CR 107.3b).
                if x_cost && self.w3ci.cast.is_some_and(|b| b.granted) {
                    let max = self.cast_x_max(p);
                    self.ask(p, Decision::ChooseCastX { card: c, mode, max });
                } else {
                    self.cast(p, c, mode);
                }
            }
            Action::CastOmen(_) => {
                let mode = CastMode {
                    mode: Some(OMEN_MODE),
                    ..plain
                };
                self.cast_maybe_x(p, c, mode);
            }
            // `w3ci_ways` makes only the actions above; without one, nothing is cast.
            _ => self.give_priority(p),
        }
    }

    /// The cost `Game::spell_cost` starts from for `c`: its beam me up cost while it's being cast that
    /// way, before increases and reductions. None for every other spell.
    pub(super) fn w3ci_base_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        let zcc = self.obj(c).zcc;
        self.w3ci
            .cast
            .filter(|b| b.card == c && (zcc == b.zcc || zcc == b.zcc + 1))
            .filter(|_| !mode.alt) // Phyrexian mana paid with life is priced from the mana cost
            .and_then(|b| {
                let d = self.def_of(c);
                let cost = if !b.granted {
                    d.zones.w3c_i.beam?
                } else if mode.mode == Some(OMEN_MODE) {
                    d.omen.as_ref()?.cost
                } else {
                    d.subsystems.left_cost.unwrap_or(d.cost)
                };
                Some(cost.with_x(mode.x))
            })
    }

    /// Whether `x` is the creature a beam me up cast in progress will return: it can't be sacrificed
    /// for the same spell.
    pub(super) fn w3ci_reserved(&self, x: ObjId) -> bool {
        self.w3ci
            .cast
            .and_then(|b| b.creature)
            .is_some_and(|(r, z)| r == x && self.obj(x).zcc == z)
    }

    /// Whether `x` can't make mana for the cast in progress: it's the creature being returned, and
    /// making mana would sacrifice it. (One that only taps can do both.)
    pub(super) fn w3ci_no_mana(&self, x: ObjId) -> bool {
        self.w3ci_reserved(x) && self.sacs_for_mana(x)
    }

    /// As `card`'s costs are paid: returns the chosen creature to its owner's hand, and marks the spell
    /// to be exiled. True when the creature isn't there anymore, so the cast rolls back.
    pub(super) fn w3ci_pay(&mut self, card: ObjId) -> bool {
        let Some(b) = self.w3ci.cast.filter(|b| b.card == card) else {
            return false;
        };
        self.w3ci.cast = None;
        self.w3ci.snapshot = None;
        let creature = b.creature.filter(|&(x, z)| {
            let o = self.obj(x);
            o.zone == Zone::Battlefield && o.zcc == z && o.controller == b.player
        });
        match creature {
            Some((x, _)) => {
                if let Some(combat) = &mut self.combat {
                    combat.at_planeswalker.retain(|&(a, _)| a != x);
                }
                self.move_to(x, Zone::Hand);
            }
            None if self.cast_snapshot.is_some() => {
                self.pay_failed = Some("beam me up: the creature is gone".to_string());
                return true;
            }
            None => {}
        }
        let gone = |g: &Game, (c, z): (ObjId, u32)| g.obj(c).zcc != z || g.obj(c).zone != Zone::Stack;
        let mut beamed = std::mem::take(&mut self.w3ci.beamed);
        beamed.retain(|&e| !gone(self, e));
        beamed.push((card, self.obj(card).zcc));
        self.w3ci.beamed = beamed;
        false
    }

    /// Whether `id` is a spell on the stack cast with beam me up.
    fn w3ci_beamed(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Stack && self.w3ci.beamed.contains(&(id, o.zcc))
    }

    /// `Game::move_to`: "Then exile this spell." A spell cast with beam me up goes to exile from the
    /// stack wherever it was going: resolved, countered or without a legal target.
    pub(super) fn w3ci_exiled_instead(&self, id: ObjId, to: Zone) -> bool {
        !matches!(to, Zone::Stack | Zone::Battlefield) && self.w3ci_beamed(id)
    }

    /// A player gets priority: no cast is in progress (an additional cost was called off).
    pub(super) fn w3ci_no_cast(&mut self) {
        self.w3ci.cast = None;
        self.w3ci.snapshot = None;
    }
}
