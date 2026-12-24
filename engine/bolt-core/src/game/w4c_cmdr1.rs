//! Push 4 core, lane cmdr1: what the commanders of eleven precons need that nothing else had.
//!
//! - **Yennett, Cryptic Sovereign**: the top card is offered in a one-spell free-cast window, as Rashmi's
//!   is (game/lp_pc.rs). If it closes with the card not cast, the ability goes on resolving with a
//!   plain "draw a card" ([`Game::w4cmdr1_window_closed`]), so everything that replaces a draw applies.
//! - **Teferi, Temporal Archmage**: `EmblemKind::W4cCmdr1LoyaltyAnyTime`, read in `Game::loyalty_actions`.
//! - **Commodore Guff**: a loyalty counter on a target; mana for planeswalker spells
//!   (`LpPbManaUse::W4cCmdr1PlaneswalkerSpells`).
//! - **Gimbal, Gremlin Prodigy**: a token with a +1/+1 counter for each differently named artifact token.
//! - **Arahbo, Roar of the World**: eminence at the beginning of combat ([`W4cCmdr1When`]), and "+X/+X,
//!   where X is its power" for the attacking Cat.
//! - **Disa the Restless**: a Lhurgoyf permanent card put into your graveyard, as that object (CR 400.7).
//! - **The Fourth Doctor, Galea, Kindler of Hope**: ways to cast from the top of the library
//!   ([`W4cCmdr1From::LibraryTop`]), offered as lane E's are (game/w3c_e.rs).
//! - **Firkraag, Cunning Instigator**: Dragons attacking an opponent; which attackers had to attack.
//! - **Henzie "Toolbox" Torre**: blitz is a way too ([`W4cCmdr1From::Blitz`]), so a spell's own alternative
//!   costs stay on offer beside it. What it does to the creature is `CardDef::blitz`'s.
//!
//! The hooks are behind [`W4cCmdr1State::on`], set by a card with one of [`W4cCmdr1When`]'s triggers, or
//! read state only this lane's effects and emblem set, so any other game runs as before.

use super::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use super::w3c_e::{W3cECards, W3cEFrom, W3cEWay};
use super::w4c_p1::W4cP1Was;
use super::*;
use crate::effect::{Controller, W3cHKinds, Who};

/// The artifact tokens you control, by name (a token with no name has none to count).
const ARTIFACT_TOKEN_NAMES: W3cACount = W3cACount::DistinctNames(
    W3cAWho::You,
    W3cAWhat {
        token: true,
        ..W3cAWhat::ARTIFACT
    },
);

/// This lane's trigger conditions ([`When::W4cCmdr1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr1When {
    /// "Eminence — At the beginning of combat on your turn, if [this] is in the command zone or on
    /// the battlefield".
    EminenceBeginCombat,
    /// "Whenever another [subtype] you control attacks"; slot 0 (if `triggering`) is the attacker.
    AnotherSubtypeYouControlAttacks(&'static str),
    /// "Whenever a [subtype] permanent card is put into your graveyard from anywhere other than the
    /// battlefield".
    SubtypeCardToYourGraveyard(&'static str),
    /// "When you do", of the source's own way to cast or play a card.
    UsedItsWay,
    /// "Whenever one or more [subtype]s you control attack an opponent", about that opponent.
    SubtypeYouControlAttackOpponent(&'static str),
    /// "Whenever a creature deals combat damage to one of your opponents, if that creature had to attack
    /// this combat".
    ForcedAttackerHitsOpponent,
    /// Never by itself: it marks the card that gives blitz (the "draw a card" is the creature's own).
    BlitzDies,
    /// "Whenever one or more creature cards leave your graveyard."
    CreatureCardsLeaveYourGraveyard,
}

/// Infection counters (Genestealer Patriarch), a kind of `Game::counter_kinds_on`.
pub const W4CMDR1_INFECTION: u8 = 17;

/// Where this lane's ways' cards are (`W3cEFrom::W4cCmdr1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr1From {
    /// The top card of your library.
    LibraryTop,
    /// Wherever you may cast the card from.
    Blitz,
    /// Your graveyard, with a permission that's limited.
    Limited(W4cCmdr1Limit),
}

/// The limited permissions older than lane E's ways that blitz can go with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr1Limit {
    /// Karador: a creature spell once during each of your turns.
    Karador,
    /// Muldrotha: a permanent spell of this type (`Game::graveyard_types_used`).
    Muldrotha(u8),
    /// Yawgmoth's Will: any number this turn.
    YawgmothsWill,
}

/// Asks `Game::priority_actions` only for the cards it would price, without a copy of the game. A `Mutex`,
/// not a `RefCell`, so `Game` stays `Sync`.
#[derive(Debug, Default)]
pub struct CandidateProbe(std::sync::Mutex<Option<Vec<ObjId>>>);

impl Clone for CandidateProbe {
    fn clone(&self) -> Self {
        CandidateProbe::default() // nothing is being asked of a copy
    }
}

