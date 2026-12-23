//! Push 3 core, lane M: power-up abilities.
//!
//! "Power-up — [cost]: [effect] (Activate each power-up ability only once. Reduce the cost by [this
//! permanent's] mana cost if [it] entered this turn.)" A power-up ability is an activated ability with
//! `Activated::w3c_m_power_up`; everything here is reached only through that flag, this lane's
//! effects and decisions, or a [`W3cMExt`] static, so no other card's behaviour depends on it.
//!
//! - **Only once** is per ability and per object ([`W3cMState::used`]). A permanent that leaves and
//!   returns is a new object (CR 400.7) and may activate it again; a change of controller doesn't
//!   reset it (CR 602.5b). The mark names the ability itself, not its place in the list, so a
//!   permanent that becomes a copy of something else has that card's abilities unused, and one that
//!   becomes the same card again finds its own still used.
//! - **The discount** (`Game::w3cm_cost`) is the source's mana cost, on the turn it entered the
//!   battlefield, by CR 118.7: generic mana reduces only generic; colored or colorless mana reduces
//!   its own symbols, and what's left of it generic; nothing goes below zero. It's applied last, in
//!   `Game::s13_ability_cost`, which both the legal-action list and the payment use. That order is
//!   the best one for the player: Training Grounds' "can't reduce to less than one mana" then
//!   doesn't cut into it.
//! - **Hybrid symbols** in the discount or the cost are the player's picks (CR 118.7e, 601.2b). No
//!   card of this lane needs one with its own mana cost (tests/w3_c_m.rs proves it for each), but a
//!   creature can have another card's ability (Hazel's Brewmaster with Ygra, Eater of All), so any
//!   two costs can meet. Where one price allows every payment the others do, that's the price; else
//!   the player picks among them as they pay (`Decision::W3cMDiscount`).
//! - Hulk, Gamma Goliath's discount, Wonder Man, Hollywood Hero's additional activation, and Kang
//!   the Conqueror's extra turn without power-ups.
//!
//! The rest are the other printed pieces of the power-up cards.

use super::*;

/// Lane M's effects ([`Effect::LaneW3cM`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cMEffect {
    /// Runs these effects on the source only if it's still the permanent the ability came from:
    /// one that left and returned is a new object (CR 400.7), and gets nothing.
    OnSameSource(&'static [Effect]),
    /// "He fights [the creature in `slot`]", if the source is still the same creature (CR 701.12b).
    FightSlot(u8),
    /// "Put X +1/+1 counters on [the source]", X the ability's.
    CountersX,
    /// "Take an extra turn after this one. During that turn, power-up abilities can't be activated."
    /// (Kang the Conqueror)
    ExtraTurnWithoutPowerUps,
    /// Stops here unless the source's power is at least this (Viv Vision's "if her power is 4 or
    /// greater"), its last known power if it's gone (CR 608.2h).
    StopUnlessSourcePower(i32),
    /// "Choose odd or even. Destroy each other creature with mana value of the chosen quality."
    /// (Thanos, the Mad Titan; `Decision::W3cMOddOrEven`)
    DestroyEachOtherCreatureOddOrEven,
    /// "When you next cast an instant or sorcery spell with mana value less than or equal to [the
    /// source]'s power this turn": the source's trigger number `.0` then triggers, that spell in
    /// `extra` (Loki Laufeyson).
    NextInstantOrSorceryUpToPower(usize),
    /// Remembers the top `.0` cards of your library, just before they're looked at, for
    /// `MayTransformPut` (Nick Fury, Agent of S.H.I.E.L.D.).
    NoteTop(u8),
    /// "If it's a double-faced card, you may transform it": the noted card that was put onto the
    /// battlefield (`Decision::W3cMTransform`).
    MayTransformPut,
}

/// Lane M's static pieces on a card (`ZonesExt::w3c_m`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cMExt {
    /// "Power-up abilities of other creatures you control cost {N} less to activate." (Hulk)
    pub others_cost_less: u8,
    /// "Each power-up ability of permanents you control can be activated an additional time."
    /// (Wonder Man)
    pub additional_activation: bool,
    /// "[This] can't be blocked if [its] power is N or less." (Stature)
    pub unblockable_at_power: Option<i32>,
    /// "If [this] is in your opening hand, you may begin the game with [it] on the battlefield",
    /// asked (`Decision::W3cMOpeningHand`), unlike `CardDef::leyline` (Quicksilver).
    pub may_begin_on_battlefield: bool,
}

