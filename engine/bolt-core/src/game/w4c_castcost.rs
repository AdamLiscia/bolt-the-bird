//! Cards push 4, core lane castcost: more extra and other costs of casting a spell, on top of lane
//! addcost (game/w4c_addcost.rs), whose hooks, questions and [`W4cAddcostState::on`] it shares. A
//! card's pieces are [`W4cCastcostExt`] (`ManaExt::w4c_addcost.castcost`):
//!
//! - `emerge` (CR 702.119): `Action::CastWith` naming the creature to sacrifice.
//! - `replicate` with an object for each time it's paid (CR 702.56): `Action::CastX(card, times)`.
//! - `escape_objects`: what an escape cost has besides mana and graveyard cards.
//! - `counters_less`: remove any number of +1/+1 counters from among creatures you control for a
//!   reduction each: `Action::CastX(card, counters)`, then each creature is picked.
//! - `flash_objects`: flash for objects on top of the other costs, as addcost's `flash_more`.
//! - `kickers`: "Kicker {A} and/or {B}" (CR 702.33b), asked as it's cast.
//! - `more_mana` (a permanent's): "As an additional cost to cast creature spells, you may pay any
//!   amount of mana", asked as each is cast.
//! - `overload_x`: an overload cost with {X}; X is asked as it's cast.
//! - `alt_if_destroyed`: the alternative cost's condition (Cobra Trap).
//! - [`W4cAddcostEffect::NextSpellForLife`]: the next spell this turn may be paid with life
//!   (CR 118.9), asked as it's cast when mana would do too.
//! - `squad`: a squad cost (CR 702.157) with objects in it, on top of `W3cFExt::squad`'s mana.
//! - `alt_objects`: the objects of the card's alternative cost ("Blitz—{2}{R}{R}, Discard a card").
//! - A permanent's `first_artifact_casualty`, `sagas_replicate` and `exile_conspire`: spells you cast
//!   have casualty (CR 702.153), replicate or conspire (CR 702.78), each asked about as it's cast.
//!   `first_historic_convoke`: convoke.
//! - A permanent's `zombies_for_zero`: {0} rather than a Zombie creature spell's mana cost, asked too.
//! - `exile_less`: as `counters_less`, exiling creature cards from your graveyard.
//! - `links_exiled`: the cards exiled for the spell's cost are "exiled with" the permanent.
//! - `sacrifice_discard_or_life`: "sacrifice a creature, discard a card, or pay N life":
//!   `Action::CastWith` naming the creature or the card, or `Action::Cast` for the life.
//! - `Activated::w4c_exile_x_graveyard`: "Exile X cards from your graveyard" in an ability's cost.
//!
//! A spell cast from a graveyard (or exile) with another card's permission, by an action that says
//! only which permission (Karador, Muldrotha, Underworld Breach), is asked first how its additional
//! costs of this lane and lane addcost are paid ([`W4cAddcostAsk::AdditionalCost`]; CR 601.2b).
//!
//! What is asked as a spell is cast comes before the objects and targets (CR 601.2b), and only
//! answers that leave the rest of the cost payable are offered.

use super::w4c_addcost::*;
use super::*;

/// A card's pieces of this lane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCastcostExt {
    pub emerge: Option<ManaCost>,
    pub replicate: Option<W4cPay>,
    pub escape_objects: Option<W4cObjects>,
    /// This much less for each +1/+1 counter removed.
    pub counters_less: u8,
    pub flash_objects: Option<W4cObjects>,
    pub kickers: Option<[ManaCost; 2]>,
    pub more_mana: bool,
    pub overload_x: bool,
    /// The alternative cost only "if a noncreature permanent under your control was destroyed this
    /// turn by a spell or ability an opponent controlled".
    pub alt_if_destroyed: bool,
    /// "Choose another target for each time this spell was kicked": no more kicks than targets.
    pub kicks_need_targets: bool,
    /// Each time the squad cost is paid, this many of these.
    pub squad: Option<(W4cPay, u8)>,
    pub alt_objects: Option<W4cObjects>,
    /// "The first nonlegendary artifact spell you cast each turn has casualty N."
    pub first_artifact_casualty: u8,
    /// "The first instant or sorcery spell you cast each turn has casualty N."
    pub first_instant_sorcery_casualty: u8,
    /// "Each Saga spell you cast has replicate. The replicate cost is equal to its mana cost."
    pub sagas_replicate: bool,
    /// "Each noncreature spell you cast from exile has conspire."
    pub exile_conspire: bool,
    /// "The first historic spell you cast each turn has convoke."
    pub first_historic_convoke: bool,
    /// "You may pay {0} rather than pay the mana cost for Zombie creature spells you cast."
    pub zombies_for_zero: bool,
    /// This much less for each creature card exiled from your graveyard.
    pub exile_less: u8,
    /// The cards its additional cost exiles are exiled with the permanent it becomes.
    pub links_exiled: bool,
    /// The life in "sacrifice a creature, discard a card, or pay N life".
    pub sacrifice_discard_or_life: i32,
}

/// What a player has been asked about the spell being cast, and answered.
#[derive(Clone, Debug)]
struct Steps {
    card: ObjId,
    /// How its additional costs are paid is settled: its action said so, or it was asked.
    way: bool,
    /// The other graveyard cards Underworld Breach's escape has still to exile.
    escape: usize,
    x_asked: bool,
    /// Life equal to its mana value rather than its mana cost.
    life: Option<bool>,
    /// {0} rather than its mana cost.
    zero: Option<bool>,
    /// The kickers paid: 1 the first, 2 the second.
    kicks: Option<u8>,
    more: Option<u8>,
    /// Times a granted replicate cost is paid.
    replicate: Option<u8>,
    /// The creatures sacrificed for granted casualty, one for each time.
    casualty: Vec<ObjId>,
    casualty_done: bool,
    /// The creatures tapped for granted conspire, two for each time.
    conspire: Vec<ObjId>,
    conspire_done: bool,
    /// Cast face down (CR 708.2).
    face_down: bool,
}

impl Steps {
    fn new(card: ObjId) -> Steps {
        Steps {
            card,
            way: false,
            escape: 0,
            x_asked: false,
            life: None,
            zero: None,
            kicks: None,
            more: None,
            replicate: None,
            casualty: Vec::new(),
            casualty_done: false,
            conspire: Vec::new(),
            conspire_done: false,
            face_down: false,
        }
    }
}

