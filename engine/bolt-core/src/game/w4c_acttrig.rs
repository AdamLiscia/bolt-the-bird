//! Push 4 core, lane acttrig: triggers on what players do (surveil, scry, search or shuffle a
//! library, get energy), on a creature evolving, and exert as a creature attacks.
//!
//! Each action is reported from one function here, called wherever the engine does it, so every way
//! of doing it counts:
//! - **Surveil** (CR 701.25), [`Game::w4cacttrig_surveiled`]: `Effect::Surveil`. "For the first time
//!   each turn" counts the player's own surveils this turn, seen by the watching permanent or not. A
//!   surveil with an empty library is one; surveil 0 isn't.
//! - **Scry** (CR 701.22), [`Game::w4cacttrig_scried`]: `Effect::Scry`, `Effect::ScryXTargetPlayer`
//!   and `Game::scry_now`, with the number of cards looked at.
//! - **Search** (CR 701.23), [`Game::w4cacttrig_searching`]: a player searching their own library.
//!   `Game::ask` reports every library-search decision; `finish_search` and the searches that can
//!   finish without asking report themselves. One resolution's search is one event until that
//!   library is shuffled. A player who can't search (Stranglehold, an unpaid Leonin Arbiter) didn't.
//! - **Shuffle** (CR 701.24), [`Game::w4cacttrig_shuffled_own`], when the player who shuffles also
//!   controls the ability that caused it. `Game::shuffle_library` is only ever called by the spell or
//!   ability resolving, so that one's controller; a spell that shuffles itself in once resolved, its
//!   controller. "If this would be put into a graveyard, shuffle it into its owner's library
//!   instead" (Blightsteel Colossus, `Game::move_to`) is the card's own ability, whoever's spell put
//!   it there: its controller as it moved, or its owner where cards have no controller.
//! - **Energy** (CR 107.14), [`Game::w4cacttrig_energy`]: once for each time a player gets one or
//!   more.
//! - **Explore** (CR 701.44), [`Game::w4cacttrig_explores`]: `Effect::Explore`, with whether the
//!   top card is a land, a nonland card or missing.
//! - **Mill** (CR 701.17), [`Game::w4cacttrig_milled`]: `Game::mill`, once for each nonland card. A
//!   surveil, or an explored card put into the graveyard, isn't milled.
//! - **Discard** (CR 701.9), [`Game::w4cacttrig_discarded`]: `Game::move_to`, the first time each turn
//!   a player discards nonland cards, seen by the watching permanent or not.
//! - **Evolve** (CR 702.100): [`W4cActtrigWhen::Evolve`] compares the creatures as one enters,
//!   [`W4cActtrigEffect::EvolveCounter`] again as it resolves, with last known values. A creature
//!   "evolves" only if that put a counter on it.
//! - **Exert** (CR 701.43): a card with a [`W4cActtrigWhen::Exerted`] trigger ("You may exert this
//!   creature as it attacks. When you do, ...") is offered once attackers are declared, before
//!   anyone gets priority. It doesn't untap during the next untap step of the player who exerted it,
//!   whoever controls it by then.
//!
//! "You draw cards from the bottom of your library" (River Song): [`Game::w4cacttrig_before_draw`],
//! in the one place a card is drawn.
//!
//! # Caps
//! - "Search your library and/or graveyard" (Finale of Devastation, Invasion of Ikoria) counts as
//!   searching the library even if the player only wants the graveyard: the engine always searches
//!   the library and shuffles. River Song then triggers when it shouldn't.
//! - Leonin Arbiter: a search that would find nothing can finish without asking, and then the {2}
//!   isn't offered, so an unpaid search there still counts. River Song then triggers when it
//!   shouldn't. (Offered and refused, it doesn't count.)
//! - "You may search" asked as one question with what to find (Remembrance, Light-Paws, Sovereigns of
//!   Lost Alara) counts even if the answer is to find nothing, since declining to search and failing
//!   to find are the same answer. River Song triggers for the player who declined.
//! - A creature that left before it would explore doesn't (`Effect::Explore` needs it there), so
//!   Merfolk Cave-Diver and Nicanzil don't trigger, though by their rulings it still explores.
//!
//! Every hook does nothing unless a card with one of these pieces is in the game
//! ([`W4cActtrigState::on`]), so every other game runs exactly as before.
//!
//! # Merging lane bugs5 (delete this section once done)
//! Written from reading core-w4-bugs5 at 04a317fb, neither side compiled. Its `w4b5_searches`
//! (game/w4c_bugs5.rs) is the one place that knows a player really searched their own library.
//! - Add there, after its `fire_opponents_of`: `if self.w4cacttrig.on { self.fire_opponents_of(p,
//!   When::W4cActtrig(W4cActtrigWhen::OpponentScriesSurveilsOrSearches), None); }`.
//! - Where the two conflict over a search (`ask`, `finish_search`, the searches with nothing to ask,
//!   the two "library and/or graveyard" effects), take bugs5's side whole.
//! - Delete `w4cacttrig_searching`, all its calls, `W4cActtrigState::searching` with the lines that
//!   clear it, and this lane's `if` in `lppd_searching`. The calls in d3.rs, grow5.rs, grow13.rs,
//!   lp_g.rs and lp_h.rs merge without a conflict: left in, those searches trigger River Song twice.
//! - Keep `w4cacttrig_shuffled` at the end of `shuffle_library`, after bugs5's early return: a
//!   declined search doesn't shuffle, so Widespread Panic doesn't trigger.
//! - Not a search, but it conflicts too: `Effect::Evolve`. Take bugs5's `w4b5_evolve`, and call
//!   `w4cacttrig_evolved(src)` in it if the counters went up, or "evolves" is never seen there.
//! - Caps: the first goes (the player says if the library is searched). The third goes for the cards
//!   in bugs5's `MAY_SEARCH`. The second turns around: an unpaid search with nothing to find doesn't
//!   count, but the {2} still isn't offered, so River Song can miss one the player would have paid for.
//! - Tests (bolt-cards/tests/w4_c_acttrig.rs): with nothing to find, Sovereigns of Lost Alara,
//!   Remembrance and Doubling Chant now offer `No` (decline) before `Yes` (search), so
//!   `searches_once` must answer `Yes` there to keep its one trigger. Add: `No` gives no trigger and
//!   no shuffle, and the same for Finale of Devastation with only the graveyard searched.

