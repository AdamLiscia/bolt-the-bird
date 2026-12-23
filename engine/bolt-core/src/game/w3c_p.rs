//! Push 3 core, lane P: choices the rules give to the player that the engine used to make itself.
//! Each is asked only when there is more than one possible answer; otherwise the game goes on as it
//! did before, with no extra decision. The options are listed with the engine's old pick first.
//!
//! - Amass (CR 701.44a): which Army creature gets the counters (`Decision::W3cPAmassArmy`).
//! - Escape (CR 702.138a) and delve (CR 702.66a): which other graveyard cards are exiled
//!   (`Decision::EscapeExile`, as Underworld Breach's). Picked before targets, exiled as the costs
//!   are paid.
//! - "Sacrifice N [subtype]s" (`Activated::sacrifice_subtype_count`): `Action::ActivateWith` names
//!   the first, `Decision::PayWithObjects` picks the rest.
//! - Replicate's, casualty's and Thousand-Year Storm's copies may get new targets (CR 707.10c), and
//!   several copies of a spell made at once all choose their targets before anyone gets priority.
//! - Convoke (CR 702.51a): which untapped creatures are tapped, any of them (mana creatures too), or
//!   none while mana can pay (`Decision::W3cPConvoke`). Asked once the total cost is known, before
//!   any of it is paid; only picks that leave the cost payable are offered.
//! - "Equip commander" with two commanders (`Decision::W3cPEquipCommander`): chosen as it's
//!   activated, and kept as the ability's target.
//! - "Remove a counter" from a permanent with several kinds, as an ability's cost: which kind
//!   (`Decision::W3cPRemoveCounter`).
//! - "Change the target" (`Effect::W3cPChangeTarget`): to another legal target, not optional.
//! - "Target ability" when one source has several on the stack (`Decision::W3cPStackAbility`):
//!   legality is checked for each, and the one picked is the one affected (or nothing is, if it's
//!   gone by then), not the topmost.

use super::*;
use crate::effect::SubsystemEffect;

/// `StackItem::division` for a slot with no picked ability.
pub(super) const NO_PICK: u8 = 255;

/// Lane P's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cPState {
    /// The counters picked for a cost: (the permanent, `counter_kinds_on`' code).
    counters: Vec<(ObjId, u8)>,
    /// The graveyard cards picked for the spell being cast: (the spell, for delve (else escape), the
    /// cards). Used up as its costs are paid.
    exiles: Vec<(ObjId, bool, Vec<ObjId>)>,
    /// Abilities picked as targets: (the ability's stack entry when it was picked, its index in
    /// `items` then). A stack entry that targets one holds its place here in `StackItem::division`,
    /// under the target's slot (no "divided" ability targets abilities). Every ability targeted is here
    /// (lane bugs26): it exists on the stack independently of its source (CR 113.7a).
    abilities: Vec<(StackItem, usize)>,
    /// The ability `Game::ability_on_stack` answers for this source, while each of its abilities is
    /// checked as a target.
    pub(super) viewed: Option<(ObjId, usize)>,
    /// The answer to `Decision::W3cPStackAbility`, for `choose_target`.
    ability_answer: Option<usize>,
    /// `Decision::W3cPStackAbility` was asked for a changed target: (the entry, its slot, whether its
    /// other targets may change after it). Lane bugs26.
    pub(super) retarget: Option<(usize, usize, bool)>,
    /// What the spell being cast was aimed at: (the spell, its zcc, the index in `items`), for a cost
    /// that depends on it. Lane bugs26.
    pub(super) aimed: Option<(ObjId, u32, usize)>,
    /// The commander chosen for the "Equip commander" being activated: (the Equipment, the
    /// commander).
    equip: Option<(ObjId, ObjId)>,
    /// The `Decision::ChooseNewTarget` asked now is for "change the target": it must be changed.
    must_change: bool,
    /// The convoke being chosen, or (`done`) about to be paid.
    convoke: Option<Convoke>,
    /// The only creatures the payer may convoke with (`None`: any), while lane P works out or pays
    /// a convoked cost.
    convoke_only: Option<Vec<ObjId>>,
}

/// A spell's convoke while its creatures are picked.
#[derive(Clone, Debug)]
struct Convoke {
    /// The spell being cast, for `finish_cast` to go on with.
    item: StackItem,
    chosen: Vec<ObjId>,
    /// A set of creatures, with all of `chosen` in it, that the cost can be paid with.
    plan: Vec<ObjId>,
    done: bool,
}

/// What a convoked cost is worked out for: who pays, the cost, what can't tap for it, the spell, and
/// every creature that could convoke it.
struct ConvokeBill {
    p: PlayerId,
    cost: ManaCost,
    exclude: Option<ObjId>,
    spell: PayFor,
    creatures: Vec<ObjId>,
}

/// What decides how a creature that makes no mana pays: its card, its colors and its power (Relic of
/// Legends taps the weakest).
type PayKey = (usize, [bool; 5], i32);

/// Each way creatures of `colors` can each pay {1} or one mana of their colors of `cost`: (what's
/// left, what they paid). Their own colors first, so that the generic mana left can be anything.
fn convoke_ways(cost: &ManaCost, colors: &[[bool; 5]]) -> Vec<(ManaCost, ManaCost)> {
    let mut ways = vec![(*cost, ManaCost::default())];
    for of in colors {
        let mut next: Vec<(ManaCost, ManaCost)> = Vec::new();
        let mut add = |way: (ManaCost, ManaCost)| {
            if !next.iter().any(|w| w.0 == way.0) {
                next.push(way);
            }
        };
        for (left, paid) in &ways {
            for c in (0..5).filter(|&c| of[c]) {
                if left.colored[c] > 0 {
                    let (mut l, mut q) = (*left, *paid);
                    l.colored[c] -= 1;
                    q.colored[c] += 1;
                    add((l, q));
                }
                if left.twobrid[c] > 0 {
                    let (mut l, mut q) = (*left, *paid);
                    l.twobrid[c] -= 1;
                    q.colored[c] += 1;
                    add((l, q));
                }
            }
            for (i, &(a, b)) in mana::PAIRS.iter().enumerate() {
                if left.hybrid[i] > 0 && (of[a] || of[b]) {
                    let (mut l, mut q) = (*left, *paid);
                    l.hybrid[i] -= 1;
                    q.hybrid[i] += 1;
                    add((l, q));
                }
            }
            if left.generic > 0 {
                let (mut l, mut q) = (*left, *paid);
                l.generic -= 1;
                q.generic += 1;
                add((l, q));
            }
            // Half of a {2/C} paid as {2}.
            for c in (0..5).filter(|&c| left.twobrid[c] > 0) {
                let (mut l, mut q) = (*left, *paid);
                l.twobrid[c] -= 1;
                l.generic += 1;
                q.generic += 1;
                add((l, q));
            }
        }
        ways = next;
    }
    ways
}

