//! Push 4 core, lane exilecast: casting one of the cards an effect just exiled, milled or revealed as
//! that effect resolves, and lasting permissions for one particular exiled card.
//!
//! - **Finding cards**: [`W4cxFind`] fills `found` (every card found this way) and `pool` (those that
//!   may be cast), each card with its zone-change count, so a card that left is never meant.
//! - **Casting during the resolution** ([`W4cExilecastEffect::Offer`], CR 608.2g): the engine's
//!   free-cast window over `pool`. The effects after it wait in the [`Offer`] and run once the window
//!   closes, when they can read what was cast ("if you don't", "the rest", "each player who owns a
//!   spell you cast this way").
//! - **Permissions** ([`W4cExilecastEffect::Permit`]): lane E's (game/w3c_e.rs), for `found`. "If that
//!   spell would be put into a graveyard, exile it instead" is remembered per exiled card.
//! - **Triggers** the engine has no `When` for are `When::Never` triggers named by [`W4cxHas`].
//!
//! Every hook is behind [`W4cExilecastState::on`], set by a card with a [`W4cxHas`] or by the first of
//! this lane's effects, so other games are untouched.

use std::collections::VecDeque;

use super::w3c_e::{W3cECards, W3cEPlay, W3cEUntil};
use super::*;
use crate::effect::Who;

/// The first number of the delayed triggers this module makes, whose abilities no definition lists
/// (`Game::trigger_snapshots`). A block of its own: `1 << 24` to `(1 << 31) + 1` and `3 << 30` up are
/// other modules' (game/lp_p.rs, game/w3c_f.rs and the push 4 lanes').
const OWN_TRIGGERS: usize = 5 << 29;

/// What a card has beyond its script's effects. One small value: `CardDef`s are built on the stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cxHas {
    #[default]
    Nothing,
    /// Trigger `n`: "Whenever you discard one or more nonland cards". (Conspiracy Theorist)
    DiscardTrigger(u8),
    /// Trigger `n`: "Whenever one or more Pirates you control deal damage to your opponents".
    /// (Breeches, Brazen Plunderer)
    PirateDamageTrigger(u8),
    /// "Can't be blocked by creatures with greater power." (Locke, Treasure Hunter)
    NotBlockedByGreaterPower,
}

/// How many cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cxN {
    Fixed(u8),
    X,
    /// The energy just paid (`W3cHEffect::MayPayAnyEnergy`).
    EnergyPaid,
}

/// The cards an effect finds: `found`, with those that may be cast in `pool`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cxFind {
    /// Exile the top cards of your library.
    YourTop(W4cxN),
    /// Shuffle your library, then exile the top cards. Not with none to exile.
    ShuffleTop(W4cxN),
    /// Exile the top card of the library of the player in slot 0.
    TargetsTop,
    /// Exile the top card of each library whose player the trigger noted. (Breeches)
    NotedPlayersTop,
    /// The damaged player exiles cards from the top of their library until they exile a nonland card.
    DamagedUntilNonland,
    /// The player in slot 0 exiles cards from the top of their library until they exile an instant,
    /// sorcery, or creature card.
    TargetUntilSpellOrCreature,
    /// Reveal cards from the top of your library until a nonlegendary, nonland card with mana value 3
    /// or less. They stay in the library.
    RevealUntilNonlegendary,
    /// Exile a card at random from each opponent's graveyard.
    RandomFromOpponentsGraveyards,
    /// Exile all opponents' graveyards, then choose a nonland card exiled this way: that one is found.
    OpponentsGraveyardsChooseOne,
    /// Exile the card or permanent in this slot.
    Slot(u8),
    /// Counter the spell in this slot and exile it. Found only if it was countered this way.
    Countered(u8),
    /// The player in slot 0 reveals a card at random from their hand; exiled (and found) if it's an
    /// instant or sorcery card.
    RandomFromHand,
    /// Mill cards; those in your graveyard.
    Mill(W4cxN),
    /// The card the trigger noted, if it's still in exile.
    Noted,
    /// The cards exiled with the source.
    ExiledWithSource,
    /// The source, exiled from the battlefield.
    Source,
    /// That many cards from the top of the library of the owner of the creature that died (`extra`),
    /// as many as its last power. (Dead Man's Chest)
    DeadCreaturesPower,
}

/// What a spell cast during the resolution costs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cxPrice {
    /// "Without paying its mana cost": X is 0 (CR 107.3b) and no other alternative cost (118.9a).
    #[default]
    Free,
    /// "By paying life equal to the spell's mana value rather than paying its mana cost."
    Life,
    /// "You may cast that card": its costs, alternative ones too.
    Normal,
}

/// The mana values allowed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cxMax {
    #[default]
    Any,
    /// X or less, each.
    X,
    /// X or less, in total.
    TotalX,
    /// Less than the number of artifacts you control.
    BelowYourArtifacts,
}

/// "You may cast [spells] from among" `pool`, as the spell or ability resolves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cxOffer {
    pub price: W4cxPrice,
    pub max: W4cxMax,
    /// "Any number of spells": otherwise one.
    pub any_number: bool,
    pub instant_or_sorcery: bool,
    /// "Play": a land too, on your turn with a land play left. Only as the list's last effect.
    pub lands: bool,
    /// "If that spell would be put into [a] graveyard, exile it instead."
    pub exile_after: bool,
    /// A creature spell cast this way "gains haste and 'At the beginning of the end step, sacrifice
    /// this creature.'"
    pub haste_sacrifice: bool,
}

impl W4cxOffer {
    /// One spell, without paying its mana cost.
    pub const FREE: W4cxOffer = W4cxOffer {
        price: W4cxPrice::Free,
        max: W4cxMax::Any,
        any_number: false,
        instant_or_sorcery: false,
        lands: false,
        exile_after: false,
        haste_sacrifice: false,
    };
}

