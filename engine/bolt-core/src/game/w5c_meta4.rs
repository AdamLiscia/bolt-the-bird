//! Push 5 core, lane meta4: cost pieces for parked Standard and Modern meta cards. Nothing here is
//! read by a card that doesn't opt in, so no existing card or game changes; every choice is the
//! player's, through decisions that already exist.
//!
//! - **Costs paid with objects** ([`W5cMeta4Ext::cost`], a [`W5cM4Cost`]): the player names the
//!   first object with `Action::CastWith(card, x)`; if more are needed they pick the rest one at a
//!   time with `Decision::PayWithObjects` (`ObjectsCost::W5cMeta4`, `need` the number or the total
//!   mana value; `No`: not cast, nothing paid). The objects are sacrificed, discarded, exiled,
//!   returned to their owner's hand or only revealed (behold) as the spell's costs are paid (CR
//!   601.2h, where the other additional costs are). The ways ([`W5cM4Way`]):
//!   - `Additional`: "As an additional cost to cast this spell, [cost]." (Familiar's Ruse,
//!     Abhorrent Oculus); the spell can't be cast without it.
//!   - `OrPay(mana)`: "As an additional cost to cast this spell, [cost] or pay [mana]." (Deadly
//!     Precision, Stir Up Trouble, Lightning Axe, Countersculpt's "behold a Jace or pay {1}"):
//!     `Action::Cast` pays the mana. The mana is an additional cost, so a free cast still pays it.
//!   - `May`: "As an additional cost to cast this spell, you may [cost]." (collect evidence:
//!     Analyze the Pollen): the cast that pays it is kicked (`CardDef::kicked_spell`).
//!   - `Alternative { mana, your_turn }`: "You may [cost] rather than pay this spell's mana cost."
//!     (Salvage Titan, Allosaurus Rider, Mine Collapse "if it's your turn"; web-slinging's "[mana]
//!     if you also return a tapped creature you control", Spider-Sense). It pays `mana` instead of
//!     the mana cost (CR 118.9), so it's never combined with another alternative cost: a free
//!     cast's window ("without paying its mana cost") doesn't offer it, and a cast that would
//!     otherwise be free (Omniscience) pays `mana` when it's chosen.
//!   - `Flashback`: "Flashback—[mana], [cost]." (Twinned Vision's discard, Lava Dart's "Sacrifice a
//!     Mountain"): cast from the graveyard with `CastWith`, paying `CardDef::flashback` too.
//! - **March** ([`W5cMeta4Ext::march_color`]): March of Swirling Mist's "exile any number of blue
//!   cards from your hand. This spell costs {2} less to cast for each card exiled this way." for
//!   another color (game/lp_c.rs, `Decision::ExileBlueCardsForCost`).
//! - **Trinisphere** ([`W5cMeta4Ext::trinisphere`]): "As long as this artifact is untapped, each
//!   spell that would cost less than three mana to cast costs three mana to cast." Applied last,
//!   to the total cost (CR 601.2f), free and alternative costs included.
//! - **Cost counts** for lane D (game/w3c_d.rs): [`W3cDCount::W5cMeta4`] with a [`W5cM4Count`],
//!   [`W3cDCond::W5cMeta4`] with a [`W5cM4Cond`].
//!
//! Caps: an object cost offers objects until the need is met (like teamwork, a pick beyond it
//! can't be added); a spell with {X} can't have one. Trinisphere counts each monocolored hybrid
//! {2/C} symbol as one mana.

use super::*;
#[allow(unused_imports)]
use crate::game::w3c_d::{W3cDCond, W3cDCount}; // for the docs' links

/// The lane's text on a card (`LpPbExt::w5c_meta4`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cMeta4Ext {
    /// A cost paid with objects.
    pub cost: Option<W5cM4Cost>,
    /// March: exile any number of cards of this color (WUBRG index) from your hand, {2} less each.
    pub march_color: Option<u8>,
    /// Trinisphere.
    pub trinisphere: bool,
}

impl W5cMeta4Ext {
    fn any(&self) -> bool {
        self.cost.is_some() || self.trinisphere
    }
}

/// A cost paid with objects (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct W5cM4Cost {
    pub way: W5cM4Way,
    pub what: W5cM4What,
    pub act: W5cM4Act,
    pub need: W5cM4Need,
}

/// How an object cost goes with the spell's other costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum W5cM4Way {
    Additional,
    OrPay(ManaCost),
    May,
    Alternative { mana: ManaCost, your_turn: bool },
    Flashback,
}