impl CandidateProbe {
    /// The cards to price, if they're being asked for: true, and those castable in the ordinary way (not
    /// with flashback and its like) are the answer.
    pub(super) fn answer(&self, candidates: &[(ObjId, bool)]) -> bool {
        let mut asked = self.0.lock().expect("one thread");
        let Some(cards) = asked.as_mut() else {
            return false;
        };
        cards.extend(candidates.iter().filter(|c| !c.1).map(|c| c.0));
        true
    }

    fn ask(&self, list: impl FnOnce()) -> Vec<ObjId> {
        *self.0.lock().expect("one thread") = Some(Vec::new());
        list();
        self.0.lock().expect("one thread").take().unwrap_or_default()
    }
}

/// Which cards this lane's ways cover (`W3cECards::W4cCmdr1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr1Cards {
    /// Artifacts, legendaries and Sagas (CR 700.6).
    Historic,
    /// Aura and Equipment spells; "it gains 'When this Equipment enters, attach it to target creature you
    /// control'" for an Equipment.
    AuraOrEquipment,
    /// Creature spells with mana value 4 or greater, X counted (CR 202.3e).
    BigCreature,
}

/// This lane's effects ([`Effect::LaneW4cCmdr1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr1Effect {
    /// "Reveal the top card of your library. You may cast it without paying its mana cost if its mana
    /// value is odd. If you don't cast it, draw a card."
    RevealTopCastFreeIfOddElseDraw,
    /// "Put a loyalty counter on [the planeswalker in this slot]."
    LoyaltyCounter(u8),
    /// "Create a [token]. Put X +1/+1 counters on it, where X is the number of differently named artifact
    /// tokens you control", the new one included.
    TokenCountersPerArtifactTokenName { def: usize },
    /// Eminence's effect: +`n`/+`n` until end of turn for the creature in `slot`, if the source is still in
    /// the command zone or on the battlefield (CR 603.4).
    EminencePump { slot: u8, n: i32 },
    /// "It gains trample and gets +X/+X until end of turn, where X is its power", the creature in this
    /// slot, X taken once as this resolves (CR 608.2h).
    TrampleAndPumpByItsPower(u8),
    /// "Put it onto the battlefield", the card of `W4cCmdr1When::SubtypeCardToYourGraveyard`, if it's still
    /// there.
    TriggeringCardOntoBattlefield,
    /// "Transform [this] at the beginning of the next upkeep", any player's.
    TransformAtNextUpkeep,
    /// That delayed trigger's effect: the source transforms unless it has since then (CR 701.27g). The
    /// amount is how often it had, or -1 if it's gone.
    TransformUnlessSince,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCmdr1State {
    /// A card with one of this lane's triggers has been in the game (never cleared).
    pub on: bool,
    /// Yennett's ability with its free-cast window open: the ability, the card, the card's zone-change
    /// count in the library.
    pub odd_card: Option<(Box<StackItem>, ObjId, u32)>,
    /// Equipment spells cast with Galea's permission: the card, its zone-change count on the stack.
    attaching: Vec<(ObjId, u32)>,
    /// The attackers of this combat that had to attack, with their zone-change counts.
    had_to_attack: Vec<(ObjId, u32)>,
    /// Creature spells cast for a blitz cost Henzie gave: the card, its zone-change count on the stack.
    blitz_cast: Vec<(ObjId, u32)>,
    /// The permanents with blitz, given or printed, with their zone-change counts: each has haste and "When
    /// this creature dies, draw a card" itself (CR 702.152a), whatever became of the card that gave it.
    pub(super) blitzed: Vec<(ObjId, u32)>,
    pub(super) probe: CandidateProbe,
    /// A card in the game triggers on creature cards leaving a graveyard, asks about infection counters, or
    /// transforms at the next upkeep.
    graveyard_watch: bool,
    infection_watch: bool,
    upkeep_watch: bool,
    /// The permanents with the first of these as the event under way began, that it hasn't made trigger: the
    /// permanent, its controller, the ability.
    watchers: Vec<(ObjId, PlayerId, Ability)>,
    /// Permanents that died transformed, with their zone-change counts after.
    died_transformed: Vec<(ObjId, u32)>,
    /// How often permanents transformed: the permanent, its zone-change count, the number.
    transforms: Vec<(ObjId, u32, i32)>,
    /// Permanents to transform at the next upkeep: with the zone-change count, who controls the delayed
    /// trigger, and how often it had transformed.
    at_upkeep: Vec<(ObjId, Option<u32>, PlayerId, i32)>,
}

impl Game {
    pub(super) fn w4cmdr1_note_def(&mut self, def: usize) {
        let has = |d: &CardDef| {
            d.triggers.iter().any(|t| matches!(t.when, When::W4cCmdr1(_)))
                || d.zones
                    .w3c_e
                    .ways
                    .iter()
                    .any(|w| matches!(w.from, W3cEFrom::W4cCmdr1(_)))
        };
        let d = &self.defs[def];
        self.w4cmdr1.on |= has(d) || d.back.as_deref().is_some_and(has);
        self.w4cmdr1_note_watchers(def);
    }