impl Game {
    // ---------------------------------------------------------------- decisions

    /// The answers to lane P's decisions, and to shared decisions asked for lane P's costs. `None`:
    /// not one of them.
    pub(super) fn w3cp_answers(&self, p: PlayerId, d: &Decision) -> Option<Vec<Action>> {
        match d {
            Decision::W3cPAmassArmy { cards, .. } | Decision::W3cPEquipCommander { cards, .. } => {
                Some(cards.iter().copied().map(Action::Pick).collect())
            }
            Decision::W3cPRemoveCounter { kinds, .. } => {
                Some(kinds.iter().map(|&k| Action::Mode(k)).collect())
            }
            Decision::W3cPStackAbility { options, .. } => {
                Some((0..options.len()).map(|i| Action::Mode(i as u8)).collect())
            }
            Decision::ChooseNewTarget { item, slot } if self.w3cp.must_change => {
                let v = self.w3cp_new_targets(*item, *slot as usize);
                Some(v.into_iter().map(Action::Target).collect())
            }
            Decision::W3cPConvoke {
                chosen,
                options,
                done,
                ..
            } => {
                let mut v: Vec<Action> = options.iter().copied().map(Action::Pick).collect();
                if *done {
                    // First once the engine's own pick is tapped, as it would stop there.
                    let plan = self.w3cp.convoke.as_ref().map(|c| &c.plan);
                    let first = plan.is_none_or(|plan| plan.iter().all(|x| chosen.contains(x)));
                    v.insert(if first { 0 } else { v.len() }, Action::Yes);
                }
                Some(v)
            }
            Decision::EscapeExile {
                card, chosen, mode, ..
            } => {
                let delve = self.w3cp_exile_for(*card, *mode)?;
                let mut v: Vec<Action> = self
                    .w3cp_exile_options(p, *card, delve)
                    .into_iter()
                    .filter(|x| !chosen.contains(x))
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                Some(v)
            }
            Decision::PayWithObjects {
                source,
                cost: s16::ObjectsCost::Activate(n),
                chosen,
                ..
            } if self.w3cp_sacrifices_several(*source, *n) => {
                let mut v: Vec<Action> = self
                    .w3cp_sacrifice_options(p, *source, *n)
                    .into_iter()
                    .filter(|x| !chosen.contains(x))
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                Some(v)
            }
            _ => None,
        }
    }

    /// Answers lane P's decisions; any other is handed back.
    pub(super) fn w3cp_decide(&mut self, p: PlayerId, d: Decision, a: Action) -> Option<Decision> {
        match (d, a) {
            (Decision::W3cPAmassArmy { n, subtype, .. }, Action::Pick(c)) => {
                self.w3cp_amass_onto(c, n, subtype);
                if self.decision.is_none() {
                    self.continue_resolving();
                }
                None
            }
            (Decision::W3cPEquipCommander { source, n, .. }, Action::Pick(c)) => {
                self.w3cp.equip = Some((source, c));
                self.activate(p, source, n, None);
                None
            }
            (d @ Decision::ChooseNewTarget { .. }, _) => {
                self.w3cp.must_change = false;
                Some(d)
            }
            (Decision::W3cPConvoke { .. }, a) => {
                if let Some(c) = self.w3cp.convoke.as_mut() {
                    match a {
                        Action::Pick(x) => c.chosen.push(x),
                        _ => c.done = true,
                    }
                    let item = c.item.clone();
                    self.finish_cast(item);
                }
                None
            }
            (Decision::RemoveCountersFromOthers { source, n, left }, Action::Pick(x))
                if self.w3cp.counters.is_empty() && self.counter_kinds_on(x).len() > 1 =>
            {
                self.w3cp_ask_counter(p, source, n, x, left); // Tekuthal
                None
            }
            (
                Decision::W3cPRemoveCounter {
                    source,
                    n,
                    target,
                    left,
                    ..
                },
                Action::Mode(k),
            ) => {
                self.w3cp.counters.push((target, k));
                if target != source {
                    // Tekuthal: that permanent's counter goes, then the next is asked for.
                    self.decision = Some(Decision::RemoveCountersFromOthers { source, n, left });
                    self.decide(p, Action::Pick(target));
                } else if !self.w3cp_ask_counter(p, source, n, target, left.saturating_sub(1)) {
                    self.activate(p, source, n, None);
                }
                None
            }
            (Decision::W3cPStackAbility { options, .. }, Action::Mode(i)) if self.w3cp.retarget.is_some() => {
                self.w4cb26_retarget_answered(p, options.get(i as usize).copied()); // game/w4c_bugs26.rs
                None
            }
            (Decision::W3cPStackAbility { source, options }, Action::Mode(i)) => {
                self.w3cp.ability_answer = options.get(i as usize).copied();
                self.pending = Pending::ChooseTarget(p);
                self.choose_target(Target::Object(source));
                None
            }
            (Decision::ChooseDelve { card, mode, max }, Action::Amount(n)) => {
                if n == 0 || self.w3cp_exile_options(p, card, true).len() <= n as usize {
                    return Some(Decision::ChooseDelve { card, mode, max }); // no choice of cards
                }
                self.obj_mut(card).delve = n;
                self.w3cp_ask_exile(p, card, mode, Vec::new(), n);
                None
            }
            (
                Decision::EscapeExile {
                    card,
                    mut chosen,
                    need,
                    mode,
                },
                a,
            ) => {
                let Some(delve) = self.w3cp_exile_for(card, mode) else {
                    // Underworld Breach's.
                    return Some(Decision::EscapeExile {
                        card,
                        chosen,
                        need,
                        mode,
                    });
                };
                let Action::Pick(x) = a else {
                    self.w3cp_cancel_cast(p, card);
                    return None;
                };
                chosen.push(x);
                if chosen.len() < need as usize {
                    self.w3cp_ask_exile(p, card, mode, chosen, need);
                    return None;
                }
                self.w3cp.exiles.push((card, delve, chosen));
                if delve {
                    self.cast_now(p, card, mode);
                } else {
                    self.cast(p, card, mode);
                }
                None
            }
            (d, _) => Some(d),
        }
    }

    // ---------------------------------------------------------------- amass

    /// Amass `n` (CR 701.44a) with two or more Army creatures: asks which one (true). With one or
    /// none, the engine goes on as it did.
    pub(super) fn w3cp_asks_amass(&mut self, p: PlayerId, n: u8, subtype: &'static str) -> bool {
        let cards: Vec<ObjId> = self
            .creatures(p)
            .filter(|&c| self.has_subtype(c, "Army"))
            .collect();
        if cards.len() < 2 {
            return false;
        }
        self.ask(p, Decision::W3cPAmassArmy { cards, n, subtype });
        true
    }

