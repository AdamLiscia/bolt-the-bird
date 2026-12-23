//! Push 4 core piece "prevent2": the damage prevention and redirection that pieces dmgmod
//! (game/w4c_dmgmod.rs) and prevent (game/w4c_prevent.rs) leave out.
//!
//! - "Prevent the next N damage ... divided as you choose" ([`W4cPrevent2Effect::NextDivided`]).
//! - Prevention for one object for a turn, also with +1/+1 counters for the damage prevented.
//! - "Prevent all damage target instant or sorcery spell would deal this turn."
//! - "The next time that creature would deal combat damage": doubled or prevented.
//! - "If a source would deal damage to you, prevent 1 of that damage" ([`DmgChange::W4cPrevent2Some`],
//!   a static of dmgmod's).
//! - "All damage that would be dealt to you and creatures you control is dealt to the chosen creature
//!   instead", for a turn.
//! - A permanent's protection from each of your opponents (CR 702.16k).
//! - The other halves of these cards: a dead creature's counters put on another, a sacrificed card
//!   returned with counters.
//!
//! Gate: [`W4cPrevent2State::on`], set only when a card with a piece of this module exists in the game.
//! It turns on dmgmod's gate too: sources are read as dmgmod reads them. Other games play as before.
//!
//! Order (CR 616.1): fixed rather than asked, as in dmgmod and prevent. Redirection comes first, so
//! everything else applies to the new recipient; this piece's prevention comes after prevent's and
//! before Gisela's half and the "next N" shields. In a game with this piece, "prevent N of it", Gisela's
//! half and the "next N" shields come before the changes that raise the damage, which is never worse for
//! the affected player ([`Game::w4c_prevent2_fixed`]); counters for the damage come before preventions
//! that give nothing.
//!
//! Known limit: when several sources deal damage at the same time and a "next N" shield doesn't cover it
//! all, the player should choose which damage it prevents (CR 615.7). Here, as for every older shield of
//! that kind, it's used in the order the damage is dealt.

use super::w4c_dmgmod::{DmgChange, DmgRecipient, DmgSource};
use super::*;
use crate::effect::GrowPdEffect;

/// This piece's effects ([`Effect::LaneW4cPrevent2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPrevent2Effect {
    /// Prevent the next damage to each target this turn, as much as it was given (`Ability::divide`).
    NextDivided,
    /// "Prevent all damage target instant or sorcery spell would deal this turn."
    SpellDealsNone(u8),
    /// "Prevent all damage that would be dealt to this permanent this turn."
    ShieldSource,
    /// "If damage would be dealt to that creature this turn, prevent that damage and put that many +1/+1
    /// counters on it."
    ShieldSlotAddCounters(u8),
    /// "Permanents you control with counters on them gain hexproof and indestructible until end of turn.
    /// Prevent all damage that would be dealt to those permanents this turn."
    GuardYourPermanentsWithCounters,
    /// "Until end of turn, all damage that would be dealt to you and creatures you control is dealt to
    /// the chosen creature instead", and its trigger number `dies` when that creature dies this turn
    /// (the creature is `StackItem::extra`).
    RedirectToSlot { slot: u8, dies: u8 },
    /// Put the counters the trigger's creature died with on the creature in this slot.
    PutItsCountersOn(u8),
    /// The permanent in the slot gains protection from each of your opponents until end of turn.
    ProtectFromOpponents(u8),
    /// The next time the trigger's creature would deal combat damage this turn: double it, or prevent
    /// it.
    NextCombatDamage { double: bool },
    /// After `Effect::MaySacrificeAnother`: return that card to the battlefield under its owner's
    /// control with this many +1/+1 counters on it.
    ReturnSacrificedWithCounters(u8),
    /// The player in the slot sacrifices an enchantment of their choice.
    PlayerSacrificesEnchantment(u8),
}

/// This piece's static on a card (`CardDef::zones.w4c_prevent2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cPrevent2Ext {
    /// "Enters with a counter for each [such] card in your graveyard": it's still in the graveyard as
    /// that is counted, so entering from there it counts itself (Unbreathing Horde).
    pub counts_itself_in_graveyard: bool,
    /// "Prevent that damage and remove a +1/+1 counter from it" (`W3cHExt::phantom`): the counter goes
    /// even if the damage can't be prevented (CR 615.12).
    pub phantom_if_unpreventable: bool,
}

