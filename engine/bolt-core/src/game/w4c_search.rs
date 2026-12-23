//! Push 4 core, lane "search": library searches the engine couldn't describe (CR 701.23), and
//! putting cards into a library in new ways (CR 701.24).
//!
//! **Searches** ([`W4cSearchEffect::Search`] with a [`W4cSearchSpec`]). Who searches, for what, for
//! how many and where the cards go, all worked out as the effect resolves. Every one of them is
//! asked as the engine's own `Decision::Search`, so whatever watches, limits or takes over a search
//! (Archivist of Oghma, Leonin Arbiter, Aven Mindcensor, Stranglehold, Opposition Agent, Panglacial
//! Wurm) sees it like any other, and `finish_search` shuffles once per search, found or not.
//! - Every search here is for a card with a stated quality, so its player may find fewer or none
//!   (CR 701.23b): `Action::No`.
//! - "Up to" none (X is 0) is still a search: it's asked with nothing to find.
//! - Cards that go on top, or partly onto the battlefield and partly into the hand, wait in the
//!   library (`SearchTo::LpPdHold`) until the shuffle is done, then are placed
//!   ([`W4cSearchEffect::PlaceFound`]).
//! - "If you search your library this way": [`Game::w4csearch_before_shuffle`], after the find and
//!   before the shuffle. It depends on the search being made, not on finding anything; a player who
//!   can't search (Stranglehold, an unpaid Leonin Arbiter) didn't.
//! - [`W4cSearchEffect::FromZones`]: "your graveyard, hand, and/or library". The player says whether
//!   the library is searched, and only then is it shuffled.
//!
//! **Placement**: Memory Lapse, Oblation, Elixir of Immortality, Portent and Lim-Dûl's Vault. A card
//! always goes to its owner's library (CR 400.3). Libraries are ordered with the engine's own
//! `Decision::ScryOrder` (top) and `Decision::BottomOrder` (bottom). A library is shuffled even if
//! the objects to be shuffled into it aren't there any more or go elsewhere (CR 701.24c, 701.24d).
//!
//! Every hook in the rest of the engine does nothing unless one of these pieces set its field of
//! [`W4cSearchState`], so games without these cards run exactly as before.

use super::*;

/// One search (CR 701.23). Used as a `&'static` constant, so `Effect` doesn't grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cSearchSpec {
    pub who: W4cSearchWho,
    pub what: W4cSearchWhat,
    pub count: W4cSearchCount,
    pub to: W4cSearchTo,
    /// "If you search your library this way, put this creature on the bottom of its owner's
    /// library, then shuffle." (Unlucky Cabbage Merchant)
    pub source_to_bottom: bool,
}