    /// Teferi's emblem: "You may activate loyalty abilities of planeswalkers you control on any player's
    /// turn any time you could cast an instant."
    pub(super) fn w4cmdr1_loyalty_any_time(&self, p: PlayerId) -> bool {
        self.emblems
            .iter()
            .any(|&(q, k, _)| q == p && k == EmblemKind::W4cCmdr1LoyaltyAnyTime)
    }

    /// Combat begins on `a`'s turn: eminence, from the battlefield and from the command zone.
    pub(super) fn w4cmdr1_begin_combat(&mut self, a: PlayerId) {
        let when = When::W4cCmdr1(W4cCmdr1When::EminenceBeginCombat);
        self.fire(a, when, None);
        let commanders: Vec<ObjId> = self
            .command
            .iter()
            .copied()
            .filter(|&x| self.obj(x).owner == a && self.obj(x).zone == Zone::Command)
            .collect();
        for x in commanders {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, _) in whens.into_iter().enumerate().filter(|e| e.1 == when) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, a)
                });
            }
        }
    }

    /// Creature `c` was declared as an attacker.
    pub(super) fn w4cmdr1_attacks(&mut self, c: ObjId) {
        let p = self.obj(c).controller;
        for x in self.permanents(p).collect::<Vec<_>>() {
            if x == c || self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let When::W4cCmdr1(W4cCmdr1When::AnotherSubtypeYouControlAttacks(sub)) = w else {
                    continue;
                };
                if self.has_subtype(c, sub) {
                    let before = self.triggered.len();
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                    self.fill_triggering(before, c);
                }
            }
        }
    }

    /// A free-cast window is closing: Yennett's card, if it wasn't cast, stays on top of the library (it
    /// isn't one of the cards that go to the bottom).
    pub(super) fn w4cmdr1_window_closing(&mut self) {
        if let Some((_, c, _)) = self.w4cmdr1.odd_card {
            self.free_casts.retain(|&x| x != c);
            self.obj_mut(c).cast_free = false;
        }
    }

    /// The window has closed. "If you don't cast it, draw a card": the ability resolves on with that draw,
    /// and gives priority when it's done. True if it does.
    pub(super) fn w4cmdr1_window_closed(&mut self) -> bool {
        let Some((item, c, zcc)) = self.w4cmdr1.odd_card.take() else {
            return false;
        };
        let o = self.obj(c);
        if o.zone != Zone::Library || o.zcc != zcc || self.players[item.controller].lost {
            return false; // it was cast
        }
        self.resolving = Some(Resolving {
            item: *item,
            legal: Vec::new(),
            remaining: VecDeque::from([Effect::Draw { who: Who::You, n: 1 }]),
            acts: true,
        });
        self.continue_resolving();
        true
    }

    pub(super) fn w4cmdr1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCmdr1Effect) {
        let p = item.controller;
        match e {
            W4cCmdr1Effect::RevealTopCastFreeIfOddElseDraw => {
                let Some(&c) = self.players[p].library.last() else {
                    return self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                };
                let d = self.def_of(c); // {X} is 0 in a library, a split card has both halves' (CR 202.3)
                if d.types.land || d.cost.mana_value().is_multiple_of(2) {
                    return self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                }
                self.w4cmdr1.odd_card = Some((Box::new(item.clone()), c, self.obj(c).zcc));
                self.obj_mut(c).cast_free = true;
                self.free_casts.push(c);
                self.free_caster = p;
                self.free_casts_one = true;
                self.free_casts_from_library = true;
            }
            W4cCmdr1Effect::LoyaltyCounter(slot) => {
                let Some(w) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(w).zone != Zone::Battlefield || self.cant_have_counters(w) {
                    return;
                }
                let n = self.vorinclex_scale(p, self.doubling(self.obj(w).controller));
                self.obj_mut(w).loyalty += n;
                self.counters_placed(p, n);
                self.counter_put_on(w);
            }
            W4cCmdr1Effect::TokenCountersPerArtifactTokenName { def } => {
                self.create_token(p, def);
                let made = self.last_created.clone();
                // Counted for the controller of any permanent of `p`'s; the new token is there by now.
                let x = self.permanents(p).next();
                let n = x.map_or(0, |x| self.w3ca_scale(&ARTIFACT_TOKEN_NAMES, x, x));
                for t in made {
                    self.add_counters(t, n);
                }
            }
            W4cCmdr1Effect::EminencePump { slot, n } => {
                if matches!(self.obj(item.source).zone, Zone::Command | Zone::Battlefield) {
                    self.w4cmdr1_pump(item, legal, slot, |_, _| n, Keywords::NONE);
                }
            }
            W4cCmdr1Effect::TransformAtNextUpkeep => {
                let (src, same) = (item.source, self.still_same_source(item));
                let zcc = (same && self.obj(src).zone == Zone::Battlefield).then(|| self.obj(src).zcc);
                let times = self.w4cmdr1_times_transformed(src);
                self.w4cmdr1.at_upkeep.push((src, zcc, p, times));
            }
            W4cCmdr1Effect::TransformUnlessSince => {
                if self.still_same_source(item) && item.amount == self.w4cmdr1_times_transformed(item.source)
                {
                    self.run_effect(item, legal, Effect::TransformSelf);
                }
            }
            W4cCmdr1Effect::TrampleAndPumpByItsPower(slot) => {
                self.w4cmdr1_pump(item, legal, slot, |g, c| g.power(c).max(0), Keywords::TRAMPLE);
            }
            W4cCmdr1Effect::TriggeringCardOntoBattlefield => {
                let Some(c) = item.extra else { return };
                if self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc as i32 == item.amount {
                    self.move_to_under(c, p);
                }
            }
        }
    }

    /// The creature in `slot` gets +N/+N and `keywords` until end of turn.
    fn w4cmdr1_pump(
        &mut self,
        item: &StackItem,
        legal: &[bool],
        slot: u8,
        n: impl Fn(&Game, ObjId) -> i32,
        keywords: Keywords,
    ) {
        let Some(c) = Game::slot_object(item, legal, slot) else {
            return;
        };
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
        let (n, zcc) = (n(self, c), self.obj(c).zcc);
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power: n,
            toughness: n,
            keywords,
            dies: None,
        });
    }
}

