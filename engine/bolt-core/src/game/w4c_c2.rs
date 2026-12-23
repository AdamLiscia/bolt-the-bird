//! Push 4, core lane C2: copying activated and triggered abilities (CR 707.10), "whenever you copy a
//! spell", and the legend rule switched off for some permanents.
//!
//! - **Abilities as targets** ([`W4cC2Only::Stack`]). The target is the ability's source, as
//!   `Filter::abilities` does it, but every ability on the stack counts, also one whose source has
//!   left (CR 113.7a) or is itself a spell. If the source has several abilities (or spell and ability)
//!   there that fit, its controller is asked which one ([`W4cC2Why::Which`]) before anyone gets
//!   priority.
//! - **"That spell", "that ability"**: a trigger of this lane keeps what it's about in
//!   [`W4cC2State::refs`], its `StackItem::amount` being the number, so it can still be copied once it
//!   has left the stack (CR 608.2h).
//! - **"Whenever you copy a spell"** fires from `Game::push_item`, the one place a stack entry is
//!   put onto the stack, so once for each copy, whichever effect made it. A copy isn't cast and an
//!   ability's copy isn't activated: neither goes through `finish_cast` or `pay_activation`.
//!
//! - **"For each it could target"**: `Game::w4c2_put_in_order` has the copies' controller choose their
//!   order (CR 707.10d), Radiate's, Zada's and Mirrorwing Dragon's too.
//!
//! Everything else here does nothing unless a card with this lane's pieces is in the game
//! ([`W4cC2State::on`]), except how a copy is put onto the stack (`Game::w4c2_place`: what it's about
//! stays, its targets are chosen anew) and that a copied Adventure or Omen isn't a permanent spell.

use super::*;
use crate::effect::{
    W3cCEffect, W3cObjs, W3cRider, W3cSpell, W3cTimes, W3cTokens, W4cC2Effect, W4cC2Kind, W4cC2Legends,
    W4cC2Only, W4cC2Source, W4cC2Stack, W4cC2Times, W4cC2When,
};

#[derive(Clone, Debug, Default)]
pub struct W4cC2State {
    /// A card in the game uses this lane's pieces: until then every hook does nothing.
    pub on: bool,
    /// What triggers and targets refer to.
    refs: Vec<Ref>,
    /// The number of the last one.
    last_ref: i32,
    /// Stack entries (by position) whose target has several abilities on the stack that fit.
    asking: Vec<usize>,
    /// The activation whose costs are being paid.
    paying: Option<Paying>,
    /// Permanents that left the battlefield while their abilities may be on the stack: the object,
    /// its zone-change count there, what it was, and whether it was tapped.
    left: Vec<(ObjId, u32, Types, bool)>,
    /// The turn, and who has cast an instant spell in it.
    instants: (u32, Vec<PlayerId>),
    /// The counters a permanent about to enter as a copy enters with.
    counters: Vec<(ObjId, Counters)>,
    /// The loyalty and time counters the last of them got, for its own to be added to: the object,
    /// its zone-change count, and how many.
    copied_own: Option<(ObjId, u32, i32, u8)>,
    /// Cards exiled with a permanent: it, its zone-change count, the card and the card's.
    exiled: Vec<(ObjId, u32, ObjId, u32)>,
}

/// A spell or ability something refers to.
#[derive(Clone, Debug)]
struct Ref {
    n: i32,
    item: StackItem,
    /// The life paid to activate it.
    life: i32,
}

#[derive(Clone, Debug)]
struct Paying {
    id: ObjId,
    n: usize,
    /// It's an ability of an artifact or creature.
    artifact_or_creature: bool,
    /// Its mana is being paid: life and sacrifices for mana don't count.
    mana: bool,
    /// Abilities activated for that mana whose own mana is being paid.
    nested: u8,
    life: i32,
    sacrificed: bool,
}

/// The counters on a permanent, by kind.
#[derive(Clone, Debug)]
struct Counters {
    plus: i32,
    stun: i32,
    incubation: i32,
    soul: i32,
    revival: i32,
    fellowship: i32,
    bait: i32,
    quest: i32,
    slime: i32,
    kind: i32,
    loyalty: i32,
    lore: u8,
    time: u8,
    shield: u8,
    keywords: Keywords,
    finality: bool,
    decayed: bool,
    corpse: bool,
}

/// What a [`Decision::W4cC2Ask`] asks.
#[derive(Clone, Debug, PartialEq)]
pub enum W4cC2Why {
    /// Which ability (or spell) of the chosen source the entry at `item` on the stack targets:
    /// `Mode(i)` is `options[i]`, the topmost first. Then `then` gets priority.
    Which {
        item: usize,
        options: Vec<StackItem>,
        then: PlayerId,
    },
    /// "You may sacrifice an artifact": `Pick` one, or `No`.
    SacrificeArtifact,
    /// `Pick` the exiled card to make a token copy of, except `rider`.
    ExiledCard {
        cards: Vec<ObjId>,
        rider: Option<W3cRider>,
    },
    /// Which of these copies goes onto the stack next, under the others: `Mode(i)` is `copies[i]`.
    NextCopy { copies: Vec<StackItem> },
}

/// What [`Game::w4c2_place`] did with a pending copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Placed {
    /// Nothing: it's placed as any copy.
    AsUsual,
    /// It's choosing targets.
    Asked,
    /// It can't be copied.
    Done,
}

/// "X can't be 0."
pub(super) fn x_cant_be_zero(a: &Ability) -> bool {
    a.effects.iter().any(|e| {
        matches!(
            e,
            Effect::LaneW4cC2(W4cC2Effect::CopyAbility { n: W4cC2Times::X, .. })
        )
    })
}

/// "This ability can't be copied": the same ability (Gogo, Master of Mimicry).
fn cant_be_copied(a: &Ability) -> bool {
    x_cant_be_zero(a)
}

fn is_spell(i: &StackItem) -> bool {
    matches!(i.kind, StackKind::Spell | StackKind::SpellCopy)
}

fn lane(e: W4cC2Effect) -> Effect {
    Effect::LaneW4cC2(e)
}