/// A question waiting for its answer.
#[derive(Clone, Debug)]
enum Asking {
    /// As a spell is cast.
    Step {
        card: ObjId,
        mode: CastMode,
        what: W4cAddcostAsk,
        options: Vec<Action>,
    },
    /// On resolution: "you may pay {X}", then a search for a card with this subtype.
    PayX { max: u8, subtype: &'static str },
    /// The graveyard cards an ability's cost exiles.
    Exile {
        id: ObjId,
        n: usize,
        x: u8,
        chosen: Vec<ObjId>,
    },
}

/// This lane's state (`W4cAddcostState::castcost`).
#[derive(Clone, Debug, Default)]
pub struct W4cCastcostState {
    steps: Option<Steps>,
    asking: Option<Asking>,
    /// The card (and its zone-change count) being cast by an action that doesn't say how its
    /// additional costs are paid.
    unsaid: Option<(ObjId, u32)>,
    /// (player, turn, the spells they had cast then): their next spell may be paid with life.
    next_for_life: Vec<(PlayerId, u32, u32)>,
    /// (player, turn) of a noncreature permanent of theirs an opponent's spell or ability destroyed.
    destroyed: Vec<(PlayerId, u32)>,
    /// (permanent, turn, whether it was a creature) of each that left the battlefield this turn, as
    /// it last existed there.
    left: Vec<(ObjId, u32, bool)>,
    /// The cards picked for the cost of the ability being activated.
    exiling: Option<(ObjId, Vec<ObjId>)>,
    /// (player, turn, whether it was historic, whether it was a nonlegendary artifact) of each spell
    /// cast this turn.
    cast: Vec<(PlayerId, u32, bool, bool, bool)>,
    /// The granted abilities paid for as this card was cast: replicate, casualty, conspire.
    granted: Option<(ObjId, [u8; 3])>,
    /// The spells those copy, as they were cast.
    copying: Vec<StackItem>,
}

/// The most mana or counters an answer names, as for {X} everywhere in the engine.
const MOST: u8 = 30;

fn ext(d: &crate::card::CardDef) -> &W4cCastcostExt {
    &d.mana_ext.w4c_addcost.castcost
}

impl Game {
    fn w4cc(&self) -> &W4cCastcostState {
        &self.w4ac.castcost
    }

    fn w4cc_steps(&self, c: ObjId) -> Option<&Steps> {
        self.w4cc().steps.as_ref().filter(|s| s.card == c)
    }

    /// A cast in progress was called off, or a new one begins.
    pub(super) fn w4cc_forget(&mut self) {
        self.w4ac.castcost.steps = None;
        self.w4ac.castcost.asking = None;
    }

    // ------------------------------------------------------------------ what a cast costs

    /// Whether `mode` casts `c` for its emerge cost.
    pub(super) fn w4cc_emerges(&self, c: ObjId, mode: CastMode) -> bool {
        ext(self.def_of(c)).emerge.is_some() && mode.extra.is_some() && !mode.flashback && !mode.alt
    }

    /// The objects of this lane's costs that the cast of `c` in `mode` has to pay with.
    pub(super) fn w4cc_due(&self, c: ObjId, mode: CastMode, flash: bool) -> Option<W4cObjects> {
        let (e, o) = (ext(self.def_of(c)), self.obj(c));
        if self.w3ce.on {
            let n = self.w3ce_way_sacrifice(c);
            if n > 0 {
                return Some(W4cObjects::new(W4cPay::Sacrifice(W4cPermanents::Creature), n));
            }
        }
        if self.w4cc_emerges(c, mode) {
            return Some(W4cObjects::new(W4cPay::Sacrifice(W4cPermanents::Creature), 1));
        }
        let from_graveyard = o.zone == Zone::Graveyard || (o.zone == Zone::Stack && o.graveyard_origin);
        if mode.alt && from_graveyard && self.def_of(c).mana_ext.escape.is_some() {
            return e.escape_objects;
        }
        if let (true, Some(x), false) = (e.sacrifice_discard_or_life > 0, mode.extra, mode.alt) {
            let pay = if self.obj(x).zone == Zone::Hand {
                W4cPay::Discard { land: false }
            } else {
                W4cPay::Sacrifice(W4cPermanents::Creature)
            };
            return Some(W4cObjects::new(pay, 1));
        }
        if mode.flashback {
            return None;
        }
        if let Some((pay, n)) = e.squad {
            return Some(W4cObjects::new(pay, n.saturating_mul(mode.x)));
        }
        if mode.alt {
            return e.alt_objects;
        }
        if flash && e.flash_objects.is_some() {
            return e.flash_objects;
        }
        if let Some(pay) = e.replicate {
            return Some(W4cObjects::x(pay));
        }
        if e.exile_less > 0 {
            return Some(W4cObjects::x(W4cPay::ExileCreatureFromGraveyard));
        }
        (e.counters_less > 0).then(|| W4cObjects::x(W4cPay::RemoveCounter))
    }

    /// Whether the spell being cast is paid for with life equal to its mana value.
    fn w4cc_for_life(&self, c: ObjId) -> bool {
        self.w4cc_steps(c).is_some_and(|s| s.life == Some(true))
    }

    /// Whether the spell being cast is paid for with life, or {0}, rather than its mana cost.
    pub(super) fn w4cc_not_for_mana(&self, c: ObjId) -> bool {
        self.w4cc_for_life(c) || self.w4cc_steps(c).is_some_and(|s| s.zero == Some(true))
    }

    /// The life the cast of `c` pays for this lane's costs.
    pub(super) fn w4cc_life(&self, c: ObjId, mode: CastMode) -> i32 {
        let instead = ext(self.def_of(c)).sacrifice_discard_or_life;
        let additional = if mode.extra.is_none() || mode.alt {
            instead
        } else {
            0
        };
        if !self.w4cc_for_life(c) {
            return additional;
        }
        let half = self
            .def_of(c)
            .omen
            .as_ref()
            .filter(|_| mode.mode == Some(OMEN_MODE));
        additional + half.map_or_else(|| self.w4ac_spell_mv(c), |h| h.cost.mana_value() as i32)
    }

    /// `cost` with this lane's costs in mana.
    pub(super) fn w4cc_cost(&self, c: ObjId, mode: CastMode, cost: ManaCost) -> ManaCost {
        let d = self.def_of(c);
        let e = ext(d);
        let mut cost = cost;
        if let (true, Some(x), Some(emerge)) = (self.w4cc_emerges(c, mode), mode.extra, e.emerge) {
            // CR 702.119a: reduced by generic mana equal to its mana value (none face down: CR 708.2).
            let mv = if self.obj(x).face_down {
                0
            } else {
                self.def_of(x).cost.mana_value()
            };
            cost = emerge;
            cost.generic = cost.generic.saturating_sub(mv.min(u8::MAX as u32) as u8);
        }
        if let (true, true, Some((alt, _))) = (e.overload_x, mode.alt, d.alt_cost) {
            cost = alt.with_x(mode.x);
        }
        if let Some(s) = self.w4cc_steps(c) {
            for (k, kicker) in e.kickers.iter().flatten().enumerate() {
                if s.kicks.unwrap_or(0) & (1 << k) != 0 {
                    cost = add_costs(&cost, kicker);
                }
            }
            cost.generic = cost.generic.saturating_add(s.more.unwrap_or(0));
            for _ in 0..s.replicate.unwrap_or(0) {
                cost = add_costs(&cost, &d.cost);
            }
        }
        cost
    }

    /// How much less `c` costs for the counters removed, or cards exiled, as it's cast.
    pub(super) fn w4cc_less(&self, c: ObjId, mode: CastMode) -> u32 {
        if mode.alt || mode.flashback || mode.mode == Some(OMEN_MODE) {
            return 0;
        }
        let e = ext(self.def_of(c));
        (e.counters_less + e.exile_less) as u32 * mode.x as u32
    }