/// Lane M's state on [`Game`]: plain data, so a cloned, saved or replayed game carries it.
#[derive(Clone, Debug, Default)]
pub struct W3cMState {
    /// Each activation of a power-up ability: object, its zone-change count, the ability, and which
    /// of the abilities it has that read exactly like that one (0 but for a permanent with the same
    /// ability twice).
    pub used: Vec<(ObjId, u32, Activated, usize)>,
    /// Kang's extra turns not yet taken: the place in `Game::extra_turns`, and whose.
    pub kang_turns: Vec<(usize, PlayerId)>,
    /// The turn during which power-up abilities can't be activated.
    pub locked_turn: Option<u32>,
    /// Loki's waiting triggers: source, trigger number, controller, turn.
    pub next_spell: Vec<(ObjId, usize, PlayerId, u32)>,
    /// `W3cMEffect::NoteTop`'s cards and their zone-change counts.
    pub noted: Vec<(ObjId, u32)>,
    /// The price picked (`Decision::W3cMDiscount`) for the ability of this object being activated,
    /// until it's paid.
    pub price: Option<(ObjId, ManaCost)>,
    /// The activation waiting on that decision.
    pub(crate) resume: Option<lp_ec::AbilityResume>,
}

/// `cost` reduced by the mana cost `by` (CR 118.7).
///
/// A hybrid symbol is one of its halves, the payer's pick, in the cost and in the reduction alike
/// (CR 118.7e). {R/G} off a cost with both {R} and {G} leaves {R/G}, payable either way; elsewhere
/// this makes the pick that is usually best. [`discounts`] checks that nothing is lost by it.
pub fn reduced_by(mut cost: ManaCost, by: &ManaCost) -> ManaCost {
    let mut generic = by.generic as u32;
    for c in 0..5 {
        for _ in 0..by.colored[c] {
            let hybrid = (0..mana::PAIRS.len())
                .find(|&i| cost.hybrid[i] > 0 && (mana::PAIRS[i].0 == c || mana::PAIRS[i].1 == c));
            if cost.colored[c] > 0 {
                cost.colored[c] -= 1;
            } else if let Some(i) = hybrid {
                cost.hybrid[i] -= 1;
            } else if cost.twobrid[c] > 0 {
                cost.twobrid[c] -= 1;
            } else {
                generic += 1;
            }
        }
        for _ in 0..by.twobrid[c] {
            if cost.twobrid[c] > 0 {
                cost.twobrid[c] -= 1;
            } else if cost.colored[c] > 0 {
                cost.colored[c] -= 1;
            } else {
                generic += 2;
            }
        }
    }
    for _ in 0..by.colorless {
        if cost.colorless > 0 {
            cost.colorless -= 1;
        } else {
            generic += 1;
        }
    }
    for (i, &(a, b)) in mana::PAIRS.iter().enumerate() {
        for _ in 0..by.hybrid[i] {
            let other = (0..mana::PAIRS.len()).find(|&k| {
                let (x, y) = mana::PAIRS[k];
                cost.hybrid[k] > 0 && (x == a || x == b || y == a || y == b)
            });
            if cost.hybrid[i] > 0 {
                cost.hybrid[i] -= 1;
            } else if cost.colored[a] > 0 && cost.colored[b] > 0 {
                cost.colored[a] -= 1;
                cost.colored[b] -= 1;
                cost.hybrid[i] += 1;
            } else if cost.colored[a] > 0 {
                cost.colored[a] -= 1;
            } else if cost.colored[b] > 0 {
                cost.colored[b] -= 1;
            } else if let Some(k) = other {
                cost.hybrid[k] -= 1;
            } else {
                generic += 1;
            }
        }
    }
    cost.generic = (cost.generic as u32).saturating_sub(generic) as u8;
    cost
}

/// `cost` with each hybrid symbol as one of its halves, in every way.
fn halves(cost: &ManaCost) -> Vec<ManaCost> {
    let mut all = cost.twobrid_options();
    for (i, &(a, b)) in mana::PAIRS.iter().enumerate() {
        let n = cost.hybrid[i];
        if n == 0 {
            continue;
        }
        all = all
            .into_iter()
            .flat_map(|c| {
                (0..=n).map(move |k| {
                    let mut c = c;
                    c.hybrid[i] = 0;
                    c.colored[a] += k;
                    c.colored[b] += n - k;
                    c
                })
            })
            .collect();
    }
    all
}

/// Whether any mana that pays `b` also pays `a` (neither has hybrid symbols).
fn covers(a: &ManaCost, b: &ManaCost) -> bool {
    a.colored.iter().zip(&b.colored).all(|(x, y)| x <= y)
        && a.colorless <= b.colorless
        && a.mana_value() <= b.mana_value()
}

