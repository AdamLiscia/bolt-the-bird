//! Push 5 core, round 2, lane zone2: more ways to cast or play cards from a library, a graveyard or
//! exile, on top of lane E's (game/w3c_e.rs) and lane zonecast2's (game/w4c_zonecast2.rs). Nothing
//! here is read by a card that doesn't opt in, so no existing card or game changes; every choice is
//! the player's, through decisions that already exist.
//!
//! - **The top of your library** ([`W5cZone2Ext::top`], [`W5cZ2Top`]): "You may play lands and cast
//!   Mutant, Ninja, or Turtle spells from the top of your library"; "You may cast Spider spells and
//!   noncreature spells from the top of your library"; "As long as [this] attacked this turn, you may
//!   play the top card of your library". The card is offered beside the other top-of-library
//!   permissions, with its normal costs and timing.
//!   - [`W5cZone2Ext::top_creature_counter`]: "If you cast a creature spell this way, that creature
//!     enters with an additional +1/+1 counter on it." (`Game::spell_enters_with_counters`).
//! - **Your graveyard**:
//!   - [`W5cZone2Ext::graveyard_cast_if_gained_life`]: "You may cast this card from your graveyard
//!     if you gained life this turn." (its owner, normal costs and timing);
//!   - [`W5cZone2Ext::retrace_subtypes`]: "Merfolk and Druid cards in your graveyard have retrace."
//!     (the engine's retrace, `Game::t8_has_retrace`);
//!   - [`W5cZone2Ext::finality_way`]: a spell cast with this permanent's own lane E way (in
//!     `zones.w3c_e.ways`) enters with a finality counter ("You may cast artifact spells from your
//!     graveyard by paying 3 life in addition to paying their other costs. If you cast a spell this
//!     way, that artifact enters with a finality counter on it.").
//! - **Exiled cards you may play while something holds** ([`W5cZone2Effect::ExileTopHeld`],
//!   [`W5cZ2Hold`]): the top card of your library, exiled with the source, playable "for as long as
//!   you control [the source]" (ends for good as the source leaves or changes control, checked with
//!   the state-based actions), "if you control a Kavu" (playable only while you do), or "until you
//!   exile another card with [the source]". The permission itself is lane E's
//!   (`W3cEUntil::WhileExiled`).
//! - **Exile until a nonland card**:
//!   - [`W5cZone2Effect::ExileUntilNonlandFreeIf`]: "You may cast that card without paying its mana
//!     cost if the spell's mana value is less than or equal to the amount of life you gained this
//!     turn / is less than the number of Mountains you control. Otherwise, put it into your hand."
//!     (Breaching Dragonstorm's free-cast window, with the bound counted as it resolves);
//!   - [`W5cZone2Effect::ExileFromTopUntilNonlandPlay`]: "You may cast that card this turn." (lane E's
//!     permission for that card);
//!   - [`W5cZone2Effect::SuspendUntilNonland`]: "Put two time counters on that card. If it doesn't
//!     have suspend, it gains suspend." A card in exile with time counters is suspended (the
//!     upkeep's existing suspend step: its owner removes one, and with the last gone may cast it
//!     free, a creature with haste).
//! - **Suspend from other zones**: [`W5cZone2Effect::SuspendSlot`] (a target card in a graveyard)
//!   and [`W5cZone2Effect::SuspendSelfThenSlot`] ("you may exile it and put three time counters on
//!   it. If you do, exile up to one target creature and put three time counters on it.").
//! - **Exile until a total mana value** ([`W5cZone2Effect::OpponentsExileFromTopUntilTotalMv`]): "Each
//!   opponent exiles cards from the top of their library until they have exiled cards with total
//!   mana value 5 or greater this way. Until end of turn, you may cast cards exiled this way without
//!   paying their mana costs."
//! - **A search to hand, or to the battlefield if this spell was cast from a graveyard**
//!   ([`W5cZone2Effect::SearchToBattlefieldIfFromGraveyard`]).
//! - **Exiled with the source, cast later**: [`W5cZone2Effect::EachOpponentExileFromTopUntilNonlandWithSource`]
//!   and disappear's [`W5cZone2Effect::DisappearCastExiledWithSourceFree`] (lane E's `CastNow`).
//! - **Each player's top card** ([`W5cZone2Effect::EachExileTopPlayYoursAndLesserFree`]).
//! - **Hideaway with a legendary creature count** ([`W5cZone2Effect::PlayHideawayIfLegendaryCreatures`]).
//!
//! Every hook in game.rs (the top of the library, exiled cards' permissions, the graveyard
//! permission, the cast, the state-based actions) and t8.rs (retrace) is behind
//! [`W5cZone2State::on`], set once a card with [`W5cZone2Ext`] is in the game or one of this lane's
//! effects resolves.
//!
//! Caps:
//! - A creature cast from the top of the library while a top creature counter permission covers it
//!   gets the counter even if another permission (Vizier of the Menagerie's) covered it too: the
//!   player would choose the permission that gives the counter.
//! - "If you control a Kavu" is checked as the card is offered; a newer permission to play the same
//!   exiled card from another effect is held to it too.
//! - Disappear's "if a permanent left the battlefield under your control this turn" is checked as
//!   the ability resolves only, as Rat King, Verminister's is: the trigger goes on the stack and
//!   does nothing when no permanent left.
//! - A hideaway card played with [`W5cZone2Effect::PlayHideawayIfLegendaryCreatures`] is playable
//!   for the rest of the turn, as `Effect::PlayHideaway` makes it.