impl W4cSearchSpec {
    /// "Search your library for a [`what`] card, reveal it, put it into your hand, then shuffle."
    pub const fn one(what: W4cSearchWhat, to: SearchTo) -> W4cSearchSpec {
        W4cSearchSpec {
            who: W4cSearchWho::You,
            what,
            count: W4cSearchCount::UpTo(1),
            to: W4cSearchTo::Each(to),
            source_to_bottom: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSearchWho {
    You,
    /// Each player searches their own library, in turn order from the active player (CR 101.4).
    EachPlayer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSearchWhat {
    Card(SearchFor),
    /// "A card with mana value less than or equal to your devotion to [these colors, WUBRG]" (CR
    /// 700.5), counted on resolution.
    ManaValueAtMostDevotion([bool; 5]),
}

/// How many cards may be found, counted on resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSearchCount {
    UpTo(u8),
    AnyNumber,
    /// "Up to that many": the trigger's amount.
    Amount,
    /// The number of players who control more lands than you (Oreskos Explorer).
    PlayersWithMoreLands,
    /// Spell mastery: `mastery` with two or more instant and/or sorcery cards in your graveyard,
    /// else `usual`.
    SpellMastery {
        usual: u8,
        mastery: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSearchTo {
    Each(SearchTo),
    /// One onto the battlefield (the player's choice), the rest into the hand.
    OneThenHand {
        tapped: bool,
    },
    /// "Then shuffle and put those cards on top in any order."
    TopInAnyOrder,
}

/// `Effect::LaneW4cSearch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSearchEffect {
    Search(&'static W4cSearchSpec),
    /// One player's part of an `EachPlayer` search (queued by `Search`).
    SeatSearches {
        seat: u8,
        spec: &'static W4cSearchSpec,
    },
    /// After the shuffle, where the found cards go (queued by `Search`).
    PlaceFound {
        seat: u8,
        spec: &'static W4cSearchSpec,
    },
    /// The found cards not put onto the battlefield go into the hand (queued by `PlaceFound`).
    RestToHand,
    /// "Search your graveyard, hand, and/or library for a card named [one of these] and put it onto
    /// the battlefield. If you search your library this way, shuffle."
    FromZones(&'static [&'static str]),
    /// "Counter target spell. If that spell is countered this way, put it on top of its owner's
    /// library instead of into that player's graveyard."
    CounterToTopOfLibrary(u8),
    /// "The owner of [the permanent in `slot`] shuffles it into their library, then draws `draw`
    /// cards."
    OwnerShufflesInThenDraws {
        slot: u8,
        draw: u8,
    },
    /// "Shuffle this artifact and your graveyard into their owner's library."
    ShuffleSourceAndGraveyardIn,
    /// "Look at the top `n` cards of [the player in `slot`]'s library, then put them back in any
    /// order." You look and choose; nobody else sees them.
    LookAtTopReorder {
        slot: u8,
        n: u8,
    },
    /// "You may have [the player in `slot`] shuffle."
    MayHaveShuffle(u8),
    /// "... at the beginning of the next turn's upkeep": the source's trigger number `trigger`, as
    /// a delayed triggered ability (CR 603.7) in whichever player's turn comes next.
    AtNextTurnsUpkeep {
        trigger: usize,
    },
    /// "Look at the top `n` cards of your library. As many times as you choose, you may pay `life`
    /// life, put those cards on the bottom of your library in any order, then look at the top `n`
    /// cards of your library. Then shuffle and put the last cards you looked at this way on top in
    /// any order."
    LookPayLifeRepeat {
        n: u8,
        life: u8,
    },
}

/// What `Decision::LaneW4cSearch` asks.
#[derive(Clone, Debug, PartialEq)]
pub enum W4cSearchAsk {
    /// `FromZones`: `Yes` searches the library too, `No` only the graveyard and hand.
    LibraryToo { names: &'static [&'static str] },
    /// `FromZones`: `Pick` the card to put onto the battlefield, or `No` to find nothing.
    Find { names: &'static [&'static str] },
    /// `LookPayLifeRepeat`: `Yes` pays `life` life, puts `cards` (the ones being looked at, top
    /// first) on the bottom and looks at the next `n`; `No` stops, and keeps them.
    PayLifeLookAgain { cards: Vec<ObjId>, n: u8, life: u8 },
    /// `MayHaveShuffle`: `Yes` has `player` shuffle.
    MayHaveShuffle { player: PlayerId },
}

/// "If you search your library this way", for the search being asked.
#[derive(Clone, Copy, Debug)]
pub struct W4cSearchPlan {
    pub key: lp_pd::SearchKey,
    pub source: ObjId,
    pub zcc: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct W4cSearchState {
    /// Set as a search with `source_to_bottom` is asked, taken as it ends.
    pub plan: Option<W4cSearchPlan>,
    /// A card with `When::W4cSearchYouAttackWithPowerAtLeast` has been in this game.
    pub attack_watch: bool,
    /// Someone has ordered cards of another player's library (`LookAtTopReorder`).
    pub orders_theirs: bool,
    /// (source, trigger number, controller, turn): delayed until the next turn's upkeep.
    pub next_turn_upkeep: Vec<(ObjId, usize, PlayerId, u32)>,
}

impl Game {
    /// The library cards `viewer` is looking at while `W4cSearchAsk::PayLifeLookAgain` asks them, the
    /// top one first. Nobody else may see them, so for every other player there are none. A view of
    /// the game takes them from here, never from the decision.
    pub fn w4csearch_looked_at(&self, viewer: PlayerId) -> &[ObjId] {
        match (&self.pending, &self.decision) {
            (Pending::Decide(p), Some(Decision::LaneW4cSearch { ask, .. })) if *p == viewer => {
                match ask.as_ref() {
                    W4cSearchAsk::PayLifeLookAgain { cards, .. } => cards,
                    _ => &[],
                }
            }
            _ => &[],
        }
    }

    /// The library cards `viewer` has already put in order while `Decision::ScryOrder` asks them for
    /// the next one (Portent).
    pub(super) fn w4csearch_ordered(&self, viewer: PlayerId) -> &[ObjId] {
        match (&self.pending, &self.decision) {
            (Pending::Decide(p), Some(Decision::ScryOrder { placed, .. })) if *p == viewer => placed,
            _ => &[],
        }
    }

    pub(super) fn w4csearch_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSearchEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            W4cSearchEffect::Search(spec) => match spec.who {
                W4cSearchWho::You => self.w4csearch_start(item, p, spec),
                W4cSearchWho::EachPlayer => {
                    let seats: Vec<PlayerId> = self.apnap().collect();
                    for q in seats.into_iter().rev() {
                        self.w4csearch_next(W4cSearchEffect::SeatSearches { seat: q as u8, spec });
                    }
                }
            },
            W4cSearchEffect::SeatSearches { seat, spec } => {
                let q = seat as PlayerId;
                if !self.has_left(q) {
                    self.w4csearch_start(item, q, spec);
                }
            }
            W4cSearchEffect::PlaceFound { seat, spec } => self.w4csearch_place(seat as PlayerId, spec),
            W4cSearchEffect::RestToHand => {
                for c in self.w4csearch_take_held() {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cSearchEffect::FromZones(names) => {
                self.w4csearch_ask(p, false, W4cSearchAsk::LibraryToo { names });
            }
            W4cSearchEffect::CounterToTopOfLibrary(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.w4csearch_counter_to_top(p, id);
                }
            }
            W4cSearchEffect::OwnerShufflesInThenDraws { slot, draw } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    // Its owner, whoever controls it. A token goes nowhere, a commander to the
                    // command zone: the owner still shuffles (CR 701.24c) and draws.
                    let owner = self.obj(id).owner;
                    self.move_to(id, Zone::Library);
                    self.shuffle_library(owner);
                    self.draws_with_dredge(vec![(owner, u32::from(draw))], false);
                }
            }
            W4cSearchEffect::ShuffleSourceAndGraveyardIn => {
                let owner = self.obj(src).owner;
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.move_to(src, Zone::Library);
                }
                for c in self.players[p].graveyard.clone() {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
                if owner != p && !self.has_left(owner) {
                    self.shuffle_library(owner);
                }
            }
            W4cSearchEffect::LookAtTopReorder { slot, n } => {
                if let Some(q) = Game::w4csearch_slot_player(item, legal, slot) {
                    let kept = self.w4csearch_top(q, n);
                    if !kept.is_empty() {
                        self.w4csearch.orders_theirs |= q != p;
                        let placed = Vec::new();
                        self.ask(p, Decision::ScryOrder { kept, placed });
                    }
                }
            }
            W4cSearchEffect::MayHaveShuffle(slot) => {
                if let Some(player) = Game::w4csearch_slot_player(item, legal, slot) {
                    self.w4csearch_ask(p, false, W4cSearchAsk::MayHaveShuffle { player });
                }
            }
            W4cSearchEffect::AtNextTurnsUpkeep { trigger } => {
                let entry = (src, trigger, p, self.turn);
                self.w4csearch.next_turn_upkeep.push(entry);
            }
            W4cSearchEffect::LookPayLifeRepeat { n, life } => {
                let cards = self.w4csearch_top(p, n);
                // CR 119.4, 119.8: only a player who can pay the life may choose to.
                let can_pay = self.players[p].life >= i32::from(life) && !self.life_locked(p);
                if can_pay && !cards.is_empty() {
                    self.w4csearch_ask(p, false, W4cSearchAsk::PayLifeLookAgain { cards, n, life });
                } else {
                    self.shuffle_library(p);
                    self.w4csearch_top_in_any_order(p, cards);
                }
            }
        }
    }