/// What `cost` can be once reduced by `by`, over the player's picks for the hybrid symbols of both.
///
/// One price when it takes exactly the mana that some pick or other would: then no pick is lost, and
/// a hybrid symbol left in it is paid either way, as in any cost. Otherwise each price that no other
/// one is at least as good as, cheapest first: {6}{R} less {2/R}{2/W}{2/B} is {R} or {2}.
pub fn discounts(cost: &ManaCost, by: &ManaCost) -> Vec<ManaCost> {
    let one = reduced_by(*cost, by);
    let hybrid = |c: &ManaCost| c.hybrid != [0; 10] || c.twobrid != [0; 5];
    if !hybrid(cost) && !hybrid(by) {
        return vec![one];
    }
    let mut all: Vec<ManaCost> = Vec::new();
    for c in halves(cost) {
        for b in halves(by) {
            let r = reduced_by(c, &b);
            if !all.contains(&r) {
                all.push(r);
            }
        }
    }
    let mut best: Vec<ManaCost> = all
        .iter()
        .copied()
        .filter(|c| !all.iter().any(|d| d != c && covers(d, c)))
        .collect();
    let open = halves(&one);
    if best.iter().all(|c| open.iter().any(|o| covers(o, c)))
        && open.iter().all(|o| best.iter().any(|c| covers(c, o)))
    {
        return vec![one];
    }
    best.sort_by_key(ManaCost::mana_value);
    best
}

impl Game {
    // ---- power-up abilities (`Activated::w3c_m_power_up`) ----

    /// How many abilities before number `n` of `id` read exactly like it.
    fn w3cm_twin(&self, id: ObjId, n: usize, a: &Activated) -> usize {
        (0..n).filter(|&m| self.activated_of(id, m) == a).count()
    }

    /// Whether power-up ability `n` (`a`) of `id` can't be activated now: used up, or it's Kang's
    /// extra turn.
    pub(super) fn w3cm_blocked(&self, id: ObjId, n: usize, a: &Activated) -> bool {
        if self.w3cm.locked_turn == Some(self.turn) {
            return true;
        }
        let (zcc, controller) = (self.obj(id).zcc, self.obj(id).controller);
        let mine = |u: &&(ObjId, u32, Activated, usize)| u.0 == id && u.1 == zcc && u.2 == *a;
        if !self.w3cm.used.iter().any(|u| mine(&u)) {
            return false;
        }
        let twin = self.w3cm_twin(id, n, a);
        let used = self.w3cm.used.iter().filter(mine).filter(|u| u.3 == twin).count();
        let more = self
            .permanents(controller)
            .filter(|&x| self.def_of(x).zones.w3c_m.additional_activation && !self.lost_abilities(x))
            .count();
        used > more
    }

    /// Power-up ability `n` (`a`) of `id` is being activated.
    pub(super) fn w3cm_use(&mut self, id: ObjId, n: usize, a: &Activated) {
        let zcc = self.obj(id).zcc;
        let twin = self.w3cm_twin(id, n, a);
        self.w3cm.used.retain(|u| u.0 != id || u.1 == zcc);
        self.w3cm.used.push((id, zcc, a.clone(), twin));
        self.w3cm.price = None; // paid
    }

    /// What a power-up ability of `id` that would cost `cost` costs `p`: the price picked, else the
    /// first one they can pay (`w3cm_prices`; nearly always there is only one).
    pub(super) fn w3cm_cost(&self, p: PlayerId, id: ObjId, cost: ManaCost) -> ManaCost {
        let prices = self.w3cm_prices(id, cost);
        if prices.len() > 1 {
            if let Some((source, picked)) = self.w3cm.price {
                if source == id && prices.contains(&picked) {
                    return picked;
                }
            }
            if let Some(c) = self.w3cm_payable(p, id, &prices).first() {
                return *c;
            }
        }
        prices[0]
    }

    fn w3cm_payable(&self, p: PlayerId, id: ObjId, prices: &[ManaCost]) -> Vec<ManaCost> {
        prices
            .iter()
            .copied()
            .filter(|c| self.can_pay_for(p, c, None, PayFor::Ability(id)))
            .collect()
    }

    /// Before a power-up ability is paid for: asks which price, if the picks for hybrid symbols
    /// leave more than one that differ and can be paid. True if it asked.
    pub(super) fn w3cm_ask_price(&mut self, r: &lp_ec::AbilityResume) -> bool {
        let a = self.activated_of(r.id, r.n);
        if !a.w3c_m_power_up || self.w3cm.price.is_some_and(|c| c.0 == r.id) {
            return false;
        }
        // Its cost before this lane's discounts.
        let plain = Activated {
            w3c_m_power_up: false,
            ..a.clone()
        };
        let cost = self.activation_bill(r.p, r.id, &plain, r.victim, r.x, None).0;
        let prices = self.w3cm_prices(r.id, cost);
        if prices.len() < 2 {
            return false;
        }
        let options = self.w3cm_payable(r.p, r.id, &prices);
        if options.len() < 2 {
            return false; // the only way
        }
        self.w3cm.resume = Some(r.clone());
        self.ask(
            r.p,
            Decision::W3cMDiscount {
                source: r.id,
                options,
            },
        );
        true
    }

    /// `Decision::W3cMDiscount` answered: the activation goes on at that price.
    pub(super) fn w3cm_price_answer(&mut self, source: ObjId, options: &[ManaCost], a: Action) {
        let Action::Mode(k) = a else { return };
        self.w3cm.price = Some((source, options[k as usize]));
        let r = self
            .w3cm
            .resume
            .take()
            .expect("an activation waiting on its price");
        self.w3cm_resume_activation(r); // game/lp_ec.rs
    }

