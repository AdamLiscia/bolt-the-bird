//! Push 4 core, lane skipslots: effects for cards with several "up to one target" words.
//!
//! Choosing the targets is lane targets' [`W4cTargetsRule::skippable`] (game/w4c_targets.rs): `No`
//! on a skippable word goes on to the next one. There is nothing about targeting here. A skipped
//! word's slot holds a player, which [`Game::slot_object`] never returns, and one object may be in
//! several slots (CR 115.3: once for each "target" word), so these effects take each object once.
//!
//! - [`W4cSkipslotsEffect::ReturnTargetsToHand`]: "Return up to one target A card, up to one target B
//!   card, ... from your graveyard to your hand" (Reconstruct History, Rise from the Wreck).
//! - [`W4cSkipslotsEffect::BlinkTargetsToOwners`]: "exile A and B. Then return them to the battlefield
//!   under their owners' control" (Don & Leo): all exiled before any returns.
//! - [`W4cSkipslotsEffect::ExileTargetsWithSource`] and [`W4cSkipslotsEffect::BottomSourceReturnExiled`]:
//!   The Spot, through `Game::exiled_with`.
//! - [`W4cSkipslotsEffect::ExileTargetsRevealSharing`]: Chaotic Transformation.
//! - [`W4cSkipslotsEffect::SearchLibraryOrGraveyardToHand`]: "you may search your library and/or
//!   graveyard for a [card], reveal it, and put it into your hand. If you search your library this way,
//!   shuffle." The engine has no separate reveal event; a card found by any search is the same.
//!
//! Another lane's effect on several such targets can take them from [`Game::w4cs_targets`].
//!
//! Limits, all of them when an earlier word was skipped and a permanent is the only target: the
//! "targets only [this]" checks (`Game::lpns_spell_cast`, `Game::w3cc_spell_cast`,
//! `Game::w3cc_one_target`) and Grip of Chaos's "a single target" (`Game::lppc_put_on_stack`) count the
//! skipped word's player as a target, so they don't trigger. Lane targets' own skippable card has the
//! same.
//!
//! Nothing here runs without one of these effects.

use super::w3c_e::W3cECards;
use super::*;

/// This lane's effects ([`Effect::LaneW4cSkipslots`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSkipslotsEffect {
    /// Each target card still in a graveyard returns to its owner's hand.
    ReturnTargetsToHand,
    /// Exile the target permanents, then return those cards under their owners' control.
    BlinkTargetsToOwners,
    /// Exile the targets, remembered as exiled with the source.
    ExileTargetsWithSource,
    /// In a dies trigger: put the source on the bottom of its owner's library. If you do, the cards
    /// exiled with it return to their owners' hands.
    BottomSourceReturnExiled,
    /// Exile the target permanents. For each, its controller reveals cards from the top of their
    /// library until one shares a card type with it, puts it onto the battlefield, then shuffles.
    ExileTargetsRevealSharing,
    /// The next of those permanents: whose turn it is, and which of theirs they consider first.
    NextReveal,
    /// That player reveals for the permanent in [`REVEAL_SLOT`].
    Reveal,
    /// This player shuffles their library.
    Shuffle(u8),
    /// "You may search your library and/or graveyard" (the "may" is the ability's) for such a card.
    SearchLibraryOrGraveyardToHand(W3cECards),
}

/// The slot the player's answer to "which permanent first" goes in, after the card's five targets.
const REVEAL_SLOT: u8 = 5;

/// A permanent Chaotic Transformation exiled, as it last existed on the battlefield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Exiled {
    card: ObjId,
    controller: PlayerId,
    /// Its card types, in [`card_types`]' order.
    types: [bool; 9],
}

/// This lane's state on [`Game`], used only while one of its effects resolves.
#[derive(Clone, Debug, Default)]
pub struct W4cSkipslotsState {
    /// The exiled permanents nobody has revealed for yet.
    exiled: Vec<Exiled>,
    /// The search being asked about: its source and what it looks for.
    search: Option<(ObjId, W3cECards)>,
}