    // ------------------------------------------------------------------ the next spell for life

    /// Whether `p` may pay life rather than the mana cost of `c`, cast in `mode`.
    fn w4cc_life_offered(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let given = (p, self.turn, self.spells_cast[p]);
        self.w4cc().next_for_life.contains(&given) && self.w4cc_alternative_fits(p, c, mode)
    }

    /// Whether `p` may pay {0} rather than the mana cost of `c`, cast in `mode` (Rooftop Storm).
    fn w4cc_zero_offered(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        self.w4cc_types(c, mode).creature
            && !self.w4cc_face_down(c, mode) // no subtypes (CR 708.2a)
            && self.has_subtype(c, "Zombie")
            && !self.w4cc_granters(p, |e| e.zombies_for_zero).is_empty()
            && self.w4cc_alternative_fits(p, c, mode)
    }

    /// Whether the cast of `c` in `mode` can take an alternative cost: not with another (CR 118.9a)
    /// nor for an X other than 0 (CR 107.3b).
    fn w4cc_alternative_fits(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        if self.obj(c).zone == Zone::Stack {
            return false;
        }
        let d = self.def_of(c);
        let pitched = mode.extra.is_some()
            && (d.pitch_not_your_turn.is_some()
                || d.mana_ext.pitch_with_life.is_some()
                || d.gr_pc.pitch_blue > 0
                || d.mana_ext.alt_sacrifice_nontoken_color.is_some());
        let half_x = mode.mode == Some(OMEN_MODE) && d.omen.as_ref().is_some_and(|o| o.cost.x > 0);
        !(mode.alt
            || mode.flashback
            || (mode.x > 0 && (d.cost.x > 0 || half_x))
            || self.obj(c).cast_free
            || pitched
            || self.w4cc_emerges(c, mode)
            || self.w4ac_other_cost(c, mode)
            || self.citadel_top(p, c)
            || self.lppc_airbend_cost(c).is_some()
            || (d.mana_ext.foretell.is_some() && self.foretold_cast(c))
            || self.lpdk_disturb_cost(c).is_some()
            || self.lpdk_granted_foretell_cost(c, mode.x).is_some()
            || self.w4cc_breach_escape(p, c)
            || (self.w3ce.on && self.w3ce_way_alternative(c)))
    }

    /// Whether `c` is cast from `p`'s graveyard for the escape Underworld Breach gives it: an
    /// alternative cost (CR 702.138a).
    fn w4cc_breach_escape(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        self.obj(c).zone == Zone::Graveyard
            && self.breach_exile_count(p) > 0
            && d.graveyard_cast_remove_counters == 0
            && !d.cast_from_graveyard_finality
            && self.breach_only(p, c)
    }

    /// Whether `mode` can be paid with `s` answered so far.
    fn w4cc_payable(&self, p: PlayerId, mode: CastMode, s: Steps) -> bool {
        let mut g = self.clone();
        let c = s.card;
        for &x in s.conspire.iter().chain(&s.casualty) {
            if s.conspire.contains(&x) || self.sacs_for_mana(x) {
                g.obj_mut(x).tapped = true; // it can't make mana for the spell too
            }
        }
        g.w4ac.castcost.steps = Some(s);
        g.mode_affordable(p, c, mode)
    }

    // ------------------------------------------------------------------ cast with a permission

    /// `action` is about to be done: whether it casts a card with a permission and says no more.
    pub(super) fn w4cc_note_action(&mut self, action: Action) {
        if !matches!(self.pending, Pending::Priority(_) | Pending::FreeCast(_)) {
            return; // an answer: the cast goes on
        }
        self.w4ac.castcost.unsaid = match action {
            Action::CastFromGraveyardAs(c, t) if t < W3CE_WAY && t != DISTURB_CAST => {
                Some((c, self.obj(c).zcc))
            }
            Action::CastFromGraveyard(c) => Some((c, self.obj(c).zcc)),
            _ => None,
        };
    }

    /// Whether `c` is being cast by such an action, or could be and by no other: where other casts
    /// of it are offered, each names what it pays with.
    fn w4cc_unsaid(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        let there =
            o.zone == Zone::Graveyard || (o.zone == Zone::Exile && self.dissident_cast_counters(p, c) > 0);
        self.w4cc().unsaid == Some((c, o.zcc))
            || (there
                && !o.cast_free
                && self.w3ce_way_of(c).is_none()
                && !self.graveyard_cast_permitted(p, c, self.spells_cast[p] == 0)
                && !self.casts_from_any_graveyard(p, c))
    }

    /// `mode`, with the additional costs of `c` paid as the answer `a` says.
    fn w4cc_paying(&self, c: ObjId, mode: CastMode, a: Action) -> CastMode {
        let additional = self.def_of(c).mana_ext.w4c_addcost.additional;
        match a {
            Action::Pick(x) => CastMode {
                extra: Some(x),
                kicked: matches!(additional, W4cAdditional::Kicker(_)),
                ..mode
            },
            Action::Amount(x) => CastMode { x, ..mode },
            _ => mode,
        }
    }

