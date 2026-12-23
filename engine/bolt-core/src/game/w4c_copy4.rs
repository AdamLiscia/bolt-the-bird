//! Push 4, core lane copy4: tokens and permanents that are copies of cards milled, revealed, exiled from
//! a hand or imprinted; "copy the exiled card" whenever a creature connects; and doubling X.
//!
//! - **"Exiled with this artifact"** ([`Imprinted`]) and **"created with it"** ([`Made`]) are kept by the
//!   source and its zone-change count, so they still mean the same cards and tokens once the source has
//!   left the battlefield, and nothing to it if it comes back (CR 400.7).
//! - **Triggers about something that moved** are marked as they trigger (`w4copy4_moved`): with the object
//!   their source was, and which object the creature that died became.
//! - **Surge to Victory**'s delayed trigger refers to its [`Surge`] by number in `StackItem::amount`: two
//!   of them in one turn each copy their own card.
//! - **Unbound Flourishing** uses lane C2's references (`w4c2_note`) for "that spell or ability".
//!
//! Everything here does nothing unless a card with this lane's pieces is in the game
//! ([`W4cCopy4State::on`]). Such a card turns the hooks of lanes C2 and copy2 on too.

use super::*;
use crate::effect::{
    W3cCEffect, W3cHaste, W3cObjs, W3cRider, W3cThen, W3cTokens, W3cUntil, W4cCopy4Effect, W4cCopy4When,
};

#[derive(Clone, Debug, Default)]
pub struct W4cCopy4State {
    /// A card in the game uses this lane's pieces: until then every hook does nothing.
    pub on: bool,
    imprinted: Vec<Imprinted>,
    /// The other card of a melded permanent that died: (the card it was, its zone-change count in the
    /// graveyard, the other card).
    melded: Vec<(ObjId, u32, ObjId)>,
    made: Vec<Made>,
    /// Sources (with their zone-change counts) whose "exile all tokens created with it" waits for the
    /// next end step: the turn it was set up in.
    leaving: Vec<(ObjId, u32, u32)>,
    surges: Vec<Surge>,
    last_surge: i32,
}

/// A card exiled with a permanent, both with their zone-change counts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Imprinted {
    source: (ObjId, u32),
    card: (ObjId, u32),
}

/// A token created with a permanent, both with their zone-change counts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Made {
    source: (ObjId, u32),
    token: (ObjId, u32),
}

/// "Whenever a creature you control deals combat damage to a player this turn, copy the exiled card."
#[derive(Clone, Copy, Debug)]
struct Surge {
    n: i32,
    p: PlayerId,
    turn: u32,
    /// The Surge to Victory.
    source: ObjId,
    card: (ObjId, u32),
}

/// What a [`Decision::W4cCopy4Ask`] asks.
#[derive(Clone, Debug, PartialEq)]
pub enum W4cCopy4Why {
    /// "Exiles a card from their hand": `Pick` it. `with` is the permanent the token is created with.
    ExileFromHand { with: (ObjId, u32) },
    /// "You may exile a creature card from among the cards milled this way": `Pick` it, or `No`. The
    /// resolving ability's source becomes a copy of it, except `rider`.
    MilledCreature { cards: Vec<ObjId>, rider: W3cRider },
    /// `Pick` which of the cards exiled with the source the token copies.
    ImprintedCard { cards: Vec<ObjId> },
    /// Lane copy5's questions (game/w4c_copy5.rs).
    Copy5(super::w4c_copy5::W4cCopy5Why),
    /// Lane copy6's questions (game/w4c_copy6.rs).
    Copy6(super::w4c_copy6::W4cCopy6Why),
}

fn ask_why(why: W4cCopy4Why) -> Decision {
    Decision::W4cCopy4Ask(Box::new(why))
}