    /// `e` is the next effect of what's resolving.
    fn w4csearch_next(&mut self, e: W4cSearchEffect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW4cSearch(e));
        }
    }

    fn w4csearch_ask(&mut self, p: PlayerId, library: bool, ask: W4cSearchAsk) {
        let ask = Box::new(ask);
        self.ask(p, Decision::LaneW4cSearch { library, ask });
    }

    fn w4csearch_slot_player(item: &StackItem, legal: &[bool], slot: u8) -> Option<PlayerId> {
        match item.targets.get(slot as usize) {
            Some(&Chosen::Player(q)) if legal.get(slot as usize) == Some(&true) => Some(q),
            _ => None,
        }
    }

    /// The top `n` cards of `p`'s library, the top one first.
    fn w4csearch_top(&self, p: PlayerId, n: u8) -> Vec<ObjId> {
        let lib = &self.players[p].library;
        lib.iter().rev().take(n as usize).copied().collect()
    }

    // ---- Searches ----

    /// `p` starts the search `spec` describes.
    fn w4csearch_start(&mut self, item: &StackItem, p: PlayerId, spec: &'static W4cSearchSpec) {
        let what = match spec.what {
            W4cSearchWhat::Card(what) => what,
            W4cSearchWhat::ManaValueAtMostDevotion(colors) => {
                SearchFor::ManaValueAtMost(self.devotion(p, colors))
            }
        };
        let n = self.w4csearch_count(item, p, spec.count);
        let to = match spec.to {
            W4cSearchTo::Each(to) => to,
            W4cSearchTo::OneThenHand { .. } | W4cSearchTo::TopInAnyOrder => {
                self.lppd.held.clear();
                self.w4csearch_next(W4cSearchEffect::PlaceFound { seat: p as u8, spec });
                SearchTo::LpPdHold
            }
        };
        self.w4csearch.plan = spec.source_to_bottom.then(|| W4cSearchPlan {
            key: self.lppd_search_key(p),
            source: item.source,
            zcc: item.source_zcc,
        });
        // Up to none: the library is still searched and shuffled.
        let (what, left) = if n == 0 {
            (SearchFor::Named(&[]), 1)
        } else {
            (what, n)
        };
        self.ask(p, Decision::Search { what, to, left });
    }

    fn w4csearch_count(&self, item: &StackItem, p: PlayerId, count: W4cSearchCount) -> u8 {
        match count {
            W4cSearchCount::UpTo(n) => n,
            W4cSearchCount::AnyNumber => u8::MAX,
            W4cSearchCount::Amount => item.amount.clamp(0, i32::from(u8::MAX)) as u8,
            W4cSearchCount::PlayersWithMoreLands => {
                let lands = |q: PlayerId| self.permanents(q).filter(|&x| self.types_of(x).land).count();
                let mine = lands(p);
                self.opponents(p).filter(|&q| lands(q) > mine).count() as u8
            }
            W4cSearchCount::SpellMastery { usual, mastery } => {
                let spells = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.instant || self.def_of(c).types.sorcery)
                    .count();
                if spells >= 2 {
                    mastery
                } else {
                    usual
                }
            }
        }
    }

    /// Whether the search `p` was just asked for was made: not one they couldn't make
    /// (Stranglehold) or didn't pay for (Leonin Arbiter).
    fn w4csearch_searched(&self, p: PlayerId) -> bool {
        self.lppd.arbiter_refused != Some(self.lppd_search_key(p))
    }

    /// `finish_search`, just before `p` shuffles: Unlucky Cabbage Merchant's "if you search your
    /// library this way".
    #[cold]
    pub(super) fn w4csearch_before_shuffle(&mut self, p: PlayerId) {
        let Some(plan) = self.w4csearch.plan.take() else {
            return;
        };
        if plan.key != self.lppd_search_key(p) || !self.w4csearch_searched(p) {
            return;
        }
        let o = self.obj(plan.source);
        if o.zone != Zone::Battlefield || plan.zcc.is_some_and(|z| z != o.zcc) {
            return; // it left: a new object (CR 400.7)
        }
        let owner = o.owner;
        self.move_to(plan.source, Zone::Library);
        let lib = &mut self.players[owner].library;
        if let Some(pos) = lib.iter().position(|&x| x == plan.source) {
            let card = lib.remove(pos);
            lib.insert(0, card); // the bottom is the start
        }
    }

    /// The cards the last search found and left in the library.
    fn w4csearch_take_held(&mut self) -> Vec<ObjId> {
        let mut cards = std::mem::take(&mut self.lppd.held);
        cards.retain(|&c| self.obj(c).zone == Zone::Library);
        cards
    }

    fn w4csearch_place(&mut self, p: PlayerId, spec: &'static W4cSearchSpec) {
        let found = self.w4csearch_take_held();
        match spec.to {
            W4cSearchTo::Each(_) => {} // put there as each was found
            W4cSearchTo::TopInAnyOrder => self.w4csearch_top_in_any_order(p, found),
            W4cSearchTo::OneThenHand { tapped } => {
                let Some(&first) = found.first() else {
                    return;
                };
                self.w4csearch_next(W4cSearchEffect::RestToHand);
                self.lppd.held = found.clone();
                // Which one matters only if they aren't all the same card.
                let name = |c: ObjId| self.def_of(c).name.as_str();
                if found.iter().any(|&c| name(c) != name(first)) {
                    self.lppa.pick_one_tapped = tapped;
                    let to_hand = false;
                    self.ask(
                        p,
                        Decision::PickOneOf {
                            cards: found,
                            to_hand,
                        },
                    );
                } else {
                    self.move_to(first, Zone::Battlefield);
                    if tapped && self.obj(first).zone == Zone::Battlefield {
                        self.obj_mut(first).tapped = true;
                    }
                }
            }
        }
    }

    /// Put `cards`, which are in `p`'s library, on top of it in the order `p` chooses.
    fn w4csearch_top_in_any_order(&mut self, p: PlayerId, cards: Vec<ObjId>) {
        let lib = &mut self.players[p].library;
        lib.retain(|x| !cards.contains(x));
        lib.extend(cards.iter().rev()); // the top is the end
        if cards.len() > 1 {
            let placed = Vec::new();
            self.ask(p, Decision::ScryOrder { kept: cards, placed });
        }
    }

    // ---- Decisions ----

    pub(super) fn w4csearch_answers(&self, p: PlayerId, library: bool, ask: &W4cSearchAsk) -> Vec<Action> {
        match ask {
            W4cSearchAsk::LibraryToo { .. }
            | W4cSearchAsk::PayLifeLookAgain { .. }
            | W4cSearchAsk::MayHaveShuffle { .. } => vec![Action::Yes, Action::No],
            W4cSearchAsk::Find { names } => {
                let me = &self.players[p];
                let library: &[ObjId] = if library { &me.library } else { &[] };
                let mut v: Vec<Action> = me
                    .graveyard
                    .iter()
                    .chain(&me.hand)
                    .chain(library)
                    .copied()
                    .filter(|&c| names.contains(&self.def_of(c).name.as_str()))
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
        }
    }

    pub(super) fn w4csearch_decide(&mut self, p: PlayerId, library: bool, ask: W4cSearchAsk, a: Action) {
        let yes = a == Action::Yes;
        match ask {
            W4cSearchAsk::LibraryToo { names } => {
                let ask = W4cSearchAsk::Find { names };
                // Nothing to find outside the library, and it isn't searched: nothing to ask.
                if yes || self.w4csearch_answers(p, false, &ask).len() > 1 {
                    self.w4csearch_ask(p, yes, ask);
                }
            }
            W4cSearchAsk::Find { .. } => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Battlefield);
                }
                if library && self.w4csearch_searched(p) {
                    self.finish_search(p, SearchTo::Hand, None); // its watchers, and the shuffle
                }
            }
            W4cSearchAsk::PayLifeLookAgain { cards, n, life } => {
                if yes {
                    self.pay_life(p, i32::from(life));
                    self.w4csearch_next(W4cSearchEffect::LookPayLifeRepeat { n, life });
                    self.bottom_in_order(p, cards);
                } else {
                    self.shuffle_library(p);
                    self.w4csearch_top_in_any_order(p, cards);
                }
            }
            W4cSearchAsk::MayHaveShuffle { player } => {
                if yes {
                    self.shuffle_library(player);
                }
            }
        }
    }

    /// `Decision::ScryOrder` answered with a card of another player's library (Portent): the same
    /// order, in the library the cards are in. False if it isn't that.
    #[cold]
    pub(super) fn w4csearch_order_theirs(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        let (Decision::ScryOrder { kept, placed }, Action::Pick(c)) = (d, a) else {
            return false;
        };
        let owner = self.obj(c).owner;
        if owner == p {
            return false;
        }
        let (mut kept, mut placed) = (kept.clone(), placed.clone());
        kept.retain(|&x| x != c);
        placed.push(c);
        if kept.len() > 1 {
            self.ask(p, Decision::ScryOrder { kept, placed });
        } else {
            placed.extend(kept);
            // `placed` runs from the top down; the library's top is its end.
            let lib = &mut self.players[owner].library;
            placed.retain(|x| lib.contains(x));
            lib.retain(|x| !placed.contains(x));
            lib.extend(placed.iter().rev());
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
        true
    }

    // ---- Placement ----

    /// Memory Lapse, cast by `p`, on the spell `id`.
    fn w4csearch_counter_to_top(&mut self, p: PlayerId, id: ObjId) {
        let Some(i) = self.targeted_item(id) else {
            return;
        };
        // "Can't be countered", Spider-Punk included: it stays on the stack.
        if self.uncounterable(id) {
            return;
        }
        if self.items[i].kind != StackKind::Spell {
            self.counter_from(id); // a copy ceases to exist (CR 707.10a)
            return;
        }
        let removed = self.items.remove(i);
        self.events.push(Event::Fizzled { source: id });
        // The Great Work and others: cast from a graveyard for its mana cost, and exiled all the same.
        if self.take_any_graveyard_cast(id) || removed.flashback {
            self.leave_stack(id, true); // exiled instead of going anywhere else (CR 702.34a)
        } else {
            self.put_on_top(id);
        }
        if !self.lppa.watch.is_empty() {
            self.lppa_countered(p); // Baral (game/lp_pa.rs)
        }
    }

    // ---- Triggers ----

    /// `note_def_gates`: a card with this lane's attack trigger.
    pub(super) fn w4csearch_note_def(&mut self, def: usize) {
        self.w4csearch.attack_watch |= self.defs[def]
            .triggers
            .iter()
            .any(|t| matches!(t.when, When::W4cSearchYouAttackWithPowerAtLeast(_)));
    }

    /// Attackers were declared: "whenever one or more creatures you control with power N or greater
    /// attack", once, with how many as the amount.
    #[cold]
    pub(super) fn w4csearch_attacked(&mut self) {
        let p = self.active;
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if let When::W4cSearchYouAttackWithPowerAtLeast(least) = w {
                    let count = attackers
                        .iter()
                        .filter(|&&a| self.obj(a).controller == p && self.power(a) >= least)
                        .count();
                    if count > 0 {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            amount: count as i32,
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// An upkeep begins: the delayed triggers of an earlier turn ("the next turn's upkeep").
    #[cold]
    pub(super) fn w4csearch_upkeep(&mut self) {
        let turn = self.turn;
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4csearch.next_turn_upkeep)
            .into_iter()
            .partition(|e| e.3 < turn);
        self.w4csearch.next_turn_upkeep = wait;
        for (src, n, p, _) in due {
            if !self.has_left(p) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(src, p)
                });
            }
        }
    }
}