/// Disa; what the ways to cast do.
impl Game {
    /// The triggers of `p`'s permanents that `fits`: (the permanent, the trigger's number).
    fn w4cmdr1_triggers(&self, p: PlayerId, fits: impl Fn(W4cCmdr1When) -> bool) -> Vec<(ObjId, usize)> {
        let mut v = Vec::new();
        for x in self.permanents(p).filter(|&x| !self.lost_abilities(x)) {
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if matches!(t.when, When::W4cCmdr1(w) if fits(w)) {
                    v.push((x, n));
                }
            }
        }
        v
    }

    /// `id` changed zones (`zone_triggers`).
    pub(super) fn w4cmdr1_zone(&mut self, id: ObjId, from: Zone, to: Zone) {
        let zcc = self.obj(id).zcc;
        if to == Zone::Battlefield && from == Zone::Stack && !self.w4cmdr1.attaching.is_empty() {
            let before = self.w4cmdr1.attaching.len();
            self.w4cmdr1.attaching.retain(|&(c, z)| (c, z + 1) != (id, zcc));
            if self.w4cmdr1.attaching.len() < before && !self.lost_abilities(id) {
                let yours = Filter::CREATURE.controlled_by(Controller::You);
                let attach = Ability::new(vec![yours], vec![Effect::Attach { slot: 0 }]);
                self.w4cmdr1_push_trigger(id, self.obj(id).controller, attach);
            }
        }
        if to != Zone::Graveyard || from == Zone::Battlefield || self.is_token(id) {
            return;
        }
        if !self.def_of(id).types.is_permanent() {
            return;
        }
        let owner = self.obj(id).owner;
        let fits = |w| match w {
            W4cCmdr1When::SubtypeCardToYourGraveyard(sub) => self.has_base_subtype(id, sub),
            _ => false,
        };
        for (x, n) in self.w4cmdr1_triggers(owner, fits) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                amount: zcc as i32,
                ..Game::casting(x, owner)
            });
        }
    }

    pub(super) fn w4cmdr1_matches(&self, cards: W4cCmdr1Cards, c: ObjId) -> bool {
        let d = self.def_of(c);
        let t = d.types;
        match cards {
            W4cCmdr1Cards::Historic => t.artifact || t.legendary || self.has_subtype(c, "Saga"),
            // A card with bestow is an Aura spell when cast that way (CR 702.103b).
            W4cCmdr1Cards::AuraOrEquipment => {
                self.has_subtype(c, "Aura") || self.has_subtype(c, "Equipment") || d.mana_ext.bestow
            }
            W4cCmdr1Cards::BigCreature => t.creature && (d.cost.x > 0 || d.cost.mana_value() >= 4),
        }
    }

    /// The cards one of `p`'s ways could be for now.
    pub(super) fn w4cmdr1_from(&self, p: PlayerId, from: W4cCmdr1From) -> Vec<ObjId> {
        match from {
            W4cCmdr1From::LibraryTop => self.players[p].library.last().copied().into_iter().collect(),
            W4cCmdr1From::Blitz => self.w4cmdr1_blitz_cards(p),
            W4cCmdr1From::Limited(limit) => {
                let fits = |c: &ObjId| {
                    let t = self.def_of(*c).types;
                    let of_type = match limit {
                        W4cCmdr1Limit::Muldrotha(k) => Game::has_type(t, k),
                        W4cCmdr1Limit::Karador | W4cCmdr1Limit::YawgmothsWill => true,
                    };
                    of_type && !t.land
                };
                self.players[p].graveyard.iter().copied().filter(fits).collect()
            }
        }
    }

    /// The creature cards `p` could cast from where they are for a blitz cost: those in hand, their
    /// commanders, and any other card something lets them cast for its mana cost.
    fn w4cmdr1_blitz_cards(&self, p: PlayerId) -> Vec<ObjId> {
        let big = |c: &ObjId| self.w4cmdr1_matches(W4cCmdr1Cards::BigCreature, *c);
        let command = self.command.iter().filter(|&&c| self.obj(c).owner == p);
        let mut v: Vec<ObjId> = self.players[p].hand.iter().chain(command).copied().collect();
        v.retain(big);
        // Elsewhere: the cards something lets them cast. Not a card whose permission is itself for another
        // cost than its mana cost (CR 118.9a).
        let elsewhere = |&c: &ObjId| {
            let o = self.obj(c);
            big(&c)
                && matches!(o.zone, Zone::Graveyard | Zone::Exile | Zone::Library)
                && !o.cast_free
                && o.plotted.is_none()
                && !self.citadel_top(p, c)
                && !self.foretold_cast(c)
                && self.lpdk_disturb_cost(c).is_none()
                && self.lpdk_granted_foretell_cost(c, 0).is_none()
                // Not one whose own warp or mayhem is what lets it be cast from there.
                && (o.zone != Zone::Graveyard
                    || self.graveyard_cast_permitted(p, c, self.spells_cast[p] == 0)
                    || o.owner != p)
        };
        let graves = self.seats().flat_map(|q| self.players[q].graveyard.iter());
        let others: Vec<ObjId> = graves
            .chain(self.players[p].library.last())
            .chain(self.exile.iter())
            .copied()
            .filter(elsewhere)
            .collect();
        if others.is_empty() {
            return v;
        }
        let offered = self.w4cmdr1.probe.ask(|| {
            self.priority_actions(p);
        });
        v.extend(others.into_iter().filter(|c| offered.contains(c)));
        v
    }

    /// Whether `c` could be a creature spell with mana value 4 or greater.
    pub(super) fn w4cmdr1_blitzable(&self, c: ObjId) -> bool {
        self.w4cmdr1_matches(W4cCmdr1Cards::BigCreature, c)
    }

    /// The limited permissions `p` has now, outside lane E's ways.
    pub(super) fn w4cmdr1_limited(&self, p: PlayerId) -> Vec<W4cCmdr1Limit> {
        let mut v = Vec::new();
        if p == self.active {
            let karador =
                |x| self.def_of(x).mana_ext.creature_from_graveyard_once_each_turn && !self.lost_abilities(x);
            if self.karador_turn[p] != self.turn && self.permanents(p).any(karador) {
                v.push(W4cCmdr1Limit::Karador);
            }
            if self.permanents(p).any(|x| self.def_of(x).graveyard_permanents) {
                let unused = |&t: &u8| !self.graveyard_types_used[p][t as usize];
                v.extend(
                    [0u8, 1, 2, 4]
                        .into_iter()
                        .filter(unused)
                        .map(W4cCmdr1Limit::Muldrotha),
                );
            }
        }
        if self.yawgmoth_now(p) {
            v.push(W4cCmdr1Limit::YawgmothsWill);
        }
        v
    }

    /// Whether this casting action goes with the way, if it's one of this lane's.
    pub(super) fn w4cmdr1_way_allows(&self, way: &W3cEWay, a: &Action) -> bool {
        let cards = match (way.w4cmdr1_blitz, way.cards) {
            (Some(_), _) => W4cCmdr1Cards::BigCreature,
            (None, W3cECards::W4cCmdr1(cards)) => cards,
            _ => return true,
        };
        match (cards, *a) {
            (W4cCmdr1Cards::Historic, _) => true,
            (W4cCmdr1Cards::AuraOrEquipment, Action::CastAlternative(_)) => true,
            (W4cCmdr1Cards::AuraOrEquipment, a) => match a {
                // A bestow card cast as a creature is no Aura spell.
                Action::Cast(c) | Action::CastKicked(c) | Action::CastWith(c, _) | Action::CastX(c, _) => {
                    self.has_subtype(c, "Aura") || self.has_subtype(c, "Equipment")
                }
                _ => true,
            },
            (W4cCmdr1Cards::BigCreature, a) => {
                let mv = |c: ObjId, x: u8| {
                    let cost = &self.def_of(c).cost;
                    cost.mana_value() + cost.x as u32 * x as u32
                };
                match a {
                    Action::Cast(c) | Action::CastKicked(c) => mv(c, 0) >= 4,
                    Action::CastX(c, x) => mv(c, x) >= 4,
                    // Exiling a card, or sacrificing a creature, instead is another alternative cost.
                    Action::CastWith(c, _) => {
                        let d = self.def_of(c);
                        mv(c, 0) >= 4
                            && d.pitch_not_your_turn.is_none()
                            && d.mana_ext.pitch_with_life.is_none()
                            && d.gr_pc.pitch_blue == 0
                            && d.mana_ext.alt_sacrifice_nontoken_color.is_none()
                    }
                    _ => false,
                }
            }
        }
    }

    /// `card` is being cast or played with a way of the permanent `src`. `zcc`: its zone-change count as a
    /// spell (for a land, where it's played from).
    pub(super) fn w4cmdr1_way_used(
        &mut self,
        way: &W3cEWay,
        src: Option<(ObjId, u32)>,
        card: ObjId,
        zcc: u32,
    ) {
        if let W3cEFrom::W4cCmdr1(W4cCmdr1From::Limited(limit)) = way.from {
            let p = self.obj(card).owner; // from their own graveyard
            match limit {
                W4cCmdr1Limit::Karador => self.karador_turn[p] = self.turn,
                W4cCmdr1Limit::Muldrotha(t) => self.graveyard_types_used[p][t as usize] = true,
                W4cCmdr1Limit::YawgmothsWill => {}
            }
        }
        if way.w4cmdr1_blitz.is_some() {
            self.w4cmdr1_blitz_paid(card, zcc);
        }
        let (W3cECards::W4cCmdr1(cards), Some((x, xz))) = (way.cards, src) else {
            return;
        };
        let find = |w: W4cCmdr1When| {
            let triggers = &self.def_of(x).triggers;
            triggers.iter().position(|t| t.when == When::W4cCmdr1(w))
        };
        match cards {
            W4cCmdr1Cards::Historic => {
                if let Some(n) = find(W4cCmdr1When::UsedItsWay) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        source_zcc: Some(xz),
                        ..Game::casting(x, self.obj(x).controller)
                    });
                }
            }
            W4cCmdr1Cards::AuraOrEquipment => {
                if self.has_subtype(card, "Equipment") {
                    self.w4cmdr1.attaching.retain(|e| e.0 != card);
                    self.w4cmdr1.attaching.push((card, zcc));
                }
            }
            W4cCmdr1Cards::BigCreature => self.w4cmdr1_blitz_paid(card, zcc),
        }
    }
}

