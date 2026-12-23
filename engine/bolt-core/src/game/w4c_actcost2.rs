//! Cards push 4, core lane actcost2: more activation costs, on top of game/w4c_actcost.rs. Scripts in
//! bolt-cards/src/scripts/w4_c_actcost2.rs, tests in bolt-cards/tests/w4_c_actcost2.rs.
//!
//! - [`W4cActcost2Cost::x`]: an {X} the player announces first (CR 602.2b, 601.2b), read as the
//!   ability's X. It is how many objects the cost takes ("tap X untapped Knights": `objects`, with
//!   [`w4c_actcost2_x`]'s list as the parts), or it's in the mana cost beside other objects.
//! - [`W4cActcost2Cost::untap_self`]: {Q}; [`W4cActcost2Cost::boast`]: boast (CR 702.142), twice each
//!   turn with [`W4cActcost2Ext::boast_twice`] (Birgi).
//! - `W4cActcostWhat::nontoken`, `planeswalker` and `all_types`; the verb
//!   `ExileFromOneGraveyard` ("two creature cards from a single graveyard").
//! - `W3cHCost::w4c_plus_or_charge`: "Remove a +1/+1 counter or a charge counter from a permanent you
//!   control"; the player names the permanent, then the kind if it has both.
//! - `W3cHCost::w4c_from` ([`W4cActcost2From`]): a counter of any kind from one of these permanents, or
//!   from the source itself; [`W4cActcost2Cost::only_opponents`].
//! - `W4cActcostEffect::TransformCopyingExiled`: "As this transforms into ..., it becomes a copy of a
//!   creature card exiled with it, except ...", then a +1/+1 counter for each.
//!
//! The hooks are game/w4c_actcost.rs's, behind [`W4cActcostState::on`]; the others read a field that is
//! empty on every other card.

use super::*;

/// The rest of an activated ability's cost and its limits (`Activated::w4c_actcost2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cActcost2Cost {
    pub x: Option<W4cActcost2X>,
    /// {Q}: untap this permanent, which has to be tapped (CR 107.6, 602.5a).
    pub untap_self: bool,
    /// "Boast": only if this creature attacked this turn, and once each turn (CR 702.142a).
    pub boast: bool,
    /// The first object paid is the ability's `StackItem::extra` ("the sacrificed permanent's mana
    /// value"), read as it last existed (CR 608.2h).
    pub paid_in_extra: bool,
    /// The cards this cost exiles are "exiled with" the source.
    pub link_exiled: bool,
    /// "Only your opponents may activate this ability": with `LpPbExt::g13_any_player_activates`, and
    /// not its controller.
    pub only_opponents: bool,
}

/// "Remove a counter from a [permanent] you control" (`W3cHCost::w4c_from`). It keeps nothing out of a
/// mana payment, so it's for costs with no mana; a part with a `Take...` verb does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cActcost2From {
    pub what: W4cActcostWhat,
    /// "From this".
    pub this: bool,
}

/// An X in the cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cActcost2X {
    /// "X can't be 0": 1.
    pub least: u8,
    /// X is how many objects are paid: the cost's `parts` are [`w4c_actcost2_x`]'s, and the first X
    /// of them are used.
    pub objects: bool,
}

/// "X [objects]": as many parts of one object as X can be.
pub const fn w4c_actcost2_x(
    ways: &'static [(W4cActcostVerb, W4cActcostWhat)],
) -> [W4cActcostPart; W4C_ACTCOST2_MOST] {
    [W4cActcostPart { n: 1, more: 0, ways }; W4C_ACTCOST2_MOST]
}

/// The most objects an X counts here.
pub const W4C_ACTCOST2_MOST: usize = 99;

/// This lane's static text on a card (`LpPbExt::w4c_actcost2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cActcost2Ext {
    /// "Creatures you control can boast twice during each of your turns rather than once."
    pub boast_twice: bool,
    /// The card's text names a kind of counter of its own that isn't charge
    /// ([`w4c_actcost2_other_kind`]), so the counters in `Object::kind_counters` are of that kind.
    pub other_kind: bool,
    /// "Whenever ... equipped creature attacks, ... it": the attacker is kept for
    /// `W4cActcostEffect::PumpBearerPerEnergy`.
    pub equipped_attacks: bool,
}