use super::*;
use crate::effect::{SearchFor, SearchTo};
use crate::game::w3c_e::{W3cECards, W3cEPlay, W3cEUntil};
use crate::game::w4c_freecast::FreeLimit;

/// A top-of-library permission ([`W5cZone2Ext::top`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W5cZ2Top {
    /// Lands may be played from there.
    pub lands: bool,
    /// The spells that may be cast from there (by the card's printed characteristics).
    pub cards: W3cECards,
    /// Only as long as this permanent attacked this turn.
    pub if_attacked: bool,
}

/// The lane's text on a card (`LpPbExt::w5c_zone2`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cZone2Ext {
    /// "You may play lands and/or cast [cards] from the top of your library."
    pub top: Option<W5cZ2Top>,
    /// "If you cast a creature spell this way, that creature enters with an additional +1/+1
    /// counter on it." (with `top`)
    pub top_creature_counter: bool,
    /// "You may cast this card from your graveyard if you gained life this turn."
    pub graveyard_cast_if_gained_life: bool,
    /// "[Subtype] and [subtype] cards in your graveyard have retrace."
    pub retrace_subtypes: &'static [&'static str],
    /// A spell cast with this permanent's lane E way enters with a finality counter.
    pub finality_way: bool,
}

impl W5cZone2Ext {
    fn any(&self) -> bool {
        self.top.is_some()
            || self.top_creature_counter
            || self.graveyard_cast_if_gained_life
            || !self.retrace_subtypes.is_empty()
            || self.finality_way
    }
}

/// How long, or while what, an exiled card stays playable ([`W5cZone2Effect::ExileTopHeld`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZ2Hold {
    /// "For as long as you control [the source]."
    ControlSource,
    /// "You may play it if you control a [subtype]" (for as long as it remains exiled).
    IfYouControlSubtype(&'static str),
    /// "Until you exile another card with [the source]."
    UntilAnotherWithSource,
}

/// The greatest mana value [`W5cZone2Effect::ExileUntilNonlandFreeIf`] casts free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZ2Bound {
    /// "Less than or equal to the amount of life you gained this turn."
    LifeGainedThisTurn,
    /// "Less than the number of [subtype]s you control."
    LessThanYourSubtype(&'static str),
}