impl Game {
    pub(super) fn w4c2_note_def(&mut self, def: usize) {
        if self.w4c2.on {
            return;
        }
        let d = &self.defs[def];
        let mine = |a: &Ability| {
            a.effects.iter().any(|e| matches!(e, Effect::LaneW4cC2(_)))
                || a.targets.iter().any(|f| f.w4c_c2 != W4cC2Only::Any)
        };
        self.w4c2.on = d.gr_pc.w4c_c2 != crate::card::W4cC2Ext::default()
            || d.spell.as_ref().is_some_and(mine)
            || d.modes.iter().any(mine)
            || d.activated.iter().any(|a| mine(&a.ability))
            || d.triggers
                .iter()
                .any(|t| matches!(t.when, When::W4cC2(_)) || mine(&t.ability));
    }

    // ------------------------------------------------------------------ what's on the stack

    /// The number of a reference to `item`.
    pub(super) fn w4c2_note(&mut self, item: StackItem, life: i32) -> i32 {
        let idle = self.items.len() <= 1 && self.triggered.is_empty() && self.resolving.is_none();
        if idle && self.pending_copies.is_empty() && self.w4c2.refs.len() > 64 {
            self.w4c2.refs.clear();
        }
        self.w4c2.last_ref += 1;
        let n = self.w4c2.last_ref;
        self.w4c2.refs.push(Ref { n, item, life });
        n
    }

    fn w4c2_ref(&self, n: i32) -> Option<&Ref> {
        self.w4c2.refs.iter().rfind(|r| r.n == n)
    }

    /// Where the entry `r` was taken from is on the stack now, whatever its targets have become.
    fn w4c2_live(&self, r: &StackItem) -> Option<usize> {
        let same = |i: &StackItem| {
            i.kind == r.kind
                && i.source == r.source
                && (i.kind == StackKind::Spell
                    || (i.controller == r.controller
                        && i.source_zcc == r.source_zcc
                        && (i.x, i.mode, i.extra, i.about) == (r.x, r.mode, r.extra, r.about)))
        };
        let exact = self.items.iter().rposition(|i| i == r);
        exact.or_else(|| self.items.iter().rposition(same))
    }

    /// The spell or ability reference `n` means: as it is, or as it last was.
    pub(super) fn w4c2_that(&self, n: i32) -> Option<StackItem> {
        let r = &self.w4c2_ref(n)?.item;
        let live = self.w4c2_live(r).map(|i| &self.items[i]);
        Some(live.unwrap_or(r).clone())
    }

    /// Whether the spell `i` is an instant, a sorcery, a permanent spell: by the half it was cast as.
    pub(super) fn w4c2_spell_kind(&self, i: &StackItem) -> (bool, bool, bool) {
        let d = self.def_of(i.source);
        match &d.omen {
            Some(o) if i.mode == Some(OMEN_MODE) && !d.zones.room => (o.instant, !o.instant, false),
            _ => {
                let t = self.types_of(i.source);
                (t.instant, t.sorcery, t.is_permanent())
            }
        }
    }

    /// Whether the spell `i` is a permanent spell: an Adventure or Omen half isn't, whatever its card.
    pub(super) fn w4c2_permanent_spell(&self, i: &StackItem) -> bool {
        self.w4c2_spell_kind(i).2
    }

    /// What the source of the ability `i` is, or last was on the battlefield.
    fn w4c2_source_types(&self, i: &StackItem) -> Types {
        let zcc = i.source_zcc.unwrap_or(self.obj(i.source).zcc);
        let was = |e: &&(ObjId, u32, Types, bool)| e.0 == i.source && (e.1 == zcc || e.1 + 1 == zcc);
        match self.w4c2.left.iter().rfind(was) {
            Some(e) => e.2,
            None => self.types_of(i.source),
        }
    }

    /// `id` is about to leave the battlefield.
    pub(super) fn w4c2_leaving(&mut self, id: ObjId) {
        if self.items.is_empty() && self.triggered.is_empty() && self.w4c2.left.len() > 64 {
            self.w4c2.left.clear();
        }
        let o = self.obj(id);
        let left = (id, o.zcc, self.types_of(id), o.tapped);
        self.w4c2.left.push(left);
    }

    /// Whether the permanent `id` was at zone-change count `zcc` is tapped, or was as it left the
    /// battlefield. Back again, it's another object (CR 400.7).
    pub(super) fn w4c2_was_tapped(&self, id: ObjId, zcc: Option<u32>) -> bool {
        let zcc = zcc.unwrap_or(self.obj(id).zcc);
        match self.w4c2.left.iter().rfind(|e| (e.0, e.1) == (id, zcc)) {
            Some(e) => e.3,
            None => self.obj(id).tapped,
        }
    }

    /// The one permanent or player `i` targets, if that's all it targets.
    fn w4c2_one_target(&self, i: &StackItem) -> Option<Chosen> {
        let filters = &self.ability_of(i).targets;
        let mut one = None;
        for (&t, f) in i.targets.iter().zip(filters).filter(|(_, f)| !f.triggering) {
            let there = match t {
                Chosen::Player(_) => true,
                Chosen::Object(x, z) => {
                    // An ability is a target here by its source, which isn't one itself.
                    let itself = f.abilities || matches!(f.w4c_c2, W4cC2Only::Stack(_));
                    self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == z && !itself
                }
            };
            if !there || one.is_some_and(|o| o != t) {
                return None;
            }
            one = Some(t);
        }
        one
    }

    /// Whether the entry `i` is a target `s` allows `p`.
    fn w4c2_fits(&self, s: W4cC2Stack, p: PlayerId, i: &StackItem) -> bool {
        let activated = matches!(i.kind, StackKind::Activated(_) | StackKind::Loyalty(_));
        let kind = match s.kind {
            W4cC2Kind::Ability => !is_spell(i),
            W4cC2Kind::TriggeredAbility => !is_spell(i) && !activated,
            W4cC2Kind::SpellOrAbility => true,
            W4cC2Kind::InstantOrSorcerySpell => {
                is_spell(i) && {
                    let (instant, sorcery, _) = self.w4c2_spell_kind(i);
                    instant || sorcery
                }
            }
        };
        // These have no source; the object only stands in for one.
        let sourceless = matches!(
            i.kind,
            StackKind::MonarchDraw | StackKind::Room { .. } | StackKind::InitiativeVenture
        );
        kind && (!s.yours || i.controller == p)
            && (s.source == W4cC2Source::Any || !sourceless)
            && match s.source {
                W4cC2Source::Any => true,
                W4cC2Source::Artifact => self.w4c2_source_types(i).artifact,
                W4cC2Source::Creature => self.w4c2_source_types(i).creature,
                W4cC2Source::OtherLegendaryNotCommander => {
                    self.w4c2_source_types(i).legendary && !self.is_commander(i.source)
                }
            }
            && (!s.one_target || self.w4c2_one_target(i).is_some())
    }