    fn w3cp_amass_onto(&mut self, a: ObjId, n: u8, subtype: &'static str) {
        self.add_counters(a, n as i32);
        if !self.has_subtype(a, subtype) {
            self.obj_mut(a).extra_subtypes.push(subtype);
        }
    }

    // ---------------------------------------------------------------- escape and delve

    /// What a pending `Decision::EscapeExile` for `card` is paying: delve (true), its printed escape
    /// (false), or neither (Underworld Breach).
    fn w3cp_exile_for(&self, card: ObjId, mode: CastMode) -> Option<bool> {
        let picked = |delve: bool| self.w3cp.exiles.iter().any(|e| e.0 == card && e.1 == delve);
        if self.obj(card).delve > 0 && !picked(true) {
            return Some(true);
        }
        (self.w3cp_escape_need(card, mode) > 0 && !picked(false)).then_some(false)
    }

    /// How many other graveyard cards `card`'s own escape cost exiles, cast in `mode` (0: it isn't
    /// escaping).
    fn w3cp_escape_need(&self, card: ObjId, mode: CastMode) -> u8 {
        match self.def_of(card).mana_ext.escape {
            Some((_, n, _)) if mode.alt => n,
            _ => 0,
        }
    }

    /// The graveyard cards `p` may exile for `card`, in the order `exile_for_delve` takes them.
    fn w3cp_exile_options(&self, p: PlayerId, card: ObjId, delve: bool) -> Vec<ObjId> {
        let taken: Vec<ObjId> = self
            .w3cp
            .exiles
            .iter()
            .filter(|e| delve && e.0 == card && !e.1)
            .flat_map(|e| e.2.iter().copied())
            .collect();
        self.forage_cards(p, card)
            .into_iter()
            .filter(|x| !taken.contains(x))
            .collect()
    }

    /// `card` is being cast in `mode`: asks which cards its escape exiles, when there are more than
    /// it needs. True: asked, and the cast goes on with the answer.
    pub(super) fn w3cp_asks_escape(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        self.w3cp.exiles.retain(|e| e.0 == card);
        let need = self.w3cp_escape_need(card, mode);
        if need == 0
            || self.w3cp.exiles.iter().any(|e| !e.1)
            || self.w3cp_exile_options(p, card, false).len() <= need as usize
        {
            return false;
        }
        self.w3cp_ask_exile(p, card, mode, Vec::new(), need);
        true
    }

    fn w3cp_ask_exile(&mut self, p: PlayerId, card: ObjId, mode: CastMode, chosen: Vec<ObjId>, need: u8) {
        self.ask(
            p,
            Decision::EscapeExile {
                card,
                chosen,
                need,
                mode,
            },
        );
    }

    /// `No` to the exile: the spell isn't cast, and the game is as it was before (CR 727.1).
    fn w3cp_cancel_cast(&mut self, p: PlayerId, card: ObjId) {
        if let Some((snap, _)) = self.cast_snapshot.take() {
            *self = *snap;
            return;
        }
        // No snapshot (`cast_guard` off, imagined games): nothing has been paid yet.
        self.obj_mut(card).delve = 0;
        self.w3cp.exiles.clear();
        if self.free_casts.is_empty() {
            self.give_priority(p);
        } else {
            self.open_free_casts();
        }
    }

    /// `card`'s delve (or, while its delve isn't paid yet, its escape) exiles `n` cards: the ones the
    /// player picked. False: none were, so there was nothing to choose.
    pub(super) fn w3cp_exiles_picked(&mut self, p: PlayerId, card: ObjId, n: u8) -> bool {
        let escape_only = self.obj(card).delve > 0;
        let picked = |e: &(ObjId, bool, Vec<ObjId>)| e.0 == card && !(escape_only && e.1);
        let Some(i) = self.w3cp.exiles.iter().position(picked) else {
            return false;
        };
        let mut left = n;
        for x in self.w3cp.exiles.remove(i).2 {
            if left > 0 && self.obj(x).zone == Zone::Graveyard {
                self.move_to(x, Zone::Exile);
                left -= 1;
            }
        }
        if left > 0 {
            self.exile_for_delve(p, card, left); // (one left the graveyard meanwhile)
        }
        true
    }

    // ---------------------------------------------------------------- convoke

