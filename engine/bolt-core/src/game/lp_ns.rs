//! Lane NS: three engine-wide mechanisms for parked cards (Nelly NL 1602, Angels NL 101). Each is
//! reached only through its own trigger condition, flag or effect, so every other card plays as
//! before.
//!
//! - Damage to a player prevented (CR 615): every prevention of damage that would be dealt to a
//!   player in `Game::deal_damage` reports the prevented amount through
//!   [`Game::lpns_damage_prevented`], which fires `When::DamageToYouPrevented` (Selfless Squire).
//! - Feather, Radiant Arbiter (CR 707.10): a noncreature spell its controller casts that targets
//!   only Feather triggers it (`Game::lpns_spell_cast`, which keeps the spell as cast in
//!   `LpNsState::feather_spells`); as the trigger resolves its controller chooses other creatures
//!   one at a time and pays {2} for each (`Decision::LpNsFeatherCopies`), and each copy targets its
//!   creature. Copies of permanent spells become tokens (CR 707.10f, `Game::continue_resolving`).
//! - Miracle (CR 702.94): `Game::draw_now` reports each draw (`Game::lpns_drew`); a card with
//!   `LpNsExt::miracle` that is the first card its owner drew this turn waits in
//!   `LpNsState::miracle_pending`. Before anyone next gets priority (`Game::give_priority`), its
//!   owner chooses whether to reveal it (`Decision::LpNsMiracleReveal`); revealing puts its
//!   `When::LpNsMiracle` trigger with the other waiting triggers. As that resolves, if the card is
//!   still in hand, a one-spell cast window offers only the miracle cast (`Game::cast_modes`,
//!   paid with the miracle cost in `Game::cast_cost`, {X} chosen with `Decision::ChooseCastX`);
//!   passing declines. Casting during the resolution ignores timing (CR 702.94a, 608.2g).
//!   The one simplification: the reveal is asked at the next priority check rather than in the
//!   middle of the effect that drew the card (no player gets priority in between; if the card has
//!   left the hand by then, there's nothing to reveal and no trigger, as there would be none to
//!   cast).

use super::*;
use crate::effect::LpNsEffect;

/// Lane NS's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpNsState {
    /// Spells that triggered Feather, as they were put on the stack (what the copies copy, even if
    /// the spell has left the stack by the time the trigger resolves, as `cast_snapshots`).
    pub feather_spells: Vec<StackItem>,
    /// The spell `Decision::LpNsFeatherCopies` is about.
    pub feather_spell: Option<StackItem>,
    /// Miracle cards drawn as their owner's first draw of the turn, not yet offered for the reveal:
    /// (card, its zcc in hand, the turn).
    pub miracle_pending: Vec<(ObjId, u32, u32)>,
    /// Revealed miracle cards whose trigger hasn't resolved yet: (card, zcc in hand, turn).
    pub miracle_revealed: Vec<(ObjId, u32, u32)>,
    /// Who gets priority once the reveal is answered.
    pub miracle_then: PlayerId,
    /// The miracle card open in the current cast window (only its miracle cost is offered).
    pub miracle_casts: Vec<ObjId>,
}

impl Game {
    /// CR 615: `amount` damage that would have been dealt to `target` was prevented. If `target` is
    /// a player, "Whenever damage that would be dealt to you is prevented" triggers for them, the
    /// amount as the item's amount ("that many"). Prevention of damage to a permanent doesn't count.
    pub(super) fn lpns_damage_prevented(&mut self, target: Target, amount: i32) {
        let Target::Player(p) = target else {
            return;
        };
        if amount <= 0 {
            return;
        }
        let before = self.triggered.len();
        self.fire(p, When::DamageToYouPrevented, None);
        for t in &mut self.triggered[before..] {
            t.amount = amount;
        }
    }