    /// The ways to pay the additional costs of `c`, cast in `mode` with a permission, that it has
    /// targets for, whether or not `p` can pay them. Empty: there's nothing to choose, now or ever.
    fn w4cc_ways(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Vec<(Action, CastMode)> {
        let settled =
            mode.alt || mode.flashback || mode.kicked || mode.extra.is_some() || mode.mode.is_some();
        if settled || self.obj(c).zone == Zone::Stack {
            return Vec::new();
        }
        let d = self.def_of(c);
        let mut pays = match d.mana_ext.w4c_addcost.additional {
            W4cAdditional::Or(o, _) | W4cAdditional::Kicker(o) | W4cAdditional::May(o) => vec![o.pay],
            _ => Vec::new(),
        };
        if ext(d).sacrifice_discard_or_life > 0 {
            pays.push(W4cPay::Sacrifice(W4cPermanents::Creature));
            pays.push(W4cPay::Discard { land: false });
        }
        let mut v: Vec<Action> = pays
            .into_iter()
            .flat_map(|pay| self.w4ac_objects(p, c, pay))
            .map(Action::Pick)
            .collect();
        if !v.is_empty() {
            v.insert(0, Action::No);
        } else if d.cost.x == 0 && mode.x == 0 {
            // (An {X} in its mana cost is another number, chosen on its own.)
            let most = self.w4cc_most_times(p, c);
            if most > 0 {
                v.extend((0..=most).map(Action::Amount));
            }
        }
        v.into_iter()
            .map(|a| (a, self.w4cc_paying(c, mode, a)))
            .filter(|(_, m)| self.w4ac_x_targets_ok(p, c, m.x) && self.mode_can_target(p, c, *m))
            .collect()
    }

    /// The most times a cost of `c` paid any number of times could be, for the objects there are.
    fn w4cc_most_times(&self, p: PlayerId, c: ObjId) -> u8 {
        let d = self.def_of(c);
        let own = &d.mana_ext.w4c_addcost;
        let (pay, each) = match (own.additional, ext(d).squad) {
            (W4cAdditional::Must(o), _) if o.count == W4cCount::X => (Some(o.pay), 1),
            (_, Some((pay, n))) => (Some(pay), n.max(1)),
            _ => (None, 1),
        };
        let times = if let Some(pay) = pay {
            self.w4ac_objects(p, c, pay).len() / each as usize
        } else if own.kicker_x {
            self.untapped_sources(p).len()
                + self.players[p].pool.len()
                + self.convoke_sources(p, None, PayFor::Spell(c)).len()
        } else {
            self.w4cc_times(p, c)
        };
        times.min(MOST as usize) as u8
    }

    /// Whether `p` can pay for `c` in one of `ways`, with `escape` other cards still to be exiled.
    fn w4cc_some_way(&self, p: PlayerId, c: ObjId, ways: &[(Action, CastMode)], escape: usize) -> bool {
        let known = self.w4cc_steps(c).cloned().unwrap_or_else(|| Steps::new(c));
        let s = Steps {
            way: true,
            escape,
            ..known
        };
        ways.iter().any(|(_, m)| self.w4cc_payable(p, *m, s.clone()))
    }

    /// The graveyard cards the escape Underworld Breach gives `card` has still to exile.
    pub(super) fn w4cc_escape_takes(&self, card: ObjId) -> usize {
        self.w4cc_steps(card).map_or(0, |s| s.escape)
    }

    /// Whether `c` can be paid for with Underworld Breach's `n` cards exiled too.
    pub(super) fn w4cc_breach_payable(&self, p: PlayerId, c: ObjId, n: u8) -> bool {
        let ways = self.w4cc_ways(p, c, CastMode::default());
        ways.is_empty() || self.w4cc_some_way(p, c, &ways, n as usize)
    }

    /// Whether Underworld Breach's escape of `card` can exile `x` next, after `chosen`, and leave
    /// what the spell's own costs need.
    pub(super) fn w4cc_breach_can_exile(
        &self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        chosen: &[ObjId],
        x: ObjId,
    ) -> bool {
        if self.def_of(card).cost.x > 0 || self.w4cc_ways(p, card, mode).is_empty() {
            return true;
        }
        let left = (self.breach_exile_count(p) as usize).saturating_sub(chosen.len() + 1);
        let mut g = self.clone();
        g.players[p].graveyard.retain(|c| *c != x && !chosen.contains(c));
        let ways = g.w4cc_ways(p, card, mode);
        if ways.is_empty() {
            return g.mode_affordable(p, card, mode); // only the plain way is left
        }
        g.w4cc_some_way(p, card, &ways, left)
    }

    /// `mode_affordable` while the next spell may be paid with life; `None` when it's not up to that.
    pub(super) fn w4cc_affordable(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Option<bool> {
        if !self.w4cc_steps(c).is_some_and(|s| s.way) && self.w4cc_unsaid(p, c) {
            let ways = self.w4cc_ways(p, c, mode);
            if !ways.is_empty() {
                return Some(self.w4cc_some_way(p, c, &ways, 0));
            }
        }
        let noted = self.w4cc_steps(c).is_some_and(|s| s.face_down);
        if self.w4cc_face_down(c, mode) && !noted && self.w4cc_historic_convoke(p, c) {
            let s = self.w4cc_steps(c).cloned();
            let mut s = s.unwrap_or_else(|| Steps::new(c));
            s.face_down = true;
            return Some(self.w4cc_payable(p, mode, s));
        }
        let known = self.w4cc_steps(c).cloned().unwrap_or_else(|| Steps::new(c));
        let (zero, life) = (known.zero.unwrap_or(false), known.life.unwrap_or(false));
        let may_zero = known.zero.is_none() && !life && self.w4cc_zero_offered(p, c, mode);
        let may_life = known.life.is_none() && !zero && self.w4cc_life_offered(p, c, mode);
        if !may_zero && !may_life {
            return None;
        }
        let with = |zero, life| Steps {
            zero: Some(zero),
            life: Some(life),
            ..known.clone()
        };
        let ok = |s| self.w4cc_payable(p, mode, s);
        Some(
            ok(with(zero, life))
                || (may_zero && ok(with(true, false)))
                || (may_life && ok(with(false, true))),
        )
    }

    // ------------------------------------------------------------------ asked as it's cast

    fn w4cc_ask(&mut self, p: PlayerId, source: ObjId, ask: W4cAddcostAsk, asking: Asking) {
        self.w4ac.castcost.asking = Some(asking);
        self.w4ac_ask(p, source, ask);
    }

    /// As `card` begins to be cast in `mode`: asks the next of this lane's questions about it. True
    /// if it asked; the cast goes on with the answer.
    pub(super) fn w4cc_offer(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        let e = ext(self.def_of(card)).clone();
        let bestowed = mode.alt && self.def_of(card).mana_ext.bestow;
        let creature = self.def_of(card).types.creature && mode.mode != Some(OMEN_MODE) && !bestowed;
        let more = creature
            && self
                .permanents(p)
                .any(|x| ext(self.def_of(x)).more_mana && !self.lost_abilities(x));
        let known = self.w4ac.castcost.steps.take().filter(|s| s.card == card);
        let mut s = known.unwrap_or_else(|| Steps::new(card));
        s.face_down = self.w4cc_face_down(card, mode);
        if !s.way {
            s.way = true;
            let unsaid = self.w4cc().unsaid == Some((card, self.obj(card).zcc));
            let mut ways = if unsaid {
                self.w4cc_ways(p, card, mode)
            } else {
                Vec::new()
            };
            ways.retain(|(_, m)| self.w4cc_payable(p, *m, s.clone()));
            if ways.len() > 1 {
                self.w4ac.castcost.steps = Some(s);
                let options = ways.into_iter().map(|w| w.0).collect();
                return self.w4cc_step(p, card, mode, W4cAddcostAsk::AdditionalCost, options);
            }
            if let Some(&(_, only)) = ways.first().filter(|w| w.1 != mode) {
                self.w4ac.castcost.steps = Some(s);
                self.cast(p, card, only);
                return true;
            }
        }
        if e.overload_x && mode.alt && !s.x_asked {
            s.x_asked = true;
            self.w4ac.castcost.steps = Some(s);
            let max = self.cast_x_max(p);
            self.ask(p, Decision::ChooseCastX { card, mode, max });
            return true;
        }
        if s.zero.is_none() {
            let with = |zero| Steps {
                zero: Some(zero),
                ..s.clone()
            };
            let offered = self.w4cc_zero_offered(p, card, mode) && self.w4cc_payable(p, mode, with(true));
            if offered && self.w4cc_payable(p, mode, with(false)) {
                self.w4ac.castcost.steps = Some(s);
                let options = vec![Action::Yes, Action::No];
                return self.w4cc_step(p, card, mode, W4cAddcostAsk::ZeroInstead, options);
            }
            s.zero = Some(offered);
        }
        if s.zero == Some(true) {
            s.life = Some(false); // one alternative cost
        }
        if s.life.is_none() {
            let with = |life| Steps {
                life: Some(life),
                ..s.clone()
            };
            let offered = self.w4cc_life_offered(p, card, mode) && self.w4cc_payable(p, mode, with(true));
            if offered && self.w4cc_payable(p, mode, with(false)) {
                self.w4ac.castcost.steps = Some(s);
                let options = vec![Action::Yes, Action::No];
                return self.w4cc_step(p, card, mode, W4cAddcostAsk::LifeInstead, options);
            }
            s.life = Some(offered);
        }
        if e.kickers.is_some() && s.kicks.is_none() {
            let options: Vec<Action> = (0..4)
                .filter(|&k| {
                    let kicks = Some(k);
                    k == 0 || self.w4cc_payable(p, mode, Steps { kicks, ..s.clone() })
                })
                .map(Action::Mode)
                .collect();
            if options.len() > 1 {
                self.w4ac.castcost.steps = Some(s);
                return self.w4cc_step(p, card, mode, W4cAddcostAsk::Kickers, options);
            }
            s.kicks = Some(0);
        }
        if more && s.more.is_none() {
            let payable = |n: &u8| {
                let more = Some(*n);
                self.w4cc_payable(p, mode, Steps { more, ..s.clone() })
            };
            let max = (1..=MOST).take_while(payable).last().unwrap_or(0);
            if max > 0 {
                self.w4ac.castcost.steps = Some(s);
                let options = (0..=max).map(Action::Amount).collect();
                return self.w4cc_step(p, card, mode, W4cAddcostAsk::MoreMana, options);
            }
            s.more = Some(0);
        }
        let Some(s) = self.w4cc_offer_granted(p, card, mode, s) else {
            return true;
        };
        self.w4ac.castcost.steps = Some(s);
        false
    }

    /// Whether `mode` casts `c` face down.
    fn w4cc_face_down(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        mode.alt && d.morph.is_some() && d.alt_cost.is_none()
    }

    /// The types of the spell `c` cast in `mode`.
    fn w4cc_types(&self, c: ObjId, mode: CastMode) -> Types {
        if self.w4cc_face_down(c, mode) {
            return Types {
                creature: true, // face down (CR 708.2)
                ..Types::default()
            };
        }
        self.w3ck_cast_types(c, mode.mode)
    }

    fn w4cc_granters(&self, p: PlayerId, has: impl Fn(&W4cCastcostExt) -> bool) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| has(ext(self.def_of(x))) && !self.lost_abilities(x))
            .collect()
    }