/// One object, as it was with that zone-change count.
type Exact = (ObjId, u32);

#[derive(Clone, Copy, Debug)]
struct Redirect {
    by: PlayerId,
    to: Exact,
    turn: u32,
}

#[derive(Clone, Copy, Debug)]
struct Dies {
    creature: Exact,
    source: ObjId,
    trigger: usize,
    by: PlayerId,
    turn: u32,
}

#[derive(Clone, Copy, Debug)]
struct NextHit {
    creature: Exact,
    turn: u32,
    double: bool,
    /// This combat damage step is that time.
    now: bool,
}

/// This piece's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cPrevent2State {
    /// A card with a piece of this module has been in this game (any zone, either face).
    pub on: bool,
    redirects: Vec<Redirect>,
    dies: Vec<Dies>,
    /// (spell, it's a copy, turn).
    spells: Vec<(Exact, bool, u32)>,
    /// (permanent, +1/+1 counters for the damage, turn).
    shields: Vec<(Exact, bool, u32)>,
    /// (permanent, whose opponents, turn).
    protected: Vec<(Exact, PlayerId, u32)>,
    next_hits: Vec<NextHit>,
    /// `Game::deal_damage` is called again for what's left of the same damage.
    pub again: bool,
    /// The creature last sacrificed to `Effect::MaySacrificeAnother`, where it went.
    pub sacrificed: Option<Exact>,
    /// The card entering with this many additional +1/+1 counters.
    entering: Option<(ObjId, i32)>,
}

