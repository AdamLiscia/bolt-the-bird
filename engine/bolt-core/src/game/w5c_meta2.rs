//! Push 5 core, lane meta2: additive pieces that real Modern meta decks' parked cards asked for.
//! Nothing here is read by a card that doesn't opt in, so no existing card or game changes:
//!
//! - **Chalice of the Void** ([`W5cMeta2Ext::counter_mv_equal_counters`]): "Whenever a player casts
//!   a spell with mana value equal to the number of charge counters on this artifact, counter that
//!   spell." The named trigger (an internal `When::Never` one with `Effect::CounterExtra`) fires as
//!   the spell is cast, comparing the spell's mana value on the stack (X included, CR 202.3e) with
//!   the counters then; it counters the spell even if the counters change before it resolves.
//! - **Opening-hand reveal** ([`W5cMeta2Ext::opening_hand_reveal`], Devourer of Destiny): "You may
//!   reveal this card from your opening hand. If you do, at the beginning of your first upkeep,
//!   [the named trigger]." Asked as a pregame action (CR 103.6), the starting player first, then
//!   each other player in turn order (so a Gemstone Caverns of a later player is asked in its
//!   place), one card at a time: `Yes` / `No`. A `Yes` sets up the delayed trigger at that player's
//!   first upkeep (`Game::delayed_next_upkeep`). The reveal itself is only information.
//! - **Effects** ([`Effect::LaneW5cMeta2`] with a [`W5cMeta2Effect`]):
//!   - Birthing Ritual's "look at the top seven cards of your library. Then you may sacrifice a
//!     creature. If you do, you may put a creature card with mana value X or less from among those
//!     cards onto the battlefield, where X is 1 plus the sacrificed creature's mana value. Put the
//!     rest on the bottom of your library in a random order.";
//!   - Devourer of Destiny's "look at the top four cards of your library. You may put one of those
//!     cards back on top of your library. Exile the rest.";
//!   - Wrath of the Skies' "Destroy each artifact, creature, and enchantment with mana value less
//!     than or equal to the amount of {E} paid this way", after core lane H's
//!     `W3cHEffect::MayPayAnyEnergy` (the player chooses the amount; `No` pays none). Lane H's
//!     effects need no lane H flag, so its hooks stay off;
//!   - Splinter Twin's granted "{T}: Create a token that's a copy of this creature, except it has
//!     haste. Exile that token at the beginning of the next end step." Cap, as Kiki-Jiki's and
//!     Flameshadow Conjuring's recipe: the copy is of the creature's card and its haste is
//!     granted, not a copiable value;
//!   - Enlightened Confidant's "surveil 1. If you put a card with mana value less than or equal to
//!     the amount of life you gained this turn into your graveyard this way, put that card into
//!     your hand." (the top card noted, then the existing surveil, then the check).
//!   - Unholy Heat's "deals 2 damage ... Delirium: 6 damage instead", checked as it resolves.
//!   - Prismatic Ending's converge exile, checked as it resolves;
//!   - Phelia, Exuberant Shepherd's exile with a delayed return at the beginning of the next end
//!     step (a trigger on the stack, CR 603.7), and the +1/+1 counter only if the card entered
//!     under the trigger's controller's control.
//!   - Salt Vampire's "You may choose a nonland card from it. If you do, that player exiles that
//!     card, then draws a card." (the draw only with a card chosen);
//! - `Pick::W5cMeta2NonAvatarCreatureOrPlaneswalker`: "a non-Avatar creature card or a planeswalker
//!   card" (Overlord of the Balemurk; a changeling is an Avatar, CR 702.73a).
//!
//! Every question is a `Decision::LpPbAsk` with `LpPbWhy::W5cMeta2`, answered with existing
//! actions (`Yes`, `No`, `Pick`); nothing new for the play encoding.

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_meta2`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cMeta2Ext {
    /// Chalice of the Void: the trigger number to put on the stack when a player casts a spell
    /// with mana value equal to the charge counters on this permanent.
    pub counter_mv_equal_counters: Option<u8>,
    /// "You may reveal this card from your opening hand. If you do, at the beginning of your first
    /// upkeep, ...": the delayed trigger's number.
    pub opening_hand_reveal: Option<u8>,
}

impl W5cMeta2Ext {
    fn any(&self) -> bool {
        self.counter_mv_equal_counters.is_some() || self.opening_hand_reveal.is_some()
    }
}

/// The lane's effects ([`Effect::LaneW5cMeta2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta2Effect {
    /// Birthing Ritual: look at the top `n`, may sacrifice a creature, may put a creature card
    /// with mana value up to 1 plus the sacrificed one's from among them onto the battlefield,
    /// the rest on the bottom in a random order.
    BirthingLook(u8),
    /// Devourer of Destiny: look at the top `n`, may put one back on top, exile the rest.
    LookOneBackExileRest(u8),
    /// Splinter Twin's granted ability (`Activated::granted_to_attached`, so the creature is the
    /// item's `extra`): "Create a token that's a copy of this creature, except it has haste. Exile
    /// that token at the beginning of the next end step." As Flameshadow Conjuring's copies
    /// (`Effect::CopyToken` of the creature's card, haste granted, `exile_at_end`).
    TokenCopyOfAttachedHasteExileAtEnd,
    /// Wrath of the Skies: "Destroy each artifact, creature, and enchantment with mana value less
    /// than or equal to the amount of {E} paid this way", after core lane H's
    /// `W3cHEffect::MayPayAnyEnergy` (its `W3cHState::removed`: 0 if none was paid).
    DestroyEachArtifactCreatureEnchantmentMvAtMostEnergyPaid,
    /// Notes the top card of your library (before `Effect::Surveil { n: 1 }`).
    NoteTopCard,
    /// Enlightened Confidant: "If you put a card with mana value less than or equal to the amount
    /// of life you gained this turn into your graveyard this way, put that card into your hand."
    /// The noted card counts if its one move since was into your graveyard (CR 400.7).
    NotedBinnedToHandIfMvAtMostLifeGained,
    /// Unholy Heat: the source deals `n` damage to the target in `slot`, or `delirium` instead if
    /// there are four or more card types among cards in your graveyard, checked as it resolves
    /// (CR 608.2c).
    DamageOrDelirium { slot: u8, n: i32, delirium: i32 },
    /// Prismatic Ending: "Exile target nonland permanent [in `slot`] if its mana value is less
    /// than or equal to the number of colors of mana spent to cast this spell." (converge as lane
    /// PA reads it, checked as it resolves).
    ExileSlotIfMvAtMostConverge(u8),
    /// Phelia, Exuberant Shepherd: exile the permanent in `slot`; "at the beginning of the next end
    /// step" the source's trigger `trigger` (a `When::Never` one with
    /// [`W5cMeta2Effect::ReturnExiledCounterIfYours`]) returns it (CR 603.7).
    ExileSlotReturnAtNextEnd { slot: u8, trigger: u8 },
    /// The delayed trigger: "return that card to the battlefield under its owner's control. If it
    /// entered under your control, put a +1/+1 counter on [the source]." The card is the item's
    /// `extra`; the counter only on the same source object (CR 400.7).
    ReturnExiledCounterIfYours,
    /// Salt Vampire: "look at target opponent's hand [the player in `slot`]. You may choose a
    /// nonland card from it. If you do, that player exiles that card, then draws a card."
    MayChooseNonlandFromHandExileThenDraw { slot: u8 },
}