use super::*;

/// Lane acttrig's triggers ([`When::W4cActtrig`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cActtrigWhen {
    /// "Whenever you scry"; the amount is how many cards were looked at.
    YouScry,
    /// "Whenever you surveil".
    YouSurveil,
    /// "Whenever you surveil for the first time each turn".
    YouSurveilFirstTimeEachTurn,
    /// "Whenever an opponent scries, surveils, or searches their library" ("that player").
    OpponentScriesSurveilsOrSearches,
    /// "Whenever a spell or ability causes its controller to shuffle their library", any player's;
    /// `about` is that player. A replacement effect's ability counts too (Blightsteel Colossus).
    ShufflesOwnLibrary,
    /// "Whenever you get one or more {E} during your turn".
    YouGetEnergyOnYourTurn,
    /// Evolve (CR 702.100a): another creature you control entered with greater power or toughness.
    /// That creature is `StackItem::extra`.
    Evolve,
    /// "Whenever this creature evolves" (CR 702.100b).
    Evolves,
    /// "You may exert this creature as it attacks. When you do" (CR 701.43d).
    Exerted,
    /// "Whenever a creature you control explores".
    YourCreatureExplores,
    /// "Whenever a creature you control explores a land card".
    YourCreatureExploresLand,
    /// "Whenever a creature you control explores a nonland card".
    YourCreatureExploresNonland,
    /// "Whenever a player mills a nonland card", once for each.
    PlayerMillsNonlandCard,
    /// "Whenever you discard one or more nonland cards for the first time each turn".
    YouDiscardNonlandFirstTimeEachTurn,
}

/// Lane acttrig's effects ([`Effect::LaneW4cActtrig`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cActtrigEffect {
    /// Evolve's effect, for the creature in `StackItem::extra`.
    EvolveCounter,
    /// "Create a token that's a copy of [the source]", as it last was if it left the battlefield
    /// since it triggered [`W4cActtrigWhen::Evolves`] or [`W4cActtrigWhen::YouSurveil`].
    CopySource,
    /// "[The source] deals damage to that player equal to its power."
    PowerDamageToThatPlayer,
    /// "That player puts a card from their hand on top of their library", a card of their choice.
    ThatPlayerPutsHandCardOnTop,
    /// The source gets +N/+N until end of turn, N the trigger's amount.
    PumpSelfPerAmount,
    /// "Return [the card in this slot] to the battlefield with a finality counter on it", under your
    /// control.
    ReturnWithFinality(u8),
    /// "When you do", after paying one or more {E}: this trigger of the source's triggers now, its
    /// amount the energy paid.
    ReflexiveEnergyPaid(u8),
    /// The source deals damage equal to the trigger's amount to each other creature.
    AmountDamageToEachOtherCreature,
}