/// The lane's effects ([`crate::Effect::LaneW4cExilecast`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cExilecastEffect {
    Find(W4cxFind),
    Offer(W4cxOffer),
    /// "If you don't [cast a spell this way]": these effects.
    IfNotCast(&'static [Effect]),
    /// `found` may be played as `play` says, by you or (`owner`) by each card's owner.
    Permit {
        play: W3cEPlay,
        owner: bool,
        exile_after: bool,
    },
    /// "You may [yes]. If you don't, [no]."
    MayElse {
        yes: &'static [Effect],
        no: &'static [Effect],
    },
    /// "At the beginning of your next upkeep," these, about the card found.
    AtYourNextUpkeep(&'static [Effect]),
    /// "At the beginning of the next end step, if you haven't cast it," these, about the card found.
    AtNextEndStep(&'static [Effect]),
    /// The card the trigger noted goes back to its owner's hand if it's still in exile.
    NotedToHand,
    /// You may exile one of the discarded cards from your graveyard; if you do, you may cast it this
    /// turn. (Conspiracy Theorist)
    MayExileDiscarded,
    /// Each player mills this many cards. Then you may exile a creature or planeswalker card from each
    /// graveyard, with the source. (King Narfi's Betrayal)
    MillThenExileFromEachGraveyard(u8),
    /// The second half of it, for the graveyard of this seat.
    MayExileFromGraveyardOf(u8),
    /// "If an opponent has 0 or less life, draw seven cards. Otherwise," these. (Heaven Sent)
    DrawSevenIfOpponentDeadElse(&'static [Effect]),
    /// Each player who owns a spell cast this way loses life equal to its mana value. (Kefka)
    OwnersLoseManaValue,
    /// Each player mills a card; a Treasure (`treasure`) if a land card was milled; you may cast one
    /// of them this turn. (Locke)
    Mug {
        treasure: usize,
    },
    /// Shuffle your library, then exile its top card as many times as you choose; nothing may be cast
    /// if their total mana value is over 13. (Dance with Calamity)
    Dance,
    /// The question of it.
    DanceOn,
    /// `found`, what wasn't cast: instant and sorcery cards to your hand, the rest on the bottom of
    /// your library in a random order. (Muse Vortex)
    SpellsToHandRestToBottom,
    /// `found`, what wasn't cast, on the bottom of your library in a random order. (Plargg)
    RestToBottom,
    /// Untap each creature you control, then tap any number of them. (Augusta)
    UntapAllThenTapAny,
}

/// What a question is about ([`LpPbWhy::W4cExilecast`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cxWhy {
    /// `Yes` or `No`.
    May,
    /// `Pick` a card or permanent, or (unless it must be done) `No`.
    Pick,
}

#[derive(Clone, Copy, Debug)]
enum Then {
    MayElse {
        yes: &'static [Effect],
        no: &'static [Effect],
    },
    Dance,
    ExileDiscarded,
    ExileWithSource,
    ChooseFound,
    TapAny,
}

/// The question in progress.
#[derive(Clone, Debug)]
struct Ask {
    player: PlayerId,
    source: (ObjId, u32),
    options: Vec<ObjId>,
    optional: bool,
    then: Then,
}

/// A spell cast with an [`Offer`].
#[derive(Clone, Copy, Debug)]
struct CastOne {
    card: ObjId,
    owner: PlayerId,
    mana_value: i32,
}

/// An open window, and the resolution that goes on when it closes.
#[derive(Clone, Debug)]
struct Offer {
    player: PlayerId,
    cards: Vec<ObjId>,
    what: W4cxOffer,
    /// The most mana value: of each spell, or with `TotalX` of all of them.
    max: Option<u32>,
    cast: Vec<CastOne>,
    rest: Option<(StackItem, Vec<bool>, VecDeque<Effect>)>,
}

/// What a trigger remembers, found again by its source and its `extra`.
#[derive(Clone, Debug)]
struct Note {
    source: ObjId,
    extra: ObjId,
    cards: Vec<(ObjId, u32)>,
}

/// A delayed trigger about a card.
#[derive(Clone, Copy, Debug)]
struct Delayed {
    source: (ObjId, u32),
    /// What it does, whatever its source is by then (CR 603.7).
    effects: &'static [Effect],
    player: PlayerId,
    /// The turn it was set up.
    turn: u32,
    card: (ObjId, u32),
    /// At the player's next upkeep, else at the next end step.
    upkeep: bool,
}

#[derive(Clone, Debug, Default)]
pub struct W4cExilecastState {
    pub on: bool,
    found: Vec<(ObjId, u32)>,
    pool: Vec<(ObjId, u32)>,
    offer: Option<Offer>,
    /// What the last window cast.
    cast: Vec<CastOne>,
    ask: Option<Ask>,
    /// Exiled cards that are exiled again rather than put into a graveyard once cast.
    exile_after: Vec<(ObjId, u32)>,
    /// Spells that get haste and are sacrificed at the end step: with their zone-change count as
    /// permanents.
    riders: Vec<(ObjId, u32)>,
    notes: Vec<Note>,
    delayed: Vec<Delayed>,
    /// How many of them have triggered: the next one's number is `OWN_TRIGGERS` plus this.
    next_trigger: usize,
    /// Milled cards one of which may be cast this turn: (the batch, the turn, the card, its count).
    batches: Vec<(u32, u32, ObjId, u32)>,
    batch: u32,
    /// The effect that last made a Pirate's damage trigger: (its source, the effects left after it).
    last_hit: Option<(ObjId, usize)>,
}

impl Game {
    pub(super) fn w4cx_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let has = f.mana_ext.w4c_exilecast;
            self.w4cx.on |= has != W4cxHas::Nothing;
        }
    }

    /// What the permanent has now.
    fn w4cx_has(&self, x: ObjId) -> W4cxHas {
        let has = self.def_of(x).mana_ext.w4c_exilecast;
        if has == W4cxHas::Nothing || self.lost_abilities(x) {
            W4cxHas::Nothing
        } else {
            has
        }
    }

    /// The card with its zone-change count now.
    fn w4cx_id(&self, c: ObjId) -> (ObjId, u32) {
        (c, self.obj(c).zcc)
    }

    /// Those that haven't moved since.
    fn w4cx_still(&self, cards: &[(ObjId, u32)], zone: Zone) -> Vec<ObjId> {
        let there = |e: &&(ObjId, u32)| self.obj(e.0).zone == zone && self.obj(e.0).zcc == e.1;
        cards.iter().filter(there).map(|e| e.0).collect()
    }

    /// Runs these next in the resolution.
    fn w4cx_queue(&mut self, effects: &[Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    fn w4cx_instant_or_sorcery(&self, c: ObjId) -> bool {
        let t = self.def_of(c).types;
        t.instant || t.sorcery
    }

    // ----- Finding cards -----

    /// Exiles the card. `None` if it went somewhere else.
    fn w4cx_exile(&mut self, c: ObjId) -> Option<ObjId> {
        self.move_to(c, Zone::Exile);
        (self.obj(c).zone == Zone::Exile).then_some(c)
    }

    fn w4cx_exile_top(&mut self, q: PlayerId, n: usize) -> Vec<ObjId> {
        let mut v = Vec::new();
        for _ in 0..n {
            let Some(&c) = self.players[q].library.last() else {
                break;
            };
            v.extend(self.w4cx_exile(c));
        }
        v
    }

    /// `q` exiles cards from the top of their library until one that `hit` accepts: all of them, and
    /// that one.
    fn w4cx_exile_until(
        &mut self,
        q: PlayerId,
        hit: impl Fn(&Game, ObjId) -> bool,
    ) -> (Vec<ObjId>, Vec<ObjId>) {
        let mut all = Vec::new();
        for _ in 0..self.players[q].library.len() {
            let Some(&c) = self.players[q].library.last() else {
                break;
            };
            let is_hit = hit(self, c);
            let exiled = self.w4cx_exile(c);
            all.extend(exiled);
            if is_hit {
                return (all, exiled.into_iter().collect());
            }
        }
        (all, Vec::new())
    }

    fn w4cx_n(&self, item: &StackItem, n: W4cxN) -> usize {
        match n {
            W4cxN::Fixed(n) => n as usize,
            W4cxN::X => item.x as usize,
            W4cxN::EnergyPaid => self.w3ch.removed.max(0) as usize,
        }
    }

    /// The cards the trigger noted.
    fn w4cx_noted(&self, item: &StackItem) -> Vec<(ObjId, u32)> {
        let mut notes = self.w4cx.notes.iter().rev();
        notes
            .find(|n| n.source == item.source && Some(n.extra) == item.extra)
            .map_or_else(Vec::new, |n| n.cards.clone())
    }

    fn w4cx_find(&mut self, item: &StackItem, legal: &[bool], what: W4cxFind) {
        let p = item.controller;
        let source = (item.source, item.source_zcc.unwrap_or(self.obj(item.source).zcc));
        let target = self
            .players_for(item, legal, Who::TargetPlayer(0))
            .first()
            .copied();
        let mut pool = None;
        let found: Vec<ObjId> = match what {
            W4cxFind::YourTop(n) => self.w4cx_exile_top(p, self.w4cx_n(item, n)),
            W4cxFind::ShuffleTop(n) => {
                let n = self.w4cx_n(item, n);
                if n > 0 {
                    self.shuffle_library(p);
                }
                self.w4cx_exile_top(p, n)
            }
            W4cxFind::TargetsTop => target.map_or_else(Vec::new, |q| self.w4cx_exile_top(q, 1)),
            W4cxFind::NotedPlayersTop => {
                let mut v = Vec::new();
                for q in self.apnap().collect::<Vec<_>>() {
                    if item.division.contains(&(q as u8)) {
                        v.extend(self.w4cx_exile_top(q, 1));
                    }
                }
                v
            }
            W4cxFind::DamagedUntilNonland => {
                let q = self.damaged_player(item);
                let (all, hit) = self.w4cx_exile_until(q, |g, c| !g.def_of(c).types.land);
                pool = Some(hit);
                all
            }
            W4cxFind::TargetUntilSpellOrCreature => match target {
                Some(q) => {
                    let (all, hit) = self.w4cx_exile_until(q, |g, c| {
                        g.w4cx_instant_or_sorcery(c) || g.def_of(c).types.creature
                    });
                    pool = Some(hit);
                    all
                }
                None => Vec::new(),
            },
            W4cxFind::RevealUntilNonlegendary => {
                let hit = |c: ObjId| {
                    let d = self.def_of(c);
                    !d.types.land && !d.types.legendary && d.cost.mana_value() <= 3
                };
                let library = &self.players[p].library;
                let at = library.iter().rev().position(|&c| hit(c));
                let n = at.map_or(library.len(), |k| k + 1);
                let all: Vec<ObjId> = library.iter().rev().take(n).copied().collect();
                pool = Some(if at.is_some() {
                    all.last().copied().into_iter().collect()
                } else {
                    Vec::new()
                });
                all
            }
            W4cxFind::RandomFromOpponentsGraveyards => {
                let mut v = Vec::new();
                for q in self.opponents(p).collect::<Vec<_>>() {
                    let n = self.players[q].graveyard.len();
                    if n > 0 {
                        let k = self.rng.below(n);
                        v.push(self.players[q].graveyard[k]);
                    }
                }
                v.retain(|&c| self.w4cx_exile(c).is_some());
                v
            }
            W4cxFind::OpponentsGraveyardsChooseOne => {
                let mut v: Vec<ObjId> = Vec::new();
                for q in self.opponents(p) {
                    v.extend(&self.players[q].graveyard);
                }
                v.retain(|&c| self.w4cx_exile(c).is_some());
                v.retain(|&c| !self.def_of(c).types.land);
                if v.len() > 1 {
                    self.w4cx_ask(p, source, v, false, Then::ChooseFound);
                    Vec::new()
                } else {
                    v
                }
            }
            W4cxFind::Slot(n) => {
                let c = Game::slot_object(item, legal, n);
                let c = c.and_then(|c| self.w4cx_exile(c));
                c.filter(|&c| !self.is_token(c)).into_iter().collect()
            }
            W4cxFind::Countered(n) => {
                let spell = Game::slot_object(item, legal, n);
                self.run_effect(item, legal, Effect::CounterExile(n));
                let gone = |c: &ObjId| {
                    let o = self.obj(*c);
                    // Not a copy of a card, which isn't one (CR 707.10a).
                    o.zone == Zone::Exile && !o.card_copy && !self.is_token(*c)
                };
                spell.filter(gone).into_iter().collect()
            }
            W4cxFind::RandomFromHand => {
                let hand = target.map_or_else(Vec::new, |q| self.players[q].hand.clone());
                if hand.is_empty() {
                    Vec::new()
                } else {
                    let c = hand[self.rng.below(hand.len())];
                    let hit = self.w4cx_instant_or_sorcery(c);
                    let c = if hit { self.w4cx_exile(c) } else { None };
                    c.into_iter().collect()
                }
            }
            W4cxFind::Mill(n) => {
                let mut v = self.mill(p, self.w4cx_n(item, n));
                v.retain(|&c| self.obj(c).zone == Zone::Graveyard);
                v
            }
            W4cxFind::Noted => self.w4cx_still(&self.w4cx_noted(item), Zone::Exile),
            W4cxFind::ExiledWithSource => self.w4cx_exiled_with(source),
            W4cxFind::Source => {
                let o = self.obj(source.0);
                if o.zone == Zone::Battlefield && o.zcc == source.1 {
                    let c = self.w4cx_exile(source.0);
                    c.filter(|&c| !self.is_token(c)).into_iter().collect()
                } else {
                    Vec::new()
                }
            }
            W4cxFind::DeadCreaturesPower => item.extra.map_or_else(Vec::new, |c| {
                let o = self.obj(c);
                let (owner, n) = (o.owner, o.last_power.max(0) as usize);
                self.w4cx_exile_top(owner, n)
            }),
        };
        let pool = pool.unwrap_or_else(|| found.clone());
        self.w4cx.found = found.into_iter().map(|c| self.w4cx_id(c)).collect();
        self.w4cx.pool = pool.into_iter().map(|c| self.w4cx_id(c)).collect();
    }

    // ----- Casting during the resolution -----

    fn w4cx_offer(&mut self, item: &StackItem, legal: &[bool], what: W4cxOffer) {
        let p = item.controller;
        self.w4cx.cast.clear();
        if self.has_left(p) {
            return;
        }
        let max = match what.max {
            W4cxMax::Any => None,
            W4cxMax::X | W4cxMax::TotalX => Some(item.x as u32),
            W4cxMax::BelowYourArtifacts => {
                let n = self.permanents(p).filter(|&x| self.types_of(x).artifact).count() as u32;
                if n == 0 {
                    return; // no mana value is less than 0
                }
                Some(n - 1)
            }
        };
        let mut cards = Vec::new();
        for zone in [Zone::Exile, Zone::Graveyard, Zone::Library] {
            cards.extend(self.w4cx_still(&self.w4cx.pool, zone));
        }
        // The limit is the resulting spell's: a half or a back face within it will do, whatever the front
        // is (game/w4c_freecast.rs). "That card" is found by its own characteristics, with no limit here.
        let kind = if what.instant_or_sorcery {
            W3cECards::InstantOrSorcery
        } else {
            W3cECards::Any
        };
        let limit = FreeLimit::new(max.unwrap_or(u32::MAX), kind);
        // A card prototyped has another mana value (CR 719.3a).
        let small = |g: &Game, c: ObjId| {
            let small = g
                .w4cx_prototype_cost(c)
                .is_some_and(|m| m.mana_value() <= limit.max_mv);
            small && kind == W3cECards::Any
        };
        cards.retain(|&c| {
            self.w4fc_any(c, limit) || small(self, c) || (what.lands && self.def_of(c).types.land)
        });
        if cards.is_empty() {
            return;
        }
        let rest = self.resolving.as_mut().and_then(|r| {
            let left = std::mem::take(&mut r.remaining);
            (!left.is_empty()).then(|| (item.clone(), legal.to_vec(), left))
        });
        for &c in &cards {
            self.obj_mut(c).cast_free = what.price != W4cxPrice::Normal;
        }
        self.w4fc_allow(&cards, limit);
        for &c in &cards {
            if small(self, c) {
                // Looked at as its front only: `w4cx_filter` measures each way to cast it.
                self.w4fc_allow(&[c], FreeLimit::new(u32::MAX, kind));
            }
        }
        self.free_casts = cards.clone();
        self.free_caster = p;
        self.free_casts_one = !what.any_number;
        self.free_casts_lands = what.lands;
        self.free_casts_from_library = cards.iter().any(|&c| self.obj(c).zone == Zone::Library);
        self.w4cx.offer = Some(Offer {
            player: p,
            cards,
            what,
            max,
            cast: Vec::new(),
            rest,
        });
    }

    /// Whether the card is on offer without paying its mana cost now.
    pub(super) fn w4cx_offered(&self, c: ObjId) -> bool {
        let offer = self.w4cx.offer.as_ref();
        offer.is_some_and(|o| o.cards.contains(&c) && o.what.price != W4cxPrice::Normal)
    }

    /// The prototype cost, on a card with prototype.
    fn w4cx_prototype_cost(&self, c: ObjId) -> Option<ManaCost> {
        let d = self.def_of(c);
        let own = d.mana_ext.prototype.filter(|_| d.alt_cost.is_none());
        own.map(|e| e.0)
    }

    /// `c` has prototype and is on offer here, may be cast by a permission or a way of this turn's, or
    /// was cast with one: it can be prototyped in any zone it can be cast from. That's a choice of
    /// characteristics, not an alternative cost, so a free cast is still free (CR 702.160a, 719).
    pub(super) fn w4cx_prototype(&self, c: ObjId) -> bool {
        if !self.w4cx.on || self.w4cx_prototype_cost(c).is_none() {
            return false;
        }
        let o = self.obj(c);
        let zcc = o.zcc.saturating_sub((o.zone == Zone::Stack) as u32); // where it was cast from
        let offer = self.w4cx.offer.as_ref();
        let milled = |e: &(u32, u32, ObjId, u32)| (e.1, e.2, e.3) == (self.turn, c, zcc);
        offer.is_some_and(|w| w.cards.contains(&c))
            || self.w4cx_permitted(c)
            || self.w4cx.batches.iter().any(milled)
    }

    /// Whether the spell's mana cost isn't paid in this mode, besides the plain ones: prototyped where
    /// it's free, or for life in place of its mana cost with an additional cost chosen as X.
    pub(super) fn w4cx_no_mana(&self, c: ObjId, mode: CastMode) -> bool {
        if mode.flashback || !self.obj(c).cast_free {
            return false;
        }
        if mode.alt {
            return mode.extra.is_none() && self.w4cx_prototype(c);
        }
        let offer = self.w4cx.offer.as_ref();
        mode.x > 0
            && mode.mode != Some(OMEN_MODE)
            && self.def_of(c).cost.x == 0
            && offer.is_some_and(|w| w.what.price == W4cxPrice::Life && w.cards.contains(&c))
    }

    /// Whether casting `c` with `x` (`Action::CastWith`) pays an alternative cost: a card pitched or a
    /// creature sacrificed rather than the mana cost, or energy (Nissa, Worldsoul Speaker), as
    /// `spell_cost` has it. Every other `CastWith` pays an additional cost.
    fn w4cx_paid_with(&self, c: ObjId, x: ObjId) -> bool {
        let d = self.def_of(c);
        d.pitch_not_your_turn.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.gr_pc.pitch_blue > 0
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some()
            || (d.extra_cost.is_none() && d.types.is_permanent() && self.def_of(x).permanents_for_energy > 0)
    }

    /// A card a lasting permission makes free: whether it may be cast so, if that's for this lane to say.
    pub(super) fn w4cx_free_permission(&self, c: ObjId, a: &Action) -> Option<bool> {
        if !self.obj(c).cast_free || !self.w4cx_permitted(c) {
            return None;
        }
        match *a {
            Action::CastAlternative(_) if self.w4cx_prototype(c) => Some(true),
            Action::CastWith(_, x) if self.w4cx_paid_with(c, x) => Some(false), // CR 118.9a
            _ => None,
        }
    }

    /// The spell's card types and mana value (X is 0), cast in this mode; `alt`: for its alternative
    /// cost, or prototyped.
    fn w4cx_spell(&self, p: PlayerId, c: ObjId, mode: Option<u8>, alt: bool) -> (Types, u32) {
        let d = self.def_of(c);
        let types = self.w3ck_cast_types(c, mode);
        if let Some(cost) = self.w4cx_prototype_cost(c).filter(|_| alt) {
            return (types, cost.mana_value()); // CR 719.3a
        }
        let cost = match &d.omen {
            Some(o) if mode == Some(OMEN_MODE) && !d.subsystems.split_card => o.cost,
            _ => self.cast_mana_cost(&StackItem {
                mode,
                ..Game::casting(c, p)
            }),
        };
        (types, cost.mana_value())
    }

    /// Drops the casts the open offer doesn't allow.
    pub(super) fn w4cx_filter(&self, p: PlayerId, v: &mut Vec<Action>) {
        let Some(offer) = self.w4cx.offer.as_ref().filter(|o| o.player == p) else {
            return;
        };
        let what = offer.what;
        let spent: u32 = offer.cast.iter().map(|e| e.mana_value.max(0) as u32).sum();
        v.retain(|a| {
            let (c, mode) = match *a {
                Action::PlayLand(c) => return what.lands && offer.cards.contains(&c),
                Action::CastOmen(c) => (c, Some(OMEN_MODE)),
                Action::CastModal(c, m) => (c, Some(m)),
                Action::Cast(c)
                | Action::CastKicked(c)
                | Action::CastWith(c, _)
                | Action::CastX(c, _)
                | Action::CastAlternative(c) => (c, None),
                _ => return true,
            };
            if !offer.cards.contains(&c) {
                return false;
            }
            let back = self.defs[self.obj(c).def].back.as_ref();
            let (types, mv) = match back.filter(|_| mode == Some(1) && self.casts_back_face(c)) {
                Some(b) => (b.types, b.cost.mana_value()), // only that face counts (CR 712.8c)
                None => self.w4cx_spell(p, c, mode, matches!(*a, Action::CastAlternative(_))),
            };
            if what.instant_or_sorcery && !(types.instant || types.sorcery) {
                return false;
            }
            let before = if what.max == W4cxMax::TotalX { spent } else { 0 };
            if offer.max.is_some_and(|m| before + mv > m) {
                return false;
            }
            if what.price == W4cxPrice::Normal {
                return true;
            }
            let d = self.def_of(c);
            let mut also = 0; // life the spell costs besides
            match *a {
                Action::CastAlternative(_) if !self.w4cx_prototype(c) => return false,
                Action::CastX(_, 1..) if d.cost.x > 0 => return false,
                Action::CastWith(_, x) if self.w4cx_paid_with(c, x) => return false, // CR 118.9a
                Action::CastX(_, x) if d.mana_ext.pay_x_life => also = x as i32,
                Action::Cast(_) => {
                    if let Some(ExtraCost::DiscardOrPayLife(n)) = d.extra_cost {
                        also = n;
                    }
                }
                _ => {}
            }
            // CR 119.4: only life you have; none at all if your life total can't change.
            let life = mv as i32 + also;
            what.price != W4cxPrice::Life
                || life == 0
                || (self.players[p].life >= life && !self.life_locked(p))
        });
    }

    /// `p` casts the card, still where it was. Whether it's exiled instead of put into a graveyard.
    pub(super) fn w4cx_cast(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        let id = self.w4cx_id(card);
        let mut exiled = self.w4cx.exile_after.contains(&id);
        self.w4cx.exile_after.retain(|e| e.0 != card);
        let (types, mv) = self.w4cx_spell(p, card, mode.mode, mode.alt);
        let owner = self.obj(card).owner;
        let offer = self.w4cx.offer.as_mut();
        if let Some(o) = offer.filter(|o| o.player == p && o.cards.contains(&card)) {
            o.cast.push(CastOne {
                card,
                owner,
                mana_value: mv as i32,
            });
            exiled |= o.what.exile_after;
            if o.what.haste_sacrifice && types.creature {
                // From exile to the stack, then to the battlefield.
                self.w4cx.riders.push((card, id.1 + 2));
            }
        }
        exiled
    }

    /// The spell's mana is paid: now the life, if that's the price (CR 601.2h).
    pub(super) fn w4cx_pay(&mut self, p: PlayerId, card: ObjId) {
        let offer = self.w4cx.offer.as_ref();
        let life = offer
            .filter(|o| o.player == p && o.what.price == W4cxPrice::Life)
            .and_then(|o| o.cast.iter().find(|e| e.card == card))
            .map_or(0, |e| e.mana_value);
        if life > 0 {
            self.pay_life(p, life);
        }
    }

    /// The window closed. True if the resolution goes on, which sees to priority itself.
    pub(super) fn w4cx_window_closed(&mut self) -> bool {
        let Some(offer) = self.w4cx.offer.take() else {
            return false;
        };
        self.w4cx.cast = offer.cast;
        let Some((item, legal, remaining)) = offer.rest else {
            return false;
        };
        self.resolving = Some(Resolving {
            item,
            legal,
            remaining,
            acts: false,
        });
        self.continue_resolving();
        true
    }

    /// These players just left a game that goes on (CR 800.4a), their objects with them. What they were
    /// casting from ends here: the game would wait for them as the next spell is cast.
    pub(super) fn w4cx_players_left(&mut self, who: &[PlayerId]) {
        if !self.free_casts.is_empty() && who.contains(&self.free_caster) {
            self.w4cx_drop_window();
        }
        self.w4cx.offer.take_if(|w| who.contains(&w.player));
        self.w4cx.ask.take_if(|k| who.contains(&k.player));
        self.w4cx.delayed.retain(|e| !who.contains(&e.player));
        if self.w4cx.offer.is_some() {
            // Another player's window: a card that left the game isn't "one spell, already cast".
            let here = |g: &Game, c: ObjId| g.obj(c).zone != Zone::Left;
            if self.free_casts.iter().any(|&c| here(self, c)) {
                let mut cards = std::mem::take(&mut self.free_casts);
                cards.retain(|&c| here(self, c));
                self.free_casts = cards;
            }
        }
    }

    /// The player of the open cast window (any card's) has left. The spell or ability it belongs to no
    /// longer exists, so nothing more of it happens: the cards stay where they are.
    fn w4cx_drop_window(&mut self) {
        self.grpc7_free_casts_closing(); // Tinybones (game/gr_pc7.rs)
        self.lppc.rashmi_card = None;
        let offered = std::mem::take(&mut self.free_casts);
        self.w4fc_closed(&offered);
        for c in offered {
            let o = self.obj_mut(c);
            o.cast_free = false;
            if o.zone == Zone::Exile {
                o.transformed = false; // as `close_free_casts` does
            }
        }
        self.free_casts_one = false;
        self.free_casts_lands = false;
        self.free_casts_from_library = false;
        self.free_casts_from_hand = false;
        self.free_casts_to_hand = false;
        self.free_casts_to_bottom = false;
        self.free_casts_max = 0;
        self.free_casts_rest_to_graveyard.clear();
        self.madness_casts.clear();
        self.lpns.miracle_casts.clear();
        self.lppc.must_free_cast = false;
        self.grpc.finale_window = false;
        self.w4cx_window_dropped(); // game/w3c_e.rs
    }

    // ----- Questions -----

    fn w4cx_ask(
        &mut self,
        player: PlayerId,
        source: (ObjId, u32),
        options: Vec<ObjId>,
        optional: bool,
        then: Then,
    ) {
        let why = match then {
            Then::MayElse { .. } | Then::Dance => W4cxWhy::May,
            _ => W4cxWhy::Pick,
        };
        self.w4cx.ask = Some(Ask {
            player,
            source,
            options,
            optional,
            then,
        });
        self.ask(
            player,
            Decision::LpPbAsk {
                source: source.0,
                player,
                why: LpPbWhy::W4cExilecast(why),
            },
        );
    }

    /// The legal answers to the lane's question.
    pub(super) fn w4cx_legal(&self, why: W4cxWhy) -> Vec<Action> {
        match (&self.w4cx.ask, why) {
            (Some(k), W4cxWhy::Pick) => {
                // Not a card whose owner has left the game since.
                let here = k.options.iter().filter(|&&c| self.obj(c).zone != Zone::Left);
                let mut v: Vec<Action> = here.map(|&c| Action::Pick(c)).collect();
                if k.optional || v.is_empty() {
                    v.push(Action::No);
                }
                v
            }
            _ => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w4cx_decide(&mut self, a: Action) {
        let Some(k) = self.w4cx.ask.take() else {
            return;
        };
        let (p, source) = (k.player, k.source);
        match (k.then, a) {
            (Then::MayElse { yes, no }, a) => self.w4cx_queue(if a == Action::Yes { yes } else { no }),
            (Then::Dance, Action::Yes) => {
                for c in self.w4cx_exile_top(p, 1) {
                    let id = self.w4cx_id(c);
                    self.w4cx.found.push(id);
                }
                self.w4cx_queue(&[Effect::LaneW4cExilecast(W4cExilecastEffect::DanceOn)]);
            }
            (Then::Dance, _) => self.w4cx_dance_done(),
            (Then::ExileDiscarded, Action::Pick(c)) => {
                if self.w4cx_exile(c).is_some() {
                    self.w4cx_permit(p, &[c], W3cEPlay::cast(W3cEUntil::EndOfTurn));
                }
            }
            (Then::ExileWithSource, Action::Pick(c)) => {
                if self.w4cx_exile(c).is_some() {
                    self.w4cx_link(source, c);
                }
            }
            (Then::ChooseFound, Action::Pick(c)) => {
                self.w4cx.found = vec![self.w4cx_id(c)];
                self.w4cx.pool = self.w4cx.found.clone();
            }
            (Then::TapAny, Action::Pick(c)) => {
                self.become_tapped(c);
                self.w4cx_tap_any(p, source);
            }
            _ => {}
        }
    }

    /// "Tap any number of creatures you control", one at a time until `No`.
    fn w4cx_tap_any(&mut self, p: PlayerId, source: (ObjId, u32)) {
        let untapped: Vec<ObjId> = self.creatures(p).filter(|&c| !self.obj(c).tapped).collect();
        if !untapped.is_empty() {
            self.w4cx_ask(p, source, untapped, true, Then::TapAny);
        }
    }

    fn w4cx_dance_done(&mut self) {
        let total: u32 = self
            .w4cx
            .found
            .iter()
            .map(|e| self.def_of(e.0).cost.mana_value())
            .sum();
        self.w4cx.pool = if total <= 13 {
            self.w4cx.found.clone()
        } else {
            Vec::new()
        };
    }

    // ----- Effects -----

    pub(super) fn w4cx_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cExilecastEffect) {
        self.w4cx.on = true;
        let p = item.controller;
        if self.has_left(p) {
            return; // it no longer exists (CR 800.4a)
        }
        let source = (item.source, item.source_zcc.unwrap_or(self.obj(item.source).zcc));
        match e {
            W4cExilecastEffect::Find(what) => self.w4cx_find(item, legal, what),
            W4cExilecastEffect::Offer(what) => self.w4cx_offer(item, legal, what),
            W4cExilecastEffect::IfNotCast(effects) => {
                if self.w4cx.cast.is_empty() {
                    self.w4cx_queue(effects);
                }
            }
            W4cExilecastEffect::Permit {
                play,
                owner,
                exile_after,
            } => {
                let found = self.w4cx.found.clone();
                let cards = self.w4cx_still(&found, Zone::Exile);
                if exile_after {
                    self.w4cx.exile_after.extend(&found);
                }
                if owner {
                    for c in cards {
                        self.w4cx_permit(self.obj(c).owner, &[c], play);
                    }
                } else if !cards.is_empty() {
                    self.w4cx_permit(p, &cards, play);
                }
            }
            W4cExilecastEffect::MayElse { yes, no } => {
                self.w4cx_ask(p, source, Vec::new(), true, Then::MayElse { yes, no });
            }
            W4cExilecastEffect::AtYourNextUpkeep(effects) | W4cExilecastEffect::AtNextEndStep(effects) => {
                for card in self.w4cx.found.clone() {
                    self.w4cx.delayed.push(Delayed {
                        source,
                        effects,
                        player: p,
                        turn: self.turn,
                        card,
                        upkeep: matches!(e, W4cExilecastEffect::AtYourNextUpkeep(_)),
                    });
                }
            }
            W4cExilecastEffect::NotedToHand => {
                for c in self.w4cx_still(&self.w4cx_noted(item), Zone::Exile) {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cExilecastEffect::MayExileDiscarded => {
                let cards = self.w4cx_still(&self.w4cx_noted(item), Zone::Graveyard);
                if !cards.is_empty() {
                    self.w4cx_ask(p, source, cards, true, Then::ExileDiscarded);
                }
            }
            W4cExilecastEffect::MillThenExileFromEachGraveyard(n) => {
                let seats: Vec<PlayerId> = self.apnap().collect();
                for &q in &seats {
                    self.mill(q, n as usize);
                }
                let each: Vec<Effect> = seats
                    .iter()
                    .map(|&q| W4cExilecastEffect::MayExileFromGraveyardOf(q as u8))
                    .map(Effect::LaneW4cExilecast)
                    .collect();
                self.w4cx_queue(&each);
            }
            W4cExilecastEffect::MayExileFromGraveyardOf(q) => {
                let fits = |&c: &ObjId| {
                    let t = self.def_of(c).types;
                    t.creature || t.planeswalker
                };
                let graveyard = self.players[q as usize].graveyard.iter().copied();
                let cards: Vec<ObjId> = graveyard.filter(fits).collect();
                if !cards.is_empty() {
                    self.w4cx_ask(p, source, cards, true, Then::ExileWithSource);
                }
            }
            W4cExilecastEffect::DrawSevenIfOpponentDeadElse(otherwise) => {
                if self.opponents(p).any(|q| self.players[q].life <= 0) {
                    self.w4cx_queue(&[Effect::Draw { who: Who::You, n: 7 }]);
                } else {
                    self.w4cx_queue(otherwise);
                }
            }
            W4cExilecastEffect::OwnersLoseManaValue => {
                let cast = self.w4cx.cast.clone();
                for q in self.apnap().collect::<Vec<_>>() {
                    let n: i32 = cast.iter().filter(|e| e.owner == q).map(|e| e.mana_value).sum();
                    if n > 0 {
                        self.lose_life(q, n);
                    }
                }
            }
            W4cExilecastEffect::Mug { treasure } => {
                let mut milled = Vec::new();
                for q in self.apnap().collect::<Vec<_>>() {
                    milled.extend(self.mill(q, 1));
                }
                self.w4cx.batch += 1;
                let (batch, turn) = (self.w4cx.batch, self.turn);
                self.w4cx.batches.retain(|e| e.1 == turn);
                for &c in &milled {
                    // CR 701.17c: found in the public zone it went to (Rest in Peace).
                    if matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) {
                        let zcc = self.obj(c).zcc;
                        self.w4cx.batches.push((batch, turn, c, zcc));
                    }
                }
                self.w4cx_turn_way(p, W3cECards::W4cBatch(batch));
                if milled.iter().any(|&c| self.def_of(c).types.land) {
                    self.w4cx_queue(&[Effect::CreateToken {
                        who: Who::You,
                        def: treasure,
                        n: 1,
                    }]);
                }
            }
            W4cExilecastEffect::Dance => {
                self.shuffle_library(p);
                self.w4cx.found.clear();
                self.w4cx.pool.clear();
                self.w4cx_queue(&[Effect::LaneW4cExilecast(W4cExilecastEffect::DanceOn)]);
            }
            W4cExilecastEffect::DanceOn => {
                if self.players[p].library.is_empty() {
                    self.w4cx_dance_done();
                } else {
                    self.w4cx_ask(p, source, Vec::new(), true, Then::Dance);
                }
            }
            W4cExilecastEffect::SpellsToHandRestToBottom => {
                let left = self.w4cx_still(&self.w4cx.found, Zone::Exile);
                let (hand, bottom): (Vec<ObjId>, Vec<ObjId>) =
                    left.into_iter().partition(|&c| self.w4cx_instant_or_sorcery(c));
                for c in hand {
                    self.move_to(c, Zone::Hand);
                }
                self.w4cx_to_bottom(p, bottom);
            }
            W4cExilecastEffect::RestToBottom => {
                let left = self.w4cx_still(&self.w4cx.found, Zone::Library);
                self.w4cx_to_bottom(p, left);
            }
            W4cExilecastEffect::UntapAllThenTapAny => {
                for c in self.creatures(p).collect::<Vec<_>>() {
                    self.untap_by_effect(c);
                }
                self.w4cx_tap_any(p, source);
            }
        }
    }

    /// `p`'s cards on the bottom of their library in a random order.
    fn w4cx_to_bottom(&mut self, p: PlayerId, cards: Vec<ObjId>) {
        for &c in &cards {
            if self.obj(c).zone != Zone::Library {
                self.move_to(c, Zone::Library);
            }
        }
        let there: Vec<ObjId> = cards
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Library)
            .collect();
        if !there.is_empty() {
            self.put_among_rest(p, there, false);
        }
    }

    /// The cards milled this way that went to exile instead, and are still there.
    pub(super) fn w4cx_batch_exiled(&self, batch: u32) -> Vec<ObjId> {
        let there = |c: ObjId| self.obj(c).zone == Zone::Exile && self.w4cx_in_batch(batch, c);
        let cards = self.w4cx.batches.iter().map(|e| e.2);
        cards.filter(|&c| there(c)).collect()
    }

    /// `W3cECards::W4cBatch`: a card milled this way, still where it was put.
    pub(super) fn w4cx_in_batch(&self, batch: u32, c: ObjId) -> bool {
        let (turn, zcc) = (self.turn, self.obj(c).zcc);
        self.w4cx.batches.contains(&(batch, turn, c, zcc))
    }

    // ----- Triggers -----

    /// Trigger `n` of `source`, about these cards.
    fn w4cx_note(&mut self, source: ObjId, n: usize, p: PlayerId, card: (ObjId, u32)) {
        self.w4cx.notes.push(Note {
            source,
            extra: card.0,
            cards: vec![card],
        });
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: Some(card.0),
            ..Game::casting(source, p)
        });
    }

    /// `owner` discarded the card, which has moved: one trigger for all that are discarded before it
    /// goes on the stack, as `batch_trigger`.
    pub(super) fn w4cx_discarded(&mut self, owner: PlayerId, card: ObjId) {
        if self.def_of(card).types.land {
            return;
        }
        let id = self.w4cx_id(card);
        for x in self.permanents(owner).collect::<Vec<_>>() {
            let W4cxHas::DiscardTrigger(n) = self.w4cx_has(x) else {
                continue;
            };
            let kind = StackKind::Trigger(n as usize);
            let waiting = self
                .triggered
                .iter()
                .find(|t| t.source == x && t.kind == kind && t.controller == owner)
                .and_then(|t| t.extra);
            let notes = &mut self.w4cx.notes;
            let note = notes
                .iter_mut()
                .rev()
                .find(|e| e.source == x && waiting == Some(e.extra));
            match note {
                Some(e) => e.cards.push(id),
                None => self.w4cx_note(x, n as usize, owner, id),
            }
        }
    }

    /// Pirates' damage to opponents: `hits` happened together.
    fn w4cx_pirate_hits(&mut self, hits: &[(ObjId, PlayerId)], sig: Option<(ObjId, usize)>) {
        for x in self.battlefield.clone() {
            let W4cxHas::PirateDamageTrigger(n) = self.w4cx_has(x) else {
                continue;
            };
            let p = self.obj(x).controller;
            let kind = StackKind::Trigger(n as usize);
            let mut hit: Vec<u8> = Vec::new();
            for &(s, q) in hits {
                let pirate = self.obj(s).zone == Zone::Battlefield
                    && self.obj(s).controller == p
                    && self.has_subtype(s, "Pirate");
                if pirate && self.opponents(p).any(|o| o == q) && !hit.contains(&(q as u8)) {
                    hit.push(q as u8);
                }
            }
            if hit.is_empty() {
                continue;
            }
            let together = sig.is_some() && self.w4cx.last_hit == sig;
            let waiting = self
                .triggered
                .iter_mut()
                .rev()
                .find(|t| together && t.source == x && t.kind == kind && t.controller == p);
            match waiting {
                Some(t) => {
                    hit.retain(|q| !t.division.contains(q));
                    t.division.extend(hit);
                }
                None => self.triggered.push(StackItem {
                    kind,
                    division: hit, // the opponents dealt damage
                    ..Game::casting(x, p)
                }),
            }
        }
        self.w4cx.last_hit = sig;
    }

    /// Damage outside the combat damage step.
    pub(super) fn w4cx_noncombat_damage(&mut self, source: ObjId, target: Target, amount: i32) {
        if let (Target::Player(q), 1..) = (target, amount) {
            // One effect's damage is dealt at once.
            let sig = self
                .resolving
                .as_ref()
                .map(|r| (r.item.source, r.remaining.len()));
            self.w4cx_pirate_hits(&[(source, q)], sig);
        }
    }

    /// A combat damage step's damage was dealt.
    pub(super) fn w4cx_combat_damage(&mut self, events_before: usize) {
        let mut hits = Vec::new();
        for e in &self.events[events_before..] {
            let Event::Damage {
                source,
                target,
                amount: 1..,
            } = *e
            else {
                continue;
            };
            if let Target::Player(q) = target {
                hits.push((source, q));
            }
        }
        self.w4cx_pirate_hits(&hits, None);
    }

    /// The delayed triggers whose step has begun: `upkeep`, the active player's; else an end step.
    pub(super) fn w4cx_step(&mut self, upkeep: bool) {
        let (active, turn) = (self.active, self.turn);
        let delayed = std::mem::take(&mut self.w4cx.delayed);
        let (due, wait): (Vec<Delayed>, Vec<Delayed>) = delayed
            .into_iter()
            .partition(|e| e.upkeep == upkeep && (!upkeep || (e.player == active && e.turn < turn)));
        self.w4cx.delayed = wait;
        for e in due {
            // "If you haven't cast it": it has to be there still (CR 603.4).
            let gone = !upkeep && self.w4cx_still(&[e.card], Zone::Exile).is_empty();
            if gone || self.has_left(e.player) {
                continue;
            }
            let n = OWN_TRIGGERS + self.w4cx.next_trigger;
            self.w4cx.next_trigger += 1;
            let ability = Ability::new(vec![], e.effects.to_vec());
            let (source, zcc) = e.source;
            self.trigger_snapshots.push((source, zcc, n, ability));
            self.w4cx_note(source, n, e.player, e.card);
            if let Some(t) = self.triggered.last_mut() {
                t.source_zcc = Some(zcc);
            }
        }
    }

    // ----- Permanents -----

    /// A permanent has just entered.
    pub(super) fn w4cx_entered(&mut self, id: ObjId) {
        let (_, zcc) = self.w4cx_id(id);
        if let Some(i) = self.w4cx.riders.iter().position(|e| *e == (id, zcc)) {
            self.w4cx.riders.remove(i);
            let o = self.obj_mut(id);
            o.granted = o.granted.with(Keywords::HASTE);
            o.sacrifice_at_end = true;
        }
    }

    /// "Can't be blocked by creatures with greater power."
    pub(super) fn w4cx_block_forbidden(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.w4cx_has(attacker) == W4cxHas::NotBlockedByGreaterPower
            && self.power(blocker) > self.power(attacker)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{Ability, CardDef, Color, Keywords};

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const ONE: usize = 2;
    const THREE: usize = 3;
    /// Mill X, then cast an instant or sorcery spell with mana value X or less from among them.
    const MILL: usize = 4;
    /// Cast any number of the cards exiled with it, with total mana value X or less.
    const TOTAL: usize = 5;

    fn game() -> Game {
        let lane = Effect::LaneW4cExilecast;
        let gain = |cost| {
            let gain = Effect::GainLife { who: Who::You, n: 1 };
            CardDef::spell("Gain", cost, true, Ability::new(vec![], vec![gain]))
        };
        let x_spell = |find, what| {
            let effects = vec![
                lane(W4cExilecastEffect::Find(find)),
                lane(W4cExilecastEffect::Offer(what)),
            ];
            CardDef::spell("X", "{X}{W}", false, Ability::new(vec![], effects))
        };
        let mill = W4cxOffer {
            max: W4cxMax::X,
            instant_or_sorcery: true,
            ..W4cxOffer::FREE
        };
        let total = W4cxOffer {
            max: W4cxMax::TotalX,
            any_number: true,
            ..W4cxOffer::FREE
        };
        let defs = vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, Keywords::NONE),
            gain("{W}"),
            gain("{2}{W}"),
            x_spell(W4cxFind::Mill(W4cxN::X), mill),
            x_spell(W4cxFind::ExiledWithSource, total),
        ];
        let mut g = Game::empty(Arc::new(defs), 1, 0);
        g.n_players = 2;
        g.auto_pass = false;
        for p in 0..2 {
            for _ in 0..8 {
                g.add_card(p, LAND, Zone::Battlefield);
                g.add_card(p, LAND, Zone::Library);
            }
        }
        g.start_turn(3, 0);
        while g.step != Step::Main1 || g.pending != Pending::Priority(0) {
            g.apply(Action::PassPriority).unwrap();
        }
        g
    }

    /// Casts it for X = 3 and resolves it, to the window it opens.
    fn window(g: &mut Game, c: ObjId) -> Vec<Action> {
        g.apply(Action::CastX(c, 3)).unwrap();
        while !matches!(g.pending, Pending::FreeCast(_)) {
            g.apply(Action::PassPriority).unwrap();
        }
        g.legal_actions()
    }

    /// Summons of Saruman's second half.
    #[test]
    fn one_milled_spell_of_mana_value_x_or_less() {
        let mut g = game();
        let deeper = g.add_card(0, ONE, Zone::Library);
        let bear = g.add_card(0, BEAR, Zone::Library);
        let one = g.add_card(0, ONE, Zone::Library);
        let three = g.add_card(0, THREE, Zone::Library);
        let c = g.add_card(0, MILL, Zone::Hand);
        let life = g.players[0].life;
        let legal = window(&mut g, c);
        assert!(legal.contains(&Action::Cast(one)) && legal.contains(&Action::Cast(three)));
        assert!(!legal.contains(&Action::Cast(bear)) && !legal.contains(&Action::Cast(deeper)));
        g.apply(Action::Cast(three)).unwrap();
        assert_eq!(g.pending, Pending::Priority(0), "one spell");
        while !g.items.is_empty() {
            g.apply(Action::PassPriority).unwrap();
        }
        assert_eq!(g.players[0].life, life + 1);
        assert_eq!(g.obj(one).zone, Zone::Graveyard);
    }

    /// Rod of Absorption's last ability.
    #[test]
    fn any_number_of_spells_with_total_mana_value_x_or_less() {
        for first_three in [false, true] {
            let mut g = game();
            let c = g.add_card(0, TOTAL, Zone::Hand);
            let on_stack = g.obj(c).zcc + 1;
            let mut cards = Vec::new();
            for def in [THREE, ONE, ONE] {
                let x = g.add_card(1, def, Zone::Exile);
                let zcc = g.obj(x).zcc;
                g.exiled_with.push((c, on_stack, x, zcc));
                cards.push(x);
            }
            let legal = window(&mut g, c);
            assert!(cards.iter().all(|&x| legal.contains(&Action::Cast(x))));
            if first_three {
                g.apply(Action::Cast(cards[0])).unwrap();
                assert_eq!(g.pending, Pending::Priority(0), "3 of 3 used");
                continue;
            }
            g.apply(Action::Cast(cards[1])).unwrap();
            let legal = g.legal_actions();
            assert!(!legal.contains(&Action::Cast(cards[0])), "1 + 3");
            assert!(legal.contains(&Action::Cast(cards[2])), "1 + 1");
            g.apply(Action::PassPriority).unwrap();
            assert_eq!(g.obj(cards[2]).zone, Zone::Exile);
        }
    }
}