    pub(super) fn lpns_effect(&mut self, item: &StackItem, _legal: &[bool], e: LpNsEffect) {
        let p = item.controller;
        match e {
            LpNsEffect::FeatherCopies => {
                let Some(card) = item.extra else {
                    return;
                };
                let Some(i) = self.lpns.feather_spells.iter().rposition(|s| s.source == card) else {
                    return;
                };
                let snap = self.lpns.feather_spells.remove(i);
                if self.lpns_feather_options(&snap, item.source, &[]).is_empty()
                    || !self.lpns_can_pay_two(p, 1)
                {
                    return; // nothing to choose
                }
                self.lpns.feather_spell = Some(snap);
                self.ask(
                    p,
                    Decision::LpNsFeatherCopies {
                        feather: item.source,
                        chosen: Vec::new(),
                    },
                );
            }
            LpNsEffect::MiracleCastWindow => {
                let c = item.source;
                let o = self.obj(c);
                let (zone, zcc, owner) = (o.zone, o.zcc, o.owner);
                let revealed = self
                    .lpns
                    .miracle_revealed
                    .iter()
                    .position(|e| e.0 == c && e.1 == zcc);
                if let Some(i) = revealed {
                    self.lpns.miracle_revealed.remove(i);
                }
                if zone != Zone::Hand || revealed.is_none() {
                    return; // it left the hand: nothing to cast
                }
                self.lpns.miracle_casts.push(c);
                self.free_casts.push(c);
                self.free_caster = owner;
                self.free_casts_one = true;
            }
        }
    }

    /// Miracle (CR 702.94a): `p` just drew `card`. If it's the first card they drew this turn and
    /// it has miracle, its reveal is offered before anyone next gets priority.
    pub(super) fn lpns_drew(&mut self, p: PlayerId, card: ObjId) {
        if self.w4cmdr3.on && self.w4cmdr3_drew(p, card) {
            return; // Aminatou (game/w4c_cmdr3.rs)
        }
        let granted = self.lppb.g5.miracle_seen && self.g5_miracle_granted(card); // Lorehold (game/grow5.rs)
        if self.turn == 0
            || self.draws_this_turn[p] != 1
            || (self.def_of(card).lp_ns.miracle.is_none() && !granted)
        {
            return; // the opening hand isn't drawn "this turn"
        }
        let (zcc, turn) = (self.obj(card).zcc, self.turn);
        self.lpns.miracle_pending.push((card, zcc, turn));
    }

    /// `give_priority`'s hook: asks the owner of a waiting miracle card, still in their hand,
    /// whether to reveal it. Returns true if that decision is now pending.
    pub(super) fn lpns_ask_miracle_reveal(&mut self, then: PlayerId) -> bool {
        while !self.lpns.miracle_pending.is_empty() {
            let (c, zcc, turn) = self.lpns.miracle_pending.remove(0);
            let o = self.obj(c);
            if o.zone != Zone::Hand || o.zcc != zcc || turn != self.turn {
                continue;
            }
            let owner = o.owner;
            self.lpns.miracle_then = then;
            self.ask(owner, Decision::LpNsMiracleReveal { card: c });
            return true;
        }
        false
    }