/// Lane acttrig's static text on a card ([`crate::card::LpPbExt::w4c_acttrig`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cActtrigExt {
    /// "You draw cards from the bottom of your library rather than the top."
    pub draws_from_bottom: bool,
    /// "As long as this creature has N or more +1/+1 counters on it, it can attack as though it
    /// didn't have defender."
    pub ignores_defender_with_counters: Option<u8>,
}

/// What lane acttrig asks ([`Decision::LaneW4cActtrig`]).
#[derive(Clone, Debug, PartialEq)]
pub enum W4cActtrigAsk {
    /// Attackers are declared: `Pick` one of these to exert, or `No` to exert no more.
    Exert { left: Vec<ObjId> },
}

/// Lane acttrig's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cActtrigState {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// The turn each player last surveiled.
    surveiled: [u32; MAX_SEATS],
    /// The search going on: its player, the turn and the source of the spell or ability resolving.
    searching: Option<(PlayerId, u32, Option<ObjId>)>,
    /// Exerted permanents: each with its zone-change count and the player whose next untap step it
    /// doesn't untap in.
    exerted: Vec<(ObjId, u32, PlayerId)>,
    /// This turn's evolve triggers: the creature with evolve, the one that entered and its
    /// zone-change count, the turn.
    entered: Vec<(ObjId, ObjId, u32, u32)>,
    /// The definition each creature had as it evolved, or its "whenever you surveil" ability
    /// triggered, and the turn.
    evolved: Vec<(ObjId, usize, u32)>,
    /// The turn each player last discarded a nonland card.
    discarded: [u32; MAX_SEATS],
    /// A nonland card was explored: `Effect::Mill`, if next, puts it into the graveyard. Once
    /// `Effect::Explore` moves the card itself, drop this, or it would hide a real mill later in the
    /// same resolution.
    explored: bool,
}

const fn when(w: W4cActtrigWhen) -> When {
    When::W4cActtrig(w)
}