/// This lane's part of [`W4cActcostState`].
#[derive(Clone, Debug, Default)]
pub struct W4cActcost2State {
    /// The creatures that attacked this turn, each as the object it was: (id, zcc, turn).
    attacked: Vec<(ObjId, u32, u32)>,
    /// Boasts this turn: (id, zcc, which ability, turn). Each boast ability has its own limit.
    boasts: Vec<(ObjId, u32, usize, u32)>,
    /// (source, its zcc, the card, its zcc in exile): cards exiled with a source by its cost.
    exiled: Vec<(ObjId, u32, ObjId, u32)>,
    /// (permanent, its zcc, how many times it has transformed).
    transforms: Vec<(ObjId, u32, i32)>,
    /// (source, which ability, how often the source had transformed) for the abilities of double-faced
    /// permanents on the stack, as each was put there.
    pushed: Vec<(ObjId, StackKind, i32)>,
    /// (Equipment, the creature that attacked with it, that creature's zcc, turn): the latest attack.
    bearers: Vec<(ObjId, ObjId, u32, u32)>,
}

/// Whether a card's text names a counter of its own kind other than charge. Kinds the engine counts
/// apart (+1/+1, stun, shield, loyalty, keyword counters, ...) don't matter here.
pub fn w4c_actcost2_other_kind(text: &str) -> bool {
    const KNOWN: &str =
        "+1/+1 -1/-1 \u{2212}1/\u{2212}1 stun shield loyalty lore time quest finality decayed \
        corpse incubation soul revival fellowship bait slime poison rad energy experience ticket defense \
        flying strike deathtouch hexproof indestructible lifelink menace reach trample vigilance haste \
        shadow counters a an the of those that these more fewer other all any each no one two three four \
        five six seven eight nine ten x many additional may to then and or can't cannot with you first \
        would it had have moved extra";
    let lower = text.to_lowercase();
    if lower.contains("charge counter") {
        return false;
    }
    let mut before = "";
    for word in lower.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && !"+-\u{2212}/".contains(c));
        // At the start of a sentence "Counter target spell" is a verb.
        let ends = before.ends_with(['.', ':', '\u{2014}', '\u{2022}']);
        let kind = before.trim_matches(|c: char| !c.is_alphanumeric() && !"+-\u{2212}/".contains(c));
        if (bare == "counter" || bare == "counters")
            && !ends
            && !kind.is_empty()
            && !KNOWN.split(' ').any(|k| k == kind)
        {
            return true;
        }
        before = word;
    }
    false
}

