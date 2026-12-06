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
        }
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