    fn w4cc_first_this_turn(
        &self,
        p: PlayerId,
        k: impl Fn(&(PlayerId, u32, bool, bool, bool)) -> bool,
    ) -> bool {
        !self
            .w4cc()
            .cast
            .iter()
            .any(|e| e.0 == p && e.1 == self.turn && k(e))
    }

    /// Whether `c`, cast by `p`, has convoke as their first historic spell this turn.
    pub(super) fn w4cc_historic_convoke(&self, p: PlayerId, c: ObjId) -> bool {
        self.lppc_historic(c)
            && !self.w4cc_steps(c).is_some_and(|s| s.face_down) // not historic (CR 708.2)
            && self.w4cc_first_this_turn(p, |e| e.2)
            && !self.w4cc_granters(p, |e| e.first_historic_convoke).is_empty()
    }

    /// Whether `x` is to be sacrificed for the casualty of the spell being cast.
    pub(super) fn w4cc_spoken_for(&self, card: ObjId, x: ObjId) -> bool {
        self.w4cc_steps(card).is_some_and(|s| s.casualty.contains(&x))
    }

    /// Colors of the spell `c` cast in `mode`: an Adventure or Omen half has its own (CR 715.3b).
    fn w4cc_colors(&self, c: ObjId, mode: CastMode) -> [bool; 5] {
        let half = self
            .def_of(c)
            .omen
            .as_ref()
            .filter(|_| mode.mode == Some(OMEN_MODE));
        let Some(cost) = half.map(|h| h.cost) else {
            return self.colors_of(c);
        };
        std::array::from_fn(|k| {
            let hybrid = |j: usize| j != k && cost.hybrid[crate::mana::pair_index(j, k)] > 0;
            cost.colored[k] > 0 || (0..5).any(hybrid)
        })
    }

    /// Asks about the additional costs other permanents give this spell. `None`: it asked. Each
    /// instance is paid for on its own (CR 702.56b, 702.78b, 702.153b); replicate's all at once.
    fn w4cc_offer_granted(&mut self, p: PlayerId, card: ObjId, mode: CastMode, s: Steps) -> Option<Steps> {
        let mut s = s;
        let t = self.w4cc_types(card, mode);
        if s.replicate.is_none() {
            let saga = mode.mode != Some(OMEN_MODE) && self.has_subtype(card, "Saga");
            let mut max = 0;
            if saga && !self.w4cc_granters(p, |e| e.sagas_replicate).is_empty() {
                let payable = |n: &u8| {
                    let replicate = Some(*n);
                    self.w4cc_payable(
                        p,
                        mode,
                        Steps {
                            replicate,
                            ..s.clone()
                        },
                    )
                };
                max = (1..=MOST).take_while(payable).last().unwrap_or(0);
            }
            if max > 0 {
                self.w4ac.castcost.steps = Some(s);
                let options = (0..=max).map(Action::Amount).collect();
                self.w4cc_step(p, card, mode, W4cAddcostAsk::Replicate, options);
                return None;
            }
            s.replicate = Some(0);
        }
        if !s.casualty_done {
            let mut powers = Vec::new();
            if t.artifact && !t.legendary && self.w4cc_first_this_turn(p, |e| e.3) {
                for x in self.w4cc_granters(p, |e| e.first_artifact_casualty > 0) {
                    powers.push(ext(self.def_of(x)).first_artifact_casualty as i32);
                }
            }
            if (t.instant || t.sorcery) && self.w4cc_first_this_turn(p, |e| e.4) {
                for x in self.w4cc_granters(p, |e| e.first_instant_sorcery_casualty > 0) {
                    powers.push(ext(self.def_of(x)).first_instant_sorcery_casualty as i32);
                }
            }
            if let Some(&power) = powers.get(s.casualty.len()) {
                let mut options = vec![Action::No];
                for x in self.creatures(p).collect::<Vec<_>>() {
                    let fits = x != card
                        && mode.extra != Some(x)
                        && !s.casualty.contains(&x)
                        && self.power(x) >= power
                        && !self.cant_be_sacrificed(x);
                    let mut with = s.clone();
                    with.casualty.push(x);
                    if fits && self.w4cc_payable(p, mode, with) {
                        options.push(Action::Pick(x));
                    }
                }
                if options.len() > 1 {
                    self.w4ac.castcost.steps = Some(s);
                    self.w4cc_step(p, card, mode, W4cAddcostAsk::Casualty, options);
                    return None;
                }
            }
            s.casualty_done = true;
        }
        if !s.conspire_done {
            let from_exile = {
                let o = self.obj(card);
                o.zone == Zone::Exile || (o.zone == Zone::Stack && o.from_exile)
            };
            let times = if from_exile && !t.creature {
                self.w4cc_granters(p, |e| e.exile_conspire).len()
            } else {
                0
            };
            if s.conspire.len() < 2 * times {
                let second = s.conspire.len() % 2 == 1;
                let picks = self.w4cc_conspirators(p, mode, &s);
                if !picks.is_empty() {
                    let no = (!second).then_some(Action::No);
                    let options = no
                        .into_iter()
                        .chain(picks.into_iter().map(Action::Pick))
                        .collect();
                    self.w4ac.castcost.steps = Some(s);
                    self.w4cc_step(p, card, mode, W4cAddcostAsk::Conspire, options);
                    return None;
                }
            }
            s.conspire_done = true;
        }
        Some(s)
    }

