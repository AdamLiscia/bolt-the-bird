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
//! - **Search** (CR 701.23), [`Game::w4cacttrig_searched`]: `Game::w4b5_searches`
//!   (game/w4c_bugs5.rs), once for each time a player really searches their own library. One who
//!   can't (Stranglehold, an unpaid Leonin Arbiter), or who declines a "may search", didn't.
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
//! - Leonin Arbiter: a search with nothing to find can finish without asking, and then the {2} isn't
//!   offered. It doesn't count as a search, so River Song misses one the player would have paid for.
//! - A creature that left before it would explore doesn't (`Effect::Explore` needs it there), so
//!   Merfolk Cave-Diver and Nicanzil don't trigger, though by their rulings it still explores.
//! - The token of a copy that left (Watchful Radstag, Copy Catchers) keeps the exceptions lane C's copy
//!   effects made, but not those other lanes keep as flags (Phyrexian Metamorph's "it's an artifact").
//!   Only the last departure is remembered: a copy that left, came back and left again before its
//!   trigger resolves gives a token of its own card or of what it was the second time.
//!
//! # Merge after or together with lane bugs60 (63a97f09)
//! A source that left and came back is a new object (CR 400.7), which gets nothing from an ability the
//! old one had. For the shared `CountersSelf`, `PumpSelf`, `GrantSelf` and `BounceSelf` that check is in
//! core-w4-bugs60, not here: River Song, Thoughtbound Phantasm, Mirko, Dimir Spybug, Nicanzil, Merfolk
//! Cave-Diver, Clockwork Droid and Disinformation Campaign need it. No card of this lane returns itself
//! and then acts, so none has to call `w4bugs16_source_moved`.
//!
//! Every hook does nothing unless a card with one of these pieces is in the game
//! ([`W4cActtrigState::on`]), so every other game runs exactly as before.
//!
//! # Merged with lane bugs5
//! On top of core-w4-bugs5 at 891d80b6. bugs5's side was taken wherever both reported a search, and
//! this lane's own tracking of searches is gone. Two calls were added to game/w4c_bugs5.rs:
//! [`Game::w4cacttrig_searched`] in `w4b5_searches`, and [`Game::w4cacttrig_evolved`] in
//! `w4b5_evolve`, which now resolves `Effect::Evolve`. `shuffle_library` returns early for a search
//! that never happened, before it reports a shuffle here.

use super::*;
use crate::effect::{W3cObjs, W3cTokens};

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
    /// Exerted permanents: each with its zone-change count and the player whose next untap step it
    /// doesn't untap in.
    exerted: Vec<(ObjId, u32, PlayerId)>,
    /// This turn's evolve triggers: the creature with evolve, the one that entered and its
    /// zone-change count, the turn.
    entered: Vec<(ObjId, ObjId, u32, u32)>,
    /// The turn each player last discarded a nonland card.
    discarded: [u32; MAX_SEATS],
    /// A nonland card was explored, and the resolving ability's next effect is the `Effect::Mill` that
    /// puts it into the graveyard (Path of Discovery): that one isn't a mill. Only a mill in the same
    /// resolution can be it.
    ///
    /// Once lane bugs14 (4c1be118) is in, `Effect::Explore` moves the card itself. Then:
    /// - Delete this field, the `explored = ...` in `w4cacttrig_explores`, the `mem::take` with its
    ///   `return` in `w4cacttrig_milled`, and `w4cacttrig_resolving` with its call in `Game::resolve`,
    ///   which only clears this.
    /// - `Effect::Explore` in game.rs conflicts: take bugs14's side, and call `w4cacttrig_explores(p)`
    ///   in `w4c_bugs14_explore` once `p` is known, before the top card moves.
    /// - The cap above about a creature that left goes.
    /// - Test `merfolk_cave_diver_and_nicanzil_see_your_creatures_explore`: every assertion stays, also
    ///   that Glowing One sees no mill. Only its doc comment goes. Add an explore by a creature that
    ///   left, and a mill after an explore in one resolution.
    explored: bool,
}

const fn when(w: W4cActtrigWhen) -> When {
    When::W4cActtrig(w)
}