/// The lane's questions (`LpPbWhy::W5cMeta2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta2Ask {
    /// Pregame: `Yes` reveals this card from the opening hand, `No` doesn't.
    RevealFromOpeningHand(ObjId),
    /// Birthing Ritual: `Pick` the creature to sacrifice, or `No`.
    BirthingSacrifice,
    /// Birthing Ritual: `Pick` the creature card to put onto the battlefield, or `No`.
    BirthingPut,
    /// `Pick` the card to put back on top, or `No` (none).
    OneBackOnTop,
    /// `Pick` a nonland card from this player's hand, or `No`.
    NonlandFromHand(PlayerId),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMeta2State {
    /// A card with one of the lane's texts on it is in the game.
    pub on: bool,
    /// The cards whose opening-hand reveal has been asked.
    pub(super) asked: Vec<ObjId>,
    /// The cards being looked at (still in the looking player's library), and who looks.
    looked: Vec<ObjId>,
    looker: Option<PlayerId>,
    /// The cards revealed from an opening hand, with their zcc (public while they stay in that
    /// hand: they keep their identity in search).
    revealed: Vec<(ObjId, u32)>,
    /// Birthing Ritual: the greatest mana value that may be put onto the battlefield.
    up_to: u32,
    /// [`W5cMeta2Effect::NoteTopCard`]'s card and its zone-change count then.
    noted: Option<(ObjId, u32)>,
    /// Phelia's exiled cards: (card, its zcc in exile, source, source zcc, trigger, controller,
    /// whether its end step trigger is on its way).
    pub returns: Vec<(ObjId, u32, ObjId, u32, u8, PlayerId, bool)>,
}