/// The lane's effects ([`Effect::LaneW5cZone2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZone2Effect {
    /// Exile the top card of your library with the source; you may play it as `hold` says.
    ExileTopHeld(W5cZ2Hold),
    /// Exile cards from the top of your library until you exile a nonland card. You may cast it
    /// without paying its mana cost if its mana value is within the bound; otherwise (or if you
    /// don't), put it into your hand.
    ExileUntilNonlandFreeIf(W5cZ2Bound),
    /// Exile cards from the top of your library until you exile a nonland card; you may play that
    /// card as `play` says.
    ExileFromTopUntilNonlandPlay(W3cEPlay),
    /// Exile cards from the top of your library until you exile a nonland card; it's suspended with
    /// this many time counters.
    SuspendUntilNonland(u8),
    /// Exile the card in this target slot (from a graveyard); it's suspended with `n` time counters.
    SuspendSlot { slot: u8, n: u8 },
    /// The source, in its owner's graveyard, is exiled with `n` time counters. If it is, so is the
    /// creature in this target slot (a token ceases to exist).
    SuspendSelfThenSlot { slot: u8, n: u8 },
    /// Each opponent exiles cards from the top of their library until the cards they exiled this
    /// way have total mana value `total` or greater (or their library is empty). Until end of turn,
    /// you may cast those cards without paying their mana costs.
    OpponentsExileFromTopUntilTotalMv(u32),
    /// "Search your library for a [card], reveal it, and put it into your hand. If this spell was
    /// cast from a graveyard, put that card onto the battlefield instead. Then shuffle."
    SearchToBattlefieldIfFromGraveyard(SearchFor),
    /// "Each opponent exiles cards from the top of their library until they exile a nonland card",
    /// all of them exiled with the source.
    EachOpponentExileFromTopUntilNonlandWithSource,
    /// Disappear (Krang & Shredder): if a permanent left the battlefield under your control this
    /// turn (`LpPbExt::g13_disappear`'s record, checked as it resolves, as Rat King's), you may cast
    /// a card exiled with the source without paying its mana cost.
    DisappearCastExiledWithSourceFree,
    /// "Each player exiles the top card of their library. Until end of turn, you may play the card
    /// you own exiled this way and each other card exiled this way with lesser mana value than it
    /// without paying their mana costs."
    EachExileTopPlayYoursAndLesserFree,
    /// "You may play the exiled card without paying its mana cost if you control this many or more
    /// legendary creatures." (the source's hideaway card, as `Effect::PlayHideaway`)
    PlayHideawayIfLegendaryCreatures(u8),
}