/// The card types (CR 205.2a) as flags; supertypes aren't card types.
fn card_types(t: Types, kindred: bool) -> [bool; 9] {
    [
        t.artifact,
        t.battle,
        t.creature,
        t.enchantment,
        t.instant,
        t.land,
        t.planeswalker,
        t.sorcery,
        kindred,
    ]
}

impl Game {
    /// The objects in `zones` that `item` still legally targets, each once.
    pub(super) fn w4cs_targets(&self, item: &StackItem, legal: &[bool], zones: &[Zone]) -> Vec<ObjId> {
        let mut all = Vec::new();
        for slot in 0..item.targets.len().min(legal.len()) as u8 {
            if let Some(x) = Game::slot_object(item, legal, slot) {
                if zones.contains(&self.obj(x).zone) && !all.contains(&x) {
                    all.push(x);
                }
            }
        }
        all
    }

    fn w4cs_push(&mut self, e: W4cSkipslotsEffect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW4cSkipslots(e));
        }
    }

    pub(super) fn w4cs_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSkipslotsEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cSkipslotsEffect::ReturnTargetsToHand => {
                for c in self.w4cs_targets(item, legal, &[Zone::Graveyard]) {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cSkipslotsEffect::BlinkTargetsToOwners => {
                let all = self.w4cs_targets(item, legal, &[Zone::Battlefield]);
                for &c in &all {
                    self.move_to(c, Zone::Exile);
                }
                for c in all {
                    // A token is gone (CR 111.7). A commander still returns: it would only go to the
                    // command zone afterwards (CR 903.9a), even where the engine moved it at once.
                    if !self.is_token(c) && matches!(self.obj(c).zone, Zone::Exile | Zone::Command) {
                        let owner = self.obj(c).owner;
                        self.move_to_under(c, owner);
                    }
                }
            }
            W4cSkipslotsEffect::ExileTargetsWithSource => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                for c in self.w4cs_targets(item, legal, &[Zone::Battlefield, Zone::Graveyard]) {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile && !self.is_token(c) {
                        let now = self.obj(c).zcc;
                        self.exiled_with.push((src, zcc, c, now));
                    }
                }
            }
            W4cSkipslotsEffect::BottomSourceReturnExiled => {
                // It must be the card this trigger put there (CR 400.7), and a token can't be moved.
                let o = self.obj(src);
                let there = o.zone == Zone::Graveyard && item.source_zcc.is_none_or(|z| z == o.zcc);
                if !there || self.is_token(src) {
                    return;
                }
                let on_battlefield = o.zcc.saturating_sub(1);
                // A commander's owner may put it into the command zone instead (CR 903.9b): that's
                // still "if you do", which asks whether it was started (CR 118.12).
                self.lppa_to_library_bottom(src);
                let cards: Vec<ObjId> = self
                    .exiled_with
                    .iter()
                    .filter(|e| (e.0, e.1) == (src, on_battlefield))
                    .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
                    .map(|e| e.2)
                    .collect();
                self.exiled_with.retain(|e| (e.0, e.1) != (src, on_battlefield));
                for c in cards {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cSkipslotsEffect::ExileTargetsRevealSharing => {
                let all = self.w4cs_targets(item, legal, &[Zone::Battlefield]);
                // "As it last existed on the battlefield" (ruling): read before any of them leaves.
                let before: Vec<Exiled> = all
                    .into_iter()
                    .map(|card| Exiled {
                        card,
                        controller: self.obj(card).controller,
                        types: card_types(self.types_of(card), self.def_of(card).lp_pa.kindred),
                    })
                    .collect();
                for e in &before {
                    self.move_to(e.card, Zone::Exile);
                }
                self.w4cs.exiled = before
                    .into_iter()
                    .filter(|e| self.obj(e.card).zone != Zone::Battlefield)
                    .collect();
                self.w4cs_push(W4cSkipslotsEffect::NextReveal);
            }
            W4cSkipslotsEffect::NextReveal => self.w4cs_next_reveal(),
            W4cSkipslotsEffect::Reveal => {
                let card = Game::slot_object(item, legal, REVEAL_SLOT);
                let at = self.w4cs.exiled.iter().position(|e| Some(e.card) == card);
                if let Some(at) = at {
                    let e = self.w4cs.exiled.remove(at);
                    self.w4cs_reveal(e);
                }
            }
            W4cSkipslotsEffect::Shuffle(q) => self.shuffle_library(q as PlayerId),
            W4cSkipslotsEffect::SearchLibraryOrGraveyardToHand(cards) => {
                self.w4cs.search = Some((src, cards));
                self.ask(
                    p,
                    Decision::LpPbAsk {
                        source: src,
                        player: p,
                        why: LpPbWhy::SearchLibraryToo,
                    },
                );
            }
        }
    }

    /// Players in turn order, each for all of their permanents. A player with several chooses which
    /// to consider next (ruling); not asked when it makes no difference (all with the same types).
    fn w4cs_next_reveal(&mut self) {
        let left = |q: PlayerId| self.w4cs.exiled.iter().filter(move |e| e.controller == q);
        let Some(q) = self.apnap().into_iter().find(|&q| left(q).next().is_some()) else {
            self.w4cs.exiled.clear();
            return;
        };
        let mine: Vec<Exiled> = left(q).copied().collect();
        if mine.iter().all(|e| e.types == mine[0].types) {
            self.w4cs.exiled.retain(|e| e.card != mine[0].card);
            return self.w4cs_reveal(mine[0]);
        }
        let from = mine
            .iter()
            .map(|e| Chosen::Object(e.card, self.obj(e.card).zcc))
            .collect();
        self.w4cs_push(W4cSkipslotsEffect::Reveal);
        let ask = w3c_g::W3cGAsk::PickFor {
            from,
            at: REVEAL_SLOT,
            optional: false,
        };
        self.ask(q, Decision::LaneW3cG(ask));
    }

    /// `e`'s controller reveals until a card shares a card type with it. The revealed cards are
    /// shuffled in again, so only the one that enters moves.
    fn w4cs_reveal(&mut self, e: Exiled) {
        let shares = |&c: &ObjId| {
            let d = self.def_of(c);
            let types = card_types(d.types, d.lp_pa.kindred);
            types.iter().zip(e.types).any(|(&a, b)| a && b)
        };
        let library = &self.players[e.controller].library;
        let found = library.iter().rev().copied().find(shares);
        // After whatever the permanent asks as it enters.
        self.w4cs_push(W4cSkipslotsEffect::NextReveal);
        self.w4cs_push(W4cSkipslotsEffect::Shuffle(e.controller as u8));
        if let Some(c) = found {
            // A kindred instant or sorcery can't enter (CR 304.4, 307.4): it stays in the library.
            if self.def_of(c).types.is_permanent() {
                self.move_to(c, Zone::Battlefield);
            }
        }
    }

    /// Whether `source`'s "search your library too?" is this lane's.
    pub(super) fn w4cs_searching(&self, source: ObjId) -> bool {
        self.w4cs.search.is_some_and(|s| s.0 == source)
    }

    /// The answer to that: the search, as `LpPbWhy::SearchLibraryToo`'s own for Sanctum of All, but for
    /// a card that goes to the hand.
    pub(super) fn w4cs_search_answer(&mut self, p: PlayerId, library: bool) {
        let Some((_, what)) = self.w4cs.search.take() else {
            return;
        };
        let pl = &self.players[p];
        let from: Vec<ObjId> = if library {
            pl.library.iter().chain(&pl.graveyard).copied().collect()
        } else {
            pl.graveyard.clone()
        };
        let cards: Vec<ObjId> = from.into_iter().filter(|&c| self.w3ce_card_is(what, c)).collect();
        if library {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining
                    .push_front(Effect::LaneLpPb(crate::effect::LpPbEffect::ShuffleYourLibrary));
            }
            self.lppd_searching(p); // Leonin Arbiter, Aven Mindcensor
        } else if cards.is_empty() {
            return;
        }
        self.ask(
            p,
            Decision::LookPick {
                cards, // only those it may find
                pick: Pick::Any,
                to: LookTo::Hand,
                rest: None,
            },
        );
    }
}