impl Game {
    pub(super) fn w4copy4_note_def(&mut self, def: usize) {
        if self.w4copy4.on {
            return;
        }
        let d = &self.defs[def];
        let mine = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cCopy4(_)));
        let on = d.gr_pc.w4c_copy4 != crate::card::W4cCopy4Ext::default()
            || d.spell.as_ref().is_some_and(mine)
            || d.modes.iter().any(mine)
            || d.activated.iter().any(|a| mine(&a.ability))
            || d.triggers
                .iter()
                .any(|t| matches!(t.when, When::W4cCopy4(_)) || mine(&t.ability));
        if on {
            self.w4copy4.on = true;
            self.w4copy2.on = true; // its own triggers
            self.w4c2.on = true; // it places the copies
        }
    }

    // --------------------------------------------------------------------------------- triggers

    /// `id` just moved, and the triggers from `before` on are what that caused: those of this lane learn
    /// which objects they're about before anything moves again.
    pub(super) fn w4copy4_moved(&mut self, before: usize, id: ObjId) {
        for n in before..self.triggered.len() {
            let t = &self.triggered[n];
            let effects = &self.ability_of(t).effects;
            let imprints = effects.contains(&Effect::LaneW4cCopy4(W4cCopy4Effect::ImprintThatCard));
            let exiles = effects.contains(&Effect::LaneW4cCopy4(W4cCopy4Effect::ExileCreatedAtNextEnd));
            if !imprints && !exiles {
                continue;
            }
            let zcc = self.obj(t.source).zcc;
            let that = t.extra.filter(|&x| x == id && imprints);
            let its = that.map(|x| self.obj(x).zcc);
            let t = &mut self.triggered[n];
            t.source_zcc = t.source_zcc.or(Some(zcc));
            if let Some(z) = its {
                t.amount = z as i32;
                let host = self.lpx.melded.iter().find(|m| m.host == id);
                let other = host.map(|m| (id, z, m.other));
                if let Some(other) = other.filter(|o| !self.w4copy4.melded.contains(o)) {
                    self.w4copy4.melded.push(other);
                }
            }
        }
    }

    /// `p`'s permanents with this trigger: each and the trigger's number.
    fn w4copy4_hits(&self, p: PlayerId, when: W4cCopy4When) -> Vec<(ObjId, usize)> {
        let mut v = Vec::new();
        for x in self.permanents(p) {
            if self.lost_abilities(x) || self.phased_out_now(x) {
                continue;
            }
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if t.when == When::W4cCopy4(when) {
                    v.push((x, n));
                }
            }
        }
        v
    }

    /// `item` sets off these triggers of its controller, which refer to it.
    fn w4copy4_fire(&mut self, item: &StackItem, when: W4cCopy4When) {
        let p = item.controller;
        let hits = self.w4copy4_hits(p, when);
        if hits.is_empty() {
            return;
        }
        let that = self.w4c2_note(item.clone(), 0);
        for (x, n) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(item.source),
                amount: that,
                source_zcc: Some(self.obj(x).zcc),
                ..Game::casting(x, p)
            });
        }
    }

    /// `item` was cast; it isn't on the stack yet.
    pub(super) fn w4copy4_spell_cast(&mut self, item: &StackItem) {
        if item.alt && self.def_of(item.source).morph.is_some() {
            return; // face down it has no mana cost
        }
        let cost = self.w4copy3_mana_cost(item.source, item.mode);
        if cost.is_none_or(|c| c.x == 0) {
            return;
        }
        let (instant, sorcery, permanent) = self.w4c2_spell_kind(item);
        if permanent {
            self.w4copy4_fire(item, W4cCopy4When::CastPermanentSpellWithX);
        }
        if instant || sorcery {
            self.w4copy4_fire(item, W4cCopy4When::CastInstantOrSorceryWithX);
        }
    }

    /// The top entry was just put onto the stack, before lane C2 sees it.
    pub(super) fn w4copy4_pushed(&mut self) {
        if !self.w4c2_being_activated() {
            return; // a spell, a trigger, a copy or a loyalty ability
        }
        let Some(item) = self.items.last().cloned() else {
            return;
        };
        if let StackKind::Activated(n) = item.kind {
            if self.activated_of(item.source, n).mana.x > 0 {
                self.w4copy4_fire(&item, W4cCopy4When::ActivateAbilityWithX);
            }
            if self.activated_of(item.source, n).exiled_card_x {
                self.w4copy4_fire(&item, W4cCopy4When::ActivateAbilityWithX); // Prototype Portal
            }
        }
    }

    /// The creature `id` dealt combat damage to a player.
    pub(super) fn w4copy4_hit_player(&mut self, id: ObjId) {
        let (p, turn) = (self.obj(id).controller, self.turn);
        self.w4copy4.surges.retain(|s| s.turn == turn);
        if !self.types_of(id).creature {
            return;
        }
        for s in self.w4copy4.surges.clone() {
            if s.p == p {
                let copy = Effect::LaneW4cCopy4(W4cCopy4Effect::CastCopyOfSurgeCard);
                self.w4copy2_lane_trigger(s.source, p, copy, s.n, 0);
            }
        }
    }

    // --------------------------------------------------------------------------- "at any time"

    /// The top card of `viewer`'s library, if "you may look at the top card of your library any time" is
    /// true of a permanent they control (Vesuvan Drifter).
    pub fn w4copy4_sees_top(&self, viewer: PlayerId) -> Option<ObjId> {
        let looks = |x: ObjId| {
            self.def_of(x).gr_pc.w4c_copy4.looks_at_top && !self.lost_abilities(x) && !self.phased_out_now(x)
        };
        let any = self.w4copy4.on && self.permanents(viewer).any(looks);
        self.players[viewer].library.last().copied().filter(|_| any)
    }

    // -------------------------------------------------------------------------------- questions

    pub(super) fn w4copy4_answers(&self, p: PlayerId, why: &W4cCopy4Why) -> Vec<Action> {
        let picks = |v: &[ObjId]| v.iter().copied().map(Action::Pick).collect::<Vec<_>>();
        match why {
            W4cCopy4Why::ExileFromHand { .. } => picks(&self.players[p].hand),
            W4cCopy4Why::MilledCreature { cards, .. } => {
                let mut v = picks(cards);
                v.push(Action::No);
                v
            }
            W4cCopy4Why::ImprintedCard { cards } => picks(cards),
            W4cCopy4Why::Copy5(why) => self.w4copy5_answers(p, why),
            W4cCopy4Why::Copy6(why) => self.w4copy6_answers(why),
        }
    }

    pub(super) fn w4copy4_decided(&mut self, p: PlayerId, why: W4cCopy4Why, a: Action) {
        if let W4cCopy4Why::Copy5(why) = why {
            return self.w4copy5_decided(p, why, a); // game/w4c_copy5.rs
        }
        if let W4cCopy4Why::Copy6(why) = why {
            return self.w4copy6_decided(why, a); // game/w4c_copy6.rs
        }
        let item = self.resolving.as_ref().map(|r| r.item.clone());
        match (why, a, item) {
            (W4cCopy4Why::ExileFromHand { with }, Action::Pick(c), Some(item)) => {
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile && self.types_of(c).creature {
                    self.w4copy4_create_with(&item, with, p, c);
                }
            }
            (W4cCopy4Why::MilledCreature { rider, .. }, Action::Pick(c), Some(item)) => {
                if self.obj(c).zone == Zone::Exile {
                    // CR 406.7: it doesn't change zones, but it's a new object.
                    let o = self.obj_mut(c);
                    o.zcc += 1;
                    o.void_counter = false;
                } else {
                    self.move_to(c, Zone::Exile);
                }
                if self.obj(c).zone == Zone::Exile && self.w4copy4_here(&item) {
                    let you = item.controller;
                    self.w3cc_become(item.source, c, false, Some(rider), W3cUntil::ForGood, you);
                }
            }
            (W4cCopy4Why::ImprintedCard { .. }, Action::Pick(c), Some(item)) => {
                self.w4copy4_imprint_token(&item, c);
            }
            (
                W4cCopy4Why::ExileFromHand { .. }
                | W4cCopy4Why::MilledCreature { .. }
                | W4cCopy4Why::Copy5(_)
                | W4cCopy4Why::Copy6(_)
                | W4cCopy4Why::ImprintedCard { .. },
                _,
                _,
            ) => {}
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }

    // ---------------------------------------------------------------------------------- effects

    /// The source of `item` is still the permanent it was.
    fn w4copy4_here(&self, item: &StackItem) -> bool {
        self.still_same_source(item) && self.obj(item.source).zone == Zone::Battlefield
    }

    /// `item`'s source as the object the ability is of.
    pub(super) fn w4copy4_source(&self, item: &StackItem) -> (ObjId, u32) {
        (item.source, item.source_zcc.unwrap_or(self.obj(item.source).zcc))
    }

    /// `p` creates `tokens`, whose `of` is slot 0, with the card `c` there: the card itself is copied, not
    /// the permanent it last was. Returns what was created.
    fn w4copy4_tokens(&mut self, item: &StackItem, p: PlayerId, c: ObjId, tokens: W3cTokens) -> Vec<ObjId> {
        let one = StackItem {
            controller: p,
            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
            ..item.clone()
        };
        self.w3cc_effect(&one, &[true], W3cCEffect::Tokens(tokens));
        self.last_created.clone()
    }

    fn w4copy4_create_with(&mut self, item: &StackItem, with: (ObjId, u32), p: PlayerId, c: ObjId) {
        let made = self.w4copy4_tokens(item, p, c, W3cTokens::of(W3cObjs::Slot(0)));
        let turn = self.turn;
        self.w4copy4.leaving.retain(|l| l.2 + 1 >= turn);
        let left = self.w4copy4.leaving.iter().any(|l| (l.0, l.1) == with);
        for t in made {
            if left {
                self.obj_mut(t).exile_at_end = true; // the source is gone already
            }
            let token = (t, self.obj(t).zcc);
            self.w4copy4.made.push(Made { source: with, token });
        }
    }

    /// "Create a token that's a copy of `c`. It gains haste. Exile it at the beginning of the next end
    /// step."
    fn w4copy4_imprint_token(&mut self, item: &StackItem, c: ObjId) {
        if !self.types_of(c).is_permanent() {
            return; // a manifested instant that died: no token can be a copy of it
        }
        let tokens = W3cTokens {
            haste: W3cHaste::Gains,
            then: W3cThen::ExileAtEnd,
            ..W3cTokens::of(W3cObjs::Slot(0))
        };
        self.w4copy4_tokens(item, item.controller, c, tokens);
    }

    /// The cards still exiled with `source`.
    pub(super) fn w4copy4_imprinted(&self, source: (ObjId, u32)) -> Vec<ObjId> {
        let there = |c: (ObjId, u32)| self.obj(c.0).zone == Zone::Exile && self.obj(c.0).zcc == c.1;
        let with = self.w4copy4.imprinted.iter().filter(|e| e.source == source);
        with.filter(|e| there(e.card)).map(|e| e.card.0).collect()
    }

    /// `card` was exiled with `source` by lane copy5 (game/w4c_copy5.rs).
    pub(super) fn w4copy4_note_imprint(&mut self, source: (ObjId, u32), card: ObjId) {
        if self.obj(card).zone == Zone::Exile {
            let card = (card, self.obj(card).zcc);
            self.w4copy4.imprinted.push(Imprinted { source, card });
        }
    }

    /// Mimic Vat's imprint.
    fn w4copy4_imprint(&mut self, item: &StackItem) {
        let there = |g: &Game, x: ObjId| g.obj(x).zone == Zone::Graveyard && !g.is_token(x);
        let Some(card) = item.extra else {
            return;
        };
        if !there(self, card) || self.obj(card).zcc as i32 != item.amount {
            return; // it has moved since: it's another object
        }
        let source = self.w4copy4_source(item);
        let others = self.w4copy4_imprinted(source);
        let mut cards = vec![card];
        let meld = std::mem::take(&mut self.w4copy4.melded);
        for m in meld {
            if (m.0, m.1 as i32) == (card, item.amount) && there(self, m.2) {
                cards.push(m.2);
            }
            // Kept while another trigger may still mean it.
            if self.obj(m.0).zcc == m.1 {
                self.w4copy4.melded.push(m);
            }
        }
        let mut any = false;
        for c in cards {
            self.move_to(c, Zone::Exile);
            if self.obj(c).zone == Zone::Exile {
                any = true;
                let card = (c, self.obj(c).zcc);
                self.w4copy4.imprinted.push(Imprinted { source, card });
            }
        }
        if any {
            for c in others {
                self.move_to(c, Zone::Graveyard);
            }
        }
    }

    pub(super) fn w4copy4_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCopy4Effect) {
        let p = item.controller;
        match e {
            W4cCopy4Effect::ImprintThatCard => self.w4copy4_imprint(item),
            W4cCopy4Effect::CopyImprinted => {
                let cards = self.w4copy4_imprinted(self.w4copy4_source(item));
                match cards.as_slice() {
                    [] => {}
                    [one] => self.w4copy4_imprint_token(item, *one),
                    _ => self.ask(p, ask_why(W4cCopy4Why::ImprintedCard { cards })),
                }
            }
            W4cCopy4Effect::EachRevealsTopCopyCreatures(rider) => {
                let mut found = Vec::new();
                for q in self.apnap() {
                    let top = self.players[q].library.last().copied();
                    found.extend(top.filter(|&c| self.types_of(c).creature));
                }
                if found.is_empty() {
                    // A copy of the spell has no card to return, and a flashed back one is exiled.
                    if item.kind == StackKind::Spell
                        && !item.flashback
                        && self.obj(item.source).zone == Zone::Stack
                    {
                        self.move_to(item.source, Zone::Hand);
                    }
                    return;
                }
                let mut made = Vec::new();
                for c in found {
                    let tokens = W3cTokens {
                        rider: Some(rider),
                        ..W3cTokens::of(W3cObjs::Slot(0))
                    };
                    made.extend(self.w4copy4_tokens(item, p, c, tokens));
                }
                self.last_created = made;
            }
            W4cCopy4Effect::EachMillsMayBecome { n, rider } => {
                let mut milled = Vec::new();
                for q in self.apnap() {
                    milled.extend(self.mill(q, n as usize));
                }
                let mut cards: Vec<ObjId> = Vec::new();
                for c in milled {
                    // Wherever it went, if that's public (CR 701.17c): Rest in Peace exiles it.
                    let found = matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile);
                    if found && self.types_of(c).creature && !cards.contains(&c) {
                        cards.push(c);
                    }
                }
                if !cards.is_empty() {
                    self.ask(p, ask_why(W4cCopy4Why::MilledCreature { cards, rider }));
                }
            }
            W4cCopy4Effect::SurgeToVictory(slot) => {
                let Some(card) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.move_to(card, Zone::Exile);
                let power = self.def_of(card).cost.mana_value() as i32;
                for c in self.creatures(p).collect::<Vec<_>>() {
                    if !self.phased_out_now(c) {
                        self.w3cc_grant_eot(c, power, 0, Keywords::NONE);
                    }
                }
                if self.obj(card).zone == Zone::Exile {
                    self.w4copy4.last_surge += 1;
                    let surge = Surge {
                        n: self.w4copy4.last_surge,
                        p,
                        turn: self.turn,
                        source: item.source,
                        card: (card, self.obj(card).zcc),
                    };
                    self.w4copy4.surges.push(surge);
                }
            }
            W4cCopy4Effect::CastCopyOfSurgeCard => {
                let surge = self.w4copy4.surges.iter().find(|s| s.n == item.amount);
                let Some((card, zcc)) = surge.map(|s| s.card) else {
                    return;
                };
                if self.obj(card).zone == Zone::Exile && self.obj(card).zcc == zcc {
                    let one = StackItem {
                        targets: vec![Chosen::Object(card, zcc)],
                        ..item.clone()
                    };
                    let copy = W3cCEffect::CastCopies {
                        of: W3cObjs::Slot(0),
                        caster: false,
                    };
                    self.w3cc_effect(&one, &[true], copy);
                }
            }
            W4cCopy4Effect::ExilesFromHandCopyCreature(slot) => {
                let q = match (item.targets.get(slot as usize), legal.get(slot as usize)) {
                    (Some(&Chosen::Player(q)), Some(true)) => q,
                    _ => return,
                };
                if !self.players[q].hand.is_empty() {
                    let with = self.w4copy4_source(item);
                    self.ask(q, ask_why(W4cCopy4Why::ExileFromHand { with }));
                }
            }
            W4cCopy4Effect::ExileCreatedAtNextEnd => {
                // The trigger was marked with the object its source became by leaving.
                let (id, zcc) = self.w4copy4_source(item);
                let source = (id, zcc.saturating_sub(1));
                for m in std::mem::take(&mut self.w4copy4.made) {
                    let (t, z) = m.token;
                    if self.obj(t).zone != Zone::Battlefield || self.obj(t).zcc != z {
                        continue;
                    }
                    if m.source == source {
                        self.obj_mut(t).exile_at_end = true;
                    }
                    self.w4copy4.made.push(m);
                }
                self.w4copy4.leaving.push((source.0, source.1, self.turn));
            }
            W4cCopy4Effect::MayRevealTop => {
                if self.players[p].library.is_empty() {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear(); // nothing to reveal
                    }
                } else {
                    self.ask(p, Decision::May);
                }
            }
            W4cCopy4Effect::BecomeRevealedTop(rider) => {
                let top = self.players[p].library.last().copied();
                if let Some(c) = top.filter(|&c| self.types_of(c).creature && self.w4copy4_here(item)) {
                    self.w3cc_become(item.source, c, false, Some(rider), W3cUntil::EndOfTurn, p);
                }
            }
            W4cCopy4Effect::EmbalmSource(rider) => {
                if self.is_token(item.source) {
                    return;
                }
                let tokens = W3cTokens {
                    rider: Some(rider),
                    ..W3cTokens::of(W3cObjs::Slot(0))
                };
                // Lane C copies the item's own source as it last was on the battlefield, so the card is
                // only its target here; a copy of a target reads nothing of the item's source.
                let of = StackItem {
                    source: ObjId(u32::MAX),
                    ..item.clone()
                };
                self.w4copy4_tokens(&of, p, item.source, tokens);
            }
            W4cCopy4Effect::DoubleThatX => {
                let Some(card) = item.extra else {
                    return;
                };
                let spell = |i: &StackItem| i.kind == StackKind::Spell && i.source == card;
                let Some(at) = self.items.iter().rposition(spell) else {
                    return; // countered already
                };
                let x = self.items[at].x.saturating_mul(2);
                self.items[at].x = x;
                self.obj_mut(card).x = x;
                if let Some(cast) = self.cast_snapshots.iter_mut().rfind(|s| s.source == card) {
                    cast.x = x;
                }
            }
        }
    }
}