    /// `Decision::LpNsMiracleReveal` answered: `Yes` reveals `card`, and its miracle trigger
    /// (CR 702.94a: "When you reveal this card this way") waits to go on the stack.
    pub(super) fn lpns_miracle_answer(&mut self, card: ObjId, a: Action) {
        if self.w4cmdr3.on && self.w4cmdr3_miracle_answer(card, a) {
            return; // Aminatou (game/w4c_cmdr3.rs)
        }
        if a == Action::Yes {
            let n = self
                .def_of(card)
                .triggers
                .iter()
                .position(|t| t.when == When::LpNsMiracle);
            if let Some(n) = n {
                let (zcc, turn, owner) = (self.obj(card).zcc, self.turn, self.obj(card).owner);
                self.lpns.miracle_revealed.retain(|e| e.2 == turn);
                self.lpns.miracle_revealed.push((card, zcc, turn));
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(card, owner)
                });
            } else if self.g5_miracle_granted(card) {
                // Lorehold's granted miracle: its trigger, the card as `extra` (game/grow5.rs).
                let (zcc, turn, owner) = (self.obj(card).zcc, self.turn, self.obj(card).owner);
                if let Some((lorehold, n)) = self.g5_lorehold(owner) {
                    self.lpns.miracle_revealed.retain(|e| e.2 == turn);
                    self.lpns.miracle_revealed.push((card, zcc, turn));
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(card),
                        ..Game::casting(lorehold, owner)
                    });
                }
            }
        }
        let then = self.lpns.miracle_then;
        self.give_priority(then);
    }

    /// Whether casting `c` with `Action::CastAlternative` is its miracle cast with {X} to choose.
    pub(super) fn lpns_miracle_x(&self, c: ObjId) -> bool {
        self.lpns.miracle_casts.contains(&c) && self.def_of(c).lp_ns.miracle.is_some_and(|m| m.x > 0)
    }

    /// Feather: the spell `item` was just cast (CR 601.2i). If it's a noncreature spell whose
    /// targets are all one creature its caster controls with Feather's trigger, that triggers, the
    /// spell as `extra`; the spell is kept as cast for the copies.
    pub(super) fn lpns_spell_cast(&mut self, item: &StackItem) {
        if item.kind != StackKind::Spell || self.types_of(item.source).creature {
            return;
        }
        let Some(&Chosen::Object(f, z)) = item.targets.first() else {
            return;
        };
        if !item.targets.iter().all(|&t| t == Chosen::Object(f, z)) {
            return; // "targets only Feather"
        }
        let o = self.obj(f);
        if o.zone != Zone::Battlefield || o.zcc != z || o.controller != item.controller {
            return;
        }
        if !self
            .def_of(f)
            .triggers
            .iter()
            .any(|t| t.when == When::LpNsCastNoncreatureTargetingOnlyThis)
        {
            return;
        }
        let before = self.triggered.len();
        self.fire_source(f, When::LpNsCastNoncreatureTargetingOnlyThis);
        if self.triggered.len() == before {
            return; // lost its abilities
        }
        for t in &mut self.triggered[before..] {
            t.extra = Some(item.source); // "that spell"
        }
        self.lpns.feather_spells.retain(|s| s.source != item.source);
        self.lpns.feather_spells.push(item.clone());
    }

    /// The other creatures the spell `snap` could target (every one of its targets: they were all
    /// Feather), not `feather` and not already `chosen`, as `snap`'s controller chooses targets.
    fn lpns_feather_options(&self, snap: &StackItem, feather: ObjId, chosen: &[ObjId]) -> Vec<ObjId> {
        let filters = self.ability_of(snap).targets.clone();
        if filters.is_empty() {
            return Vec::new();
        }
        self.battlefield
            .iter()
            .copied()
            .filter(|&c| c != feather && !chosen.contains(&c) && self.types_of(c).creature)
            .filter(|&c| {
                filters.iter().all(|f| {
                    self.target_ok(f, snap.controller, Target::Object(c))
                        && self.slot_ok(snap, f, Target::Object(c))
                })
            })
            .collect()
    }

    /// Whether `p` can pay {2} `n` times.
    fn lpns_can_pay_two(&self, p: PlayerId, n: usize) -> bool {
        let cost = ManaCost {
            generic: (2 * n).min(u8::MAX as usize) as u8,
            ..ManaCost::default()
        };
        self.can_pay(p, &cost, None)
    }

    pub(super) fn lpns_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpNsFeatherCopies { feather, chosen } => {
                let mut v = Vec::new();
                if let Some(snap) = &self.lpns.feather_spell {
                    if self.lpns_can_pay_two(p, chosen.len() + 1) {
                        v.extend(
                            self.lpns_feather_options(snap, *feather, chosen)
                                .into_iter()
                                .map(Action::Pick),
                        );
                    }
                }
                if !chosen.is_empty() {
                    v.push(Action::Yes);
                }
                v.push(Action::No);
                v
            }
            Decision::LpNsMiracleReveal { .. } => vec![Action::Yes, Action::No],
            _ => Vec::new(),
        }
    }

    pub(super) fn lpns_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::LpNsFeatherCopies { feather, mut chosen }, Action::Pick(c)) => {
                chosen.push(c);
                self.ask(p, Decision::LpNsFeatherCopies { feather, chosen });
            }
            (Decision::LpNsFeatherCopies { chosen, .. }, Action::Yes) => {
                let snap = self.lpns.feather_spell.take().expect("Feather's spell");
                let cost = ManaCost {
                    generic: (2 * chosen.len()).min(u8::MAX as usize) as u8,
                    ..ManaCost::default()
                };
                self.pay_mana(p, &cost, None);
                let slots = snap.targets.len();
                for c in chosen {
                    // CR 707.10: a copy, controlled by Feather's controller, targeting that creature.
                    let copy = StackItem {
                        kind: StackKind::SpellCopy,
                        controller: p,
                        targets: vec![Chosen::Object(c, self.obj(c).zcc); slots],
                        ..snap.clone()
                    };
                    self.ward_check(&copy);
                    self.push_item(copy);
                    self.copied_or_cast_instant_sorcery(p, snap.source);
                }
            }
            (Decision::LpNsFeatherCopies { .. }, Action::No) => {
                self.lpns.feather_spell = None;
            }
            (d, a) => unreachable!("legal action {a:?} unhandled for {d:?}"),
        }
    }
}