    /// The creatures that can be tapped next for conspire, with the pair still to be completed and
    /// the spell still payable.
    fn w4cc_conspirators(&self, p: PlayerId, mode: CastMode, s: &Steps) -> Vec<ObjId> {
        let colors = self.w4cc_colors(s.card, mode);
        let all: Vec<ObjId> = self
            .creatures(p)
            .filter(|&x| x != s.card && !self.obj(x).tapped && !s.conspire.contains(&x))
            .filter(|&x| (0..5).any(|k| colors[k] && self.colors_of(x)[k]))
            .collect();
        let payable = |more: &[ObjId]| {
            let mut with = s.clone();
            with.conspire.extend(more);
            self.w4cc_payable(p, mode, with)
        };
        let second = s.conspire.len() % 2 == 1;
        let fits = |x: ObjId| {
            if second {
                payable(&[x])
            } else {
                all.iter().any(|&y| y != x && payable(&[x, y]))
            }
        };
        all.iter().copied().filter(|&x| fits(x)).collect()
    }

    fn w4cc_step(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        what: W4cAddcostAsk,
        options: Vec<Action>,
    ) -> bool {
        let asking = Asking::Step {
            card,
            mode,
            what,
            options,
        };
        self.w4cc_ask(p, card, what, asking);
        true
    }

    /// The answers to this lane's question, if one of them is being asked.
    pub(super) fn w4cc_legal(&self, p: PlayerId) -> Option<Vec<Action>> {
        Some(match self.w4cc().asking.as_ref()? {
            Asking::Step { options, .. } => options.clone(),
            Asking::PayX { max, .. } => (0..=*max)
                .map(Action::Amount)
                .chain(std::iter::once(Action::No))
                .collect(),
            Asking::Exile { chosen, .. } => self.players[p]
                .graveyard
                .iter()
                .filter(|x| !chosen.contains(x))
                .map(|&x| Action::Pick(x))
                .collect(),
        })
    }

    /// The answer to this lane's question. False: it wasn't asking.
    pub(super) fn w4cc_decide(&mut self, p: PlayerId, a: Action) -> bool {
        let Some(asking) = self.w4ac.castcost.asking.take() else {
            return false;
        };
        match (asking, a) {
            (Asking::Step { card, mode, what, .. }, a) => {
                let mode = if what == W4cAddcostAsk::AdditionalCost {
                    self.w4cc_paying(card, mode, a)
                } else {
                    mode
                };
                let mut pair = Vec::new();
                if let Some(s) = self.w4ac.castcost.steps.as_mut() {
                    match (what, a) {
                        (W4cAddcostAsk::AdditionalCost, _) => {} // (`mode` says it)
                        (W4cAddcostAsk::LifeInstead, a) => s.life = Some(a == Action::Yes),
                        (W4cAddcostAsk::ZeroInstead, a) => s.zero = Some(a == Action::Yes),
                        (W4cAddcostAsk::Kickers, Action::Mode(k)) => s.kicks = Some(k),
                        (W4cAddcostAsk::MoreMana, Action::Amount(n)) => s.more = Some(n),
                        (W4cAddcostAsk::Replicate, Action::Amount(n)) => s.replicate = Some(n),
                        (W4cAddcostAsk::Casualty, Action::Pick(x)) => s.casualty.push(x),
                        (W4cAddcostAsk::Casualty, _) => s.casualty_done = true,
                        (W4cAddcostAsk::Conspire, Action::Pick(x)) => {
                            s.conspire.push(x);
                            if s.conspire.len() % 2 == 0 {
                                pair = s.conspire[s.conspire.len() - 2..].to_vec();
                            }
                        }
                        (W4cAddcostAsk::Conspire, _) => s.conspire_done = true,
                        _ => unreachable!("legal action {a:?} unhandled for {what:?}"),
                    }
                }
                for x in pair {
                    self.become_tapped(x); // now, as printed conspire's: they can't convoke it too
                }
                self.cast(p, card, mode);
            }
            (Asking::PayX { subtype, .. }, a) => {
                if let Action::Amount(x) = a {
                    let cost = ManaCost {
                        generic: x,
                        ..ManaCost::default()
                    };
                    self.pay_mana(p, &cost, None);
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(Effect::Search {
                            what: SearchFor::W4cSubtypeMvAtMost(subtype, x as u32),
                            to: SearchTo::Battlefield { tapped: false },
                            n: 1,
                            kicked_n: None,
                        });
                    }
                }
                if self.decision.is_none() {
                    self.continue_resolving();
                }
            }
            (Asking::Exile { id, n, x, mut chosen }, Action::Pick(c)) => {
                chosen.push(c);
                self.w4cc_exile_next(p, id, n, x, chosen);
            }
            (asking, a) => unreachable!("legal action {a:?} unhandled for {asking:?}"),
        }
        true
    }

    // ------------------------------------------------------------------ paid

    /// The spell's costs are paid: what it remembers of them, as (the kickers paid, whether its
    /// caster revealed or controls a Dragon).
    pub(super) fn w4cc_paid(&mut self, p: PlayerId, item: &mut StackItem, revealed: bool) -> (u8, bool) {
        let card = item.source;
        let steps = self.w4ac.castcost.steps.take().filter(|s| s.card == card);
        let s = steps.unwrap_or_else(|| Steps::new(card));
        let (kicks, more) = (s.kicks.unwrap_or(0), s.more.unwrap_or(0));
        for &x in &s.casualty {
            if self.obj(x).zone == Zone::Battlefield {
                self.move_to(x, Zone::Graveyard);
                self.sacrificed(x, p);
            }
        }
        let times = [
            s.replicate.unwrap_or(0),
            s.casualty.len() as u8,
            s.conspire.len() as u8 / 2,
        ];
        self.w4ac.castcost.granted = (times != [0; 3]).then_some((card, times));
        let mode = CastMode {
            alt: item.alt,
            mode: item.mode,
            ..CastMode::default()
        };
        let t = self.w4cc_types(card, mode);
        let whole = t == self.types_of(card); // not face down, and not the other half
        let historic = whole && self.lppc_historic(card);
        let turn = self.turn;
        self.w4ac.castcost.cast.retain(|e| e.1 == turn);
        self.w4ac.castcost.cast.push((
            p,
            turn,
            historic,
            t.artifact && !t.legendary,
            t.instant || t.sorcery,
        ));
        if kicks > 0 {
            item.kicked = true;
            self.obj_mut(card).kicked = true;
        }
        if more > 0 {
            let zcc = self.obj(card).zcc + 1;
            self.spell_enters_with_counters.push((card, zcc, more as i32));
        }
        // "As you cast this spell": as its casting is finished.
        let dragon = revealed || self.permanents(p).any(|x| self.has_subtype(x, "Dragon"));
        (kicks, dragon)
    }