/// Where the objects come from, and which ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cM4What {
    /// Permanents you control (not the spell itself).
    Permanent(W5cM4Kind),
    /// Cards in your hand other than this one.
    HandCard(W5cM4Kind),
    /// Cards in your graveyard other than this one.
    GraveyardCard(W5cM4Kind),
    /// Behold: a permanent you control or a card in your hand other than this one.
    Behold(W5cM4Kind),
}

/// Which objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cM4Kind {
    Any,
    Creature,
    Artifact,
    ArtifactOrCreature,
    TappedCreature,
    Subtype(&'static str),
    /// Of this color (WUBRG index).
    Color(u8),
    /// Push 5 core, lane cost2: a land, a legendary creature, a nonland permanent (game/w5c_cost2.rs).
    W5cCost2(crate::game::w5c_cost2::W5cCost2Kind),
}

/// What paying does to the objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cM4Act {
    Sacrifice,
    Discard,
    Exile,
    ReturnToHand,
    /// Behold: chosen or revealed, nothing moves.
    Reveal,
}

/// How many objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cM4Need {
    Count(u8),
    /// Total mana value N or greater (collect evidence N).
    TotalManaValue(u8),
}

impl W5cM4Need {
    fn number(self) -> u8 {
        match self {
            W5cM4Need::Count(n) | W5cM4Need::TotalManaValue(n) => n,
        }
    }
}

/// Lane D counts ([`W3cDCount::W5cMeta4`]); "you" is the player casting the spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cM4Count {
    /// Each noncreature, nonland card in your graveyard (Ravenous Cosmozoan).
    NoncreatureNonlandCardsInYourGraveyard,
    /// Each creature card you own in exile and in your graveyard (Huskburster Swarm).
    CreatureCardsYouOwnInExileAndGraveyard,
    /// Each card in your graveyard that's an instant card, a sorcery card and/or has an Adventure
    /// (Hearth Elemental).
    InstantSorceryOrAdventureCardsInYourGraveyard,
    /// The greatest mana value among permanents with this subtype you control (Sunderflock).
    GreatestManaValueAmongYour(&'static str),
    /// Each card you've cycled or discarded this turn (Hollow One; cycling discards).
    CardsCycledOrDiscardedThisTurn,
}

/// Lane D conditions ([`W3cDCond::W5cMeta4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cM4Cond {
    /// There are N or more cards with this subtype in your graveyard (Gran-Gran: Lesson, 3).
    SubtypeCardsInYourGraveyard(&'static str, u8),
}

/// The lane's effects ([`Effect::LaneW5cMeta4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cM4Effect {
    /// "Draw a card. If this spell wasn't cast from your hand, draw two cards instead." (Twinned
    /// Vision; a copy wasn't cast at all, so it draws two).
    DrawOneOrTwoIfNotCastFromHand,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMeta4State {
    /// A card with an object cost or Trinisphere is in the game.
    pub on: bool,
    /// The objects picked for a spell's object cost: (the spell, the objects), until it's paid.
    pub paying: Vec<(ObjId, Vec<ObjId>)>,
}