impl Game {
    /// Turns the lane's hooks on once a card using it is in the game, on any face.
    pub(super) fn w4cacttrig_note_def(&mut self, def: usize) {
        if self.w4cacttrig.on {
            return;
        }
        let d = &self.defs[def];
        self.w4cacttrig.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w4c_acttrig != W4cActtrigExt::default()
                || f.triggers.iter().any(|t| matches!(t.when, When::W4cActtrig(_)))
        });
    }

    // ---- surveil and scry ----

    /// `p` surveils one or more (CR 701.25). Its triggers wait until the process is complete.
    pub(super) fn w4cacttrig_surveiled(&mut self, p: PlayerId) {
        let first = self.w4cacttrig.surveiled[p] != self.turn;
        self.w4cacttrig.surveiled[p] = self.turn;
        let before = self.triggered.len();
        self.fire(p, when(W4cActtrigWhen::YouSurveil), None);
        for i in before..self.triggered.len() {
            self.w4cacttrig_note_copiable(self.triggered[i].source); // Copy Catchers
        }
        if first {
            self.fire(p, when(W4cActtrigWhen::YouSurveilFirstTimeEachTurn), None);
        }
        let theirs = when(W4cActtrigWhen::OpponentScriesSurveilsOrSearches);
        self.fire_opponents_of(p, theirs, None);
    }

    /// `p` scries one or more, looking at `looked` cards (CR 701.22).
    pub(super) fn w4cacttrig_scried(&mut self, p: PlayerId, looked: usize) {
        let before = self.triggered.len();
        self.fire(p, when(W4cActtrigWhen::YouScry), None);
        for t in &mut self.triggered[before..] {
            t.amount = looked as i32;
        }
        let theirs = when(W4cActtrigWhen::OpponentScriesSurveilsOrSearches);
        self.fire_opponents_of(p, theirs, None);
    }

    // ---- searching and shuffling ----

    /// `p` searches their own library. The same search asked again, or finishing, isn't another one.
    pub(super) fn w4cacttrig_searching(&mut self, p: PlayerId) {
        if self.lppd.arbiter_refused == Some(self.lppd_search_key(p)) {
            return; // they can't search (Stranglehold, Leonin Arbiter): nothing was searched
        }
        let barred = self.opponents(p).any(|q| {
            self.permanents(q)
                .any(|x| self.def_of(x).gr_pc.opponents_cant_search && !self.lost_abilities(x))
        });
        if barred {
            return; // Stranglehold again: a search that finished without asking
        }
        let source = self.resolving.as_ref().map(|r| r.item.source);
        let search = Some((p, self.turn, source));
        if self.w4cacttrig.searching == search {
            return;
        }
        self.w4cacttrig.searching = search;
        let theirs = when(W4cActtrigWhen::OpponentScriesSurveilsOrSearches);
        self.fire_opponents_of(p, theirs, None);
    }

    /// A spell or ability starts to resolve: any search it does is a new one, also by the same source.
    pub(super) fn w4cacttrig_resolving(&mut self) {
        self.w4cacttrig.searching = None;
        self.w4cacttrig.explored = false;
    }

    /// `p`'s library was just shuffled by the spell or ability resolving.
    pub(super) fn w4cacttrig_shuffled(&mut self, p: PlayerId) {
        if self.w4cacttrig.searching.is_some_and(|s| s.0 == p) {
            self.w4cacttrig.searching = None;
        }
        if self.resolving.as_ref().is_some_and(|r| r.item.controller == p) {
            self.w4cacttrig_shuffled_own(p);
        }
    }

    /// A spell or ability `p` controls caused `p` to shuffle their library.
    pub(super) fn w4cacttrig_shuffled_own(&mut self, p: PlayerId) {
        let before = self.triggered.len();
        for q in self.seats() {
            self.fire(q, when(W4cActtrigWhen::ShufflesOwnLibrary), None);
        }
        for t in &mut self.triggered[before..] {
            t.about = Some(p);
        }
    }

    // ---- energy ----

    /// `p` got `n` energy counters at once.
    pub(super) fn w4cacttrig_energy(&mut self, p: PlayerId, n: i32) {
        if n > 0 && self.active == p {
            self.fire(p, when(W4cActtrigWhen::YouGetEnergyOnYourTurn), None);
        }
    }

    // ---- evolve ----

    /// Whether `stats` beat `id`'s power or toughness (CR 702.100a: power to power, toughness to
    /// toughness).
    fn w4cacttrig_outgrows(&self, stats: (i32, i32), id: ObjId) -> bool {
        stats.0 > self.power(id) || stats.1 > self.toughness(id)
    }

    /// The creature `id` just entered: its controller's other creatures with evolve that it outgrows.
    pub(super) fn w4cacttrig_creature_entered(&mut self, id: ObjId) {
        let evolve = when(W4cActtrigWhen::Evolve);
        let stats = (self.power(id), self.toughness(id));
        let p = self.obj(id).controller;
        let hit: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| x != id && self.def_of(x).triggers.iter().any(|t| t.when == evolve))
            .filter(|&x| self.w4cacttrig_outgrows(stats, x))
            .collect();
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.w4cacttrig.entered.retain(|e| e.3 == turn);
        for x in hit {
            let before = self.triggered.len();
            self.fire_source(x, evolve);
            for t in &mut self.triggered[before..] {
                t.extra = Some(id);
            }
            self.w4cacttrig.entered.push((x, id, zcc, turn));
        }
    }

    /// Evolve put one or more +1/+1 counters on `id` (CR 702.100b).
    pub(super) fn w4cacttrig_evolved(&mut self, id: ObjId) {
        self.w4cacttrig_note_copiable(id);
        self.fire_source(id, when(W4cActtrigWhen::Evolves));
    }

    /// `id`'s copiable values now, for [`W4cActtrigEffect::CopySource`] once it has left.
    fn w4cacttrig_note_copiable(&mut self, id: ObjId) {
        let (def, turn) = (self.obj(id).def, self.turn);
        self.w4cacttrig.evolved.retain(|e| e.2 == turn);
        self.w4cacttrig.evolved.push((id, def, turn));
    }

    // ---- explore, mill, discard ----

    /// A permanent `p` controls explores: `p` reveals the top card of their library, if any. Its
    /// triggers wait until the process is complete (CR 701.44).
    pub(super) fn w4cacttrig_explores(&mut self, p: PlayerId) {
        let land = self.players[p].library.last().map(|&c| self.def_of(c).types.land);
        self.fire(p, when(W4cActtrigWhen::YourCreatureExplores), None);
        match land {
            Some(true) => self.fire(p, when(W4cActtrigWhen::YourCreatureExploresLand), None),
            Some(false) => {
                self.fire(p, when(W4cActtrigWhen::YourCreatureExploresNonland), None);
                self.w4cacttrig.explored = true;
            }
            None => {}
        }
    }

    /// A player milled `cards`: those that stayed in the library (Blightsteel Colossus) weren't.
    pub(super) fn w4cacttrig_milled(&mut self, cards: &[ObjId]) {
        if std::mem::take(&mut self.w4cacttrig.explored) {
            return; // the explored card, put into the graveyard: not a mill
        }
        for &c in cards {
            if self.def_of(c).types.land || self.obj(c).zone == Zone::Library {
                continue;
            }
            for q in self.seats() {
                self.fire(q, when(W4cActtrigWhen::PlayerMillsNonlandCard), None);
            }
        }
    }

    /// `p` discarded `id`. Cards discarded together are one time: the first of them triggers it.
    pub(super) fn w4cacttrig_discarded(&mut self, p: PlayerId, id: ObjId) {
        if !self.def_of(id).types.land && self.w4cacttrig.discarded[p] != self.turn {
            self.w4cacttrig.discarded[p] = self.turn;
            let first = W4cActtrigWhen::YouDiscardNonlandFirstTimeEachTurn;
            self.fire(p, when(first), None);
        }
    }

    // ---- exert ----

    /// Attackers were just declared: asks their controller which to exert, of those that may be.
    /// True if a decision is pending.
    pub(super) fn w4cacttrig_ask_exert(&mut self) -> bool {
        let exerted = when(W4cActtrigWhen::Exerted);
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        let left: Vec<ObjId> = attackers
            .into_iter()
            .filter(|&a| self.def_of(a).triggers.iter().any(|t| t.when == exerted))
            .filter(|&a| !self.lost_abilities(a))
            .collect();
        if left.is_empty() {
            return false;
        }
        let p = self.active;
        self.ask(p, Decision::LaneW4cActtrig(W4cActtrigAsk::Exert { left }));
        self.decision.is_some()
    }

    /// `p` exerts `id` (CR 701.43a): it won't untap during `p`'s next untap step.
    pub(super) fn w4cacttrig_exert(&mut self, p: PlayerId, id: ObjId) {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.obj_mut(id).exerted_turn = Some(turn);
        self.w4cacttrig.exerted.push((id, zcc, p));
    }

    /// `p`'s untap step is about to untap their permanents: those `p` exerted don't untap, and that
    /// ends the effect either way (CR 701.43b).
    pub(super) fn w4cacttrig_untap_step(&mut self, p: PlayerId) {
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4cacttrig.exerted)
            .into_iter()
            .partition(|e| e.2 == p);
        self.w4cacttrig.exerted = later;
        for (id, zcc, _) in now {
            let o = self.obj(id);
            if o.zone == Zone::Battlefield && o.zcc == zcc && o.controller == p {
                self.obj_mut(id).skip_untap = true; // read, and cleared, by this untap step
            }
        }
    }

    pub(super) fn w4cacttrig_legal(&self, k: &W4cActtrigAsk) -> Vec<Action> {
        let W4cActtrigAsk::Exert { left } = k;
        let mut v: Vec<Action> = left.iter().copied().map(Action::Pick).collect();
        v.push(Action::No);
        v
    }

    /// The answer to `Decision::LaneW4cActtrig`. Nothing is resolving: priority comes after the last.
    pub(super) fn w4cacttrig_decide(&mut self, p: PlayerId, k: W4cActtrigAsk, a: Action) {
        let W4cActtrigAsk::Exert { mut left } = k;
        if let Action::Pick(c) = a {
            self.w4cacttrig_exert(p, c);
            self.fire_source(c, when(W4cActtrigWhen::Exerted));
            left.retain(|&x| x != c);
            if !left.is_empty() {
                self.ask(p, Decision::LaneW4cActtrig(W4cActtrigAsk::Exert { left }));
                return;
            }
        }
        self.give_priority(self.active);
    }

    // ---- statics ----

    /// `p` is about to draw the top card of their library: with "You draw cards from the bottom of
    /// your library rather than the top", the bottom one is moved there to be drawn instead. Nothing
    /// can see the library in between.
    pub(super) fn w4cacttrig_before_draw(&mut self, p: PlayerId) {
        let bottom = self
            .permanents(p)
            .any(|x| self.def_of(x).lp_pb.w4c_acttrig.draws_from_bottom && !self.lost_abilities(x));
        let lib = &mut self.players[p].library;
        if bottom && !lib.is_empty() {
            let c = lib.remove(0); // the top is the end
            lib.push(c);
        }
    }

    /// "As long as this creature has N or more +1/+1 counters on it, it can attack as though it
    /// didn't have defender."
    pub(super) fn w4cacttrig_ignores_defender(&self, id: ObjId) -> bool {
        self.def_of(id)
            .lp_pb
            .w4c_acttrig
            .ignores_defender_with_counters
            .is_some_and(|n| self.obj(id).counters >= i32::from(n) && !self.lost_abilities(id))
    }

    // ---- effects ----

    pub(super) fn w4cacttrig_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cActtrigEffect) {
        let (p, src) = (item.controller, item.source);
        let here = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
        match e {
            W4cActtrigEffect::EvolveCounter => {
                let Some(c) = item.extra else { return };
                if !here {
                    return;
                }
                let zcc = self
                    .w4cacttrig
                    .entered
                    .iter()
                    .rev()
                    .find(|e| e.0 == src && e.1 == c)
                    .map(|e| e.2);
                let o = self.obj(c);
                let stats = if o.zone == Zone::Battlefield && Some(o.zcc) == zcc {
                    (self.power(c), self.toughness(c))
                } else {
                    (o.last_power, o.last_toughness) // it left: last known information
                };
                if self.w4cacttrig_outgrows(stats, src) {
                    let had = self.obj(src).counters;
                    self.add_counters(src, 1);
                    if self.obj(src).counters > had {
                        self.w4cacttrig_evolved(src);
                    }
                }
            }
            W4cActtrigEffect::CopySource => {
                if here {
                    let copy = Effect::CopyToken {
                        slot: None,
                        haste_and_sacrifice: false,
                        extra_subtype: None,
                    };
                    self.run_effect(item, legal, copy);
                    return;
                }
                // It left: what it was a copy of, if anything, as it evolved.
                let def = self
                    .w4cacttrig
                    .evolved
                    .iter()
                    .rev()
                    .find(|e| e.0 == src)
                    .map_or(self.obj(src).def, |e| e.1);
                self.last_created.clear();
                let creature = self.defs[def].types.creature;
                for _ in 0..self.token_doubling(p) * self.creature_token_tripling(p, creature) {
                    let id = self.add_card(p, def, Zone::Hand);
                    self.obj_mut(id).copy_token = !self.defs[def].token;
                    self.move_to(id, Zone::Battlefield);
                    if self.obj(id).zone == Zone::Battlefield {
                        self.last_created.push(id);
                    }
                }
            }
            W4cActtrigEffect::PowerDamageToThatPlayer => {
                let q = self.that_player(item);
                let power = if here {
                    self.power(src)
                } else {
                    self.obj(src).last_power // CR 608.2h
                };
                if power > 0 && !self.has_left(q) {
                    self.deal_damage(src, Target::Player(q), power);
                }
            }
            W4cActtrigEffect::ThatPlayerPutsHandCardOnTop => {
                let q = self.that_player(item);
                if !self.has_left(q) && !self.players[q].hand.is_empty() {
                    self.ask(q, Decision::HandToTop { left: 1 });
                }
            }
            W4cActtrigEffect::PumpSelfPerAmount => {
                if here && item.amount > 0 {
                    let pump = Effect::PumpSelf {
                        power: item.amount,
                        toughness: item.amount,
                    };
                    self.run_effect(item, legal, pump);
                }
            }
            W4cActtrigEffect::ReturnWithFinality(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.move_to_under(c, p);
                if self.obj(c).zone == Zone::Battlefield {
                    self.obj_mut(c).finality = true;
                }
            }
            W4cActtrigEffect::ReflexiveEnergyPaid(n) => {
                let paid = self.w3ch.removed;
                if paid > 0 {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(usize::from(n)),
                        amount: paid,
                        ..Game::casting(src, p)
                    });
                }
            }
            W4cActtrigEffect::AmountDamageToEachOtherCreature => {
                let others: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && !(here && x == src))
                    .collect();
                for x in others {
                    self.deal_damage(src, Target::Object(x), item.amount);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::w3c_g::{W3cGEffect, W3cGNum};
    use crate::{CardDef, Trigger};
    use std::sync::Arc;

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const SPELL: usize = 2; // a sorcery with the effect the test supplies
    const SCRYER: usize = 3; // gets +1/+1 for each card its controller looks at while scrying
    const RIVER: usize = 4; // a counter whenever an opponent scries, surveils or searches

    /// Four seats at seat 0's first main phase, with a free sorcery that does `effect`.
    fn game(effect: Effect) -> Game {
        let k = Keywords::NONE;
        let mut land = CardDef::basic_land("Plains", crate::Color::White);
        land.types.basic = true;
        let bear = CardDef::creature("Bear", "{1}{W}", 2, 2, k);
        let spell = CardDef::spell("Spell", "", false, Ability::new(vec![], vec![effect]));
        let watching = |name: &str, w: W4cActtrigWhen, e: Effect| {
            let mut d = CardDef::creature(name, "{1}", 1, 1, k);
            d.triggers.push(Trigger {
                when: when(w),
                ability: Ability::new(vec![], vec![e]),
            });
            d
        };
        let pump = Effect::LaneW4cActtrig(W4cActtrigEffect::PumpSelfPerAmount);
        let scryer = watching("Scryer", W4cActtrigWhen::YouScry, pump);
        let theirs = W4cActtrigWhen::OpponentScriesSurveilsOrSearches;
        let river = watching("River", theirs, Effect::CountersSelf { n: 1 });
        let defs = Arc::new(vec![land, bear, spell, scryer, river]);
        let deck = vec![LAND; 60];
        let decks: Vec<&[usize]> = (0..4).map(|_| deck.as_slice()).collect();
        let cmd: Vec<&[usize]> = (0..4).map(|_| &[BEAR][..]).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            act(&mut g, Action::PassPriority);
        }
        g
    }

    fn act(g: &mut Game, a: Action) {
        g.apply(a)
            .unwrap_or_else(|e| panic!("{e}; {:?} legal: {:?}", g.pending, g.legal_actions()));
    }

    /// Seat 0 casts the sorcery and everything resolves, with the first answer to each question.
    fn cast(g: &mut Game) {
        let s = g.add_card(0, SPELL, Zone::Hand);
        act(g, Action::Cast(s));
        for _ in 0..200 {
            let a = match g.pending {
                Pending::Priority(_) if g.items.is_empty() && g.triggered.is_empty() => return,
                Pending::Priority(_) => Action::PassPriority,
                _ => g.legal_actions()[0],
            };
            act(g, a);
        }
        panic!("stuck at {:?}", g.pending);
    }

    fn stats(g: &Game, id: ObjId) -> (i32, i32) {
        (g.power(id), g.toughness(id))
    }

    /// "For each card looked at while scrying this way": those there were, not the number asked for.
    #[test]
    fn you_scry_counts_the_cards_looked_at() {
        for (n, library, up) in [(3, 60, 3), (3, 2, 2), (2, 0, 0), (0, 60, 0)] {
            let mut g = game(Effect::Scry { n });
            let mine = g.add_card(0, SCRYER, Zone::Battlefield);
            let theirs = g.add_card(2, SCRYER, Zone::Battlefield);
            g.players[0].library.truncate(library);
            cast(&mut g);
            assert_eq!(stats(&g, mine), (1 + up, 1 + up), "scry {n}, {library} cards");
            assert_eq!(stats(&g, theirs), (1, 1), "seat 0 scried");
        }
    }

    #[test]
    fn a_search_for_no_lands_is_still_one_search() {
        let mut g = game(Effect::LaneW3cG(W3cGEffect::BasicsTapped(W3cGNum::N(0))));
        let mine = g.add_card(0, RIVER, Zone::Battlefield);
        let theirs = g.add_card(2, RIVER, Zone::Battlefield);
        cast(&mut g);
        assert_eq!(g.obj(theirs).counters, 1);
        assert_eq!(g.obj(mine).counters, 0, "its controller searched");
    }
}