    /// Before the spell's mana is paid: the creatures sacrificed for casualty that would make mana.
    pub(super) fn w4cc_pay_first(&mut self, item: &StackItem) {
        let (p, card) = (item.controller, item.source);
        let casualty = self
            .w4cc_steps(card)
            .map_or_else(Vec::new, |s| s.casualty.clone());
        for x in casualty {
            if self.obj(x).zone == Zone::Battlefield && self.sacs_for_mana(x) {
                self.move_to(x, Zone::Graveyard);
                self.sacrificed(x, p);
            }
        }
    }

    /// The spell `item` was cast: the triggers of the abilities other permanents gave it.
    pub(super) fn w4cc_cast(&mut self, item: &StackItem) {
        let (p, card) = (item.controller, item.source);
        let granted = self.w4ac.castcost.granted.take().filter(|g| g.0 == card);
        let Some((_, [replicate, casualty, conspire])) = granted else {
            return;
        };
        self.w4ac.castcost.copying.retain(|s| s.source != card);
        self.w4ac.castcost.copying.push(item.clone());
        let mut triggers = vec![1; (casualty + conspire) as usize];
        if replicate > 0 {
            triggers.push(replicate);
        }
        for n in triggers {
            let copy = Effect::LaneW4cAddcost(W4cAddcostEffect::CopyThisSpell(n));
            self.w4c_push_trigger(card, p, Ability::new(vec![], vec![copy]));
        }
    }

    /// The token `id` is about to enter as a copy of the permanent spell `from` (CR 707.10f): what
    /// was paid for the spell was copied with it.
    pub(super) fn w4cc_copy_enters(&mut self, from: ObjId, id: ObjId) {
        self.w4ac_copy_paid(from, id);
    }

    /// The cards `picked` were exiled for the cost of the spell `card`: with `links_exiled`, they're
    /// exiled with the permanent it becomes.
    pub(super) fn w4cc_link_exiled(&mut self, card: ObjId, picked: &[ObjId]) {
        if !ext(self.def_of(card)).links_exiled {
            return;
        }
        let zcc = self.obj(card).zcc + 1;
        for &x in picked {
            if self.obj(x).zone == Zone::Exile {
                let entry = (card, zcc, x, self.obj(x).zcc);
                self.exiled_with.push(entry);
            }
        }
    }