/// Henzie's blitz (CR 702.152).
impl Game {
    /// Whether `c` is priced now for a blitz cost Henzie gave it.
    pub(super) fn w4cmdr1_blitzing(&self, c: ObjId) -> bool {
        let blitz = W3cEFrom::W4cCmdr1(W4cCmdr1From::Blitz);
        self.w4cmdr1_way(c)
            .is_some_and(|w| w.from == blitz || w.w4cmdr1_blitz.is_some())
    }

    /// The spell `card` is being cast for the blitz cost Henzie gives it.
    fn w4cmdr1_blitz_paid(&mut self, card: ObjId, zcc: u32) {
        self.w4cmdr1.blitz_cast.retain(|e| e.0 != card);
        self.w4cmdr1.blitz_cast.push((card, zcc));
    }

    /// "Blitz costs you pay cost {1} less for each time you've cast your commander from the command zone
    /// this game": off the blitz cost, printed or given, before what's added to it (CR 601.2f).
    pub(super) fn w4cmdr1_blitz_less(&self, p: PlayerId, c: ObjId, mode: CastMode, cost: &mut ManaCost) {
        let blitz = self.w4cmdr1_blitzing(c) || (mode.alt && self.def_of(c).blitz.is_some());
        if !blitz {
            return;
        }
        let henzies = self.w4cmdr1_triggers(p, |w| w == W4cCmdr1When::BlitzDies).len();
        let o = self.obj(c);
        // A commander being cast from there has been counted, but isn't cast yet as its cost is set.
        let now = u8::from(o.zone == Zone::Stack && o.from_command);
        let casts = self.commander_casts[p].saturating_sub(now) as usize;
        cost.generic = cost.generic.saturating_sub((henzies * casts).min(255) as u8);
    }