impl Game {
    /// Turns the shared hooks on for a card with one of this lane's costs (`Game::note_def_gates`).
    pub(in crate::game) fn w4ca2_note(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4ca.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.activated
                .iter()
                .any(|a| a.w4c_actcost2 != W4cActcost2Cost::default())
                || f.lp_pb.w4c_actcost2.equipped_attacks
        });
    }

    // ---- X ----

    /// The parts of ability `n` of `id`'s cost, for this X where X counts them.
    pub(in crate::game) fn w4ca2_parts(
        &self,
        id: ObjId,
        n: usize,
        parts: &'static [W4cActcostPart],
        x: u8,
    ) -> &'static [W4cActcostPart] {
        match self.activated_of(id, n).w4c_actcost2.x {
            Some(W4cActcost2X { objects: true, .. }) => &parts[..parts.len().min(x as usize)],
            _ => parts,
        }
    }

    /// Whether ability `n` of `id` has an X this lane announces.
    pub(in crate::game) fn w4ca2_has_x(&self, id: ObjId, n: usize) -> bool {
        self.activated_of(id, n).w4c_actcost2.x.is_some()
    }

    /// Every X the ability can be activated with: the whole cost payable, and legal targets for it
    /// (targets are chosen before anything is paid, CR 601.2c, 601.2h).
    pub(in crate::game) fn w4ca2_offers(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        x_cost: W4cActcost2X,
    ) -> Vec<Action> {
        let a = self.activated_of(id, n);
        let all = a.w4c_actcost.parts;
        let ability = &a.ability;
        let most = if x_cost.objects {
            let b = self.w4ca_bill(p, id, n, 0);
            all.first()
                .map_or(0, |part| self.w4ca_units(&b, part, &[]).len())
                .min(all.len())
        } else {
            self.cast_x_max(p) as usize
        };
        let item = |x| StackItem {
            kind: StackKind::Activated(n),
            x,
            ..Game::casting(id, p)
        };
        let targets = |x: u8| {
            if !ability.targets_exactly_x {
                return self.trigger_can_target(&item(x), ability);
            }
            // "X target creature cards": X different ones (CR 601.2c).
            let Some(f) = ability.targets.first() else {
                return true;
            };
            let legal = self
                .candidates(f, p)
                .into_iter()
                .filter(|&t| self.slot_ok(&item(x), f, t))
                .count();
            (x as usize) <= legal.min(ability.targets.len())
        };
        (x_cost.least..=most.min(99) as u8)
            .take_while(|&x| {
                let parts = self.w4ca2_parts(id, n, all, x);
                self.w4ca2_payable(&self.w4ca_bill(p, id, n, x), parts)
            })
            .filter(|&x| targets(x))
            .map(|x| Action::ActivateX {
                id,
                n,
                victim: None,
                x,
            })
            .collect()
    }

    fn w4ca2_payable(&self, b: &Bill, parts: &'static [W4cActcostPart]) -> bool {
        if parts.is_empty() {
            return self.w4ca_plan(b, &[]).is_some();
        }
        // The objects that make no mana first; only if that fails, every way to begin.
        let sources: Vec<ObjId> = self.untapped_sources(b.p).into_iter().map(|e| e.0).collect();
        self.w4ca_fill(b, parts, &[], &sources)
            .is_some_and(|c| self.w4ca_plan(b, &self.w4ca_paid(b, parts, &c)).is_some())
            || !self.w4ca_next(b, parts, &[]).is_empty()
    }

    // ---- what can pay ----

    /// Whether the card types and the token part of `w` fit `x` (of types `t`), `typed` being the
    /// answer for the types in game/w4c_actcost.rs.
    pub(in crate::game) fn w4ca2_typed(&self, w: &W4cActcostWhat, x: ObjId, t: Types, typed: bool) -> bool {
        let any = w.artifact || w.creature || w.land || w.instant || w.sorcery || w.or_token;
        let typed = if w.all_types {
            (!w.artifact || t.artifact) && (!w.creature || t.creature) && (!w.land || t.land)
        } else if w.planeswalker {
            t.planeswalker || (any && typed)
        } else {
            typed
        };
        typed && !(w.nontoken && self.is_token(x))
    }

    /// The cards in graveyards `ExileFromOneGraveyard` can take after `chosen`: any graveyard's for the
    /// first, then only that one's.
    pub(in crate::game) fn w4ca2_one_graveyard(
        &self,
        part: &W4cActcostPart,
        chosen: &[ObjId],
        v: &mut Vec<ObjId>,
    ) {
        let one = part
            .ways
            .iter()
            .any(|w| w.0 == W4cActcostVerb::ExileFromOneGraveyard);
        if let (true, Some(&first)) = (one, chosen.first()) {
            let owner = self.obj(first).owner;
            v.retain(|&x| self.obj(x).owner == owner);
        }
    }

    /// Whether the parts of the cost with nothing to pick can be paid, and its limits allow it.
    pub(in crate::game) fn w4ca2_cost_ok(&self, p: PlayerId, id: ObjId, a: &Activated) -> bool {
        let c = &a.w4c_actcost2;
        (!c.untap_self
            || (self.can_untap_for_cost(id)
                && !self.attached_aura_has(id, |d| d.enchanted_cant_become_untapped)))
            && (!c.boast || self.w4ca2_may_boast(p, id, a))
            && !(c.only_opponents && self.obj(id).controller == p)
    }

    /// `Game::activate`: the first object paid, for the ability to read.
    pub(in crate::game) fn w4ca2_extra(&self, id: ObjId, n: usize, extra: Option<ObjId>) -> Option<ObjId> {
        if self.activated_of(id, n).w4c_actcost2.paid_in_extra {
            self.w4ca.picks.first().copied()
        } else {
            extra
        }
    }

    /// `w4ca_pay`, once the objects are paid.
    pub(in crate::game) fn w4ca2_pay(&mut self, id: ObjId, n: usize, picks: &[ObjId]) {
        let c = self.activated_of(id, n).w4c_actcost2;
        if c.untap_self && self.obj(id).zone == Zone::Battlefield {
            self.untap_by_effect(id);
        }
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        if c.boast {
            self.w4ca.second.boasts.retain(|e| e.3 == turn);
            self.w4ca.second.boasts.push((id, zcc, n, turn));
        }
        if c.link_exiled {
            for &x in picks {
                // Not a commander that went to the command zone instead (CR 903.9b).
                if self.obj(x).zone == Zone::Exile {
                    let z = self.obj(x).zcc;
                    self.w4ca.second.exiled.push((id, zcc, x, z));
                }
            }
        }
    }

    // ---- boast (CR 702.142) ----

    /// `c` was declared as an attacker.
    pub(in crate::game) fn w4ca2_attacked(&mut self, c: ObjId) {
        let (zcc, turn) = (self.obj(c).zcc, self.turn);
        self.w4ca.second.attacked.retain(|e| e.2 == turn);
        self.w4ca.second.attacked.push((c, zcc, turn));
        let gear: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&e| self.obj(e).attached_to == Some((c, zcc)))
            .filter(|&e| self.def_of(e).lp_pb.w4c_actcost2.equipped_attacks)
            .collect();
        for e in gear {
            self.w4ca.second.bearers.retain(|b| b.0 != e);
            self.w4ca.second.bearers.push((e, c, zcc, turn));
        }
    }

    fn w4ca2_may_boast(&self, p: PlayerId, id: ObjId, a: &Activated) -> bool {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        if !self.w4ca.second.attacked.contains(&(id, zcc, turn)) {
            return false;
        }
        let boasts = &self.w4ca.second.boasts;
        let done = boasts
            .iter()
            .filter(|&&(x, z, n, t)| (x, z, t) == (id, zcc, turn) && self.activated_of(id, n) == a)
            .count();
        let twice = p == self.active
            && self.permanents(p).any(|x| {
                !self.obj(x).face_down
                    && self.def_of(x).lp_pb.w4c_actcost2.boast_twice
                    && !self.lost_abilities(x)
            });
        done < 1 + usize::from(twice)
    }

    // ---- counters ----

    /// Whether a counter of kind `k` (`Game::w3ch_counters`) on `id` is a +1/+1 or a charge counter.
    pub(in crate::game) fn w4ca2_plus_or_charge(&self, id: ObjId, k: u8) -> bool {
        k == 0 || (k == 9 && !self.def_of(id).lp_pb.w4c_actcost2.other_kind)
    }

    /// `Game::w3ch_cost_from`: whether `x` can give a counter for this cost of `src`.
    pub(in crate::game) fn w4ca2_counter_ok(&self, src: ObjId, x: ObjId, c: &crate::card::W3cHCost) -> bool {
        c.w4c_from
            .is_none_or(|f| (!f.this || x == src) && self.w4ca_is(src, &f.what, x))
            && (!c.w4c_plus_or_charge
                || self
                    .w3ch_counters(x)
                    .iter()
                    .any(|&(k, n)| n > 0 && self.w4ca2_plus_or_charge(x, k)))
    }

    // ---- effects ----

    /// "If it has greater power than this, put a +1/+1 counter on this", as it resolves (CR 603.4);
    /// the creature's last known power once it's gone (CR 608.2h).
    pub(in crate::game) fn w4ca2_counter_if_weaker(&mut self, item: &StackItem) {
        let src = item.source;
        if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
            return;
        }
        let Some(x) = item.extra else { return };
        let power = if self.obj(x).zone == Zone::Battlefield {
            self.power(x)
        } else {
            self.obj(x).last_power
        };
        if power > self.power(src) {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.push_front(Effect::CountersSelf { n: 1 });
            }
        }
    }

    /// The cards the latest payment of `src`'s cost exiled that are still in exile. (A source its own
    /// cost sacrifices has no other such ability waiting.)
    pub(in crate::game) fn w4ca2_exiled_last(&self, src: ObjId) -> Vec<ObjId> {
        let all = &self.w4ca.second.exiled;
        let last = all.iter().rev().find(|e| e.0 == src).map(|e| e.1);
        all.iter()
            .filter(|&&(s, z, c, cz)| {
                let o = self.obj(c);
                s == src && Some(z) == last && o.zone == Zone::Exile && o.zcc == cz
            })
            .map(|e| e.2)
            .collect()
    }

    /// `bottom` goes to the bottom of its owner's library, the other card onto the battlefield tapped.
    pub(in crate::game) fn w4ca2_one_returns(&mut self, cards: &[ObjId], bottom: ObjId) {
        self.lppa_to_library_bottom(bottom);
        for &c in cards.iter().filter(|&&c| c != bottom) {
            self.move_to(c, Zone::Battlefield);
            if self.obj(c).zone == Zone::Battlefield {
                self.obj_mut(c).tapped = true;
            }
        }
    }

    /// `src` died: its owner draws a card for each -1/-1 counter it had, and each other player loses that
    /// much life.
    pub(in crate::game) fn w4ca2_owner_draws(&mut self, src: ObjId) {
        let n = self.w3ch_count_on(src, crate::effect::W3cHKinds::MINUS);
        let owner = self.obj(src).owner;
        if n <= 0 {
            return;
        }
        if !self.has_left(owner) {
            for _ in 0..n {
                self.draw(owner);
            }
        }
        let others: Vec<PlayerId> = self.opponents(owner).collect();
        for q in others {
            self.lose_life(q, n);
        }
    }

    /// The creature that attacked with `item`'s source attached gets +X/+X, X its player's energy.
    pub(in crate::game) fn w4ca2_pump_bearer(&mut self, item: &StackItem, legal: &[bool]) {
        let turn = self.turn;
        let bearer = self.w4ca.second.bearers.iter().find(|b| b.0 == item.source);
        let Some(&(_, c, zcc, t)) = bearer else { return };
        let o = self.obj(c);
        if t != turn || o.zone != Zone::Battlefield || o.zcc != zcc {
            return;
        }
        let n = self.players[item.controller].energy.min(i32::MAX as u32) as i32;
        let that = StackItem {
            source: c,
            source_zcc: Some(zcc),
            ..item.clone()
        };
        let pump = Effect::PumpSelf {
            power: n,
            toughness: n,
        };
        self.run_effect(&that, legal, pump);
    }

    /// `id` transformed (`Game::lppa_transformed`).
    pub(in crate::game) fn w4ca2_transformed(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let all = &mut self.w4ca.second.transforms;
        match all.iter_mut().find(|e| (e.0, e.1) == (id, zcc)) {
            Some(e) => e.2 += 1,
            None => all.push((id, zcc, 1)),
        }
    }

    fn w4ca2_transforms(&self, id: ObjId) -> i32 {
        let zcc = self.obj(id).zcc;
        let all = &self.w4ca.second.transforms;
        all.iter().find(|e| (e.0, e.1) == (id, zcc)).map_or(0, |e| e.2)
    }

    /// `Game::push_item`: notes how often the source of an activated or triggered ability has transformed
    /// so far, if it's double-faced. A copy of an ability gets its own note.
    pub(in crate::game) fn w4ca2_pushed(&mut self, item: &StackItem) {
        let (src, kind) = (item.source, item.kind);
        if !matches!(
            kind,
            StackKind::Activated(_) | StackKind::Trigger(_) | StackKind::Loyalty(_)
        ) || self.defs[self.obj(src).def].back.is_none()
        {
            return;
        }
        // The notes of the same ability still on the stack are the first ones, in stack order.
        let mut waiting = self.w4ca2_waiting(src, kind);
        let turns = self.w4ca2_transforms(src);
        let notes = &mut self.w4ca.second.pushed;
        notes.retain(|e| {
            let same = (e.0, e.1) == (src, kind);
            if same && waiting > 0 {
                waiting -= 1;
                return true;
            }
            !same
        });
        notes.push((src, kind, turns));
    }

    /// How often ability `kind` of `src` is on the stack.
    fn w4ca2_waiting(&self, src: ObjId, kind: StackKind) -> usize {
        self.items
            .iter()
            .filter(|i| (i.source, i.kind) == (src, kind))
            .count()
    }

    /// "If an activated or triggered ability of a permanent ... tries to transform it, the permanent does
    /// so only if it hasn't transformed or converted since the ability was put onto the stack" (CR
    /// 701.27g). True for an ability of something else that transforms `item`'s source. If the same
    /// ability of the same permanent is on the stack twice, with a transformation in between, and the
    /// lower one is countered, the upper one reads the lower one's note.
    pub(in crate::game) fn w4ca2_may_turn(&self, item: &StackItem) -> bool {
        let (src, kind) = (item.source, item.kind);
        if self.resolving.as_ref().is_none_or(|r| r.item.source != src) {
            return true;
        }
        if self.w4bugs28_source_is_new(item) {
            return false; // it left and came back as another object (CR 400.7; game/w4c_bugs28.rs)
        }
        let below = self.w4ca2_waiting(src, kind);
        let notes = &self.w4ca.second.pushed;
        let mut mine = notes.iter().filter(|e| (e.0, e.1) == (src, kind));
        mine.nth(below).is_none_or(|e| e.2 == self.w4ca2_transforms(src))
    }

    /// The creature cards exiled with `src` that are still in exile.
    pub(in crate::game) fn w4ca2_exiled(&self, src: ObjId) -> Vec<ObjId> {
        let zcc = self.obj(src).zcc;
        self.w4ca
            .second
            .exiled
            .iter()
            .filter(|&&(s, z, c, cz)| {
                let o = self.obj(c);
                (s, z) == (src, zcc) && o.zone == Zone::Exile && o.zcc == cz && self.def_of(c).types.creature
            })
            .map(|e| e.2)
            .collect()
    }

    /// Whether `item`'s source can transform by it: still there, and it hasn't transformed since the
    /// ability was put on the stack, not even there and back (CR 701.27g).
    pub(in crate::game) fn w4ca2_can_transform(&self, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        o.zone == Zone::Battlefield
            && self.still_same_source(item)
            && !o.transformed
            && self.w4ca2_may_turn(item)
            && self.defs[o.def].back.is_some()
    }

    /// `src` transforms, becoming a copy of `card` as it does (CR 614.1e), then gets its counters.
    pub(in crate::game) fn w4ca2_transform(
        &mut self,
        src: ObjId,
        card: Option<ObjId>,
        rider: crate::effect::W3cRider,
    ) {
        let count = self.w4ca2_exiled(src).len();
        self.obj_mut(src).transformed = true;
        self.resync_static_source(src);
        if let Some(card) = card {
            let item = StackItem {
                extra: Some(card),
                ..Game::casting(src, self.obj(src).controller)
            };
            let copy = crate::effect::W3cCEffect::Become {
                who: crate::effect::W3cObjs::Source,
                of: crate::effect::W3cObjs::Extra,
                rider: Some(rider),
                until: crate::effect::W3cUntil::ForGood,
            };
            self.w3cc_effect(&item, &[], copy);
        }
        self.fire_source(src, When::TransformsIntoThisFace);
        self.lppa_transformed(src); // Norn's Inquisitor (game/lp_pa.rs)
        if count > 0 {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.push_front(Effect::CountersSelf {
                    n: count.min(99) as i32,
                });
            }
        }
    }
}