    /// Whether the spell `c` has convoke as `p` casts it.
    fn w3cp_has_convoke(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).mana_ext.convoke
            || (self.grpc.on && self.grpc_room_convoke(p, c)) // Dazzling Theater (game/gr_pc.rs)
            || self.exile_spell_convoke(p, c)
            || self.lpgu_artifact_convoke(p, c) // Chief Engineer (game/lp_gu.rs)
    }

    /// Whether the payer may convoke with `x` now.
    pub(super) fn w3cp_may_convoke(&self, x: &ObjId) -> bool {
        self.w3cp.convoke_only.as_ref().is_none_or(|v| v.contains(x))
    }

    /// The costs of `item` are about to be paid: asks which creatures its convoke taps, one at a
    /// time, while there's a choice. True: asked, and `finish_cast` is called again with the answer.
    pub(super) fn w3cp_asks_convoke(&mut self, item: &StackItem) -> bool {
        let (p, card) = (item.controller, item.source);
        let state = self.w3cp.convoke.take().filter(|c| c.item.source == card);
        if state.as_ref().is_some_and(|c| c.done) {
            self.w3cp.convoke = state;
            return false;
        }
        let spell = pay_for_spell(card, item.mode);
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        if !matches!(spell, PayFor::Spell(_))
            || !self.w3cp_has_convoke(p, card)
            || self.alt_ext_tapping(card, mode).is_some()
        // (Sephara's own cost taps creatures first; the engine sorts out the rest.)
        {
            return false;
        }
        // As `finish_cast`: a creature tapped for harmonize or New Blood can't convoke too.
        let exclude = item
            .extra
            .filter(|_| item.flashback && (self.def_of(card).harmonize || self.obj(card).harmonize_eot))
            .or_else(|| self.lpjn_tapped_for_cost(card, item.extra));
        let sources = self.untapped_sources(p);
        let makes_mana = |x: ObjId| sources.iter().any(|s| s.0 == x);
        let mut creatures: Vec<ObjId> = self
            .creatures(p)
            .filter(|&x| x != card && Some(x) != exclude && !self.obj(x).tapped)
            .collect();
        if creatures.is_empty() {
            return false;
        }
        creatures.sort_by_key(|&x| makes_mana(x));
        let bill = ConvokeBill {
            p,
            cost: self.spell_cost(p, card, mode, &item.targets),
            exclude,
            spell,
            creatures,
        };
        let mut g = self.clone();
        let asked = state.is_some();
        let (mut chosen, mut plan) = state.map_or((Vec::new(), Vec::new()), |c| (c.chosen, c.plan));
        let start = chosen.len();
        loop {
            if plan.is_empty() || !chosen.iter().all(|x| plan.contains(x)) {
                match g.w3cp_convoke_plan(&bill, &chosen, None) {
                    Some(v) => plan = v,
                    None if chosen.is_empty() => {
                        // Payable only as the engine's payer sees it, or not at all.
                        return false;
                    }
                    None => plan.clone_from(&chosen), // (never offered)
                }
            }
            let done = g.w3cp_convoke_way(&bill, &chosen).is_some();
            // Creatures alike in all that matters to paying share the answer.
            let mut known: Vec<(PayKey, bool)> = Vec::new();
            let mut options: Vec<ObjId> = Vec::new();
            for &x in bill.creatures.iter().filter(|x| !chosen.contains(x)) {
                let key = (self.obj(x).def, self.colors_of(x), self.power(x));
                let ok = if plan.contains(&x) {
                    true
                } else if let Some(k) = known.iter().find(|k| k.0 == key && !makes_mana(x)) {
                    k.1
                } else {
                    let with: Vec<ObjId> = chosen.iter().copied().chain([x]).collect();
                    let ok = g.w3cp_convoke_plan(&bill, &with, None).is_some();
                    if !makes_mana(x) {
                        known.push((key, ok));
                    }
                    ok
                };
                if ok {
                    options.push(x);
                }
            }
            // Mana creatures that all have to be tapped, for mana or to convoke, aren't a choice either.
            if done && !options.iter().any(|&x| g.w3cp_can_spare(&bill, &chosen, x)) {
                options.clear();
            }
            if options.is_empty() {
                // Nothing (more) to choose. With nothing asked, the engine's payer does as it did.
                if asked {
                    let item = item.clone();
                    self.w3cp.convoke = Some(Convoke {
                        item,
                        chosen,
                        plan,
                        done: true,
                    });
                }
                return false;
            }
            // Creatures the cost can't be paid without aren't a choice.
            let must = |g: &mut Game, x: ObjId| g.w3cp_convoke_plan(&bill, &chosen, Some(x)).is_none();
            let forced = if done {
                None
            } else if options.len() == 1 {
                options.first().copied()
            } else {
                plan.iter()
                    .copied()
                    .find(|&x| !chosen.contains(&x) && must(&mut g, x))
            };
            if let Some(x) = forced {
                chosen.push(x);
                continue;
            }
            debug_assert!(chosen.len() >= start);
            options.sort_by_key(|x| !plan.contains(x)); // the engine's own pick first
            let item = item.clone();
            self.w3cp.convoke = Some(Convoke {
                item,
                chosen: chosen.clone(),
                plan,
                done: false,
            });
            self.ask(
                p,
                Decision::W3cPConvoke {
                    card,
                    chosen,
                    options,
                    done,
                },
            );
            return true;
        }
    }

    /// How the creatures `picks`, all tapped for it, and mana alone for the rest pay the bill: (what
    /// mana pays, what they do). `None`: they can't.
    fn w3cp_convoke_way(&mut self, bill: &ConvokeBill, picks: &[ObjId]) -> Option<(ManaCost, ManaCost)> {
        // K'rrik's {B} already chosen to be paid with life (game/lp_ec.rs) aren't theirs to pay.
        let life = self.w3cp_black_life(bill);
        let mut cost = bill.cost;
        cost.colored[2] -= life.unwrap_or(0);
        let colors: Vec<[bool; 5]> = picks.iter().map(|&x| self.colors_of(x)).collect();
        let ways = convoke_ways(&cost, &colors);
        if ways.is_empty() {
            return None;
        }
        self.w3cp_with_tapped(picks, Vec::new(), |g| {
            ways.into_iter().find_map(|(mut left, paid)| {
                let ok = if life.is_some() {
                    g.can_pay_mana(bill.p, &left, bill.exclude, bill.spell)
                } else {
                    g.can_pay_for(bill.p, &left, bill.exclude, bill.spell)
                };
                left.colored[2] += life.unwrap_or(0);
                ok.then_some((left, paid))
            })
        })
    }

    /// Whether the bill can be paid, `picks` convoking, with `x` left untapped.
    fn w3cp_can_spare(&mut self, bill: &ConvokeBill, picks: &[ObjId], x: ObjId) -> bool {
        self.obj_mut(x).tapped = true; // (it was untapped: neither a source nor a convoker now)
        let ok = self.w3cp_convoke_plan(bill, picks, Some(x)).is_some();
        self.obj_mut(x).tapped = false;
        ok
    }

    fn w3cp_black_life(&self, bill: &ConvokeBill) -> Option<u8> {
        let (spell, k) = self.lp_ec.black_life?;
        (spell == bill.spell).then_some(k.min(bill.cost.colored[2]))
    }

    /// `f`, with `picks` tapped and only `others` still able to convoke.
    fn w3cp_with_tapped<R>(&mut self, picks: &[ObjId], others: Vec<ObjId>, f: impl FnOnce(&Game) -> R) -> R {
        let was: Vec<bool> = picks.iter().map(|&x| self.obj(x).tapped).collect();
        for &x in picks {
            self.obj_mut(x).tapped = true;
        }
        let only = self.w3cp.convoke_only.replace(others);
        let r = f(self);
        self.w3cp.convoke_only = only;
        for (&x, was) in picks.iter().zip(was) {
            self.obj_mut(x).tapped = was;
        }
        r
    }

    /// Creatures, `picks` and as few others as the engine's payer would use (never `without`), that
    /// pay the bill. `None`: none found.
    fn w3cp_convoke_plan(
        &mut self,
        bill: &ConvokeBill,
        picks: &[ObjId],
        without: Option<ObjId>,
    ) -> Option<Vec<ObjId>> {
        let rest: Vec<ObjId> = bill
            .creatures
            .iter()
            .copied()
            .filter(|&x| !picks.contains(&x) && Some(x) != without)
            .collect();
        // The payer's own answer, for each way `picks` can pay. (At first, before any pick, that's
        // what the engine would have tapped.)
        let mut cost = bill.cost;
        cost.colored[2] -= self.w3cp_black_life(bill).unwrap_or(0);
        let colors: Vec<[bool; 5]> = picks.iter().map(|&x| self.colors_of(x)).collect();
        let ways = convoke_ways(&cost, &colors);
        if ways.is_empty() {
            return None;
        }
        if !picks.is_empty() && self.w3cp_convoke_way(bill, picks).is_some() {
            return Some(picks.to_vec());
        }
        for (left, _) in &ways {
            let more = self.w3cp_with_tapped(picks, rest.clone(), |g| g.w3cp_payer_convokes(bill, left));
            if let Some(more) = more {
                let all: Vec<ObjId> = picks.iter().copied().chain(more).collect();
                if self.w3cp_convoke_way(bill, &all).is_some() {
                    return Some(all);
                }
            }
        }
        // Signets and the like: the fewest first ones that do.
        let mut all = picks.to_vec();
        for x in std::iter::once(None).chain(rest.into_iter().map(Some)) {
            all.extend(x);
            if self.w3cp_convoke_way(bill, &all).is_some() {
                return Some(all);
            }
        }
        None
    }

    /// The creatures the engine's payer would convoke with to pay `cost`, if it can directly.
    fn w3cp_payer_convokes(&self, bill: &ConvokeBill, cost: &ManaCost) -> Option<Vec<ObjId>> {
        let (p, spell) = (bill.p, bill.spell);
        let (mut cost, ..) = self.after_creature_mana(p, cost, spell);
        if !self.rmana.pool.is_empty() {
            self.apply_restricted_mana(p, &mut cost, spell);
        }
        let sources = self.payment_sources(p, bill.exclude, spell);
        let pool = &self.players[p].pool;
        let all: Vec<ManaSource> = pool.iter().copied().chain(sources.iter().map(|s| s.1)).collect();
        let paid = if self.smart_pay {
            mana::pay_ranked(&cost, &all, pool.len(), &self.keep_weights(p, &all, spell))
        } else {
            mana::pay(&cost, &all)
        }?;
        let convoke = self.convoke_sources(p, bill.exclude, spell);
        Some(
            paid.into_iter()
                .filter_map(|i| Some(sources.get(i.checked_sub(pool.len())?)?.0))
                .filter(|x| bill.creatures.contains(x) && convoke.iter().any(|s| s.0 == *x))
                .collect(),
        )
    }

    /// Pays a spell's mana cost with the creatures picked for its convoke. False: none were asked
    /// for, so the engine pays as it did.
    pub(super) fn w3cp_pays_convoke(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> bool {
        if self.w3cp.convoke.is_none() {
            return false;
        }
        let PayFor::Spell(card) = spell else {
            return false;
        };
        let Some(picked) = self.w3cp.convoke.take().filter(|c| c.item.source == card) else {
            return false;
        };
        let bill = ConvokeBill {
            p,
            cost: *cost,
            exclude,
            spell,
            creatures: Vec::new(),
        };
        let Some((left, paid)) = self.w3cp_convoke_way(&bill, &picked.chosen) else {
            return false; // (each pick was checked)
        };
        let units: Vec<ManaSource> = picked
            .chosen
            .iter()
            .map(|&x| ManaSource {
                colors: self.colors_of(x),
                colorless: false,
            })
            .collect();
        for &x in &picked.chosen {
            self.become_tapped(x);
        }
        // What they paid is noted as the payer notes the creatures it convokes with.
        self.paid_now.extend(units.iter().copied());
        if !units.is_empty() {
            self.spent_mana_now.0.push((paid, units));
        }
        let only = self.w3cp.convoke_only.replace(Vec::new());
        self.pay_mana_for_inner(p, &left, exclude, spell);
        self.w3cp.convoke_only = only;
        if self.grpc.on && self.def_of(card).gr_pc.remembers_convokers {
            self.grpc_note_convokers(card, picked.chosen); // Everything Comes to Dust (game/gr_pc.rs)
        }
        true
    }

    // ---------------------------------------------------------------- "Remove a counter"

    /// Whether ability `n` of `id`, being activated, has its player pick the kinds of counters its
    /// cost removes from `id` (Glen Elendra Guardian). Spawning Pit's and Rimefire Torque's cost
    /// shares the field but names charge counters, so it's only for "from this creature".
    pub(super) fn w3cp_asks_counters(&mut self, p: PlayerId, id: ObjId, n: usize) -> bool {
        self.w3cp.counters.clear();
        let left = self.activated_of(id, n).remove_counters_self;
        left > 0 && self.def_of(id).types.creature && self.w3cp_ask_counter(p, id, n, id, left)
    }

    /// Asks which kind goes next from `x`, `left` to go after those picked. False: nothing to ask
    /// (once some are picked, the rest are then of the one kind left).
    fn w3cp_ask_counter(&mut self, p: PlayerId, source: ObjId, n: usize, x: ObjId, left: u8) -> bool {
        if left == 0 {
            return false;
        }
        let mut g = self.clone();
        for (c, k) in std::mem::take(&mut g.w3cp.counters) {
            g.remove_counter_kind(c, k);
        }
        let mut kinds = g.counter_kinds_on(x);
        if kinds.len() < 2 {
            if let (Some(&k), false) = (kinds.first(), self.w3cp.counters.is_empty()) {
                self.w3cp.counters.extend(vec![(x, k); left as usize]);
            }
            return false;
        }
        // The kind the engine would have removed comes first.
        let was = g.obj(x).clone();
        g.remove_any_counter(x);
        let now = g.obj(x);
        let first = if now.counters != was.counters {
            u8::from(was.counters < 0)
        } else if now.kind_counters != was.kind_counters {
            9
        } else if now.stun != was.stun {
            2
        } else if now.revival != was.revival {
            5
        } else {
            13
        };
        kinds.sort_by_key(|&k| k != first);
        self.ask(
            p,
            Decision::W3cPRemoveCounter {
                source,
                n,
                target: x,
                kinds,
                left,
            },
        );
        true
    }

    /// Removes the counter picked to go from `x` next. False: none was picked.
    pub(super) fn w3cp_removes_picked(&mut self, x: ObjId) -> bool {
        let Some(i) = self.w3cp.counters.iter().position(|c| c.0 == x) else {
            return false;
        };
        let (_, k) = self.w3cp.counters.remove(i);
        self.remove_counter_kind(x, k)
    }

    // ---------------------------------------------------------------- "Sacrifice N [subtype]s"

    /// Whether ability `n` of `id` costs sacrificing two or more permanents of a subtype.
    fn w3cp_sacrifices_several(&self, id: ObjId, n: usize) -> bool {
        let a = self.activated_of(id, n);
        a.sacrifice_subtype.is_some() && a.sacrifice_subtype_count > 1
    }

    /// The permanents `p` could sacrifice for that cost (the source too, if it has the subtype).
    fn w3cp_sacrifice_options(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<ObjId> {
        let a = self.activated_of(id, n);
        let Some(sub) = a.sacrifice_subtype else {
            return Vec::new();
        };
        self.permanents(p)
            .filter(|&c| self.has_subtype(c, sub) && !self.cant_be_sacrificed(c))
            .filter(|&c| !(a.sacrifice_another && c == id))
            .collect()
    }

    /// `first` was named for such a cost: asks for the rest (true) when there are more than enough.
    pub(super) fn w3cp_asks_sacrifices(&mut self, p: PlayerId, id: ObjId, n: usize, first: ObjId) -> bool {
        if !self.w3cp_sacrifices_several(id, n) {
            return false;
        }
        let need = self.activated_of(id, n).sacrifice_subtype_count;
        let options = self.w3cp_sacrifice_options(p, id, n);
        if options.iter().filter(|&&c| c != first).count() < need as usize {
            return false;
        }
        self.ask(
            p,
            Decision::PayWithObjects {
                source: id,
                cost: s16::ObjectsCost::Activate(n),
                chosen: vec![first],
                need,
            },
        );
        true
    }

    /// The other permanents that cost sacrifices, as it's paid (`first` already is): those picked,
    /// topped up with any others if one is gone. `None`: none were picked.
    pub(super) fn w3cp_picked_sacrifices(
        &mut self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        first: ObjId,
    ) -> Option<Vec<ObjId>> {
        if self.s16.cost_extra.is_empty() {
            return None;
        }
        let need = (self.activated_of(id, n).sacrifice_subtype_count as usize).saturating_sub(1);
        let options = self.w3cp_sacrifice_options(p, id, n);
        let mut rest = std::mem::take(&mut self.s16.cost_extra);
        rest.retain(|c| *c != first && options.contains(c));
        for c in options {
            if rest.len() < need && c != first && !rest.contains(&c) {
                rest.push(c);
            }
        }
        rest.truncate(need);
        Some(rest)
    }

    // ---------------------------------------------------------------- copies

    /// Whether a copy of `spell` controlled by `p` could be given any target other than those it
    /// has (CR 707.10c).
    pub(super) fn w3cp_copy_has_choice(&self, spell: Option<&StackItem>, p: PlayerId) -> bool {
        let Some(spell) = spell else {
            return false;
        };
        let copy = StackItem {
            kind: StackKind::SpellCopy,
            controller: p,
            targets: Vec::new(),
            ..spell.clone()
        };
        let filters = &self.ability_of(&copy).targets;
        filters.iter().take(spell.targets.len()).any(|f| {
            !f.triggering
                && self
                    .candidates(f, p)
                    .into_iter()
                    .filter(|&t| self.slot_ok(&copy, f, t))
                    .any(|t| {
                        if let Some(new) = self.w4cb26_new_target(spell, f, t) {
                            return new; // another copy on the stack (game/w4c_bugs40.rs)
                        }
                        let c = match t {
                            Target::Player(q) => Chosen::Player(q),
                            Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
                        };
                        // Not one this "target" word already has.
                        !spell
                            .targets
                            .iter()
                            .enumerate()
                            .any(|(j, &have)| have == c && filters.get(j) == Some(f))
                    })
        })
    }

    /// Thousand-Year Storm, when the spell's copies could have other targets: they're made as
    /// copies that choose them (true).
    pub(super) fn w3cp_copies_per_amount(&mut self, item: &StackItem) -> bool {
        let snap = item
            .extra
            .and_then(|c| self.cast_snapshots.iter().rev().find(|s| s.source == c))
            .cloned();
        let Some(snap) = snap.filter(|s| self.w3cp_copy_has_choice(Some(s), item.controller)) else {
            return false;
        };
        for _ in 0..item.amount.max(0) {
            self.pending_copies.push(StackItem {
                kind: StackKind::SpellCopy,
                controller: item.controller,
                ..snap.clone()
            });
            self.copied_or_cast_instant_sorcery(item.controller, snap.source);
        }
        true
    }

    /// A copy of a spell just got its targets: if more wait for theirs, the next one chooses now
    /// (true), before `then` gets priority.
    pub(super) fn w3cp_next_copy(&mut self, then: PlayerId) -> bool {
        let copy = |i: &StackItem| i.kind == StackKind::SpellCopy;
        let more = !self.pending_copies.is_empty() && !self.grpc.finale_copies;
        if !more || !self.items.last().is_some_and(copy) {
            return false; // (Finale of Promise asks for its own next copy.)
        }
        self.put_pending_copies(then);
        true
    }

    // ---------------------------------------------------------------- equip commander

    fn w3cp_is_equip_commander(&self, id: ObjId, n: usize) -> bool {
        let equip = Effect::Subsystem(SubsystemEffect::AttachToYourCommander);
        self.def_of(id)
            .activated
            .get(n)
            .is_some_and(|a| a.ability.effects.contains(&equip))
    }

    /// The commander creatures `p` controls that "Equip commander" of `id` can target, those it
    /// isn't attached to first.
    fn w3cp_commanders(&self, p: PlayerId, id: ObjId) -> Vec<ObjId> {
        let f = Filter::CREATURE.controlled_by(Controller::You);
        let mut v: Vec<ObjId> = self
            .creatures(p)
            .filter(|&c| self.is_commander(c) && self.target_ok(&f, p, Target::Object(c)))
            .collect();
        let on = self.obj(id).attached_to.map(|(c, _)| c);
        v.sort_by_key(|&c| Some(c) == on);
        v
    }

    /// Activating ability `n` of `id`: asks which commander it equips (true), if it's "Equip
    /// commander" and there are two to choose from.
    pub(super) fn w3cp_asks_commander(&mut self, p: PlayerId, id: ObjId, n: usize) -> bool {
        if !self.w3cp_is_equip_commander(id, n) {
            return false;
        }
        let cards = self.w3cp_commanders(p, id);
        if cards.len() < 2 {
            return false;
        }
        self.ask(p, Decision::W3cPEquipCommander { source: id, n, cards });
        true
    }

    /// The commander chosen for the ability `item` being activated becomes its target.
    pub(super) fn w3cp_equip_target(&mut self, item: &mut StackItem) {
        if let Some((id, c)) = self.w3cp.equip.take() {
            if id == item.source {
                item.targets.push(Chosen::Object(c, self.obj(c).zcc));
            }
        }
    }

    /// "Equip commander" resolves with a chosen commander: attached to it, if it's still one its
    /// controller controls. False: none was chosen (there was only one).
    pub(super) fn w3cp_attach_to_commander(&mut self, item: &StackItem) -> bool {
        let Some(&Chosen::Object(c, zcc)) = item.targets.first() else {
            return false;
        };
        let src = item.source;
        if self.obj(src).zone == Zone::Battlefield
            && self.obj(c).zcc == zcc
            && self.w3cp_commanders(item.controller, src).contains(&c)
        {
            self.obj_mut(src).attached_to = Some((c, zcc));
        }
        true
    }

    // ---------------------------------------------------------------- "change the target"

    /// Return the Favor: copy the spell or ability in `slot`, whoever controls it. The copy is yours
    /// (CR 707.10); it goes on the stack after this resolves, with new targets if you like.
    pub(super) fn w3cp_copy_target(&mut self, item: &StackItem, legal: &[bool], slot: u8) {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return;
        };
        if self.obj(id).zone == Zone::Stack && self.w3cp_picked(item, slot as usize).is_none() {
            self.copy_any_target_spell(item, legal, slot);
        } else if let Some(n) = self.w4cb26_in_slot(item, slot, id) {
            self.pending_copies.push(StackItem {
                controller: item.controller,
                ..self.items[n].clone()
            });
        }
    }

    /// The one target of the spell or ability in `slot` becomes another its controller could choose
    /// (CR 115.7a); with no other, it stays.
    pub(super) fn w3cp_change_target(&mut self, item: &StackItem, legal: &[bool], slot: u8) {
        let Some(i) = Game::slot_object(item, legal, slot).and_then(|id| self.w4cb26_in_slot(item, slot, id))
        else {
            return;
        };
        let slots = 0..self.items[i].targets.len();
        for slot in slots {
            if !self.w3cp_new_targets(i, slot).is_empty() {
                self.w3cp.must_change = true;
                let slot = slot as u8;
                return self.ask(item.controller, Decision::ChooseNewTarget { item: i, slot });
            }
        }
    }

    /// The new targets `items[item]` could have for `slot`. The spell changing it is one too (a
    /// Counterspell turned on it): it's still on the stack as it resolves (CR 608.2n).
    fn w3cp_new_targets(&self, item: usize, slot: usize) -> Vec<Target> {
        let resolving = self.resolving.as_ref().map(|r| &r.item);
        let Some(spell) = resolving.filter(|i| i.kind == StackKind::Spell) else {
            return self.new_target_options(item, slot);
        };
        let mut g = self.clone();
        g.items.push(spell.clone());
        g.new_target_options(item, slot)
    }

    // ---------------------------------------------------------------- abilities on the stack

    /// The abilities of `source` on the stack, by index in `items`, topmost first.
    pub(super) fn w3cp_abilities_of(&self, source: ObjId) -> Vec<usize> {
        let ability = |i: &StackItem| !matches!(i.kind, StackKind::Spell | StackKind::SpellCopy);
        (0..self.items.len())
            .rev()
            .filter(|&n| self.items[n].source == source && ability(&self.items[n]))
            .collect()
    }

    /// Whether `id` has two or more abilities on the stack, each a target of its own (or is a spell
    /// there itself, with one or more: a cast trigger).
    ///
    /// Lane bugs40: so are the copies of a spell, one alone too (its object may be the original's).
    pub(super) fn w3cp_several_abilities(&self, f: &Filter, id: ObjId) -> bool {
        self.w3cp.viewed.is_none_or(|v| v.0 != id)
            && match self.w4cb40_entries(f, id)[..] {
                [] => false,
                [n] => match self.items[n].kind {
                    StackKind::Spell => false,
                    StackKind::SpellCopy => true,
                    _ => self.obj(id).zone == Zone::Stack,
                },
                _ => true,
            }
    }

    /// Those of them that `f` can target, topmost first; the spell `id` is one too, if `f` takes spells.
    pub(super) fn w3cp_ability_options(&self, f: &Filter, controller: PlayerId, id: ObjId) -> Vec<usize> {
        let mut g = self.clone();
        self.w4cb40_entries(f, id)
            .into_iter()
            .filter(|&n| {
                if self.items[n].kind == StackKind::SpellCopy {
                    let mut g = self.clone();
                    let copy = g.w4cb40_own_object(n); // game/w4c_bugs40.rs
                    return g.target_ok(f, controller, Target::Object(copy));
                }
                g.w3cp.viewed = Some((id, n));
                g.target_ok(f, controller, Target::Object(id))
            })
            .collect()
    }

    /// The ability `ability_on_stack(source)` means now, when it isn't just the topmost: the one
    /// being checked as a target, or the one the resolving spell or ability picked (`Some(None)`:
    /// that one is gone).
    pub(super) fn w3cp_viewed_ability(&self, source: ObjId) -> Option<Option<usize>> {
        if let Some((_, n)) = self.w3cp.viewed.filter(|v| v.0 == source) {
            return Some(Some(n));
        }
        if self.w3cp.abilities.is_empty() {
            return None;
        }
        let item = &self.resolving.as_ref()?.item;
        (0..item.targets.len())
            .filter_map(|slot| self.w3cp_picked(item, slot))
            .find(|k| k.0.source == source)
            .map(|k| self.w3cp_locate(k))
    }

    /// The ability `item` picked for target number `slot`, if it did.
    pub(super) fn w3cp_picked(&self, item: &StackItem, slot: usize) -> Option<&(StackItem, usize)> {
        let &k = item.division.get(slot).filter(|&&k| k != NO_PICK)?;
        let f = self.ability_of(item).targets.get(slot)?;
        let picked = self.w3cp.abilities.get(k as usize);
        // (Lane bugs40: or a copy of a spell.)
        let picked = picked.filter(|e| f.abilities || (f.spells && e.0.kind == StackKind::SpellCopy))?;
        // (Not after the target was changed to something else.)
        let source = picked.0.source;
        matches!(item.targets.get(slot), Some(&Chosen::Object(x, _)) if x == source).then_some(picked)
    }

    /// Where a picked ability is on the stack now: the entry equal to it, or (its targets or its
    /// controller changed since) the one that's otherwise the same. Entries only ever move down.
    pub(super) fn w3cp_locate(&self, picked: &(StackItem, usize)) -> Option<usize> {
        let (it, at) = picked;
        let all = match it.kind {
            StackKind::SpellCopy => self.w4cb40_copies(it.source).into_iter().rev().collect(),
            _ => self.w3cp_abilities_of(it.source),
        };
        let alike = |n: usize| {
            StackItem {
                targets: it.targets.clone(),
                division: it.division.clone(),
                controller: it.controller,
                ..self.items[n].clone()
            } == *it
        };
        let below = || all.iter().copied().filter(|n| n <= at);
        below()
            .find(|&n| self.items[n] == *it)
            .or_else(|| below().find(|&n| alike(n)))
    }

    /// CR 608.2b for target number `slot` of `item`, if it's a picked ability: whether it's still
    /// on the stack and still a legal target. `None`: it isn't one.
    pub(super) fn w3cp_ability_still_legal(&self, item: &StackItem, slot: usize) -> Option<bool> {
        let Some(picked) = self.w3cp_picked(item, slot) else {
            return self.w4cb26_spell_still_legal(item, slot);
        };
        let f = self.ability_of(item).targets.get(slot)?;
        let id = picked.0.source;
        let Some(n) = self.w3cp_locate(picked) else {
            return Some(false);
        };
        if picked.0.kind == StackKind::SpellCopy {
            return Some(self.w4cb40_entry_ok(item, f, id, n)); // game/w4c_bugs40.rs
        }
        let mut g = self.clone();
        g.w3cp.viewed = Some((id, n));
        let t = Target::Object(id);
        Some(g.slot_ok(item, f, t) && g.target_ok(f, item.controller, t))
    }

    /// `target` was named for the next target slot. If it's a source with several abilities there to
    /// target, asks which one (true: asked; the target is chosen once that's answered).
    pub(super) fn w3cp_asks_ability(&mut self, target: Target) -> bool {
        let answer = self.w3cp.ability_answer.take();
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        let (slot, p) = (c.item.targets.len(), c.item.controller);
        let a = self.ability_of(&c.item);
        let (Some(&f), Target::Object(id)) = (a.targets.get(slot), target) else {
            return false;
        };
        if !(f.abilities || f.spells) || a.divide > 0 {
            return false;
        }
        if let Some(n) = answer {
            self.w4cb26_choose(slot, n);
            return false;
        }
        if !self.w3cp_several_abilities(&f, id) {
            if let Some(&n) = self.w3cp_abilities_of(id).first().filter(|_| f.abilities) {
                self.w4cb26_choose(slot, n);
            }
            return false;
        }
        let options = if self.w4cb40_copies(id).is_empty() {
            self.w4cb26_choices(&f, p, id)
        } else {
            self.w4cb40_choices(&c.item, &f, id) // copies of a spell (game/w4c_bugs40.rs)
        };
        if options.len() > 1 {
            self.ask(p, Decision::W3cPStackAbility { source: id, options });
            return true;
        }
        if let Some(&n) = options.first() {
            self.w4cb26_choose(slot, n); // the only legal one
        }
        false
    }

    /// Notes `items[n]` as a targeted ability; its place in `W3cPState::abilities`.
    pub(super) fn w3cp_note_ability(&mut self, n: usize) -> Option<u8> {
        // A place no entry uses any more.
        let mut used: Vec<u8> = Vec::new();
        let entries = self
            .items
            .iter()
            .chain(&self.pending_copies)
            .chain(self.choosing.as_ref().map(|c| &c.item))
            .chain(self.resolving.as_ref().map(|r| &r.item));
        for i in entries {
            let filters = &self.ability_of(i).targets;
            for (s, &k) in i.division.iter().enumerate() {
                if filters.get(s).is_some_and(|f| f.abilities || f.spells) {
                    used.push(k);
                }
            }
        }
        let k = (0..NO_PICK).find(|k| !used.contains(k))?; // (255 at once: the topmost, as with no pick)
        let entry = (self.items[n].clone(), n);
        let all = &mut self.w3cp.abilities;
        match all.get_mut(k as usize) {
            Some(e) => *e = entry,
            None => all.push(entry), // `k` is the lowest free place, so the next one
        }
        Some(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{Ability, Recipient, Trigger, When};
    use crate::{CardDef, Color};

    const MOUNTAIN: usize = 0;
    const ZAP: usize = 1; // {R} sorcery, replicate {R}: 1 damage to any target
    const GOLEM: usize = 2;

    fn four_seats() -> Game {
        let hit = Effect::Damage {
            amount: 1,
            kicked: None,
            to: Recipient::Target(0),
        };
        let mut zap = CardDef::spell("Zap", "{R}", false, Ability::new(vec![Filter::ANY], vec![hit]));
        zap.mana_ext.multikicker = ManaCost::parse("{R}");
        zap.triggers.push(Trigger {
            when: When::YouCastThis,
            ability: Ability::new(vec![], vec![Effect::CopySourceSpellPerReplicate]),
        });
        let defs = vec![
            CardDef::basic_land("Mountain", Color::Red),
            zap,
            CardDef::creature("Golem", "{9}", 9, 9, Keywords::NONE),
        ];
        let library = [GOLEM; 20];
        let decks: Vec<&[usize]> = vec![&library; 4];
        let options = CommanderOptions {
            starting_life: 20,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &[&[GOLEM][..]; 4], options, 1, 0);
        g.auto_pass = false;
        for _ in 0..5 {
            g.add_card(0, MOUNTAIN, Zone::Battlefield);
        }
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            g.apply(Action::PassPriority).unwrap();
        }
        g
    }

    /// Four seats: each copy is aimed at a player of its caster's choice (seat 2, then seat 3),
    /// before anyone gets priority, and only they are hit.
    #[test]
    fn copies_are_aimed_at_any_of_four_players() {
        let mut g = four_seats();
        let start: Vec<i32> = (0..4).map(|q| g.players[q].life).collect();
        let zap = g.add_card(0, ZAP, Zone::Hand);
        g.apply(Action::CastX(zap, 2)).unwrap();
        g.apply(Action::Target(Target::Player(2))).unwrap();
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            g.apply(Action::PassPriority).unwrap();
        }
        for q in [2, 3] {
            assert_eq!(g.pending, Pending::ChooseTarget(0));
            let legal = g.legal_actions();
            assert!((0..4).all(|q| legal.contains(&Action::Target(Target::Player(q)))));
            g.apply(Action::Target(Target::Player(q))).unwrap();
        }
        assert_eq!((g.pending, g.items.len()), (Pending::Priority(0), 3));
        while !g.items.is_empty() {
            g.apply(Action::PassPriority).unwrap();
        }
        let lost: Vec<i32> = (0..4).map(|q| start[q] - g.players[q].life).collect();
        assert_eq!(lost, [0, 0, 2, 1]);
    }

    /// CR 702.51a: {1} or one mana of the creature's color, and never more than the cost asks.
    #[test]
    fn convoke_ways_pay_a_creatures_colors_or_generic() {
        let cost = ManaCost::parse("{1}{G}{G/W}").unwrap();
        let of = |c: usize| std::array::from_fn(|i| i == c);
        let left = |colors: &[[bool; 5]]| -> Vec<ManaCost> {
            convoke_ways(&cost, colors).into_iter().map(|w| w.0).collect()
        };
        let costs = |v: &[&str]| -> Vec<ManaCost> { v.iter().map(|s| ManaCost::parse(s).unwrap()).collect() };
        assert_eq!(left(&[of(4)]), costs(&["{1}{G/W}", "{1}{G}", "{G}{G/W}"]));
        assert_eq!(left(&[of(1)]), costs(&["{G}{G/W}"]), "a blue one: only {{1}}");
        assert_eq!(left(&[of(1), of(1)]), [], "two blue ones: no");
        assert_eq!(left(&[of(4); 3]), [ManaCost::default()]);
        assert_eq!(left(&[of(4); 4]), []);
    }
}