    /// The permanent spell `id` resolved: with blitz, it has haste and "When this creature dies, draw a
    /// card", and it's sacrificed at the beginning of the next end step.
    pub(super) fn w4cmdr1_entered(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let Some(i) = self.w4cmdr1.blitz_cast.iter().position(|e| e.0 == id) else {
            return;
        };
        let (_, z) = self.w4cmdr1.blitz_cast.remove(i);
        if self.obj(id).zone != Zone::Battlefield || z + 1 != zcc {
            return;
        }
        self.w4cmdr1_blitz(id);
    }

    /// The permanent `id` has blitz.
    pub(super) fn w4cmdr1_blitz(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        self.w4cmdr1.blitzed.push((id, zcc));
        self.w4cmdr1_blitz_haste(id, zcc);
        self.obj_mut(id).sacrifice_at_end = true;
    }

    /// `id`, last controlled by `controller`, just died: with blitz, that player draws a card (CR 603.3a).
    pub(super) fn w4cmdr1_blitz_died(&mut self, id: ObjId, controller: PlayerId) {
        let was = self.obj(id).zcc - 1;
        if self.w4cmdr1.blitzed.contains(&(id, was)) {
            let draw = Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]);
            self.w4cmdr1_push_trigger(id, controller, draw);
        }
    }

    /// A copy of a permanent spell, `item`, has become the token `id` (CR 707.10f): it has blitz if the
    /// spell was cast for its printed blitz cost. The blitz Henzie gives a spell isn't copied (CR 707.2).
    pub(super) fn w4cmdr1_copy_entered(&mut self, item: &StackItem, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        if item.alt && self.def_of(item.source).blitz.is_some() {
            self.w4cmdr1_blitz(id);
        }
    }

    fn w4cmdr1_blitz_haste(&mut self, id: ObjId, zcc: u32) {
        self.until_eot.push(Modifier {
            obj: id,
            zcc,
            power: 0,
            toughness: 0,
            keywords: Keywords::HASTE,
            dies: None, // `w4cmdr1_blitz_died`
        });
    }

    /// "Until end of turn" effects just ended: a creature with blitz still there (cast during an end step)
    /// keeps what blitz gave it.
    pub(super) fn w4cmdr1_cleanup(&mut self) {
        for (id, zcc) in std::mem::take(&mut self.w4cmdr1.blitzed) {
            let o = self.obj(id);
            if o.zone == Zone::Battlefield && o.zcc == zcc {
                self.w4cmdr1.blitzed.push((id, zcc));
                self.w4cmdr1_blitz_haste(id, zcc);
            }
        }
    }
}