impl Game {
    pub(super) fn w5cm4_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cm4.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_meta4.any());
    }

    /// `card`'s object cost.
    fn w5cm4_cost(&self, card: ObjId) -> Option<W5cM4Cost> {
        self.def_of(card).lp_pb.w5c_meta4.cost
    }

    /// Whether `card` being kicked means its optional object cost was paid (not kicker).
    pub(super) fn w5cm4_kicked_is_not_kicker(&self, card: ObjId) -> bool {
        self.w5cm4_cost(card).is_some_and(|c| c.way == W5cM4Way::May)
    }

    /// Whether `Action::CastWith(card, x)` by `p` is this lane's: `x` can pay `card`'s object cost.
    pub(super) fn w5cm4_casts_with(&self, p: PlayerId, card: ObjId, x: ObjId) -> bool {
        self.w5cm4_cost(card)
            .is_some_and(|cost| self.w5cm4_candidates(p, card, &cost).contains(&x))
    }

    /// Whether a cast of `card` in `mode` leaves out its required object cost (a way of casting
    /// from another mechanic: Underworld Breach, a granted alternative cost).
    pub(super) fn w5cm4_unpaid(&self, card: ObjId, mode: CastMode) -> bool {
        match self.w5cm4_cost(card).map(|c| c.way) {
            Some(W5cM4Way::Additional) => mode.extra.is_none(),
            Some(W5cM4Way::Flashback) => mode.flashback && mode.extra.is_none(),
            _ => false,
        }
    }

    /// The permanent named for `card`'s object cost that can't also pay its mana: one whose mana
    /// ability sacrifices it (a Treasure), when the cost sacrifices it.
    pub(super) fn w5cm4_not_a_mana_source(&self, card: ObjId, mode: CastMode) -> Option<ObjId> {
        let cost = self.w5cm4_cost(card)?;
        let x = mode.extra?;
        let o = self.obj(x);
        let sac_mana = self.has_subtype(x, "Treasure")
            || self.def_of(x).mana_ext.sac_mana_no_tap
            || self.treasure_form(x);
        (cost.act == W5cM4Act::Sacrifice && o.zone == Zone::Battlefield && sac_mana).then_some(x)
    }

    /// Trinisphere again, after a discount priced outside `spell_cost` (March's cards, delve).
    pub(super) fn w5cm4_floor(&self, cost: ManaCost) -> ManaCost {
        if self.w5cm4.on {
            self.w5cm4_trinisphere(cost)
        } else {
            cost
        }
    }

    fn w5cm4_kind(&self, x: ObjId, kind: W5cM4Kind, permanent: bool) -> bool {
        let t = if permanent {
            self.types_of(x)
        } else {
            self.def_of(x).types
        };
        match kind {
            W5cM4Kind::Any => true,
            W5cM4Kind::Creature => t.creature,
            W5cM4Kind::Artifact => t.artifact,
            W5cM4Kind::ArtifactOrCreature => t.artifact || t.creature,
            W5cM4Kind::TappedCreature => t.creature && self.obj(x).tapped,
            W5cM4Kind::Subtype(sub) => {
                if permanent {
                    self.has_subtype(x, sub)
                } else {
                    self.def_of(x).subtypes.iter().any(|s| s == sub)
                }
            }
            W5cM4Kind::Color(k) => self.colors_of(x)[k as usize],
            W5cM4Kind::W5cCost2(k) => self.w5cc2_kind(x, k, permanent), // game/w5c_cost2.rs
        }
    }

    /// Every object `p` could pay `card`'s object cost with.
    fn w5cm4_candidates(&self, p: PlayerId, card: ObjId, cost: &W5cM4Cost) -> Vec<ObjId> {
        let sacrifice = cost.act == W5cM4Act::Sacrifice;
        let permanents = |kind: W5cM4Kind| {
            self.permanents(p)
                .filter(move |&x| x != card && self.w5cm4_kind(x, kind, true))
                .filter(move |&x| !sacrifice || !self.cant_be_sacrificed(x))
        };
        let cards = |zone: &[ObjId], kind: W5cM4Kind| -> Vec<ObjId> {
            zone.iter()
                .copied()
                .filter(|&x| x != card && self.w5cm4_kind(x, kind, false))
                .collect()
        };
        match cost.what {
            W5cM4What::Permanent(kind) => permanents(kind).collect(),
            W5cM4What::HandCard(kind) => cards(&self.players[p].hand, kind),
            W5cM4What::GraveyardCard(kind) => cards(&self.players[p].graveyard, kind),
            W5cM4What::Behold(kind) => {
                let mut v: Vec<ObjId> = permanents(kind).collect();
                v.extend(cards(&self.players[p].hand, kind));
                v
            }
        }
    }

    /// Whether `chosen` meets `need`.
    fn w5cm4_met(&self, need: W5cM4Need, chosen: &[ObjId]) -> bool {
        match need {
            W5cM4Need::Count(n) => chosen.len() >= n as usize,
            W5cM4Need::TotalManaValue(n) => {
                let total: u32 = chosen.iter().map(|&x| self.def_of(x).cost.mana_value()).sum();
                total >= u32::from(n)
            }
        }
    }

    /// The mode `card` is cast in when its object cost is paid.
    fn w5cm4_mode(cost: &W5cM4Cost, first: ObjId) -> CastMode {
        let mut mode = CastMode::with(first);
        match cost.way {
            W5cM4Way::May => mode.kicked = true,
            W5cM4Way::Flashback => mode.flashback = true,
            _ => {}
        }
        mode
    }

    /// `card`'s ways to be cast (`cast_modes`), with its object cost's added.
    pub(super) fn w5cm4_modes(
        &self,
        p: PlayerId,
        card: ObjId,
        from_graveyard: bool,
        v: &mut Vec<(Action, CastMode)>,
    ) {
        let Some(cost) = self.w5cm4_cost(card) else {
            return;
        };
        // No other mechanic's `CastWith` goes with an object cost: this lane's arm takes them.
        v.retain(|m| !matches!(m.0, Action::CastWith(c, _) if c == card));
        // The plain way the object cost goes with: nothing offered means a lock or timing rule
        // (Ethersworn Canonist, Ranger-Captain) stops the card.
        let plain = match cost.way {
            W5cM4Way::Flashback => v.iter().any(|m| m.0 == Action::CastFlashback(card)),
            _ => v.iter().any(|m| m.0 == Action::Cast(card)),
        };
        let flashback = cost.way == W5cM4Way::Flashback;
        if self.def_of(card).cost.x > 0 || flashback != from_graveyard {
            if cost.way == W5cM4Way::Additional {
                v.clear(); // never cast without it
            }
            return;
        }
        let offered = match cost.way {
            W5cM4Way::Additional => {
                v.retain(|m| !matches!(m.0, Action::Cast(c) if c == card));
                plain
            }
            W5cM4Way::Flashback => {
                v.retain(|m| m.0 != Action::CastFlashback(card));
                plain
            }
            W5cM4Way::OrPay(_) | W5cM4Way::May => plain,
            W5cM4Way::Alternative { your_turn, .. } => {
                self.obj(card).zone == Zone::Hand
                    && !self.obj(card).cast_free
                    && (!your_turn || p == self.active)
                    && plain
            }
        };
        let all = self.w5cm4_candidates(p, card, &cost);
        if !offered || !self.w5cm4_met(cost.need, &all) {
            return;
        }
        for x in all {
            let mode = Game::w5cm4_mode(&cost, x);
            v.push((Action::CastWith(card, x), mode));
        }
    }

    /// `Action::CastWith(card, first)` for a card with an object cost: cast once the need is met,
    /// else the player picks the rest.
    pub(super) fn w5cm4_cast_with(&mut self, p: PlayerId, card: ObjId, first: ObjId) {
        self.w5cm4_continue(p, card, vec![first]);
    }

    fn w5cm4_continue(&mut self, p: PlayerId, card: ObjId, chosen: Vec<ObjId>) {
        let cost = self.w5cm4_cost(card).expect("an object cost");
        if self.w5cm4_met(cost.need, &chosen) {
            let mode = Game::w5cm4_mode(&cost, chosen[0]);
            self.w5cm4.paying.retain(|e| e.0 != card);
            self.w5cm4.paying.push((card, chosen));
            self.cast(p, card, mode);
        } else {
            self.ask(
                p,
                Decision::PayWithObjects {
                    source: card,
                    cost: s16::ObjectsCost::W5cMeta4,
                    chosen,
                    need: cost.need.number(),
                },
            );
        }
    }

    /// The objects `p` may pick next for `card`'s object cost, `chosen` picked already.
    pub(super) fn w5cm4_options(&self, p: PlayerId, card: ObjId, chosen: &[ObjId]) -> Vec<ObjId> {
        let Some(cost) = self.w5cm4_cost(card) else {
            return Vec::new();
        };
        self.w5cm4_candidates(p, card, &cost)
            .into_iter()
            .filter(|x| !chosen.contains(x))
            .collect()
    }

    /// Answers `Decision::PayWithObjects` for an object cost: `Pick` adds an object, anything else
    /// casts nothing.
    pub(super) fn w5cm4_answer(&mut self, p: PlayerId, card: ObjId, mut chosen: Vec<ObjId>, a: Action) {
        let Action::Pick(x) = a else {
            // Not cast: nothing was paid. A free-cast window stays open.
            if self.obj(card).cast_free && self.free_casts.contains(&card) {
                self.open_free_casts();
            } else {
                self.give_priority(p);
            }
            return;
        };
        chosen.push(x);
        self.w5cm4_continue(p, card, chosen);
    }

    /// The mana `card` costs instead of its mana cost when cast in `mode` for its alternative cost.
    pub(super) fn w5cm4_alt_mana(&self, card: ObjId, mode: CastMode) -> Option<ManaCost> {
        match self.w5cm4_cost(card)?.way {
            W5cM4Way::Alternative { mana, .. } if mode.extra.is_some() && !mode.flashback && !mode.alt => {
                Some(mana)
            }
            _ => None,
        }
    }

    /// The mana an "[object] or pay [mana]" cost adds when no object is named.
    pub(super) fn w5cm4_or_pay(&self, card: ObjId, mode: CastMode) -> Option<ManaCost> {
        match self.w5cm4_cost(card)?.way {
            W5cM4Way::OrPay(mana) if mode.extra.is_none() && !mode.flashback => Some(mana),
            _ => None,
        }
    }

    /// As `card`'s costs are paid: its object cost's objects (true: paid here, so nothing else
    /// sacrifices or discards `item.extra`).
    pub(super) fn w5cm4_pay(&mut self, p: PlayerId, card: ObjId, item: &StackItem) -> bool {
        let Some(cost) = self.w5cm4_cost(card) else {
            return false;
        };
        let Some(i) = self.w5cm4.paying.iter().position(|e| e.0 == card) else {
            return false;
        };
        if item.extra != self.w5cm4.paying[i].1.first().copied() {
            self.w5cm4.paying.remove(i);
            return false;
        }
        let (_, objects) = self.w5cm4.paying.remove(i);
        for x in objects {
            let zone = self.obj(x).zone;
            let ok = match cost.what {
                W5cM4What::Permanent(_) => zone == Zone::Battlefield,
                W5cM4What::HandCard(_) => zone == Zone::Hand,
                W5cM4What::GraveyardCard(_) => zone == Zone::Graveyard,
                W5cM4What::Behold(_) => true,
            };
            if !ok {
                continue;
            }
            match cost.act {
                W5cM4Act::Sacrifice => {
                    self.move_to(x, Zone::Graveyard);
                    self.sacrificed(x, p);
                }
                W5cM4Act::Discard => self.move_to(x, Zone::Graveyard),
                W5cM4Act::Exile => self.move_to(x, Zone::Exile),
                W5cM4Act::ReturnToHand => self.move_to(x, Zone::Hand),
                W5cM4Act::Reveal => {}
            }
        }
        true
    }

    /// Trinisphere: a spell's total cost of less than three mana becomes three (CR 601.2f).
    pub(super) fn w5cm4_trinisphere(&self, mut cost: ManaCost) -> ManaCost {
        let on = self.battlefield.iter().any(|&x| {
            self.def_of(x).lp_pb.w5c_meta4.trinisphere && !self.obj(x).tapped && !self.lost_abilities(x)
        });
        if !on {
            return cost;
        }
        let total: u32 = u32::from(cost.generic)
            + cost.colored.iter().map(|&n| u32::from(n)).sum::<u32>()
            + cost.hybrid.iter().map(|&n| u32::from(n)).sum::<u32>()
            + cost.twobrid.iter().map(|&n| u32::from(n)).sum::<u32>()
            + u32::from(cost.colorless);
        if total < 3 {
            cost.generic += (3 - total) as u8;
        }
        cost
    }

    pub(super) fn w5cm4_effect(&mut self, item: &StackItem, e: W5cM4Effect) {
        let p = item.controller;
        match e {
            W5cM4Effect::DrawOneOrTwoIfNotCastFromHand => {
                let o = self.obj(item.source);
                let from_hand =
                    item.kind == StackKind::Spell && o.zone == Zone::Stack && o.from_hand && !o.copy_token;
                self.draws_with_dredge(vec![(p, if from_hand { 1 } else { 2 })], false);
            }
        }
    }

    // ---- lane D counts ----

    pub(super) fn w5cm4_count(&self, p: PlayerId, c: W5cM4Count) -> usize {
        let graveyard = || self.players[p].graveyard.iter().map(|&x| self.def_of(x));
        match c {
            W5cM4Count::NoncreatureNonlandCardsInYourGraveyard => {
                graveyard().filter(|d| !d.types.creature && !d.types.land).count()
            }
            W5cM4Count::CreatureCardsYouOwnInExileAndGraveyard => {
                let exiled = self
                    .exile
                    .iter()
                    .filter(|&&x| {
                        let o = self.obj(x);
                        o.owner == p && !o.face_down && self.def_of(x).types.creature
                    })
                    .count();
                exiled + graveyard().filter(|d| d.types.creature).count()
            }
            W5cM4Count::InstantSorceryOrAdventureCardsInYourGraveyard => graveyard()
                .filter(|d| d.types.instant || d.types.sorcery || d.adventure)
                .count(),
            W5cM4Count::GreatestManaValueAmongYour(sub) => self
                .permanents(p)
                .filter(|&x| self.has_subtype(x, sub))
                .map(|x| self.def_of(x).cost.mana_value() as usize)
                .max()
                .unwrap_or(0),
            W5cM4Count::CardsCycledOrDiscardedThisTurn => {
                let (turn, n) = self.discarded_turn[p];
                if turn == self.turn {
                    n as usize
                } else {
                    0
                }
            }
        }
    }

    pub(super) fn w5cm4_condition(&self, p: PlayerId, c: W5cM4Cond) -> bool {
        match c {
            W5cM4Cond::SubtypeCardsInYourGraveyard(sub, n) => {
                self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&x| self.def_of(x).subtypes.iter().any(|s| s == sub))
                    .count()
                    >= n as usize
            }
        }
    }
}