fn uses_piece(d: &crate::card::CardDef) -> bool {
    let ours = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cPrevent2(_)));
    d.zones.w4c_prevent2 != W4cPrevent2Ext::default()
        || d.zones.w4c_dmgmod.mods.iter().any(|m| {
            matches!(m.change, DmgChange::W4cPrevent2Some(_))
                || matches!(
                    m.to,
                    DmgRecipient::W4cPrevent2ThisWhileYourArtifactCreatureAttacks
                )
                || matches!(m.source, DmgSource::W4cPrevent2YoursOfSubtypes(_))
        })
        || d.triggers
            .iter()
            .any(|t| t.when == When::W4cPrevent2CreatureAttacks)
        || d.spell
            .iter()
            .chain(&d.modes)
            .chain(d.triggers.iter().map(|t| &t.ability))
            .chain(d.activated.iter().map(|a| &a.ability))
            .any(ours)
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): turns on the gates for a card with
    /// a piece of this module, either face.
    pub(super) fn w4c_prevent2_note_def(&mut self, def: usize) {
        if !self.w4c_prevent2.on {
            let d = &self.defs[def];
            if uses_piece(d) || d.back.as_deref().is_some_and(uses_piece) {
                self.w4c_prevent2_turn_on();
            }
        }
    }

    fn w4c_prevent2_turn_on(&mut self) {
        self.w4c_prevent2.on = true;
        self.w4c_dmgmod.on = true;
        self.w3ch.on = true; // the counters a permanent left the battlefield with (game/w3c_h.rs)
    }

    fn w4c_prevent2_exact(&self, id: ObjId) -> Exact {
        (id, self.obj(id).zcc)
    }

    fn w4c_prevent2_there(&self, e: Exact) -> bool {
        self.obj(e.0).zone == Zone::Battlefield && self.obj(e.0).zcc == e.1
    }

    // ---- redirection ----

    /// Where damage to `target` is dealt instead, after this piece's redirections: each applies at most
    /// once to one event (CR 614.5), oldest first, and does nothing if the chosen creature isn't a creature
    /// or planeswalker any more (CR 614.9).
    pub(super) fn w4c_prevent2_redirect(&self, target: Target) -> Target {
        let mut left: Vec<Redirect> = self.w4c_prevent2.redirects.clone();
        left.retain(|r| {
            let t = self.types_of(r.to.0);
            r.turn == self.turn && self.w4c_prevent2_there(r.to) && (t.creature || t.planeswalker)
        });
        let mut t = target;
        loop {
            let next = left.iter().position(|r| match t {
                Target::Player(p) => p == r.by,
                Target::Object(id) => {
                    id != r.to.0
                        && self.obj(id).zone == Zone::Battlefield
                        && self.obj(id).controller == r.by
                        && self.types_of(id).creature
                }
            });
            match next {
                Some(i) => t = Target::Object(left.remove(i).to.0),
                None => return t,
            }
        }
    }

    /// `source` is about to deal the combat damage it assigned to `target`: "the next time" is now, and
    /// where the damage goes instead.
    pub(super) fn w4c_prevent2_assigned(&mut self, source: ObjId, target: Target) -> Target {
        let (it, turn) = (self.w4c_prevent2_exact(source), self.turn);
        for n in &mut self.w4c_prevent2.next_hits {
            n.now |= n.creature == it && n.turn == turn;
        }
        self.w4c_prevent2_redirect(target)
    }

    /// The combat damage of a step has been dealt.
    pub(super) fn w4c_prevent2_combat_ends(&mut self) {
        self.w4c_prevent2.next_hits.retain(|n| !n.now);
    }

    /// Whether "the next time" of `double`'s kind is this combat damage of `source`, and how often.
    fn w4c_prevent2_now(&self, source: ObjId, double: bool) -> usize {
        if !self.in_combat_damage {
            return 0;
        }
        let it = self.w4c_prevent2_exact(source);
        let hits = self.w4c_prevent2.next_hits.iter();
        hits.filter(|n| n.now && n.creature == it && n.double == double)
            .count()
    }

    /// `amount` damage after "it deals double that damage instead".
    pub(super) fn w4c_prevent2_times(&mut self, source: ObjId, amount: i32) -> i32 {
        let n = self.w4c_prevent2_now(source, true);
        if n == 0 || amount <= 0 {
            return amount;
        }
        self.w4c_dmgmod.raised = true; // "that much damage" is the doubled amount
        amount.saturating_mul(1 << n.min(10))
    }

    // ---- prevention ----

    /// Whether this damage is dealt by a spell under "prevent all damage that spell would deal".
    fn w4c_prevent2_silenced(&self, source: ObjId) -> bool {
        let copy = self
            .resolving
            .as_ref()
            .is_some_and(|r| r.item.source == source && r.item.kind == StackKind::SpellCopy);
        let o = self.obj(source);
        self.w4c_prevent2.spells.iter().any(|&((id, zcc), c, turn)| {
            id == source
                && c == copy
                && turn == self.turn
                && (o.zcc == zcc || (o.zcc == zcc + 1 && o.zone != Zone::Battlefield))
        })
    }

    /// Whether a shield that puts counters on `target` for the damage applies. It comes before every
    /// prevention that gives nothing, as its controller would choose (CR 616.1).
    pub(super) fn w4c_prevent2_counters_first(&self, target: Target) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        let it = self.w4c_prevent2_exact(id);
        let mut shields = self.w4c_prevent2.shields.iter();
        shields.any(|s| s.0 == it && s.1 && s.2 == self.turn)
    }

    /// What's left of `amount` damage after "prevent N of that damage".
    pub(super) fn w4c_prevent2_prevent_some(&mut self, source: ObjId, target: Target, amount: i32) -> i32 {
        let some = self.w4c_prevent2_some(source, target).min(amount);
        if some > 0 {
            self.lpns_damage_prevented(target, some);
        }
        amount - some
    }

    /// What's left of `amount` damage, not raised yet, after every prevention of a part of it: "prevent N
    /// of that damage", then Gisela's half and the "next N" shields.
    pub(super) fn w4c_prevent2_fixed(&mut self, source: ObjId, target: Target, amount: i32) -> i32 {
        let before = self.w4c_prevent2_prevent_some(source, target, amount);
        if before <= 0 {
            return 0;
        }
        let left = self.prevent_damage_replacements(target, before).max(0);
        if left < before {
            self.lpns_damage_prevented(target, before - left);
        }
        left
    }

    /// `amount` damage after this piece's preventions of all of it; `None` if one applies. "Prevent N of
    /// that damage" is [`Game::w4c_prevent2_prevent_some`].
    pub(super) fn w4c_prevent2_prevent(
        &mut self,
        source: ObjId,
        target: Target,
        amount: i32,
        unpreventable: bool,
    ) -> Option<i32> {
        if amount <= 0 {
            return Some(amount);
        }
        let shields: Vec<bool> = match target {
            Target::Object(id) => {
                let it = self.w4c_prevent2_exact(id);
                let all = self.w4c_prevent2.shields.iter();
                all.filter(|s| s.0 == it && s.2 == self.turn)
                    .map(|s| s.1)
                    .collect()
            }
            Target::Player(_) => Vec::new(),
        };
        let mut counters = shields.iter().filter(|&&c| c).count();
        if !unpreventable {
            counters = counters.min(1); // it prevents it all: nothing is left for a second
        }
        if let (Target::Object(id), true) = (target, counters > 0) {
            // As dmgmod's: not the counters of the spell that's resolving. Damage that can't be
            // prevented still brings them (CR 615.12).
            let resolving = self.resolving.take();
            for _ in 0..counters {
                self.add_counters(id, amount);
            }
            self.resolving = resolving;
        }
        if unpreventable {
            return Some(amount);
        }
        if !shields.is_empty()
            || self.w4c_prevent2_now(source, false) > 0
            || self.w4c_prevent2_silenced(source)
        {
            self.lpns_damage_prevented(target, amount);
            return None;
        }
        Some(amount)
    }

    // ---- protection ----

    /// Whether `id` has protection from the player who controls `source` (CR 702.16k).
    pub(super) fn w4c_prevent2_protected(&self, id: ObjId, source: ObjId) -> bool {
        let it = self.w4c_prevent2_exact(id);
        let mut from = self
            .w4c_prevent2
            .protected
            .iter()
            .filter(|p| p.0 == it && p.2 == self.turn)
            .peekable();
        if from.peek().is_none() || self.obj(id).zone != Zone::Battlefield {
            return false;
        }
        let controller = self.w4c_prevent_source(source).controller;
        from.any(|p| p.1 != controller)
    }

    // ---- the rest ----

    /// A permanent went to a graveyard (`zcc`: its zone-change count now).
    pub(super) fn w4c_prevent2_died(&mut self, id: ObjId, zcc: u32) {
        let turn = self.turn;
        let was = |d: &Dies| d.creature.0 == id && d.creature.1 + 1 == zcc;
        let (hits, left): (Vec<Dies>, Vec<Dies>) = std::mem::take(&mut self.w4c_prevent2.dies)
            .into_iter()
            .partition(was);
        self.w4c_prevent2.dies = left;
        for d in hits.into_iter().filter(|d| d.turn == turn) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(d.trigger),
                extra: Some(id),
                ..Game::casting(d.source, d.by)
            });
        }
    }

    /// Creature `a` was declared as an attacker.
    pub(super) fn w4c_prevent2_attacks(&mut self, a: ObjId) {
        let mut watchers: Vec<(ObjId, usize)> = Vec::new();
        for &x in self.battlefield.iter().filter(|&&x| !self.lost_abilities(x)) {
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if t.when == When::W4cPrevent2CreatureAttacks {
                    watchers.push((x, n));
                }
            }
        }
        for (x, n) in watchers {
            let q = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(a),
                ..Game::casting(x, q)
            });
        }
    }

    /// The additional +1/+1 counters `id` enters with, coming from `from`.
    pub(super) fn w4c_prevent2_enters(&self, id: ObjId, from: Zone) -> i32 {
        let o = self.obj(id);
        let itself = self.def_of(id).zones.w4c_prevent2.counts_itself_in_graveyard
            && from == Zone::Graveyard
            && o.owner == o.controller;
        let given = self
            .w4c_prevent2
            .entering
            .filter(|e| e.0 == id)
            .map_or(0, |e| e.1);
        i32::from(itself) + given
    }

    /// Damage that can't be prevented is about to be dealt to `id`: the rest of its prevention effect
    /// still happens (CR 615.12), once for all combat damage dealt at the same time.
    pub(super) fn w4c_prevent2_unpreventable_hit(&mut self, id: ObjId) {
        if self.def_of(id).zones.w4c_prevent2.phantom_if_unpreventable {
            self.w3ch_phantom(id); // game/w3c_h.rs
        }
    }

    /// The cleanup step: "this turn" and "until end of turn" end (CR 514.2).
    pub(super) fn w4c_prevent2_turn_ends(&mut self) {
        self.w4c_prevent2 = W4cPrevent2State {
            on: true,
            ..Default::default()
        };
    }

    pub(super) fn w4c_prevent2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cPrevent2Effect) {
        self.w4c_prevent2_turn_on();
        let (p, turn) = (item.controller, self.turn);
        let in_play = |g: &Game, slot: u8| {
            Game::slot_object(item, legal, slot).filter(|&c| g.obj(c).zone == Zone::Battlefield)
        };
        match e {
            W4cPrevent2Effect::NextDivided => {
                for (i, &n) in item.division.iter().enumerate() {
                    if n > 0 {
                        // As Barrenton Medic's shield (game/gr_pd.rs), one for each target.
                        self.grpd.on = true;
                        let slot = i as u8;
                        let next = GrowPdEffect::PreventNextToAnyTarget { slot, n: n as i32 };
                        self.run_effect(item, legal, Effect::GrowPd(next));
                    }
                }
            }
            W4cPrevent2Effect::SpellDealsNone(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let spell = self.items.iter().rfind(|i| {
                        i.source == c && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy)
                    });
                    if let Some(copy) = spell.map(|i| i.kind == StackKind::SpellCopy) {
                        let it = self.w4c_prevent2_exact(c);
                        self.w4c_prevent2.spells.push((it, copy, turn));
                    }
                }
            }
            W4cPrevent2Effect::ShieldSource => {
                let o = self.obj(item.source);
                if o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc) {
                    let it = self.w4c_prevent2_exact(item.source);
                    self.w4c_prevent2.shields.push((it, false, turn));
                }
            }
            W4cPrevent2Effect::ShieldSlotAddCounters(slot) => {
                if let Some(c) = in_play(self, slot) {
                    let it = self.w4c_prevent2_exact(c);
                    self.w4c_prevent2.shields.push((it, true, turn));
                }
            }
            W4cPrevent2Effect::GuardYourPermanentsWithCounters => {
                let those: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.w3ch_counters(x).iter().any(|c| c.1 > 0))
                    .collect();
                for x in those {
                    let it = self.w4c_prevent2_exact(x);
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc: it.1,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE),
                        dies: None,
                    });
                    self.w4c_prevent2.shields.push((it, false, turn));
                }
            }
            W4cPrevent2Effect::RedirectToSlot { slot, dies } => {
                if let Some(c) = in_play(self, slot) {
                    let to = self.w4c_prevent2_exact(c);
                    self.w4c_prevent2.redirects.push(Redirect { by: p, to, turn });
                    self.w4c_prevent2.dies.push(Dies {
                        creature: to,
                        source: item.source,
                        trigger: dies as usize,
                        by: p,
                        turn,
                    });
                }
            }
            W4cPrevent2Effect::PutItsCountersOn(slot) => {
                if let (Some(dead), Some(c)) = (item.extra, in_play(self, slot)) {
                    let last = self.w3ch.last.iter().find(|l| l.id == dead);
                    for (kind, n) in last.map_or(Vec::new(), |l| l.counters.clone()) {
                        self.w3ch_put(p, c, kind, n);
                    }
                }
            }
            W4cPrevent2Effect::ProtectFromOpponents(slot) => {
                if let Some(c) = in_play(self, slot) {
                    let it = self.w4c_prevent2_exact(c);
                    self.w4c_prevent2.protected.push((it, p, turn));
                }
            }
            W4cPrevent2Effect::NextCombatDamage { double } => {
                let attacker = item.extra.filter(|&c| self.obj(c).zone == Zone::Battlefield);
                if let Some(c) = attacker {
                    let creature = self.w4c_prevent2_exact(c);
                    self.w4c_prevent2.next_hits.push(NextHit {
                        creature,
                        turn,
                        double,
                        now: false,
                    });
                }
            }
            W4cPrevent2Effect::ReturnSacrificedWithCounters(n) => {
                let Some((c, zcc)) = self.w4c_prevent2.sacrificed.take() else {
                    return;
                };
                let o = self.obj(c);
                // Wherever it went, if anyone can see it there (CR 400.7j).
                let there = o.zcc == zcc && matches!(o.zone, Zone::Graveyard | Zone::Exile);
                if there && !self.is_token(c) {
                    let owner = self.obj(c).owner;
                    self.w4c_prevent2.entering = Some((c, n as i32));
                    self.move_to_under(c, owner);
                    self.w4c_prevent2.entering = None;
                }
            }
            W4cPrevent2Effect::PlayerSacrificesEnchantment(slot) => {
                let ok = legal.get(slot as usize).copied().unwrap_or(false);
                if let (Some(&Chosen::Player(q)), true) = (item.targets.get(slot as usize), ok) {
                    // One player's part of Gaius van Baelsar's third mode (game/gr_pc7.rs).
                    self.grpc.sac_kind = 2;
                    self.sacrifice_nontoken_next(q, None);
                    if self.decision.is_none() {
                        self.grpc.sac_kind = 0;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::card::CardDef;

    const BEAR: usize = 0;
    const SPELL: usize = 1; // an instant of this piece: turns the gate on

    fn board() -> Game {
        let bear = CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE);
        let mut spell = CardDef::creature("Spell", "{1}{W}", 0, 0, Keywords::NONE);
        spell.types.creature = false;
        spell.types.instant = true;
        let e = Effect::LaneW4cPrevent2(W4cPrevent2Effect::RedirectToSlot { slot: 0, dies: 0 });
        spell.spell = Some(Ability::new(vec![Filter::CREATURE], vec![e]));
        let mut g = Game::empty(Arc::new(vec![bear, spell]), 1, 0);
        g.auto_pass = false;
        g
    }

    #[test]
    fn the_effect_stays_small() {
        assert!(std::mem::size_of::<W4cPrevent2Effect>() <= 4);
        assert!(std::mem::size_of::<W4cPrevent2Ext>() <= 1);
    }

    #[test]
    fn the_gate_is_a_card_of_this_piece() {
        let mut g = board();
        g.add_card(0, BEAR, Zone::Battlefield);
        assert!(!g.w4c_prevent2.on && !g.w4c_dmgmod.on && !g.w3ch.on);
        g.add_card(1, SPELL, Zone::Library);
        assert!(g.w4c_prevent2.on && g.w4c_dmgmod.on && g.w3ch.on, "in any zone");
    }

    #[test]
    fn two_redirections_each_apply_once() {
        let mut g = board();
        let [a, b, theirs] = [0, 0, 1].map(|p| g.add_card(p, BEAR, Zone::Battlefield));
        let card = g.add_card(0, SPELL, Zone::Graveyard);
        for c in [a, b] {
            let item = StackItem {
                targets: vec![Chosen::Object(c, g.obj(c).zcc)],
                ..Game::casting(card, 0)
            };
            let e = W4cPrevent2Effect::RedirectToSlot { slot: 0, dies: 0 };
            g.w4c_prevent2_effect(&item, &[true], e);
        }
        let to = |g: &Game, t| g.w4c_prevent2_redirect(t);
        assert_eq!(to(&g, Target::Player(0)), Target::Object(b), "to a, then to b");
        assert_eq!(to(&g, Target::Object(b)), Target::Object(b), "to a and back");
        assert_eq!(to(&g, Target::Player(1)), Target::Player(1));
        assert_eq!(to(&g, Target::Object(theirs)), Target::Object(theirs));
        g.move_to(b, Zone::Graveyard);
        assert_eq!(to(&g, Target::Player(0)), Target::Object(a));
        g.w4c_prevent2_turn_ends();
        assert_eq!(to(&g, Target::Player(0)), Target::Player(0));
    }
}