/// Firkraag.
impl Game {
    /// Whether `p` could attack `q`, or something of theirs, for free (CR 508.1d: no player has to pay for
    /// an attack).
    fn w4cmdr1_free_attack(&self, p: PlayerId, q: PlayerId) -> bool {
        self.as_defender(q, |g| {
            let walkers: Vec<ObjId> = g
                .permanents(q)
                .filter(|&w| g.types_of(w).planeswalker && !g.lpcl_cant_be_attacked(w))
                .collect();
            let battles: Vec<ObjId> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&b| g.types_of(b).battle && g.battle_protector(b) == Some(q))
                .collect();
            g.lptax_attack_free(p, &walkers, &battles)
        })
    }

    /// Whether `c`, just declared an attacker, had to attack one certain player, and could for free: a token
    /// encore made, in its first attack this turn (CR 702.141a), or lane G's "attacks that player this combat
    /// if able" (Ruhan of the Fomori).
    fn w4cmdr1_must_attack_one(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        let first = o.attacks_turn == (self.turn, 1);
        let encored = self
            .w3cf
            .encored
            .iter()
            .filter(|e| first && e.token == c && e.zcc == o.zcc && e.turn == self.turn)
            .map(|e| e.attacks);
        encored
            .chain(self.w4cmdr1_rule_must_attack(c))
            .filter(|&q| !self.has_left(q))
            .any(|q| {
                self.as_defender(q, |g| {
                    g.attack_tax(q, false) == 0 && g.lptax_attack_pips(p, false) == 0
                })
            })
    }

    /// Attackers were declared: which of them had to attack, then "one or more [subtype]s you control
    /// attack an opponent", once for each opponent attacked (not a planeswalker or battle).
    pub(super) fn w4cmdr1_attackers_declared(&mut self) {
        let p = self.active;
        let Some(cb) = self.combat.as_ref() else {
            return;
        };
        let attackers = cb.attackers.clone();
        let players: Vec<ObjId> = attackers
            .iter()
            .copied()
            .filter(|a| !cb.at_planeswalker.iter().any(|e| e.0 == *a))
            .collect();
        let forced = self.must_attack_turn[p] == self.turn && self.turn > 0;
        let free = self.opponents(p).any(|q| self.w4cmdr1_free_attack(p, q));
        self.w4cmdr1.had_to_attack = attackers
            .iter()
            .copied()
            .filter(|&c| {
                (free
                    && (self.def_of(c).must_attack
                        || forced
                        || self.is_goaded(c)
                        || self.mpmb_must_attack(c)))
                    || self.w4cmdr1_must_attack_one(p, c)
            })
            .map(|c| (c, self.obj(c).zcc))
            .collect();
        for q in self.opponents(p) {
            let at_q: Vec<ObjId> = players
                .iter()
                .copied()
                .filter(|&a| self.defending_player(a) == q)
                .collect();
            let fits = |w| match w {
                W4cCmdr1When::SubtypeYouControlAttackOpponent(sub) => {
                    at_q.iter().any(|&a| self.has_subtype(a, sub))
                }
                _ => false,
            };
            for (x, n) in self.w4cmdr1_triggers(p, fits) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: (self.n_players() > 2).then_some(q),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Combat damage was dealt to players: (the creature, how much, the player).
    pub(super) fn w4cmdr1_hits(&mut self, hits: &[(ObjId, i32, PlayerId)]) {
        for &(a, amount, q) in hits {
            if amount <= 0 || !self.w4cmdr1.had_to_attack.contains(&(a, self.obj(a).zcc)) {
                continue;
            }
            for p in self.seats() {
                if !self.opponents(p).any(|o| o == q) {
                    continue;
                }
                for (x, n) in self.w4cmdr1_triggers(p, |w| w == W4cCmdr1When::ForcedAttackerHitsOpponent) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }
}

/// Skeleton Crew, Genestealer Patriarch and Archangel Avacyn.
impl Game {
    fn w4cmdr1_note_watchers(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut graveyard, mut infection, mut upkeep) = (false, false, false);
        for t in std::iter::once(d)
            .chain(d.back.as_deref())
            .flat_map(|f| &f.triggers)
        {
            graveyard |= t.when == When::W4cCmdr1(W4cCmdr1When::CreatureCardsLeaveYourGraveyard);
            upkeep |= t
                .ability
                .effects
                .contains(&Effect::LaneW4cCmdr1(W4cCmdr1Effect::TransformAtNextUpkeep));
            if let When::LaneW4cP1(w) = &t.when {
                infection |= w
                    .was
                    .contains(&W4cP1Was::HadCounters(W3cHKinds::One(W4CMDR1_INFECTION)));
            }
        }
        let s = &mut self.w4cmdr1;
        s.graveyard_watch |= graveyard;
        s.infection_watch |= infection;
        s.upkeep_watch |= upkeep;
    }

    /// A new event begins (`Game::w4cfd_new_event`): abilities that trigger on a card leaving a graveyard look
    /// back to the permanents from before it (CR 603.10a), so one that itself left the graveyard in the event
    /// doesn't trigger.
    pub(super) fn w4cmdr1_new_event(&mut self) {
        if !self.w4cmdr1.graveyard_watch {
            return;
        }
        let when = When::W4cCmdr1(W4cCmdr1When::CreatureCardsLeaveYourGraveyard);
        let mut watchers = Vec::new();
        for p in self.seats() {
            for x in self.permanents(p) {
                let triggers = self.def_of(x).triggers.iter().filter(|t| t.when == when);
                for t in triggers {
                    if !self.lost_abilities(x) {
                        watchers.push((x, p, t.ability.clone()));
                    }
                }
            }
        }
        self.w4cmdr1.watchers = watchers;
    }

    /// The card `id` left `owner`'s graveyard. Its front face there says if it's a creature card.
    pub(super) fn w4cmdr1_left_graveyard(&mut self, owner: PlayerId, id: ObjId) {
        if self.w4cmdr1.watchers.is_empty() {
            return;
        }
        let o = self.obj(id);
        if !self.defs[o.printed_def.unwrap_or(o.def)].types.creature {
            return;
        }
        let (fire, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4cmdr1.watchers)
            .into_iter()
            .partition(|w| w.1 == owner);
        self.w4cmdr1.watchers = rest;
        for (x, p, ability) in fire {
            self.w4cmdr1_push_trigger(x, p, ability);
        }
    }

    /// `id` left the battlefield, and is still marked as it was there. Its counters cease to exist (CR 122.2);
    /// lane C remembers its copiable values, but for the face that was up.
    pub(super) fn w4cmdr1_left_battlefield(&mut self, id: ObjId) {
        if !self.w4cmdr1.infection_watch {
            return;
        }
        self.obj_mut(id).w4cmdr1_infection = 0;
        self.w4cmdr1.died_transformed.retain(|e| e.0 != id);
        let o = self.obj(id);
        if o.face_down {
            self.w4cmdr1_keep_face_down(id);
        } else if o.transformed && !self.defs[o.def].modal_back {
            let zcc = o.zcc;
            self.w4cmdr1.died_transformed.push((id, zcc));
        }
    }

    /// Whether `id`, not on the battlefield, was transformed as it left it.
    pub(super) fn w4cmdr1_died_transformed(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let left = |e: &(ObjId, u32)| e.0 == id && o.zcc >= e.1 && o.zcc <= e.1 + 1;
        o.zone != Zone::Battlefield && self.w4cmdr1.died_transformed.iter().any(left)
    }

    /// `id` transformed.
    pub(super) fn w4cmdr1_transformed(&mut self, id: ObjId) {
        if !self.w4cmdr1.upkeep_watch {
            return;
        }
        let zcc = self.obj(id).zcc;
        self.w4cmdr1.transforms.retain(|e| e.0 != id || e.1 == zcc);
        match self.w4cmdr1.transforms.iter_mut().find(|e| e.0 == id) {
            Some(e) => e.2 += 1,
            None => self.w4cmdr1.transforms.push((id, zcc, 1)),
        }
    }

    /// How often `id` has transformed since it entered the battlefield.
    fn w4cmdr1_times_transformed(&self, id: ObjId) -> i32 {
        let zcc = self.obj(id).zcc;
        let known = self.w4cmdr1.transforms.iter().find(|e| e.0 == id && e.1 == zcc);
        known.map_or(0, |e| e.2)
    }

    /// An upkeep begins, any player's: the delayed triggers waiting for the next one (CR 603.7b).
    pub(super) fn w4cmdr1_upkeep(&mut self) {
        for (x, zcc, p, times) in std::mem::take(&mut self.w4cmdr1.at_upkeep) {
            let effect = Effect::LaneW4cCmdr1(W4cCmdr1Effect::TransformUnlessSince);
            self.w4cmdr1_push_trigger(x, p, Ability::new(vec![], vec![effect]));
            let same = zcc == Some(self.obj(x).zcc);
            if let Some(t) = self.triggered.last_mut() {
                t.amount = if same { times } else { -1 };
            }
        }
    }
}
