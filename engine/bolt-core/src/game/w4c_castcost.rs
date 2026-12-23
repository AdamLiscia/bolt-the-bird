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
//! - `Activated::w4c_exile_x_graveyard`: "Exile X cards from your graveyard" in an ability's cost.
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
}

/// What a player has been asked about the spell being cast, and answered.
#[derive(Clone, Debug)]
struct Steps {
    card: ObjId,
    x_asked: bool,
    /// Life equal to its mana value rather than its mana cost.
    life: Option<bool>,
    /// The kickers paid: 1 the first, 2 the second.
    kicks: Option<u8>,
    more: Option<u8>,
}

impl Steps {
    fn new(card: ObjId) -> Steps {
        Steps {
            card,
            x_asked: false,
            life: None,
            kicks: None,
            more: None,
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
    /// (player, turn, the spells they had cast then): their next spell may be paid with life.
    next_for_life: Vec<(PlayerId, u32, u32)>,
    /// (player, turn) of a noncreature permanent of theirs an opponent's spell or ability destroyed.
    destroyed: Vec<(PlayerId, u32)>,
    /// The cards picked for the cost of the ability being activated.
    exiling: Option<(ObjId, Vec<ObjId>)>,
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
        if mode.flashback || mode.alt {
            return None;
        }
        if flash && e.flash_objects.is_some() {
            return e.flash_objects;
        }
        if let Some(pay) = e.replicate {
            return Some(W4cObjects::x(pay));
        }
        (e.counters_less > 0).then(|| W4cObjects::x(W4cPay::RemoveCounter))
    }

    /// Whether the spell being cast is paid for with life equal to its mana value.
    pub(super) fn w4cc_for_life(&self, c: ObjId) -> bool {
        self.w4cc_steps(c).is_some_and(|s| s.life == Some(true))
    }

    /// The life `NextSpellForLife` has the cast of `c` pay.
    pub(super) fn w4cc_life(&self, c: ObjId, mode: CastMode) -> i32 {
        if !self.w4cc_for_life(c) {
            return 0;
        }
        let half = self
            .def_of(c)
            .omen
            .as_ref()
            .filter(|_| mode.mode == Some(OMEN_MODE));
        half.map_or_else(|| self.w4ac_spell_mv(c), |h| h.cost.mana_value() as i32)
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
        }
        cost
    }

    /// How much less `c` costs for the counters removed as it's cast.
    pub(super) fn w4cc_less(&self, c: ObjId, mode: CastMode) -> u32 {
        if mode.alt || mode.flashback || mode.mode == Some(OMEN_MODE) {
            return 0;
        }
        ext(self.def_of(c)).counters_less as u32 * mode.x as u32
    }

    // ------------------------------------------------------------------ the next spell for life

    /// Whether `p` may pay life rather than the mana cost of `c`, cast in `mode`: an alternative
    /// cost, so not with another (CR 118.9a) nor for an X other than 0 (CR 107.3b).
    fn w4cc_life_offered(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let given = (p, self.turn, self.spells_cast[p]);
        if !self.w4cc().next_for_life.contains(&given) || self.obj(c).zone == Zone::Stack {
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
            || (self.w3ce.on && self.w3ce_base_cost(c).is_some()))
    }

    /// Whether `mode` can be paid with `s` answered so far.
    fn w4cc_payable(&self, p: PlayerId, mode: CastMode, s: Steps) -> bool {
        let mut g = self.clone();
        let c = s.card;
        g.w4ac.castcost.steps = Some(s);
        g.mode_affordable(p, c, mode)
    }

    /// `mode_affordable` while the next spell may be paid with life; `None` when it's not up to that.
    pub(super) fn w4cc_affordable(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Option<bool> {
        if self.w4cc().next_for_life.is_empty()
            || self.w4cc_steps(c).is_some_and(|s| s.life.is_some())
            || !self.w4cc_life_offered(p, c, mode)
        {
            return None;
        }
        let with = |life| Steps {
            life: Some(life),
            ..Steps::new(c)
        };
        Some(self.w4cc_payable(p, mode, with(false)) || self.w4cc_payable(p, mode, with(true)))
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
        if e.overload_x && mode.alt && !s.x_asked {
            s.x_asked = true;
            self.w4ac.castcost.steps = Some(s);
            let max = self.cast_x_max(p);
            self.ask(p, Decision::ChooseCastX { card, mode, max });
            return true;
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
        self.w4ac.castcost.steps = Some(s);
        false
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
                if let Some(s) = self.w4ac.castcost.steps.as_mut() {
                    match (what, a) {
                        (W4cAddcostAsk::LifeInstead, a) => s.life = Some(a == Action::Yes),
                        (W4cAddcostAsk::Kickers, Action::Mode(k)) => s.kicks = Some(k),
                        (W4cAddcostAsk::MoreMana, Action::Amount(n)) => s.more = Some(n),
                        _ => unreachable!("legal action {a:?} unhandled for {what:?}"),
                    }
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
        let (kicks, more) = steps.map_or((0, 0), |s| (s.kicks.unwrap_or(0), s.more.unwrap_or(0)));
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

    /// The ways to cast `c` this lane adds.
    pub(super) fn w4cc_added_modes(&self, p: PlayerId, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        let e = ext(self.def_of(c));
        let times = if let Some(pay) = e.replicate {
            self.w4ac_objects(p, c, pay).len()
        } else if e.counters_less > 0 {
            self.w4cc_counters_left(p, &[], usize::MAX).len()
        } else {
            0
        };
        for x in 1..=times.min(MOST as usize) as u8 {
            let mode = CastMode {
                x,
                ..CastMode::default()
            };
            v.push((Action::CastX(c, x), mode));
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