    /// What a power-up ability of `id` that would cost `cost` can cost ([`discounts`]): Hulk's
    /// discount, then its own mana cost off if it entered this turn (not if it only changed
    /// controller).
    fn w3cm_prices(&self, id: ObjId, mut cost: ManaCost) -> Vec<ManaCost> {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return vec![cost];
        }
        if self.types_of(id).creature {
            let less: u32 = self
                .permanents(o.controller)
                .filter(|&x| x != id && !self.lost_abilities(x))
                .map(|x| self.def_of(x).zones.w3c_m.others_cost_less as u32)
                .sum();
            cost.generic = (cost.generic as u32).saturating_sub(less) as u8;
        }
        if o.entered_turn == self.turn {
            return discounts(&cost, &self.w3cm_mana_cost(id));
        }
        vec![cost]
    }

    /// The mana cost permanent `id` has now. A transforming card's back face has none, though the
    /// engine keeps the front's there for its mana value (CR 712.8e); nor has an eternalized token
    /// (CR 702.129a); a prototyped permanent has its prototype's (CR 718.3b).
    fn w3cm_mana_cost(&self, id: ObjId) -> ManaCost {
        let (o, d) = (self.obj(id), self.def_of(id));
        let card = &self.defs[o.def];
        if o.eternalized || (o.transformed && card.back.is_some() && !card.modal_back) {
            return ManaCost::default();
        }
        match d.mana_ext.prototype {
            Some((cost, ..)) if o.prototyped => cost,
            _ => d.cost,
        }
    }

    /// The activations of power-up ability `n` of `id`, which has {X} in its cost: every X payable
    /// with the discounts, up to the engine's largest X (`Game::cast_x_max`'s 30).
    pub(super) fn w3cm_x_actions(&self, p: PlayerId, id: ObjId, n: usize, v: &mut Vec<Action>) {
        let a = self.activated_of(id, n);
        for x in 0..=30 {
            let cost = self.s13_ability_cost(p, id, a, a.mana.with_x(x), true);
            if !self.can_pay_for(p, &cost, None, PayFor::Ability(id)) {
                break; // a larger X only costs more
            }
            let item = StackItem {
                kind: StackKind::Activated(n),
                x,
                ..Game::casting(id, p)
            };
            if a.ability.targets.is_empty() || self.trigger_can_target(&item, &a.ability) {
                v.push(Action::ActivateX {
                    id,
                    n,
                    victim: None,
                    x,
                });
            }
        }
    }

    /// A new turn began (`from`: how many extra turns were waiting, this one included if `extra`):
    /// whether it's one of Kang's. As Final Fortune's (`Game::grpc11_turn_began`).
    pub(super) fn w3cm_turn_began(&mut self, from: usize, extra: bool) {
        let active = self.active;
        if extra && from > 0 && self.w3cm.kang_turns.contains(&(from - 1, active)) {
            self.w3cm.locked_turn = Some(self.turn);
        }
        let left = self.extra_turns.len();
        self.w3cm.kang_turns.retain(|k| k.0 < left);
    }

    // ---- the other pieces ----

    /// Stature: "can't be blocked if her power is 1 or less."
    pub(super) fn w3cm_unblockable(&self, attacker: ObjId) -> bool {
        self.def_of(attacker)
            .zones
            .w3c_m
            .unblockable_at_power
            .is_some_and(|n| !self.lost_abilities(attacker) && self.power(attacker) <= n)
    }

    /// The next card a player may begin the game with on the battlefield, not yet asked about, in
    /// turn order from the starting player (CR 103.6).
    pub(super) fn w3cm_opening_hand(&self) -> Option<(PlayerId, ObjId)> {
        std::iter::once(self.first)
            .chain(self.opponents(self.first))
            .find_map(|q| {
                self.players[q]
                    .hand
                    .iter()
                    .copied()
                    .find(|&c| {
                        self.def_of(c).zones.w3c_m.may_begin_on_battlefield
                            && !self.pregame_asked.contains(&c)
                    })
                    .map(|c| (q, c))
            })
    }

    pub(super) fn w3cm_opening_hand_answer(&mut self, card: ObjId, a: Action) {
        if a == Action::Yes {
            self.move_to(card, Zone::Battlefield);
        }
        self.pregame_actions();
    }

    /// The source's power now, or as it last was on the battlefield (CR 608.2h).
    fn w3cm_power(&self, id: ObjId) -> i32 {
        if self.obj(id).zone == Zone::Battlefield {
            self.power(id)
        } else {
            self.obj(id).last_power
        }
    }

    /// `p` cast the instant or sorcery `card` with mana value `mv`: Loki's waiting triggers. One
    /// whose Loki has too little power goes on waiting.
    pub(super) fn w3cm_instant_cast(&mut self, p: PlayerId, card: ObjId, mv: u32) {
        let turn = self.turn;
        for e in std::mem::take(&mut self.w3cm.next_spell) {
            let (source, n, q, t) = e;
            if t != turn {
                continue;
            }
            if q != p || i64::from(mv) > i64::from(self.w3cm_power(source)) {
                self.w3cm.next_spell.push(e);
                continue;
            }
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                ..Game::casting(source, q)
            });
        }
    }

    pub(super) fn w3cm_effect(&mut self, item: &StackItem, e: W3cMEffect) {
        let (src, p) = (item.source, item.controller);
        let same = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
        match e {
            W3cMEffect::OnSameSource(effects) => {
                if same {
                    self.w3cm_next(effects);
                }
            }
            W3cMEffect::FightSlot(slot) => {
                if same && self.types_of(src).creature {
                    self.w3cm_next(&[Effect::Fight(slot)]);
                }
            }
            W3cMEffect::CountersX => {
                if same {
                    self.add_counters(src, item.x as i32);
                }
            }
            W3cMEffect::ExtraTurnWithoutPowerUps => {
                self.extra_turns.push(p);
                let at = self.extra_turns.len() - 1;
                self.w3cm.kang_turns.retain(|k| k.0 != at);
                self.w3cm.kang_turns.push((at, p));
            }
            W3cMEffect::StopUnlessSourcePower(n) => {
                if self.w3cm_power(src) < n {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            W3cMEffect::DestroyEachOtherCreatureOddOrEven => {
                self.ask(p, Decision::W3cMOddOrEven { source: src });
            }
            W3cMEffect::NextInstantOrSorceryUpToPower(n) => {
                self.w3cm.next_spell.push((src, n, p, self.turn));
            }
            W3cMEffect::NoteTop(n) => {
                self.w3cm.noted = self.players[p]
                    .library
                    .iter()
                    .rev()
                    .take(n as usize)
                    .map(|&c| (c, self.obj(c).zcc))
                    .collect();
            }
            W3cMEffect::MayTransformPut => {
                let put = std::mem::take(&mut self.w3cm.noted)
                    .into_iter()
                    .find(|&(c, z)| self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == z + 1);
                if let Some((card, _)) = put {
                    let back = &self.defs[self.obj(card).def].back;
                    // An instant or sorcery face can't be on the battlefield, so it isn't transformed to.
                    if back.as_ref().is_some_and(|b| b.types.is_permanent()) {
                        self.ask(p, Decision::W3cMTransform { card });
                    }
                }
            }
        }
    }

    /// Runs `effects` next, before the rest of the resolving ability's.
    fn w3cm_next(&mut self, effects: &[Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// The answers to this lane's decisions.
    pub(super) fn w3cm_answers(&self, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W3cMOddOrEven { .. } => vec![Action::Mode(0), Action::Mode(1)],
            Decision::W3cMDiscount { options, .. } => (0..options.len() as u8).map(Action::Mode).collect(),
            _ => vec![Action::Yes, Action::No],
        }
    }

    /// An answer to a decision asked as an ability resolves.
    pub(super) fn w3cm_decide(&mut self, d: Decision, a: Action) {
        match (d, a) {
            (Decision::W3cMOddOrEven { source }, Action::Mode(m)) => {
                let even = m == 1;
                let same = self
                    .resolving
                    .as_ref()
                    .is_some_and(|r| self.still_same_source(&r.item));
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !(same && c == source))
                    // Zero is even.
                    .filter(|&c| self.def_of(c).cost.mana_value().is_multiple_of(2) == even)
                    .collect();
                for c in doomed {
                    self.destroy(c);
                }
            }
            (Decision::W3cMTransform { card }, Action::Yes) => {
                // As `Effect::TransformSelf`.
                let o = self.obj_mut(card);
                o.transformed = !o.transformed;
                self.resync_static_source(card);
                self.fire_source(card, When::TransformsIntoThisFace);
                self.lppa_transformed(card);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::Ability;
    use crate::Keywords;

    fn cost(s: &str) -> ManaCost {
        ManaCost::parse(s).expect("cost")
    }

    fn less(a: &str, b: &str) -> ManaCost {
        reduced_by(cost(a), &cost(b))
    }

    #[test]
    fn the_discount_follows_cr_118_7() {
        assert_eq!(less("{5}{W}{W}", "{3}{W}{W}"), cost("{2}"));
        assert_eq!(less("{4}{W}", "{1}{W}"), cost("{3}"));
        assert_eq!(less("{6}", "{3}"), cost("{3}"));
        // Generic mana takes nothing off colored symbols.
        assert_eq!(less("{1}{G}{G}", "{4}{G}"), cost("{G}"));
        // Colored mana past the cost's own symbols of that color comes off generic.
        assert_eq!(less("{4}{G}", "{1}{G}{G}"), cost("{2}"));
        assert_eq!(less("{5}{U}", "{1}{B}"), cost("{3}{U}"));
        // Never below zero.
        assert_eq!(less("{1}{U}", "{7}{U}{U}{U}"), ManaCost::default());
        // {C} (Thanos).
        assert_eq!(less("{C}{W}{U}{B}{R}{G}", "{R}{W}{B}"), cost("{C}{U}{G}"));
        assert_eq!(less("{2}{R}", "{C}"), cost("{1}{R}"));
        assert_eq!(less("{W}{U}{B}{R}{G}", "{W}"), cost("{U}{B}{R}{G}"));
        // Hybrid (Abomination).
        assert_eq!(less("{5}{R/G}{R/G}", "{3}{R/G}"), cost("{2}{R/G}"));
        assert_eq!(less("{3}{R}{G}", "{R/G}"), cost("{3}{R/G}"));
        assert_eq!(less("{3}{G}", "{R/G}"), cost("{3}"));
        assert_eq!(less("{3}{R/G}", "{R}"), cost("{3}"));
        assert_eq!(less("{3}{W}", "{R/G}"), cost("{2}{W}"));
        // {X} in the cost stays.
        assert_eq!(less("{X}{U}{U}", "{U}"), cost("{X}{U}"));
    }

    #[test]
    fn the_prices_are_every_pick_that_matters() {
        let all = |a: &str, b: &str| discounts(&cost(a), &cost(b));
        let costs = |v: &[&str]| v.iter().map(|s| cost(s)).collect::<Vec<_>>();
        // Nothing to pick, or one price that allows every payment.
        assert_eq!(all("{5}{W}{W}", "{3}{W}{W}"), costs(&["{2}"]));
        assert_eq!(all("{5}{R/G}{R/G}", "{3}{R/G}"), costs(&["{2}{R/G}"]));
        assert_eq!(all("{6}{R}{G}", "{R/G}"), costs(&["{6}{R/G}"]));
        assert_eq!(all("{6}{R}{G}", "{R/G}{R/G}"), costs(&["{6}"]));
        assert_eq!(all("{3}{G}", "{1}{R/G}"), costs(&["{2}"]));
        assert_eq!(all("{4}{W}", "{2/R}{2/G}"), costs(&["{W}"]));
        // One less symbol, or two less generic mana.
        assert_eq!(all("{6}{R}", "{2/R}{2/W}{2/B}"), costs(&["{R}", "{2}"]));
        // {W/U} and {U/B} take two of the three colors, never the same one twice.
        let thanos = all("{C}{W}{U}{B}{R}{G}", "{W/U}{U/B}");
        assert_eq!(thanos.len(), 3);
        for c in costs(&["{C}{W}{R}{G}", "{C}{U}{R}{G}", "{C}{B}{R}{G}"]) {
            assert!(thanos.contains(&c), "{c:?}");
        }
    }

    /// A card's power-up ability lent to another permanent takes off that permanent's own mana cost.
    #[test]
    fn a_permanent_without_a_mana_cost_has_no_discount() {
        let mut g = game();
        let mut defs = (*g.defs).clone();
        let mut two_faced = CardDef::creature("Front", "{2}{R}", 2, 2, Keywords::NONE);
        two_faced.back = Some(Box::new(CardDef::creature(
            "Back",
            "{2}{R}",
            4,
            4,
            Keywords::NONE,
        )));
        defs.push(two_faced);
        let mut small = CardDef::creature("Small", "{7}", 6, 6, Keywords::NONE);
        small.mana_ext.prototype = Some((cost("{1}{R}"), 2, 2, [false; 5]));
        defs.push(small);
        let front = defs.len() - 2;
        g.defs = std::sync::Arc::new(defs);
        let c = g.add_card(0, front, Zone::Battlefield);
        assert_eq!(g.w3cm_mana_cost(c), cost("{2}{R}"));
        g.obj_mut(c).transformed = true;
        assert_eq!(g.w3cm_mana_cost(c), ManaCost::default(), "a transforming back");
        let p = g.add_card(0, front + 1, Zone::Battlefield);
        assert_eq!(g.w3cm_mana_cost(p), cost("{7}"));
        g.obj_mut(p).prototyped = true;
        assert_eq!(g.w3cm_mana_cost(p), cost("{1}{R}"));
        g.obj_mut(p).eternalized = true;
        assert_eq!(g.w3cm_mana_cost(p), ManaCost::default());
        // And it's what the discount uses.
        g.obj_mut(c).entered_turn = g.turn;
        assert_eq!(g.w3cm_cost(0, c, cost("{4}{R}")), cost("{4}{R}"));
        g.obj_mut(c).transformed = false;
        assert_eq!(g.w3cm_cost(0, c, cost("{4}{R}")), cost("{2}"));
    }

    const LAND: usize = 0;
    const TWICE: usize = 1;
    const OTHER: usize = 2;
    const PLAIN: usize = 3;
    const HULK: usize = 4;
    const AGAIN: usize = 5;
    const FREE_X: usize = 6;

    fn power_up(d: &mut CardDef, mana: &str, effects: Vec<Effect>) {
        d.activated.push(Activated {
            mana: cost(mana),
            ability: Ability::new(vec![], effects),
            w3c_m_power_up: true,
            ..Activated::default()
        });
    }

    fn game() -> Game {
        let k = Keywords::NONE;
        // Two power-up abilities on one card.
        let mut twice = CardDef::creature("Twice", "{2}{R}", 2, 2, k);
        power_up(&mut twice, "{4}{R}", vec![Effect::CountersSelf { n: 1 }]);
        power_up(&mut twice, "{5}{R}", vec![Effect::CountersSelf { n: 2 }]);
        let mut other = CardDef::creature("Other", "{R}", 1, 1, k);
        power_up(&mut other, "{3}{R}", vec![Effect::CountersSelf { n: 1 }]);
        let mut plain = CardDef::creature("Plain", "{2}{R}", 2, 2, k);
        plain.activated.push(Activated {
            mana: cost("{4}{R}"),
            ability: Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
            ..Activated::default()
        });
        let mut hulk = CardDef::creature("Hulk", "{3}{R}", 4, 4, k);
        hulk.zones.w3c_m.others_cost_less = 3;
        power_up(&mut hulk, "{6}{R}", vec![Effect::CountersSelf { n: 5 }]);
        let mut again = CardDef::creature("Again", "{3}{R}", 4, 4, k);
        again.zones.w3c_m.additional_activation = true;
        let mut free_x = CardDef::creature("FreeX", "{4}{R}", 1, 1, k);
        power_up(
            &mut free_x,
            "{X}{R}{R}",
            vec![Effect::LaneW3cM(W3cMEffect::CountersX)],
        );
        let defs = vec![
            CardDef::basic_land("Mountain", crate::Color::Red),
            twice,
            other,
            plain,
            hulk,
            again,
            free_x,
        ];
        let mut g = Game::empty(std::sync::Arc::new(defs), 1, 0);
        g.auto_pass = false;
        for p in 0..2 {
            for _ in 0..20 {
                g.add_card(p, LAND, Zone::Library);
            }
        }
        g
    }

    fn begin(g: &mut Game) {
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            g.apply(Action::PassPriority).unwrap();
        }
    }

    fn lands(g: &mut Game, p: PlayerId, n: usize) {
        for _ in 0..n {
            g.add_card(p, LAND, Zone::Battlefield);
        }
    }

    fn offered(g: &Game, id: ObjId) -> Vec<usize> {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Activate(x, n) if x == id => Some(n),
                _ => None,
            })
            .collect()
    }

    fn activate(g: &mut Game, id: ObjId, n: usize) {
        g.apply(Action::Activate(id, n)).unwrap();
        while !g.items.is_empty() {
            g.apply(Action::PassPriority).unwrap();
        }
    }

    #[test]
    fn each_ability_once_and_each_object_anew() {
        let mut g = game();
        lands(&mut g, 0, 30);
        let a = g.add_card(0, TWICE, Zone::Battlefield);
        let b = g.add_card(0, TWICE, Zone::Battlefield);
        begin(&mut g);
        assert_eq!(offered(&g, a), vec![0, 1]);
        activate(&mut g, a, 0);
        assert_eq!(offered(&g, a), vec![1], "the other ability is tracked on its own");
        assert_eq!(offered(&g, b), vec![0, 1], "and so is another permanent");
        activate(&mut g, a, 1);
        assert_eq!((offered(&g, a), g.obj(a).counters), (vec![], 3));
        assert!(g.apply(Action::Activate(a, 0)).is_err());
        // A copied game carries the mark.
        let copy = g.clone();
        assert_eq!((offered(&copy, a), offered(&copy, b)), (vec![], vec![0, 1]));
        // It leaves and returns: a new object (CR 400.7), entered this turn.
        g.move_to(a, Zone::Exile);
        g.move_to(a, Zone::Battlefield);
        g.give_priority(0);
        assert_eq!(offered(&g, a), vec![0, 1]);
    }

    #[test]
    fn becoming_a_copy_changes_the_abilities_not_the_marks() {
        let mut g = game();
        lands(&mut g, 0, 30);
        let a = g.add_card(0, OTHER, Zone::Battlefield);
        begin(&mut g);
        activate(&mut g, a, 0);
        assert_eq!(offered(&g, a), Vec::<usize>::new());
        g.obj_mut(a).def = TWICE;
        g.give_priority(0);
        assert_eq!(
            offered(&g, a),
            vec![0, 1],
            "abilities it hasn't activated, by number or not"
        );
        g.obj_mut(a).def = OTHER;
        g.give_priority(0);
        assert_eq!(offered(&g, a), Vec::<usize>::new(), "its own, used already");
    }

    #[test]
    fn the_discount_is_for_the_turn_it_entered() {
        let mut g = game();
        lands(&mut g, 0, 2);
        let old = g.add_card(0, TWICE, Zone::Battlefield);
        begin(&mut g);
        assert_eq!(offered(&g, old), Vec::<usize>::new(), "{{4}}{{R}} with two lands");
        let new = g.add_card(0, TWICE, Zone::Hand);
        g.move_to(new, Zone::Battlefield);
        g.give_priority(0);
        assert_eq!(offered(&g, new), vec![0], "{{2}}; the other is {{3}}");
        // A new controller this turn isn't entering.
        g.obj_mut(old).since_turn = g.turn;
        assert_eq!(offered(&g, old), Vec::<usize>::new());
        activate(&mut g, new, 0);
        let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        assert_eq!((tapped, g.obj(new).counters), (2, 1), "and {{2}} is paid");
        // Next turn it's the full cost.
        lands(&mut g, 0, 2);
        while !(g.turn == 5 && g.step == Step::Main1) {
            let a = g.legal_actions();
            let pass = [Action::PassPriority, Action::FinishAttacks, Action::FinishBlocks];
            let a = pass.into_iter().find(|x| a.contains(x)).unwrap_or(a[0]);
            g.apply(a).unwrap();
        }
        assert_eq!(offered(&g, new), Vec::<usize>::new());
        lands(&mut g, 0, 2);
        g.give_priority(0);
        assert_eq!(offered(&g, new), vec![1], "{{5}}{{R}}, still unused");
    }

    #[test]
    fn hulk_and_wonder_man() {
        let mut g = game();
        lands(&mut g, 0, 1);
        let hulk = g.add_card(0, HULK, Zone::Battlefield);
        let other = g.add_card(0, OTHER, Zone::Battlefield);
        let plain = g.add_card(0, PLAIN, Zone::Battlefield);
        let theirs = g.add_card(1, OTHER, Zone::Battlefield);
        lands(&mut g, 1, 3);
        begin(&mut g);
        assert_eq!(offered(&g, other), vec![0], "{{3}}{{R}} less {{3}}");
        assert_eq!(offered(&g, hulk), Vec::<usize>::new(), "other creatures only");
        lands(&mut g, 0, 3);
        g.give_priority(0);
        assert_eq!(
            offered(&g, plain),
            Vec::<usize>::new(),
            "not a power-up: {{4}}{{R}}"
        );
        activate(&mut g, other, 0);
        assert_eq!(offered(&g, other), Vec::<usize>::new());
        g.add_card(0, AGAIN, Zone::Battlefield);
        g.give_priority(0);
        assert_eq!(offered(&g, other), vec![0], "an additional time");
        activate(&mut g, other, 0);
        assert_eq!(
            (offered(&g, other), g.obj(other).counters),
            (vec![], 2),
            "but only one more"
        );
        g.give_priority(1);
        assert_eq!(
            offered(&g, theirs),
            Vec::<usize>::new(),
            "an opponent's costs {{3}}{{R}}"
        );
    }

    #[test]
    fn the_discount_reaches_x() {
        let mut g = game();
        lands(&mut g, 0, 1);
        begin(&mut g);
        // {X}{R}{R} less {4}{R}: X up to 4 for {R}.
        let c = g.add_card(0, FREE_X, Zone::Hand);
        g.move_to(c, Zone::Battlefield);
        g.give_priority(0);
        let xs = |g: &Game| -> Vec<u8> {
            g.legal_actions()
                .into_iter()
                .filter_map(|a| match a {
                    Action::ActivateX { id, x, .. } if id == c => Some(x),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(xs(&g), vec![0, 1, 2, 3, 4]);
        g.apply(Action::ActivateX {
            id: c,
            n: 0,
            victim: None,
            x: 4,
        })
        .unwrap();
        while !g.items.is_empty() {
            g.apply(Action::PassPriority).unwrap();
        }
        assert_eq!((g.obj(c).counters, xs(&g)), (4, vec![]));
    }

    /// Nothing of this lane's is touched by a game without its cards.
    #[test]
    fn an_ordinary_ability_is_unchanged() {
        let mut g = game();
        lands(&mut g, 0, 10);
        let c = g.add_card(0, PLAIN, Zone::Hand);
        g.move_to(c, Zone::Battlefield);
        begin(&mut g);
        g.obj_mut(c).entered_turn = g.turn;
        for k in 1..=2 {
            assert_eq!(offered(&g, c), vec![0]);
            activate(&mut g, c, 0);
            let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
            assert_eq!((tapped, g.obj(c).counters), (5 * k, k as i32), "full price");
        }
        let s = &g.w3cm;
        assert!(s.used.is_empty() && s.kang_turns.is_empty() && s.locked_turn.is_none());
        assert!(s.next_spell.is_empty() && s.noted.is_empty());
    }
}