    pub(super) fn w4c2_stack_candidates(&self, s: W4cC2Stack, p: PlayerId) -> Vec<Target> {
        let mut v = Vec::new();
        for i in self.items.iter().filter(|i| self.w4c2_fits(s, p, i)) {
            let t = Target::Object(i.source);
            if !v.contains(&t) {
                v.push(t);
            }
        }
        v
    }

    pub(super) fn w4c2_stack_target_ok(&self, s: W4cC2Stack, p: PlayerId, t: Target) -> bool {
        let Target::Object(x) = t else { return false };
        self.items
            .iter()
            .any(|i| i.source == x && self.w4c2_fits(s, p, i))
    }

    /// What this lane's restrictions say about `t` for `item`; `None`: the rest of the filter decides.
    /// Hexproof and protection of the source don't protect its ability.
    pub(super) fn w4c2_slot_ok(&self, item: &StackItem, f: &Filter, t: Target) -> Option<bool> {
        match (f.w4c_c2, t) {
            (W4cC2Only::Any, _) => None,
            (W4cC2Only::Stack(s), Target::Object(x)) => {
                Some(s.source != W4cC2Source::OtherLegendaryNotCommander || x != item.source)
            }
            (W4cC2Only::EnteredThisTurn, Target::Object(x)) => {
                (self.obj(x).entered_turn != self.turn).then_some(false)
            }
            (W4cC2Only::ExiledThisWay, Target::Object(x)) => Some(self.w4copy5_exiled_by(item.source, x)),
            (W4cC2Only::ExiledThisWay, Target::Player(_)) => Some(false),
            (W4cC2Only::Stack(_) | W4cC2Only::EnteredThisTurn, Target::Player(_)) => Some(false),
        }
    }

    /// The first slot of `item` that targets a spell or ability by [`W4cC2Only::Stack`].
    fn w4c2_stack_slot(&self, item: &StackItem) -> Option<(usize, W4cC2Stack)> {
        let slots = self.ability_of(item).targets.iter().enumerate();
        slots
            .into_iter()
            .find_map(|(n, f)| match (f.w4c_c2, n < item.targets.len()) {
                (W4cC2Only::Stack(s), true) => Some((n, s)),
                _ => None,
            })
    }

    /// The spell or ability `item` targets in `slot`, as it is on the stack.
    fn w4c2_target(&self, item: &StackItem, slot: usize, s: W4cC2Stack) -> Option<StackItem> {
        let Some(&Chosen::Object(x, _)) = item.targets.get(slot) else {
            return None;
        };
        let fits = |i: &&StackItem| i.source == x && self.w4c2_fits(s, item.controller, i);
        match self.w4c2_ref(item.amount).filter(|r| r.item.source == x) {
            Some(r) => {
                let n = self.w4c2_live(&r.item)?;
                Some(&self.items[n]).filter(fits).cloned()
            }
            // Its target was changed since: the topmost that fits.
            None => self.items.iter().rev().find(fits).cloned(),
        }
    }

    pub(super) fn w4c2_still_legal(&self, s: W4cC2Stack, item: &StackItem) -> bool {
        self.w4c2_stack_slot(item)
            .is_some_and(|(slot, _)| self.w4c2_target(item, slot, s).is_some())
    }

    // --------------------------------------------------------------------------------- triggers