    /// The cards still in exile that were exiled with `src` when its zone-change count was one of
    /// `at`.
    fn w4cc_exiled_with(&self, src: ObjId, at: std::ops::RangeInclusive<u32>) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|e| e.0 == src && at.contains(&e.1))
            .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
            .map(|e| e.2)
            .collect()
    }

    /// "If a card is exiled with it", for a permanent on the battlefield.
    pub(super) fn w4cc_has_exiled(&self, src: ObjId) -> bool {
        let zcc = self.obj(src).zcc;
        self.obj(src).zone == Zone::Battlefield && !self.w4cc_exiled_with(src, zcc..=zcc).is_empty()
    }

    // ------------------------------------------------------------------ counters to remove

    /// Creatures `p` controls with a +1/+1 counter more than `chosen` takes from them.
    pub(super) fn w4cc_counter_creatures(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&x| self.obj(x).counters > chosen.iter().filter(|&&c| c == x).count() as i32)
            .collect()
    }

    /// The counters left to remove, one entry each (its creature), or just the `need` still due when
    /// one creature has them all.
    pub(super) fn w4cc_counters_left(&self, p: PlayerId, chosen: &[ObjId], need: usize) -> Vec<ObjId> {
        let from = self.w4cc_counter_creatures(p, chosen);
        let mut v = Vec::new();
        for &x in &from {
            let taken = chosen.iter().filter(|&&c| c == x).count();
            let left = self.obj(x).counters.max(0) as usize - taken;
            v.extend((0..left).map(|_| x));
        }
        if from.len() == 1 {
            v.truncate(need);
        }
        v
    }

    // ------------------------------------------------------------------ the actions offered

    /// The most times `c`'s replicate cost, or its cost for a reduction, could be paid.
    fn w4cc_times(&self, p: PlayerId, c: ObjId) -> usize {
        let e = ext(self.def_of(c));
        if let Some(pay) = e.replicate {
            self.w4ac_objects(p, c, pay).len()
        } else if e.counters_less > 0 {
            self.w4cc_counters_left(p, &[], usize::MAX).len()
        } else if e.exile_less > 0 {
            self.w4ac_objects(p, c, W4cPay::ExileCreatureFromGraveyard).len()
        } else {
            0
        }
    }

    /// The ways to cast `c` this lane adds.
    pub(super) fn w4cc_added_modes(&self, p: PlayerId, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        let e = ext(self.def_of(c));
        let times = self.w4cc_times(p, c);
        for x in 1..=times.min(MOST as usize) as u8 {
            let mode = CastMode {
                x,
                ..CastMode::default()
            };
            v.push((Action::CastX(c, x), mode));
        }
        if e.sacrifice_discard_or_life > 0 {
            let creatures = W4cPay::Sacrifice(W4cPermanents::Creature);
            for pay in [creatures, W4cPay::Discard { land: false }] {
                for x in self.w4ac_objects(p, c, pay) {
                    v.push((Action::CastWith(c, x), CastMode::with(x)));
                }
            }
        }
        if self.obj(c).cast_free {
            return;
        }
        if e.emerge.is_some() {
            for x in self.w4ac_objects(p, c, W4cPay::Sacrifice(W4cPermanents::Creature)) {
                v.push((Action::CastWith(c, x), CastMode::with(x)));
            }
        }
        if e.overload_x {
            let mode = CastMode {
                alt: true,
                ..CastMode::default()
            };
            v.push((Action::CastAlternative(c), mode));
        }
    }

    /// Takes out an alternative cost whose condition isn't met.
    pub(super) fn w4cc_drop_modes(&self, p: PlayerId, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        if ext(self.def_of(c)).alt_if_destroyed && !self.w4cc().destroyed.contains(&(p, self.turn)) {
            v.retain(|(a, _)| *a != Action::CastAlternative(c));
        }
    }

    /// The most kicks `c` has targets for.
    pub(super) fn w4cc_kick_cap(&self, p: PlayerId, c: ObjId) -> u8 {
        let d = self.def_of(c);
        let Some(a) = d.spell.as_ref().filter(|_| ext(d).kicks_need_targets) else {
            return u8::MAX;
        };
        let (f, item) = (&a.targets[0], Game::casting(c, p));
        let legal = self
            .candidates(f, p)
            .into_iter()
            .filter(|&t| self.slot_ok(&item, f, t))
            .count();
        legal.min(a.targets.len()).saturating_sub(1) as u8
    }

    // ------------------------------------------------------------------ what happened this turn

    /// `id`, controlled by `p` and a creature or not, was destroyed or its destruction replaced.
    pub(super) fn w4cc_destroyed(&mut self, id: ObjId, p: PlayerId, creature: bool) {
        let by_opponent = self.resolving.as_ref().is_some_and(|r| r.item.controller != p);
        if creature || !by_opponent || self.obj(id).zone == Zone::Battlefield {
            return; // (still there: regenerated, or saved by umbra armor)
        }
        let turn = self.turn;
        self.w4ac.castcost.destroyed.retain(|e| e.1 == turn);
        self.w4ac.castcost.destroyed.push((p, turn));
    }

    /// `id` is about to leave the battlefield.
    pub(super) fn w4cc_leaving(&mut self, id: ObjId) {
        let (turn, creature) = (self.turn, self.types_of(id).creature);
        let left = &mut self.w4ac.castcost.left;
        left.retain(|e| e.1 == turn && e.0 != id);
        left.push((id, turn, creature));
    }

    /// Whether the permanent `id`, just sacrificed, was a creature then: "whenever you sacrifice"
    /// looks back in time (CR 603.10a).
    pub(super) fn w4cc_was_creature(&self, id: ObjId) -> bool {
        let noted = self.w4cc().left.iter().find(|e| e.0 == id);
        noted.map_or_else(|| self.types_of(id).creature, |e| e.2)
    }

    // ------------------------------------------------------------------ an ability's cost

    /// Activates ability `n` of `id`, with "Exile X cards from your graveyard" in its cost, once the
    /// cards are picked.
    pub(super) fn w4cc_exile_next(&mut self, p: PlayerId, id: ObjId, n: usize, x: u8, chosen: Vec<ObjId>) {
        let mut chosen = chosen;
        let left: Vec<ObjId> = self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|c| !chosen.contains(c))
            .collect();
        if chosen.len() < x as usize {
            if left.len() + chosen.len() > x as usize {
                let asking = Asking::Exile { id, n, x, chosen };
                return self.w4cc_ask(p, id, W4cAddcostAsk::ExileFromGraveyard, asking);
            }
            chosen.extend(left); // all of them: nothing to choose
        }
        self.w4ac.castcost.exiling = Some((id, chosen));
        self.activate_x(p, id, n, None, x);
    }

    pub(super) fn w4cc_pay_exile(&mut self, id: ObjId) {
        let picked = self.w4ac.castcost.exiling.take().filter(|e| e.0 == id);
        for c in picked.map_or_else(Vec::new, |e| e.1) {
            if self.obj(c).zone == Zone::Graveyard {
                self.move_to(c, Zone::Exile);
            }
        }
    }

    // ------------------------------------------------------------------ effects and conditions

    /// Whether the replicate cost of the spell `src` was paid, though it may have left the stack.
    pub(super) fn w4cc_if_replicated(&self, src: ObjId) -> bool {
        let snap = self.cast_snapshots.iter().rev().find(|s| s.source == src);
        self.obj(src).x > 0 || snap.is_some_and(|s| s.x > 0)
    }

    pub(super) fn w4cc_effect(&mut self, item: &StackItem, e: W4cAddcostEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cAddcostEffect::NextSpellForLife => {
                let given = (p, self.turn, self.spells_cast[p]);
                self.w4ac.castcost.next_for_life.retain(|e| e.1 == given.1);
                self.w4ac.castcost.next_for_life.push(given);
            }
            W4cAddcostEffect::MayPayXSearch(subtype) => {
                let payable = |x: &u8| {
                    let cost = ManaCost {
                        generic: *x,
                        ..ManaCost::default()
                    };
                    self.can_pay(p, &cost, None)
                };
                let max = (1..=MOST).take_while(payable).last().unwrap_or(0);
                self.w4cc_ask(p, src, W4cAddcostAsk::PayX, Asking::PayX { max, subtype });
            }
            W4cAddcostEffect::ReplicateCopies => {
                let snap = self
                    .cast_snapshots
                    .iter()
                    .rev()
                    .find(|s| s.source == src)
                    .cloned();
                let Some(snap) = snap else {
                    return;
                };
                for _ in 0..snap.x {
                    let copy = StackItem {
                        kind: StackKind::SpellCopy,
                        controller: p,
                        ..snap.clone()
                    };
                    self.pending_copies.push(copy); // its controller may choose new targets (CR 707.10c)
                    self.copied_or_cast_instant_sorcery(p, src);
                }
            }
            W4cAddcostEffect::CopyThisSpell(n) => {
                let spell = self.w4cc().copying.iter().rfind(|s| s.source == src).cloned();
                if let Some(spell) = spell {
                    for _ in 0..n {
                        self.pending_copies.push(StackItem {
                            kind: StackKind::SpellCopy,
                            controller: p,
                            ..spell.clone()
                        });
                        self.copied_or_cast_instant_sorcery(p, src);
                    }
                }
            }
            W4cAddcostEffect::SourceGetsExiledCardsPower => {
                if !self.still_same_source(item) || self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                let zcc = self.obj(src).zcc;
                let cards = self.w4cc_exiled_with(src, zcc..=zcc);
                let x: i32 = cards.into_iter().map(|c| self.base_pt(c).0).sum();
                self.until_eot.push(Modifier {
                    obj: src,
                    zcc,
                    power: x,
                    toughness: x,
                    keywords: Keywords::NONE,
                    dies: None,
                });
            }
            W4cAddcostEffect::RandomExiledCardToHand { died } => {
                let now = item.source_zcc.unwrap_or(self.obj(src).zcc);
                // It died: one zone change ago, or two for a commander already back in the command
                // zone (CR 903.9a).
                let at = if died {
                    now.saturating_sub(2)..=now - 1
                } else {
                    now..=now
                };
                let cards = self.w4cc_exiled_with(src, at);
                if !cards.is_empty() {
                    let k = self.rng.below(cards.len());
                    self.move_to(cards[k], Zone::Hand);
                }
            }
            W4cAddcostEffect::DamageXToOthersCreaturesWithoutFlying => {
                if item.x > 0 {
                    for x in self.w4cc_creatures() {
                        if self.obj(x).controller != p && !self.keywords(x).has(Keywords::FLYING) {
                            self.deal_damage(src, Target::Object(x), item.x as i32);
                        }
                    }
                }
            }
            W4cAddcostEffect::ExileAllCreaturesAndGraveyards => {
                let mut all = self.w4cc_creatures();
                for q in self.seats() {
                    all.extend(&self.players[q].graveyard);
                }
                for x in all {
                    self.move_to(x, Zone::Exile);
                }
            }
            W4cAddcostEffect::SpellToBottomOfLibrary => {
                // Not for a copy: it isn't the card (CR 707.10a).
                if item.kind == StackKind::Spell && self.obj(src).zone == Zone::Stack {
                    self.put_on_bottom(src);
                }
            }
            W4cAddcostEffect::CreateTokenOrToughnessIfEmerged { def } => {
                let n = self.w4ac_emerged(src).unwrap_or(1).clamp(0, 255) as u8;
                if let (true, Some(r)) = (n > 0, self.resolving.as_mut()) {
                    let who = Who::You;
                    r.remaining.push_front(Effect::CreateToken { who, def, n });
                }
            }
            _ => unreachable!("{e:?} is lane addcost's"),
        }
    }

    fn w4cc_creatures(&self) -> Vec<ObjId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature && !self.phased_out_now(x))
            .collect()
    }
}