/// An exiled card playable while something holds.
#[derive(Clone, Copy, Debug)]
struct Held {
    card: ObjId,
    zcc: u32,
    player: PlayerId,
    hold: W5cZ2Hold,
    /// The source and its zone-change count.
    source: (ObjId, u32),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cZone2State {
    /// A card with `W5cZone2Ext` text is in the game, or one of this lane's effects has resolved.
    pub on: bool,
    held: Vec<Held>,
    /// Spells this lane marked to enter with a finality counter: (card, zone-change count on the
    /// stack). The mark is for that spell only (CR 400.7): cleared if it leaves the stack any way
    /// other than entering the battlefield.
    finality: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn w5cz2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cz2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_zone2.any());
    }

    /// The permanents `p` controls whose abilities count, with this lane's text.
    fn w5cz2_sources(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        self.permanents(p)
            .filter(move |&x| !self.lost_abilities(x) && self.def_of(x).lp_pb.w5c_zone2.any())
    }

    // ----- The top of your library -----

    /// Whether permanent `x` (controlled by `p`) lets `p` play or cast `c`, the top card of `p`'s
    /// library.
    pub(super) fn w5cz2_top_ok(&self, x: ObjId, c: ObjId) -> bool {
        let Some(t) = self.def_of(x).lp_pb.w5c_zone2.top else {
            return false;
        };
        if t.if_attacked {
            let (turn, n) = self.obj(x).attacks_turn;
            if turn != self.turn || n == 0 {
                return false;
            }
        }
        if self.def_of(c).types.land {
            t.lands
        } else {
            self.w3ce_matches(t.cards, c)
        }
    }

    // ----- Your graveyard -----

    /// Whether `p` may cast the card `c` in their graveyard with this lane's text (normal costs).
    pub(super) fn w5cz2_graveyard_cast(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).lp_pb.w5c_zone2.graveyard_cast_if_gained_life
            && self.obj(c).owner == p
            && self.obj(c).zone == Zone::Graveyard
            && self.life_gained_this_turn[p] > 0
    }

    /// Whether the card `c` in `p`'s graveyard has retrace from a permanent `p` controls.
    pub(super) fn w5cz2_retrace(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        o.zone == Zone::Graveyard
            && o.owner == p
            && !self.def_of(c).types.land
            && self.def_of(c).extra_cost.is_none() // retrace is the only additional cost here
            && self.w5cz2_sources(p).any(|x| {
                let subs = self.def_of(x).lp_pb.w5c_zone2.retrace_subtypes;
                subs.iter().any(|s| self.has_subtype(c, s))
            })
    }

    // ----- Casting -----

    /// `p` has just cast `card` (now on the stack) from `from`: the top creature counter and the
    /// finality counter.
    pub(super) fn w5cz2_cast(&mut self, p: PlayerId, card: ObjId, from: Zone) {
        if from == Zone::Library && self.types_of(card).creature {
            let counter = self
                .w5cz2_sources(p)
                .any(|x| self.def_of(x).lp_pb.w5c_zone2.top_creature_counter && self.w5cz2_top_ok(x, card));
            if counter {
                let zcc = self.obj(card).zcc + 1;
                self.spell_enters_with_counters.push((card, zcc, 1));
            }
        }
        if from == Zone::Graveyard {
            let Some((way, src)) = self.w3ce_way_and_src_on(card) else {
                return;
            };
            let finality = self.w5cz2_sources(p).any(|x| {
                let d = self.def_of(x);
                let same = src.is_none_or(|(s, z)| s == x && z == self.obj(x).zcc);
                same && d.lp_pb.w5c_zone2.finality_way && d.zones.w3c_e.ways.contains(&way)
            });
            if finality {
                self.obj_mut(card).enters_with_finality = true;
                let zcc = self.obj(card).zcc;
                self.w5cz2.finality.push((card, zcc));
            }
        }
    }

    // ----- Exiled cards playable while something holds -----

    /// Whether `p` may play the exiled card `c` now, as far as this lane's holds go.
    pub(super) fn w5cz2_exile_ok(&self, p: PlayerId, c: ObjId) -> bool {
        let zcc = self.obj(c).zcc;
        self.w5cz2.held.iter().all(|h| {
            h.card != c
                || h.zcc != zcc
                || h.player != p
                || match h.hold {
                    W5cZ2Hold::IfYouControlSubtype(s) => self.permanents(p).any(|x| self.has_subtype(x, s)),
                    W5cZ2Hold::ControlSource | W5cZ2Hold::UntilAnotherWithSource => true,
                }
        })
    }

    /// Ends the holds that no longer hold: "for as long as you control [the source]".
    pub(super) fn w5cz2_state(&mut self) {
        if !self.w5cz2.finality.is_empty() {
            let marks = std::mem::take(&mut self.w5cz2.finality);
            for (c, zcc) in marks {
                let o = self.obj(c);
                if o.zone == Zone::Stack && o.zcc == zcc {
                    self.w5cz2.finality.push((c, zcc)); // still that spell
                } else if o.zone != Zone::Battlefield {
                    self.obj_mut(c).enters_with_finality = false; // countered or otherwise gone
                }
            }
        }
        if self.w5cz2.held.is_empty() {
            return;
        }
        let held = std::mem::take(&mut self.w5cz2.held);
        let mut keep = Vec::with_capacity(held.len());
        for h in held {
            let o = self.obj(h.card);
            if o.zcc != h.zcc || o.zone != Zone::Exile {
                continue; // it left exile: the permission is over
            }
            let s = self.obj(h.source.0);
            let ended = h.hold == W5cZ2Hold::ControlSource
                && !(s.zone == Zone::Battlefield && s.zcc == h.source.1 && s.controller == h.player);
            if ended {
                self.w3ce_end_card(h.player, h.card, h.zcc);
            } else {
                keep.push(h);
            }
        }
        self.w5cz2.held = keep;
    }

    // ----- Effects -----

    pub(super) fn w5cz2_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cZone2Effect) {
        self.w5cz2.on = true;
        let p = item.controller;
        let src = item.source;
        let source = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
        match e {
            W5cZone2Effect::ExileTopHeld(hold) => {
                let Some(c) = self.w3ce_exile_top(p) else {
                    return; // nothing exiled: an earlier card stays playable
                };
                if hold == W5cZ2Hold::UntilAnotherWithSource {
                    let (done, keep): (Vec<Held>, Vec<Held>) = std::mem::take(&mut self.w5cz2.held)
                        .into_iter()
                        .partition(|h| h.source == source && h.hold == hold);
                    self.w5cz2.held = keep;
                    for h in done {
                        if self.obj(h.card).zcc == h.zcc {
                            self.w3ce_end_card(h.player, h.card, h.zcc);
                        }
                    }
                }
                if hold == W5cZ2Hold::UntilAnotherWithSource {
                    self.w3ce_link(source, c); // "exile another card with this creature"
                }
                self.w3ce_permit(p, &[c], W3cEPlay::play(W3cEUntil::WhileExiled));
                let zcc = self.obj(c).zcc;
                self.w5cz2.held.push(Held {
                    card: c,
                    zcc,
                    player: p,
                    hold,
                    source,
                });
                self.w5cz2_state(); // the source may already be gone
            }
            W5cZone2Effect::ExileUntilNonlandFreeIf(bound) => {
                let max: i64 = match bound {
                    W5cZ2Bound::LifeGainedThisTurn => i64::from(self.life_gained_this_turn[p].max(0)),
                    W5cZ2Bound::LessThanYourSubtype(s) => {
                        self.permanents(p).filter(|&x| self.has_subtype(x, s)).count() as i64 - 1
                    }
                };
                let Some(c) = self.w5cz2_exile_until_nonland(p) else {
                    return;
                };
                let limit = FreeLimit::new(max.clamp(0, i64::from(u32::MAX)) as u32, W3cECards::Any);
                if max >= 0 && self.w4fc_any(c, limit) {
                    self.obj_mut(c).cast_free = true;
                    self.w4fc_allow(&[c], limit);
                    self.free_casts.push(c);
                    self.free_caster = p;
                    self.free_casts_to_hand = true;
                } else {
                    self.move_to(c, Zone::Hand);
                }
            }
            W5cZone2Effect::ExileFromTopUntilNonlandPlay(play) => {
                if let Some(c) = self.w5cz2_exile_until_nonland(p) {
                    self.w3ce_permit(p, &[c], play);
                }
            }
            W5cZone2Effect::SuspendUntilNonland(n) => {
                if let Some(c) = self.w5cz2_exile_until_nonland(p) {
                    self.obj_mut(c).time_counters = n;
                }
            }
            W5cZone2Effect::SuspendSlot { slot, n } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w5cz2_suspend(c, n);
                }
            }
            W5cZone2Effect::SuspendSelfThenSlot { slot, n } => {
                let same = item.source_zcc.is_none_or(|z| z == self.obj(src).zcc);
                if !same || self.obj(src).zone != Zone::Graveyard || self.is_token(src) {
                    return; // it isn't there to exile: nothing else happens
                }
                self.w5cz2_suspend(src, n);
                if self.obj(src).zone != Zone::Exile {
                    return;
                }
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w5cz2_suspend(c, n);
                }
            }
            W5cZone2Effect::OpponentsExileFromTopUntilTotalMv(total) => {
                let mut cards = Vec::new();
                for q in self.opponents(p).collect::<Vec<_>>() {
                    let mut sum = 0u32;
                    while sum < total {
                        if self.players[q].library.is_empty() {
                            break;
                        }
                        let Some(c) = self.w3ce_exile_top(q) else {
                            continue; // a commander
                        };
                        sum += self.def_of(c).cost.mana_value();
                        cards.push(c);
                    }
                }
                let play = W3cEPlay::cast(W3cEUntil::EndOfTurn).mana(crate::game::w3c_e::W3cEMana::Free);
                self.w3ce_permit(p, &cards, play);
            }
            W5cZone2Effect::SearchToBattlefieldIfFromGraveyard(what) => {
                let to = if self.obj(src).zone == Zone::Stack && self.obj(src).graveyard_origin {
                    SearchTo::Battlefield { tapped: false }
                } else {
                    SearchTo::Hand
                };
                let search = Effect::Search {
                    what,
                    to,
                    n: 1,
                    kicked_n: None,
                };
                self.run_effect(item, legal, search);
            }
            W5cZone2Effect::EachOpponentExileFromTopUntilNonlandWithSource => {
                for q in self.opponents(p).collect::<Vec<_>>() {
                    while !self.players[q].library.is_empty() {
                        let Some(c) = self.w3ce_exile_top(q) else {
                            continue; // a commander
                        };
                        self.w3ce_link(source, c);
                        if !self.def_of(c).types.land {
                            break;
                        }
                    }
                }
            }
            W5cZone2Effect::DisappearCastExiledWithSourceFree => {
                if self.turn > 0 && self.lppb.g13.left_under[p] == self.turn {
                    self.w5cz2_cast_exiled_with_source(item, legal);
                }
            }
            W5cZone2Effect::EachExileTopPlayYoursAndLesserFree => {
                let seats: Vec<PlayerId> = self.seats().collect();
                let tops = self.w3ce_exile_tops(&seats);
                let Some(&mine) = tops.iter().find(|&&c| self.obj(c).owner == p) else {
                    return; // you exiled nothing: there's no card to compare with
                };
                let m = self.def_of(mine).cost.mana_value();
                let cards: Vec<ObjId> = tops
                    .iter()
                    .copied()
                    .filter(|&c| c == mine || self.def_of(c).cost.mana_value() < m)
                    .collect();
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).mana(crate::game::w3c_e::W3cEMana::Free);
                self.w3ce_permit(p, &cards, play);
            }
            W5cZone2Effect::PlayHideawayIfLegendaryCreatures(n) => {
                let legends = self.creatures(p).filter(|&c| self.types_of(c).legendary).count();
                if legends < n as usize {
                    return;
                }
                if let Some(c) = self.obj(src).hideaway {
                    if self.obj(c).zone == Zone::Exile {
                        let turn = self.turn;
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        let o = self.obj_mut(c);
                        o.playable = Some((p, turn));
                        o.cast_free = true;
                    }
                }
            }
        }
    }

    /// Lane E's `CastNow` for one card exiled with the source, free.
    fn w5cz2_cast_exiled_with_source(&mut self, item: &StackItem, legal: &[bool]) {
        use crate::game::w3c_e::{W3cEAfter, W3cEEffect, W3cEMv, W3cEPool, W3cEThen};
        let cast = W3cEEffect::CastNow {
            pool: W3cEPool::ExiledWithSource,
            cards: W3cECards::Any,
            mv: W3cEMv::Any,
            one: true,
            free: true,
            any_type: false,
            after: W3cEAfter::Graveyard,
            rest_to_bottom: false,
            then: W3cEThen::Nothing,
        };
        self.w3ce_effect(item, legal, cast);
    }

    /// Exiles cards from the top of `p`'s library until a nonland card is exiled; that card.
    fn w5cz2_exile_until_nonland(&mut self, p: PlayerId) -> Option<ObjId> {
        while !self.players[p].library.is_empty() {
            let Some(c) = self.w3ce_exile_top(p) else {
                continue; // a commander
            };
            if !self.def_of(c).types.land {
                return Some(c);
            }
        }
        None
    }

    /// Exiles the card with `n` time counters (it's suspended), if it goes to exile.
    fn w5cz2_suspend(&mut self, c: ObjId, n: u8) {
        self.move_to(c, Zone::Exile);
        if self.obj(c).zone == Zone::Exile {
            self.obj_mut(c).time_counters = n;
        }
    }
}