impl Game {
    /// Turns the lane's hooks on once a card using it is in the game, on any face.
    pub(super) fn w4cacttrig_note_def(&mut self, def: usize) {
        let copies = Effect::LaneW4cActtrig(W4cActtrigEffect::CopySource);
        let mut triggers = self.defs[def].triggers.iter();
        if !self.w3cc.watch && triggers.any(|t| t.ability.effects.contains(&copies)) {
            self.w3cc.watch = true; // what was a copy is remembered as it leaves (game/w3c_c.rs)
        }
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
        self.fire(p, when(W4cActtrigWhen::YouSurveil), None);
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

    /// `p` really searched their own library: once for each search (game/w4c_bugs5.rs).
    pub(super) fn w4cacttrig_searched(&mut self, p: PlayerId) {
        let theirs = when(W4cActtrigWhen::OpponentScriesSurveilsOrSearches);
        self.fire_opponents_of(p, theirs, None);
    }

    /// A spell or ability starts to resolve: nothing has explored in it yet.
    pub(super) fn w4cacttrig_resolving(&mut self) {
        self.w4cacttrig.explored = false;
    }

    /// `p`'s library was just shuffled by the spell or ability resolving.
    pub(super) fn w4cacttrig_shuffled(&mut self, p: PlayerId) {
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
        self.fire_source(id, when(W4cActtrigWhen::Evolves));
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
                let next = self.resolving.as_ref().and_then(|r| r.remaining.front());
                self.w4cacttrig.explored = matches!(next, Some(Effect::Mill { .. }));
            }
            None => {}
        }
    }

    /// A player milled `cards`: those that stayed in the library (Blightsteel Colossus) weren't.
    pub(super) fn w4cacttrig_milled(&mut self, cards: &[ObjId]) {
        if std::mem::take(&mut self.w4cacttrig.explored) && self.resolving.is_some() {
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

    /// Whether `p` may still exert the attacker `id`: a player who conceded since took what they own
    /// with them (CR 701.43c, 800.4a).
    fn w4cacttrig_exertable(&self, p: PlayerId, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield && self.obj(id).controller == p
    }

    pub(super) fn w4cacttrig_legal(&self, k: &W4cActtrigAsk) -> Vec<Action> {
        let W4cActtrigAsk::Exert { left } = k;
        let p = self.active; // whom `w4cacttrig_ask_exert` asked
        let here = left.iter().copied().filter(|&x| self.w4cacttrig_exertable(p, x));
        let mut v: Vec<Action> = here.map(Action::Pick).collect();
        v.push(Action::No);
        v
    }

    /// The answer to `Decision::LaneW4cActtrig`. Nothing is resolving: priority comes after the last.
    pub(super) fn w4cacttrig_decide(&mut self, p: PlayerId, k: W4cActtrigAsk, a: Action) {
        let W4cActtrigAsk::Exert { mut left } = k;
        left.retain(|&x| self.w4cacttrig_exertable(p, x));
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

    /// `item` is a "when you do" of this lane's (Territorial Aetherkite): a reflexive trigger, not an
    /// ability its source has, so nothing makes it trigger more often (CR 603.2d).
    pub(super) fn w4cacttrig_reflexive(&self, item: &StackItem) -> bool {
        let burn = Effect::LaneW4cActtrig(W4cActtrigEffect::AmountDamageToEachOtherCreature);
        self.ability_of(item).effects.contains(&burn)
    }

    /// "A token that's a copy of [the source]", which left and is back as another object: the source as
    /// it last was before that.
    fn w4cacttrig_copy_former(&mut self, item: &StackItem) {
        let p = item.controller;
        let o = self.obj(item.source);
        let was = o.w3cc.last.filter(|l| Some(l.0) == item.source_zcc);
        let (def, form) = was.map_or((o.printed_def.unwrap_or(o.def), 0), |l| (l.1, l.2));
        let creature = match form {
            0 => self.defs[def].types.creature,
            n => self.w3cc.forms[n as usize - 1].types.creature,
        };
        self.last_created.clear();
        for _ in 0..self.token_doubling(p) * self.creature_token_tripling(p, creature) {
            let id = self.add_card(p, def, Zone::Hand);
            let o = self.obj_mut(id);
            o.copy_token = true;
            o.w3cc.form = form;
            self.move_to(id, Zone::Battlefield);
            if self.obj(id).zone == Zone::Battlefield {
                self.resync_static_source(id);
                self.last_created.push(id);
            }
        }
    }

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
                if here || self.obj(src).zone != Zone::Battlefield {
                    // As it is, or as it last was (game/w3c_c.rs).
                    self.run_effect(item, legal, W3cTokens::of(W3cObjs::Source).effect());
                } else {
                    self.w4cacttrig_copy_former(item);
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
                // `p` puts it on (CR 122.6a), as many as Vorinclex and Doubling Season make it, as things
                // are before it enters (CR 614.12). Finality is a flag: any number is one.
                let n = self.vorinclex_scale(p, 1).saturating_mul(self.doubling(p));
                self.move_to_under(c, p);
                if n > 0 && self.obj(c).zone == Zone::Battlefield {
                    self.obj_mut(c).finality = true;
                    // Entering with a counter is having one put on it (CR 122.6). These triggers wait
                    // with those for its entering, and go on the stack together.
                    self.counters_placed(p, n);
                    self.counter_put_on(c);
                }
            }
            W4cActtrigEffect::ReflexiveEnergyPaid(n) => {
                let paid = self.w3ch.removed;
                if paid > 0 {
                    if !here {
                        // A copy that left is its own card again, without this ability.
                        let burn = Effect::LaneW4cActtrig(W4cActtrigEffect::AmountDamageToEachOtherCreature);
                        let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                        let when_you_do = Ability::new(vec![], vec![burn]);
                        self.trigger_snapshots
                            .push((src, zcc, usize::from(n), when_you_do));
                    }
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(usize::from(n)),
                        amount: paid,
                        source_zcc: item.source_zcc,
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

    /// Only a card that copies its source has copies remembered as they leave (game/w3c_c.rs).
    #[test]
    fn only_a_card_that_copies_its_source_turns_that_on() {
        for (e, watch) in [
            (W4cActtrigEffect::CopySource, true),
            (W4cActtrigEffect::PumpSelfPerAmount, false),
        ] {
            let mut g = game(Effect::Scry { n: 1 });
            assert!(!g.w3cc.watch);
            let mut d = CardDef::creature("Copier", "{1}", 1, 1, Keywords::NONE);
            d.triggers.push(Trigger {
                when: when(W4cActtrigWhen::YouSurveil),
                ability: Ability::new(vec![], vec![Effect::LaneW4cActtrig(e)]),
            });
            Arc::make_mut(&mut g.defs).push(d);
            g.add_card(0, g.defs.len() - 1, Zone::Hand);
            assert_eq!(g.w3cc.watch, watch);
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