impl Game {
    pub(super) fn w5cm2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cm2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_meta2.any());
    }

    fn w5cm2_ask(&mut self, p: PlayerId, source: ObjId, k: W5cMeta2Ask) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W5cMeta2(k),
            },
        );
    }

    // ---- Chalice of the Void ----

    /// `p` cast `card` with mana value `mv`: each permanent with
    /// [`W5cMeta2Ext::counter_mv_equal_counters`] and exactly that many charge counters triggers.
    pub(super) fn w5cm2_spell_cast(&mut self, p: PlayerId, card: ObjId, mv: u32) {
        let hits: Vec<(ObjId, u8)> = self
            .battlefield
            .iter()
            .copied()
            .filter_map(|x| {
                let n = self.def_of(x).lp_pb.w5c_meta2.counter_mv_equal_counters?;
                let counters = self.obj(x).kind_counters;
                (counters >= 0 && counters as u32 == mv && !self.lost_abilities(x)).then_some((x, n))
            })
            .collect();
        for (x, n) in hits {
            let q = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                extra: Some(card),
                about: Some(p),
                ..Game::casting(x, q)
            });
        }
    }

    // ---- opening-hand reveal ----

    /// The next opening-hand reveal to ask (CR 103.6: the starting player, then each other player
    /// in turn order). False: none is left before the next Gemstone Caverns question, or at all.
    pub(super) fn w5cm2_pregame(&mut self) -> bool {
        if !self.w5cm2.on {
            return false;
        }
        let mut q = self.first;
        for _ in 0..self.n_players() {
            let reveal = self.players[q].hand.iter().copied().find(|&c| {
                self.def_of(c).lp_pb.w5c_meta2.opening_hand_reveal.is_some() && !self.w5cm2.asked.contains(&c)
            });
            if let Some(c) = reveal {
                self.w5cm2.asked.push(c);
                self.w5cm2_ask(q, c, W5cMeta2Ask::RevealFromOpeningHand(c));
                if self.decision.is_some() {
                    return true;
                }
                continue;
            }
            let caverns = q != self.first
                && self.players[q].hand.iter().any(|&c| {
                    self.def_of(c).begins_game_with_luck_counter && !self.pregame_asked.contains(&c)
                });
            if caverns {
                return false; // that player's Gemstone Caverns comes first; asked again after it
            }
            q = self.next_seat(q);
            if q == self.first {
                break;
            }
        }
        false
    }

    /// The questions asked while no spell or ability resolves (`decide` answers them first).
    pub(super) fn w5cm2_outside_resolution(k: W5cMeta2Ask) -> bool {
        matches!(k, W5cMeta2Ask::RevealFromOpeningHand(_))
    }

    // ---- effects ----

    pub(super) fn w5cm2_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMeta2Effect) {
        let (src, p) = (item.source, item.controller);
        // Only this lane's cards run these effects: their looks and returns are tracked from here.
        self.w5cm2.on = true;
        match e {
            W5cMeta2Effect::BirthingLook(n) => {
                self.w5cm2.looked = self.w5cm2_top(p, n);
                self.w5cm2.looker = Some(p);
                if self.w5cm2_sacrifice_options(p).is_empty() {
                    return self.w5cm2_bottom_rest(p);
                }
                self.w5cm2_ask(p, src, W5cMeta2Ask::BirthingSacrifice);
                if self.decision.is_none() {
                    self.w5cm2_bottom_rest(p);
                }
            }
            W5cMeta2Effect::LookOneBackExileRest(n) => {
                self.w5cm2.looked = self.w5cm2_top(p, n);
                self.w5cm2.looker = Some(p);
                if self.w5cm2.looked.is_empty() {
                    return;
                }
                self.w5cm2_ask(p, src, W5cMeta2Ask::OneBackOnTop);
                if self.decision.is_none() {
                    self.w5cm2_exile_rest(p, None);
                }
            }
            W5cMeta2Effect::TokenCopyOfAttachedHasteExileAtEnd => {
                let Some(c) = item.extra else {
                    return;
                };
                let copy = Effect::CopyToken {
                    slot: None,
                    haste_and_sacrifice: false,
                    extra_subtype: None,
                };
                let of = StackItem {
                    source: c,
                    ..item.clone()
                };
                self.run_effect(&of, legal, copy);
                for id in self.last_created.clone() {
                    let o = self.obj_mut(id);
                    o.granted = o.granted.with(Keywords::HASTE);
                    o.exile_at_end = true;
                }
            }
            W5cMeta2Effect::DamageOrDelirium { slot, n, delirium } => {
                let amount = if self.graveyard_card_types(p) >= 4 {
                    delirium
                } else {
                    n
                };
                let e = Effect::Damage {
                    amount,
                    kicked: None,
                    to: Recipient::Target(slot),
                };
                self.run_effect(item, legal, e);
            }
            W5cMeta2Effect::ExileSlotIfMvAtMostConverge(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    // A copy of the spell had no mana spent on it (CR 707.10).
                    let converge = if item.kind == StackKind::SpellCopy {
                        0
                    } else {
                        self.lppa_converge(src) as i32
                    };
                    if self.w4cmass_mana_value(x) <= converge {
                        self.move_to(x, Zone::Exile);
                    }
                }
            }
            W5cMeta2Effect::ExileSlotReturnAtNextEnd { slot, trigger } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    self.move_to(x, Zone::Exile);
                    if self.obj(x).zone == Zone::Exile {
                        let (zcc, szcc) = (self.obj(x).zcc, self.obj(src).zcc);
                        self.w5cm2.returns.push((x, zcc, src, szcc, trigger, p, false));
                    }
                }
            }
            W5cMeta2Effect::ReturnExiledCounterIfYours => {
                let Some(c) = item.extra else {
                    return;
                };
                let Some(i) = self
                    .w5cm2
                    .returns
                    .iter()
                    .position(|e| e.0 == c && e.2 == src && e.6)
                else {
                    return;
                };
                let (_, zcc, _, szcc, _, _, _) = self.w5cm2.returns.remove(i);
                let o = self.obj(c);
                if o.zcc != zcc || o.zone != Zone::Exile {
                    return;
                }
                let owner = o.owner;
                self.move_to_under(c, owner);
                let entered_yours = self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == p;
                let s = self.obj(src);
                if entered_yours && s.zone == Zone::Battlefield && s.zcc == szcc {
                    self.add_counters(src, 1);
                }
            }
            W5cMeta2Effect::MayChooseNonlandFromHandExileThenDraw { slot } => {
                let Some(victim) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                if !self.w5cm2_nonland_in_hand(victim).is_empty() {
                    self.w5cm2_ask(p, src, W5cMeta2Ask::NonlandFromHand(victim));
                }
            }
            W5cMeta2Effect::DestroyEachArtifactCreatureEnchantmentMvAtMostEnergyPaid => {
                let paid = self.w3ch.removed.max(0);
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        let t = self.types_of(x);
                        (t.artifact || t.creature || t.enchantment) && self.w4cmass_mana_value(x) <= paid
                    })
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            W5cMeta2Effect::NoteTopCard => {
                self.w5cm2.noted = self.players[p].library.last().map(|&c| (c, self.obj(c).zcc));
            }
            W5cMeta2Effect::NotedBinnedToHandIfMvAtMostLifeGained => {
                let Some((c, zcc)) = self.w5cm2.noted.take() else {
                    return;
                };
                let o = self.obj(c);
                let binned = o.zone == Zone::Graveyard && o.zcc == zcc + 1 && o.owner == p;
                let gained = self.life_gained_this_turn[p].max(0) as u32;
                if binned && self.def_of(c).cost.mana_value() <= gained {
                    self.move_to(c, Zone::Hand);
                }
            }
        }
    }

    /// The beginning of an end step: Phelia's delayed triggers (each once, the next end step).
    pub(super) fn w5cm2_end_step(&mut self) {
        let due: Vec<(ObjId, ObjId, u8, PlayerId)> = self
            .w5cm2
            .returns
            .iter_mut()
            .filter(|e| !e.6)
            .map(|e| {
                e.6 = true;
                (e.0, e.2, e.4, e.5)
            })
            .collect();
        for (c, src, n, p) in due {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                extra: Some(c),
                ..Game::casting(src, p)
            });
        }
    }

    fn w5cm2_nonland_in_hand(&self, q: PlayerId) -> Vec<ObjId> {
        let hand = self.players[q].hand.iter().copied();
        hand.filter(|&c| !self.def_of(c).types.land).collect()
    }

    /// The cards `viewer` knows (`Game::determinize`): those revealed from an opening hand, and the
    /// cards being looked at if `viewer` is looking.
    pub(super) fn w5cm2_pinned(&self, viewer: PlayerId) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = self
            .w5cm2
            .revealed
            .iter()
            .filter(|&&(c, zcc)| self.obj(c).zone == Zone::Hand && self.obj(c).zcc == zcc)
            .map(|e| e.0)
            .collect();
        if self.w5cm2.looker == Some(viewer) {
            v.extend(&self.w5cm2.looked);
        }
        v
    }

    /// The top `n` cards of `p`'s library, top first.
    fn w5cm2_top(&self, p: PlayerId, n: u8) -> Vec<ObjId> {
        self.players[p]
            .library
            .iter()
            .rev()
            .take(n as usize)
            .copied()
            .collect()
    }

    /// The looked-at cards still in `p`'s library.
    fn w5cm2_still_looked(&self, p: PlayerId) -> Vec<ObjId> {
        let lib = &self.players[p].library;
        self.w5cm2
            .looked
            .iter()
            .copied()
            .filter(|c| lib.contains(c))
            .collect()
    }

    fn w5cm2_sacrifice_options(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&c| !self.cant_be_sacrificed(c))
            .collect()
    }

    fn w5cm2_put_options(&self, p: PlayerId) -> Vec<ObjId> {
        let up_to = self.w5cm2.up_to;
        self.w5cm2_still_looked(p)
            .into_iter()
            .filter(|&c| {
                let d = self.def_of(c);
                d.types.creature && d.cost.mana_value() <= up_to
            })
            .collect()
    }

    /// The rest of the looked-at cards go on the bottom of `p`'s library in a random order.
    fn w5cm2_bottom_rest(&mut self, p: PlayerId) {
        let mut rest = self.w5cm2_still_looked(p);
        self.w5cm2.looked.clear();
        self.w5cm2.looker = None;
        self.rng.shuffle(&mut rest);
        let lib = &mut self.players[p].library;
        lib.retain(|x| !rest.contains(x));
        for c in rest {
            lib.insert(0, c);
        }
    }

    /// The looked-at cards but `keep` are exiled.
    fn w5cm2_exile_rest(&mut self, p: PlayerId, keep: Option<ObjId>) {
        let rest = self.w5cm2_still_looked(p);
        self.w5cm2.looked.clear();
        self.w5cm2.looker = None;
        for c in rest {
            if Some(c) != keep {
                self.move_to(c, Zone::Exile);
            }
        }
    }

    /// `LpPbWhy::W5cMeta2`'s answers.
    pub(super) fn w5cm2_legal(&self, p: PlayerId, k: W5cMeta2Ask) -> Vec<Action> {
        let picks =
            |v: Vec<ObjId>| -> Vec<Action> { v.into_iter().map(Action::Pick).chain([Action::No]).collect() };
        match k {
            W5cMeta2Ask::RevealFromOpeningHand(_) => vec![Action::Yes, Action::No],
            W5cMeta2Ask::BirthingSacrifice => picks(self.w5cm2_sacrifice_options(p)),
            W5cMeta2Ask::BirthingPut => picks(self.w5cm2_put_options(p)),
            W5cMeta2Ask::OneBackOnTop => picks(self.w5cm2_still_looked(p)),
            W5cMeta2Ask::NonlandFromHand(q) => picks(self.w5cm2_nonland_in_hand(q)),
        }
    }

    pub(super) fn w5cm2_decide(&mut self, source: ObjId, p: PlayerId, k: W5cMeta2Ask, a: Action) {
        match (k, a) {
            (W5cMeta2Ask::RevealFromOpeningHand(c), a) => {
                if a == Action::Yes && self.obj(c).zone == Zone::Hand {
                    if let Some(n) = self.def_of(c).lp_pb.w5c_meta2.opening_hand_reveal {
                        // Set up before turn 1: due at the first upkeep of `p`'s (CR 603.7).
                        self.delayed_next_upkeep.push((c, n as usize, p, 0));
                        let zcc = self.obj(c).zcc;
                        self.w5cm2.revealed.push((c, zcc));
                    }
                }
                self.pregame_actions();
            }
            (W5cMeta2Ask::BirthingSacrifice, Action::Pick(c)) => {
                if self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == p {
                    // Its mana value as it last existed on the battlefield (CR 608.2h).
                    // Front face's for a transformed one, the prototype's (CR 712.8e, 719.3b).
                    self.w5cm2.up_to = self.w4cmass_mana_value(c).max(0) as u32 + 1;
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                    if !self.w5cm2_put_options(p).is_empty() {
                        self.w5cm2_ask(p, source, W5cMeta2Ask::BirthingPut);
                        if self.decision.is_some() {
                            return;
                        }
                    }
                }
                self.w5cm2_bottom_rest(p);
            }
            (W5cMeta2Ask::BirthingPut, Action::Pick(c)) => {
                if self.w5cm2_put_options(p).contains(&c) {
                    self.w5cm2.looked.retain(|&x| x != c);
                    self.move_to(c, Zone::Battlefield);
                }
                self.w5cm2_bottom_rest(p);
            }
            (W5cMeta2Ask::BirthingSacrifice | W5cMeta2Ask::BirthingPut, _) => self.w5cm2_bottom_rest(p),
            (W5cMeta2Ask::OneBackOnTop, Action::Pick(c)) => self.w5cm2_exile_rest(p, Some(c)),
            (W5cMeta2Ask::OneBackOnTop, _) => self.w5cm2_exile_rest(p, None),
            (W5cMeta2Ask::NonlandFromHand(q), Action::Pick(c)) => {
                if self.w5cm2_nonland_in_hand(q).contains(&c) {
                    self.move_to(c, Zone::Exile);
                    self.draw(q); // "then draws a card": only if a card was chosen
                }
            }
            (W5cMeta2Ask::NonlandFromHand(_), _) => {}
        }
    }
}