    /// The triggers `hit` picks among those of `p`'s permanents.
    fn w4c2_hits(&self, p: PlayerId, hit: impl Fn(W4cC2When) -> bool) -> Vec<(ObjId, usize)> {
        let mut v = Vec::new();
        for x in self.permanents(p) {
            if self.lost_abilities(x) || self.phased_out_now(x) {
                continue;
            }
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if matches!(t.when, When::W4cC2(w) if hit(w)) {
                    v.push((x, n));
                }
            }
        }
        v
    }

    /// Those of `p`'s triggers `hit` picks trigger, about `that` (activated for `life`).
    fn w4c2_fire(&mut self, p: PlayerId, that: &StackItem, life: i32, hit: impl Fn(W4cC2When) -> bool) {
        let hits = self.w4c2_hits(p, hit);
        if hits.is_empty() {
            return;
        }
        let amount = self.w4c2_note(that.clone(), life);
        for (x, n) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(that.source),
                amount,
                source_zcc: Some(self.obj(x).zcc),
                ..Game::casting(x, p)
            });
        }
    }

    /// The top entry was just put onto the stack.
    pub(super) fn w4c2_pushed(&mut self) {
        let Some(at) = self.items.len().checked_sub(1) else {
            return;
        };
        if let Some((slot, s)) = self.w4c2_stack_slot(&self.items[at]) {
            self.items[at].amount = 0; // a copy's: its own target may be another
            let options = self.w4c2_options(at, slot, s);
            match options.as_slice() {
                [] => {}
                [one] => self.items[at].amount = self.w4c2_note(one.clone(), 0),
                _ => self.w4c2.asking.push(at),
            }
        }
        let item = self.items[at].clone();
        let p = item.controller;
        match item.kind {
            StackKind::SpellCopy => {
                let is_instant = self.w4c2_spell_kind(&item).0;
                self.w4c2_fire(
                    p,
                    &item,
                    0,
                    |w| matches!(w, W4cC2When::YouCopySpell { instant } if is_instant || !instant),
                );
            }
            StackKind::Activated(n) => {
                let paid = self.w4c2.paying.take();
                let Some(paid) = paid.filter(|a| a.id == item.source && a.n == n) else {
                    return;
                };
                let a = self.activated_of(paid.id, n);
                // Costs paid by themselves, or before the activation began.
                let sacrificed = paid.sacrificed
                    || a.sacrifice_two_others
                    || a.sacrifice_two_artifacts_or_creatures
                    || a.sacrifice_n_creatures > 0
                    || a.grow_sacrifice_x_artifacts;
                let life = paid.life;
                self.w4c2_fire(p, &item, life, |w| match w {
                    W4cC2When::YouActivateBySacrificing => sacrificed && paid.artifact_or_creature,
                    W4cC2When::YouActivateByPayingLife => life > 0,
                    W4cC2When::YouCopySpell { .. }
                    | W4cC2When::YouCastFirstInstant
                    | W4cC2When::YouCastInstantOrSorcery
                    | W4cC2When::YouCastNotFromHand
                    | W4cC2When::YouCycle => false,
                });
            }
            _ => {} // a spell (`w4c2_spell_cast`), or an ability nobody activated
        }
    }

    /// The different spells and abilities the entry at `at` may mean by its target.
    fn w4c2_options(&self, at: usize, slot: usize, s: W4cC2Stack) -> Vec<StackItem> {
        let me = &self.items[at];
        let Some(&Chosen::Object(x, _)) = me.targets.get(slot) else {
            return Vec::new();
        };
        let mut v: Vec<StackItem> = Vec::new();
        for (n, i) in self.items.iter().enumerate().rev() {
            if n != at && i.source == x && self.w4c2_fits(s, me.controller, i) && !v.contains(i) {
                v.push(i.clone());
            }
        }
        v
    }

    /// `item` was cast.
    pub(super) fn w4c2_spell_cast(&mut self, item: &StackItem) {
        let p = item.controller;
        let (instant, sorcery, _) = self.w4c2_spell_kind(item);
        let from_hand = self.obj(item.source).from_hand;
        let mut first = false;
        if instant {
            if self.w4c2.instants.0 != self.turn {
                self.w4c2.instants = (self.turn, Vec::new());
            }
            first = !self.w4c2.instants.1.contains(&p);
            if first {
                self.w4c2.instants.1.push(p);
            }
        }
        self.w4c2_fire(p, item, 0, |w| match w {
            W4cC2When::YouCastFirstInstant => first,
            W4cC2When::YouCastInstantOrSorcery => instant || sorcery,
            W4cC2When::YouCastNotFromHand => !from_hand,
            W4cC2When::YouCopySpell { .. }
            | W4cC2When::YouActivateBySacrificing
            | W4cC2When::YouActivateByPayingLife
            | W4cC2When::YouCycle => false,
        });
    }

    /// `p` cycled a card.
    pub(super) fn w4c2_cycled(&mut self, p: PlayerId) {
        for (x, n) in self.w4c2_hits(p, |w| w == W4cC2When::YouCycle) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                source_zcc: Some(self.obj(x).zcc),
                ..Game::casting(x, p)
            });
        }
    }

    // -------------------------------------------------------------------------- what was paid

    /// The costs of ability `n` of `id` are about to be paid, its mana first.
    pub(super) fn w4c2_activating(&mut self, id: ObjId, n: usize) {
        if let Some(outer) = self.w4c2.paying.as_mut().filter(|a| a.mana) {
            outer.nested += 1; // for the mana of another ability
            return;
        }
        let t = self.types_of(id);
        self.w4c2.paying = Some(Paying {
            id,
            n,
            artifact_or_creature: self.obj(id).zone == Zone::Battlefield && (t.artifact || t.creature),
            mana: true,
            nested: 0,
            life: 0,
            sacrificed: false,
        });
    }

    pub(super) fn w4c2_mana_paid(&mut self) {
        if let Some(a) = &mut self.w4c2.paying {
            if a.nested > 0 {
                a.nested -= 1;
            } else {
                a.mana = false;
            }
        }
    }

    /// `n` black mana of a cost was paid with 2 life each: that's how the cost was paid, not a cost
    /// of getting its mana.
    pub(super) fn w4c2_black_life(&mut self, n: u8) {
        if let Some(a) = self.w4c2.paying.as_mut().filter(|a| a.mana && a.nested == 0) {
            a.life += 2 * n as i32;
        }
    }

    pub(super) fn w4c2_cost_life(&mut self, n: i32) {
        if let Some(a) = self.w4c2.paying.as_mut().filter(|a| !a.mana) {
            a.life += n;
        }
    }

    pub(super) fn w4c2_cost_sacrificed(&mut self) {
        if let Some(a) = self.w4c2.paying.as_mut().filter(|a| !a.mana) {
            a.sacrificed = true;
        }
    }

    // --------------------------------------------------------------------------------- targeting

    /// `item` has its targets. Parnesse's triggers; true if `item` targets an ability or spell by
    /// [`W4cC2Only::Stack`], so the object that stands for it isn't a target.
    pub(super) fn w4c2_targeting(&mut self, item: &StackItem) -> bool {
        if self.w4c2_stack_slot(item).is_some() {
            return true;
        }
        let guards: Vec<(ObjId, i32)> = self
            .battlefield
            .iter()
            .map(|&x| (x, self.def_of(x).gr_pc.w4c_c2.targeting_yours_costs_life as i32))
            .filter(|&(x, life)| life > 0 && self.obj(x).controller != item.controller)
            .filter(|&(x, _)| !self.lost_abilities(x) && !self.phased_out_now(x))
            .collect();
        if guards.is_empty() {
            return false;
        }
        let filters = &self.ability_of(item).targets;
        let mut targets: Vec<Chosen> = Vec::new();
        for (n, &t) in item.targets.iter().enumerate() {
            let real = filters.get(n).is_none_or(|f| !f.triggering && !f.abilities);
            if real && !targets.contains(&t) {
                targets.push(t); // once, however many of its targets it is
            }
        }
        for (x, life) in guards {
            let q = self.obj(x).controller;
            let yours = |t: &Chosen| match *t {
                Chosen::Player(p) => p == q,
                Chosen::Object(o, _) => self.obj(o).zone == Zone::Battlefield && self.obj(o).controller == q,
            };
            let n = targets.iter().filter(|t| yours(t)).count();
            for _ in 0..n {
                self.triggered.push(StackItem {
                    kind: StackKind::WardLife {
                        life,
                        against: item.source,
                    },
                    ..Game::casting(x, q)
                });
            }
        }
        false
    }

    // ----------------------------------------------------------------------------------- copies

    /// Whether more copies wait to be put onto the stack.
    pub(super) fn w4c2_more_copies(&self) -> bool {
        !self.pending_copies.is_empty()
    }

    /// A copy about to go onto the stack: one that can't be made isn't, and an ability that carries
    /// the object it's about in front of its targets chooses new ones for the rest.
    pub(super) fn w4c2_place(&mut self, copy: &StackItem) -> Placed {
        if is_spell(copy) {
            return Placed::AsUsual;
        }
        let ability = self.ability_of(copy);
        if cant_be_copied(ability) {
            return Placed::Done;
        }
        let carried = ability.targets.iter().take_while(|f| f.triggering).count();
        let rest = &ability.targets[carried..];
        if carried == 0 || rest.is_empty() || rest.iter().any(|f| f.triggering) {
            return Placed::AsUsual;
        }
        let chosen = Ability {
            targets: rest.to_vec(),
            min_targets: ability.min_targets.map(|n| n.saturating_sub(carried)),
            ..ability.clone()
        };
        let mut fresh = copy.clone();
        fresh.targets.truncate(carried);
        fresh.division.clear();
        if !self.trigger_can_target(&fresh, &chosen) {
            return Placed::AsUsual;
        }
        self.pending = Pending::ChooseTarget(copy.controller);
        self.choosing = Some(Choosing {
            item: fresh,
            then: self.active,
            cast: false,
            pay: None,
            loyalty: None,
            remove_counters: 0,
        });
        Placed::Asked
    }

    /// `p` copies the spell `spell` was or is. A copy of a permanent spell also `gains` this.
    pub(super) fn w4c2_copy_spell(&mut self, p: PlayerId, spell: &StackItem, gains: Option<W3cRider>) {
        if !self.w4c2_spell_kind(spell).2 {
            self.pending_copies.push(StackItem {
                kind: StackKind::SpellCopy,
                controller: p,
                source_zcc: None,
                ..spell.clone()
            });
            self.copied_or_cast_instant_sorcery(p, spell.source);
            return;
        }
        // Lane C's copy of "this spell" reads how it was cast from here.
        let casts = std::mem::take(&mut self.cast_snapshots);
        self.cast_snapshots.push(spell.clone());
        let before = self.pending_copies.len();
        let copy = W3cCEffect::CopySpell {
            of: W3cSpell::This,
            n: W3cTimes::N(1),
            rider: None,
            gains,
        };
        self.w3cc_effect(&Game::casting(spell.source, p), &[], copy);
        self.cast_snapshots = casts;
        if let (Some(new), None) = (self.pending_copies.get(before).map(|c| c.source), gains) {
            self.w3cc_inherit(spell.source, new); // the exceptions of a copy it copies
        }
    }

    /// `p` copies the ability `ability` `n` times.
    fn w4c2_copy_ability(&mut self, p: PlayerId, ability: &StackItem, n: u8) {
        for _ in 0..n {
            self.pending_copies.push(StackItem {
                controller: p,
                ..ability.clone()
            });
        }
    }

    /// A copy of `it` by `p` for each other permanent or player it could target, on it.
    fn w4c2_copy_for_each_other(&mut self, p: PlayerId, it: &StackItem) {
        let Some(target) = self.w4c2_one_target(it) else {
            return;
        };
        let ability = self.ability_of(it);
        if cant_be_copied(ability) || (is_spell(it) && self.def_of(it.source).zones.cant_be_copied) {
            return;
        }
        let slots: Vec<(usize, Filter)> = ability
            .targets
            .iter()
            .copied()
            .enumerate()
            .take(it.targets.len())
            .filter(|(_, f)| !f.triggering)
            .collect();
        let fresh = StackItem {
            kind: if is_spell(it) {
                StackKind::SpellCopy
            } else {
                it.kind
            },
            controller: p,
            targets: it.targets.iter().copied().filter(|&t| t != target).collect(),
            ..it.clone()
        };
        let mut others: Option<Vec<Target>> = None;
        for (_, f) in &slots {
            let could = self.candidates(f, p);
            let could = could
                .into_iter()
                .filter(|&t| self.slot_ok(&fresh, f, t) && others.as_ref().is_none_or(|o| o.contains(&t)));
            others = Some(could.collect());
        }
        let mut copies = Vec::new();
        for t in others.unwrap_or_default() {
            let t = match t {
                Target::Player(q) => Chosen::Player(q),
                Target::Object(x) if self.obj(x).zone == Zone::Battlefield => {
                    Chosen::Object(x, self.obj(x).zcc)
                }
                Target::Object(_) => continue,
            };
            if t == target {
                continue;
            }
            let mut targets = it.targets.clone();
            for (n, _) in &slots {
                targets[*n] = t;
            }
            copies.push(StackItem {
                targets,
                ..fresh.clone()
            });
        }
        self.w4c2_put_in_order(copies);
    }

    /// These copies, each with its targets, go onto the stack in the order their controller chooses
    /// (CR 707.10d). Not asked when it can't matter.
    pub(super) fn w4c2_put_in_order(&mut self, mut copies: Vec<StackItem>) {
        while let Some(one) = copies.first() {
            if copies[1..].iter().any(|c| !self.w4c2_alike(one, c)) {
                let p = one.controller;
                return self.ask(p, Decision::W4cC2Ask(W4cC2Why::NextCopy { copies }));
            }
            let next = copies.remove(0);
            self.w4c2_put_copy(next);
        }
    }

    fn w4c2_put_copy(&mut self, copy: StackItem) {
        let (p, of, spell) = (copy.controller, copy.source, is_spell(&copy));
        self.ward_check(&copy);
        if !spell {
            self.crime_check(&copy);
        }
        self.push_item(copy);
        if spell {
            self.copied_or_cast_instant_sorcery(p, of);
        }
    }

    /// Whether the copies `a` and `b` of one spell or ability differ in nothing but which of two
    /// tokens they target, and nothing tells those apart.
    fn w4c2_alike(&self, a: &StackItem, b: &StackItem) -> bool {
        a.targets.iter().zip(&b.targets).all(|(&t, &u)| match (t, u) {
            _ if t == u => true,
            (Chosen::Object(x, _), Chosen::Object(y, _)) => {
                let mut other = self.obj(y).clone();
                (other.id, other.zcc) = (x, self.obj(x).zcc);
                self.is_token(x)
                    && other == *self.obj(x)
                    && !self.w4c2_mentioned(x)
                    && !self.w4c2_mentioned(y)
            }
            _ => false,
        })
    }

    /// Whether anything on the stack or on the battlefield, or an effect, is about `id`.
    fn w4c2_mentioned(&self, id: ObjId) -> bool {
        let at = |t: &Chosen| matches!(*t, Chosen::Object(x, _) if x == id);
        let about = |i: &StackItem| i.source == id || i.extra == Some(id) || i.targets.iter().any(at);
        self.items.iter().chain(&self.triggered).any(about)
            || self.until_eot.on(id).next().is_some()
            || self.goaded.iter().any(|g| g.0 == id)
            || self.links.iter().any(|l| l.0 == id)
            || self
                .combat
                .as_ref()
                .is_some_and(|c| c.attackers.contains(&id) || c.blocks.iter().any(|b| b.0 == id))
            || self
                .battlefield
                .iter()
                .any(|&x| self.obj(x).attached_to.is_some_and(|(to, _)| to == id))
    }

    // --------------------------------------------------------------------------------- counters

    /// `card` will enter as a copy of `of`: with its counters too, if it says so.
    pub(super) fn w4c2_note_counters(&mut self, card: ObjId, of: ObjId) {
        if !self.def_of(card).gr_pc.w4c_c2.enters_with_copied_counters {
            return;
        }
        let o = self.obj(of);
        let c = Counters {
            plus: o.counters,
            stun: o.stun,
            incubation: o.incubation,
            soul: o.soul,
            revival: o.revival,
            fellowship: o.fellowship,
            bait: o.bait,
            quest: o.quest,
            slime: o.slime,
            kind: o.kind_counters,
            loyalty: o.loyalty,
            lore: o.lore,
            time: o.time_counters,
            shield: o.shield_counters,
            keywords: o.keyword_counters,
            finality: o.finality,
            decayed: o.decayed,
            corpse: o.corpse_counter,
        };
        self.w4c2.counters.push((card, c));
    }

    /// `id` has just entered: the counters it enters with.
    pub(super) fn w4c2_copied_counters(&mut self, id: ObjId) {
        let Some(n) = self.w4c2.counters.iter().position(|e| e.0 == id) else {
            return;
        };
        let (_, c) = self.w4c2.counters.remove(n);
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        let times = self.doubling(self.obj(id).controller);
        if c.plus > 0 {
            self.enter_add_counters(id, c.plus);
        }
        let o = self.obj_mut(id);
        o.counters += c.plus.min(0) * times;
        o.stun += c.stun * times;
        o.incubation += c.incubation * times;
        o.soul += c.soul * times;
        o.revival += c.revival * times;
        o.fellowship += c.fellowship * times;
        o.bait += c.bait * times;
        o.quest += c.quest * times;
        o.slime += c.slime * times;
        o.kind_counters += c.kind * times;
        o.loyalty += c.loyalty * times;
        let small = |n: u8| (n as i32 * times).clamp(0, u8::MAX as i32) as u8;
        o.time_counters = o.time_counters.saturating_add(small(c.time));
        let own = (id, o.zcc, c.loyalty * times, small(c.time));
        o.shield_counters = o.shield_counters.saturating_add(small(c.shield));
        o.keyword_counters = o.keyword_counters.with(c.keywords);
        o.finality |= c.finality;
        o.decayed |= c.decayed;
        o.corpse_counter |= c.corpse;
        self.w4c2.copied_own = Some(own);
        for _ in 0..small(c.lore) {
            self.add_lore(id); // each chapter it reaches triggers (CR 714.2b)
        }
    }

    /// The loyalty and time counters `id` has just entered with that it copied: the card's own are
    /// put on it after them, and come on top.
    pub(super) fn w4c2_copied_own(&self, id: ObjId) -> (i32, u8) {
        let own = self
            .w4c2
            .copied_own
            .filter(|e| (e.0, e.1) == (id, self.obj(id).zcc));
        own.map_or((0, 0), |e| (e.2, e.3))
    }

    // ------------------------------------------------------------------------------ static text

    /// How many Equipment are attached to what `src` is attached to, itself included.
    pub(super) fn w4c2_equipment_beside(&self, src: ObjId) -> usize {
        let Some((x, z)) = self.obj(src).attached_to.filter(|&(x, z)| self.obj(x).zcc == z) else {
            return 0;
        };
        self.battlefield
            .iter()
            .filter(|&&e| self.obj(e).attached_to == Some((x, z)))
            .filter(|&&e| self.def_of(e).subtypes.iter().any(|s| s == "Equipment"))
            .count()
    }

    /// Whether the legend rule doesn't apply to `id`, by a permanent of its controller's.
    pub(super) fn w4c2_no_legend_rule(&self, id: ObjId) -> bool {
        self.permanents(self.obj(id).controller).any(|x| {
            let of = match self.def_of(x).gr_pc.w4c_c2.no_legend_rule {
                None => false,
                Some(W4cC2Legends::Tokens) => self.is_token(id),
                Some(W4cC2Legends::Subtype(s)) => self.has_subtype(id, s),
            };
            of && !self.lost_abilities(x) && !self.phased_out_now(x)
        })
    }

    // -------------------------------------------------------------------------------- questions

    /// Before `then` gets priority: the counters of a permanent that became a copy as it entered, and
    /// which ability an entry's target means. True if asked.
    pub(super) fn w4c2_before_priority(&mut self, then: PlayerId) -> bool {
        if self.is_over() {
            return false;
        }
        for (id, _) in self.w4c2.counters.clone() {
            self.w4c2_copied_counters(id);
        }
        while !self.w4c2.asking.is_empty() {
            let at = self.w4c2.asking.remove(0);
            let item = self.items.get(at).cloned();
            let Some((item, (slot, s))) = item.and_then(|i| self.w4c2_stack_slot(&i).map(|s| (i, s))) else {
                continue;
            };
            let options = self.w4c2_options(at, slot, s);
            if options.len() < 2 {
                continue; // `w4c2_target` finds the one that's left
            }
            let why = W4cC2Why::Which {
                item: at,
                options,
                then,
            };
            self.ask(item.controller, Decision::W4cC2Ask(why));
            if self.decision.is_some() {
                return true;
            }
        }
        false
    }

    pub(super) fn w4c2_answers(&self, p: PlayerId, why: &W4cC2Why) -> Vec<Action> {
        match why {
            W4cC2Why::Which { options, .. } => (0..options.len()).map(|n| Action::Mode(n as u8)).collect(),
            W4cC2Why::SacrificeArtifact => {
                let artifacts = self.w4c2_artifacts(p).into_iter();
                artifacts.map(Action::Pick).chain([Action::No]).collect()
            }
            W4cC2Why::ExiledCard { cards, .. } => cards.iter().copied().map(Action::Pick).collect(),
            W4cC2Why::NextCopy { copies } => (0..copies.len().min(256))
                .map(|n| Action::Mode(n as u8))
                .collect(),
        }
    }

    pub(super) fn w4c2_decided(&mut self, p: PlayerId, why: W4cC2Why, a: Action) {
        match (why, a) {
            (W4cC2Why::Which { item, options, then }, a) => {
                let picked = match a {
                    Action::Mode(n) => options.get(n as usize),
                    _ => None,
                };
                if let (Some(that), true) = (picked, item < self.items.len()) {
                    let was = self.items[item].clone();
                    let n = self.w4c2_note(that.clone(), 0);
                    self.items[item].amount = n;
                    for r in self.w4c2.refs.iter_mut().filter(|r| r.item == was) {
                        r.item.amount = n;
                    }
                }
                return self.give_priority(then);
            }
            (W4cC2Why::SacrificeArtifact, Action::Pick(c)) => {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, p);
            }
            (W4cC2Why::SacrificeArtifact, _) => self.w4c2_stop(),
            (W4cC2Why::ExiledCard { rider, .. }, Action::Pick(c)) => self.w4c2_token_of(p, c, rider),
            (W4cC2Why::ExiledCard { .. }, _) => {}
            (W4cC2Why::NextCopy { mut copies }, a) => {
                let n = match a {
                    Action::Mode(n) if (n as usize) < copies.len() => n as usize,
                    _ => 0,
                };
                let next = copies.remove(n);
                self.w4c2_put_copy(next);
                self.w4c2_put_in_order(copies);
            }
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }

    /// The resolving ability does nothing more ("if you do").
    fn w4c2_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    fn w4c2_then(&mut self, e: W4cC2Effect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(lane(e));
        }
    }

    fn w4c2_artifacts(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.types_of(x).artifact && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// `p` creates a token that's a copy of the card `c`, except `rider`.
    fn w4c2_token_of(&mut self, p: PlayerId, c: ObjId, rider: Option<W3cRider>) {
        let of = StackItem {
            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
            ..Game::casting(c, p)
        };
        let tokens = W3cTokens {
            rider,
            ..W3cTokens::of(W3cObjs::Slot(0))
        };
        // By its slot: the card itself is copied, not the permanent it last was.
        let of = StackItem {
            source: self.resolving.as_ref().map_or(c, |r| r.item.source),
            ..of
        };
        self.w3cc_effect(&of, &[true], W3cCEffect::Tokens(tokens));
    }

    /// `id` gets +`power`/+0 until end of turn.
    fn w4c2_pump(&mut self, id: ObjId, power: i32) {
        self.until_eot.push(Modifier {
            obj: id,
            zcc: self.obj(id).zcc,
            power,
            toughness: 0,
            keywords: Keywords::NONE,
            dies: None,
        });
    }

    /// The mana value of the spell `i`, by the half it was cast as, its X included (CR 202.3e).
    fn w4c2_mana_value(&self, i: &StackItem) -> i32 {
        let cost = match &self.def_of(i.source).omen {
            Some(o) if i.mode == Some(OMEN_MODE) => o.cost,
            _ => self.cast_mana_cost(i), // also once it has left the stack (CR 608.2h)
        };
        (cost.mana_value() + cost.x as u32 * i.x as u32) as i32
    }

    // ---------------------------------------------------------------------------------- effects

    /// The spell or ability `item` targets in `slot`.
    fn w4c2_targeted(&self, item: &StackItem, legal: &[bool], slot: u8) -> Option<StackItem> {
        if !legal.get(slot as usize).copied().unwrap_or(false) {
            return None;
        }
        match self.ability_of(item).targets.get(slot as usize)?.w4c_c2 {
            W4cC2Only::Stack(s) => self.w4c2_target(item, slot as usize, s),
            W4cC2Only::Any | W4cC2Only::EnteredThisTurn => None,
            W4cC2Only::ExiledThisWay => None,
        }
    }

    pub(super) fn w4c2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cC2Effect) {
        let (p, src) = (item.controller, item.source);
        let here = self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield;
        match e {
            W4cC2Effect::CopyAbility { slot, n } => {
                let n = match n {
                    W4cC2Times::N(n) => n,
                    W4cC2Times::X => item.x,
                };
                if let Some(ability) = self.w4c2_targeted(item, legal, slot) {
                    self.w4c2_copy_ability(p, &ability, n);
                }
            }
            W4cC2Effect::CopyThatAbility => {
                if let Some(ability) = self.w4c2_that(item.amount) {
                    self.w4c2_copy_ability(p, &ability, 1);
                }
            }
            W4cC2Effect::CopyThatSpell { gains } => {
                if let Some(spell) = self.w4c2_that(item.amount) {
                    self.w4c2_copy_spell(p, &spell, gains);
                }
            }
            W4cC2Effect::CopyForEachOther(slot) => {
                if let Some(it) = self.w4c2_targeted(item, legal, slot) {
                    self.w4c2_copy_for_each_other(p, &it);
                }
            }
            W4cC2Effect::PlayerMayCopy(slot) => {
                let q = item.targets.get(slot as usize).copied();
                if let (Some(Chosen::Player(q)), Some(true)) = (q, legal.get(slot as usize)) {
                    self.w4c2_then(W4cC2Effect::PlayerCopies(slot));
                    self.ask(q, Decision::May); // "No" ends it
                    if self.decision.is_none() {
                        self.w4c2_stop();
                    }
                }
            }
            W4cC2Effect::PlayerCopies(slot) => {
                let q = item.targets.get(slot as usize).copied();
                if let (Some(Chosen::Player(q)), Some(spell)) = (q, self.w4c2_that(item.amount)) {
                    self.w4c2_copy_spell(q, &spell, None);
                }
            }
            W4cC2Effect::TemptCopy(slot) => {
                if self.w4c2_targeted(item, legal, slot).is_none() {
                    return;
                }
                if self.opponent_cursor.is_none() {
                    self.tempt_who.clear();
                    self.w4c2_then(W4cC2Effect::TemptedCopy(slot));
                }
                if let Some(q) = self.effect_each_opponent(p, lane(e)) {
                    self.ask(q, Decision::AcceptTemptingOffer);
                }
            }
            W4cC2Effect::TemptedCopy(slot) => {
                let who = std::mem::take(&mut self.tempt_who);
                if let Some(spell) = self.w4c2_targeted(item, legal, slot) {
                    let yours = std::iter::repeat_n(p, 1 + who.len());
                    for q in who.iter().copied().chain(yours) {
                        self.w4c2_copy_spell(q, &spell, None);
                    }
                }
            }
            W4cC2Effect::MayPayLifeAgain => {
                let life = self.w4c2_ref(item.amount).map_or(0, |r| r.life);
                if life > 0 && self.players[p].life >= life {
                    self.ask(p, Decision::MayPayLife { life });
                } else {
                    self.w4c2_stop();
                }
            }
            W4cC2Effect::MayPayEnergy(n) => {
                if self.players[p].energy >= n as u32 {
                    self.w4c2_then(W4cC2Effect::PayEnergy(n));
                    self.ask(p, Decision::May);
                } else {
                    self.w4c2_stop();
                }
            }
            W4cC2Effect::PayEnergy(n) => {
                let energy = &mut self.players[p].energy;
                *energy = energy.saturating_sub(n as u32);
            }
            W4cC2Effect::EnergyAmount => {
                let n = item.amount.clamp(0, u8::MAX as i32) as u8;
                self.run_effect(item, legal, Effect::Energy(n));
            }
            W4cC2Effect::MaySacrificeArtifact => {
                if self.w4c2_artifacts(p).is_empty() {
                    self.w4c2_stop();
                } else {
                    self.ask(p, Decision::W4cC2Ask(W4cC2Why::SacrificeArtifact));
                }
            }
            W4cC2Effect::PumpSourcePerCreature => {
                if here {
                    let n = self.creatures(p).count() as i32;
                    self.w4c2_pump(src, n);
                }
            }
            W4cC2Effect::PumpSourceByThatSpell => {
                if let (true, Some(spell)) = (here, self.w4c2_that(item.amount)) {
                    let n = self.w4c2_mana_value(&spell);
                    self.w4c2_pump(src, n);
                }
            }
            W4cC2Effect::GoadCreatedForever => {
                for id in self.last_created.clone() {
                    let zcc = self.obj(id).zcc;
                    self.goaded.push((id, zcc, u32::MAX, p));
                }
            }
            W4cC2Effect::BothAttackIfAble(slot) => {
                let turn = self.turn;
                self.mpmb.must_attack.retain(|e| e.2 == turn);
                let source = here.then_some(src);
                if !here {
                    return self.w4c2_stop(); // it didn't become a copy
                }
                for id in source.into_iter().chain(Game::slot_object(item, legal, slot)) {
                    let zcc = self.obj(id).zcc;
                    self.mpmb.must_attack.push((id, zcc, turn));
                }
            }
            W4cC2Effect::CountersEqualPowerOnNamed(name) => {
                let n = self.obj(src).last_power;
                if n > 0 {
                    let named: Vec<ObjId> = self.creatures(p).filter(|&c| self.name_of(c) == name).collect();
                    for c in named {
                        self.add_counters(c, n);
                    }
                }
            }
            W4cC2Effect::ExileWithSource(slot) => {
                if let Some(card) = Game::slot_object(item, legal, slot) {
                    self.move_to(card, Zone::Exile);
                    if self.obj(card).zone == Zone::Exile {
                        let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                        let exiled = (src, zcc, card, self.obj(card).zcc);
                        self.w4c2.exiled.push(exiled);
                    }
                }
            }
            W4cC2Effect::CopyExiledWithSource(rider) => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let cards: Vec<ObjId> = self
                    .w4c2
                    .exiled
                    .iter()
                    .filter(|e| (e.0, e.1) == (src, zcc))
                    .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
                    .map(|e| e.2)
                    .collect();
                match cards.as_slice() {
                    [] => {}
                    [one] => self.w4c2_token_of(p, *one, rider),
                    _ => self.ask(p, Decision::W4cC2Ask(W4cC2Why::ExiledCard { cards, rider })),
                }
            }
        }
    }
}

/// For lane copy3 (game/w4c_copy3.rs).
impl Game {
    /// Whether the top entry is an ability that's just being activated, not a copy of one. Asked before
    /// `w4c2_pushed` sees the entry.
    pub(super) fn w4c2_being_activated(&self) -> bool {
        match (self.items.last(), &self.w4c2.paying) {
            (Some(i), Some(a)) => i.source == a.id && i.kind == StackKind::Activated(a.n),
            _ => false,
        }
    }

    /// Reference `n` means `item`, as it is now.
    pub(super) fn w4c2_renote(&mut self, n: i32, item: &StackItem) {
        if let Some(r) = self.w4c2.refs.iter_mut().find(|r| r.n == n) {
            r.item.clone_from(item);
        }
    }
}
