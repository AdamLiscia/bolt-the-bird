//! Cards push 4, core lane eachpick: "each player" or "each opponent" chooses something, or does the
//! same thing.
//!
//! Players choose one after the other, in turn order from the active player (CR 101.4); the choices
//! are only noted ([`W4cEachpickState`]), and what follows happens for all of them at the same time
//! once the last one has chosen. [`W4cEachpickEffect::Each`] starts such a round. Before each question
//! the rest of the round is queued as the next effect ([`W4cEachpickEffect::Next`]), so it goes on
//! just the same if the player asked leaves the game; the next player comes from
//! [`Game::w4c_bugs11_after`]. A choice with only one possible answer isn't asked.
//!
//! What a round did (`W4cEachpickState::done`) can be read by the effects after it.

use super::*;
use crate::effect::W4cMassAct;

/// What the players of a round choose, and so what happens to it all afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cEachpickWhat {
    /// Each opponent may create X tokens of this definition; you create X for each who does.
    TemptWithTokens(usize),
    /// Each player exiles a card from their graveyard. If any nonland cards were, the source's
    /// trigger of this number (reflexive, CR 603.12) triggers with how many as its amount.
    ExileFromGraveyard { trigger: usize },
    /// Each opponent sacrifices a tenth of the creatures they control, rounded up.
    SacrificeTenth,
    /// Each player sacrifices a creature (after `OpponentAndYouSacrifice`: you and that opponent).
    SacrificeCreature,
    /// Each player may discard a card.
    MayDiscard,
    /// Each opponent discards a card.
    OpponentsDiscard,
    /// Each player chooses a color; then each permanent is exiled unless it's colorless or only the
    /// color its controller chose.
    ColorsExileOthers,
    /// Each player chooses a creature type; then every creature of none of them is destroyed and
    /// can't be regenerated.
    TypesDestroyOthers,
    /// Each opponent returns a nonland permanent with the greatest mana value among the permanents
    /// they control to its owner's hand.
    ReturnGreatest,
    /// Each player chooses two nontoken, non-Vehicle creatures they control; they're exiled until the
    /// source leaves the battlefield.
    ExileTwoUntilSourceLeaves,
    /// You put a card exiled with the source into its owner's graveyard. If you do, investigate
    /// (this Clue).
    ExiledIntoGraveyard { clue: usize },
    /// For each opponent in turn order, one after the other: reveal the top card of your library;
    /// that player may pay life equal to its mana value; if they do it's exiled, else you put it
    /// into your hand.
    PayLifeOrTopToHand,
}

/// This lane's effects ([`Effect::LaneW4cEachpick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cEachpickEffect {
    /// Starts a round.
    Each(W4cEachpickWhat),
    /// Internal: the player asked has answered (or left the game).
    Next(W4cEachpickWhat),
    /// Each player who discarded a card in the round draws a card.
    DiscardersDraw,
    /// If a creature card was discarded in the round, you create this token.
    TokenIfCreatureDiscarded(usize),
    /// If a noncreature card was discarded in the round, put a +1/+1 counter on each creature of this
    /// type you control.
    CountersIfNoncreatureDiscarded(&'static str),
    /// Each player who discarded a card with the greatest mana value among those discarded in the
    /// round loses that much life.
    GreatestDiscarderLosesLife,
    /// You create an X/X token of this definition, X the total power of the creatures sacrificed.
    TokenOfSacrificedPower(usize),
    /// Each player who sacrificed a creature in the round draws this many cards.
    SacrificersDraw(u8),
    /// Each player other than the target player in this slot creates a token.
    TokenForEachOther { slot: u8, def: usize },
    /// Each player shuffles their graveyard into their library.
    ShuffleGraveyards,
    /// Each player reveals the top card of their library, loses life equal to its mana value, then
    /// puts it into their hand.
    RevealTopLoseLifeToHand,
    /// Choose an opponent. You and that player each create X tokens, or with `sized` one X/X token.
    OpponentAndYouCreate { def: usize, sized: bool },
    /// Choose an opponent. You and that player each sacrifice a creature.
    OpponentAndYouSacrifice,
    /// Choose an opponent. Return a creature card from your graveyard to the battlefield, then that
    /// player returns one from theirs.
    OpponentAndYouReturn,
    /// Internal: this seat's part of `OpponentAndYouReturn`.
    ReturnCreatureOf(u8),
}

/// What this lane asks ([`LpPbWhy::W4cEachpickPick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cEachpickAsk {
    /// `Pick` one (and `No` where the player may).
    Pick(W4cEachpickWhat),
    /// `Yes` creates the tokens, `No` doesn't.
    CreateTokens,
    /// `Yes` pays this much life, so that the revealed card is exiled; `No`: it goes to the hand.
    PayLife(i32),
    /// `Pick` a creature card of your graveyard to return to the battlefield.
    ReturnCreature,
}

/// Something a player did in the last round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Done {
    player: PlayerId,
    /// The mana value of a card discarded, or the power of a creature sacrificed.
    n: i32,
    /// A creature card (or a creature).
    creature: bool,
}

/// This lane's state on [`Game`]: the round going on, and what the last one did.
#[derive(Clone, Debug, Default)]
pub struct W4cEachpickState {
    /// The player the round started with.
    start: PlayerId,
    /// The player asked.
    at: PlayerId,
    /// How many more they choose.
    left: usize,
    /// Only you and this opponent.
    with: Option<PlayerId>,
    picks: Vec<(PlayerId, ObjId)>,
    /// Who said `Yes`.
    yes: Vec<PlayerId>,
    colors: Vec<(PlayerId, u8)>,
    types: Vec<String>,
    /// The card revealed to everyone.
    revealed: Option<ObjId>,
    done: Vec<Done>,
}

impl Game {
    pub(super) fn w4c_eachpick_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cEachpickEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cEachpickEffect::Each(what) => self.w4c_eachpick_start(item, what, None),
            W4cEachpickEffect::Next(what) => {
                let q = self.w4c_eachpick.at;
                self.w4c_eachpick_answered(what, p, q);
                if self.has_left(q) || !self.w4c_eachpick_ask(item, what, q) {
                    let next = self.w4c_bugs11_after(self.w4c_eachpick.start, q);
                    self.w4c_eachpick_go(item, what, next);
                }
            }
            W4cEachpickEffect::DiscardersDraw => self.w4c_eachpick_doers_draw(1),
            W4cEachpickEffect::SacrificersDraw(n) => self.w4c_eachpick_doers_draw(n),
            W4cEachpickEffect::TokenIfCreatureDiscarded(def) => {
                // CR 800.4b: no token for a player who has left.
                if !self.has_left(p) && self.w4c_eachpick.done.iter().any(|d| d.creature) {
                    self.create_token(p, def);
                }
            }
            W4cEachpickEffect::CountersIfNoncreatureDiscarded(subtype) => {
                if self.w4c_eachpick.done.iter().any(|d| !d.creature) {
                    let on: Vec<ObjId> = self
                        .permanents(p)
                        .filter(|&x| self.has_subtype(x, subtype))
                        .collect();
                    for x in on {
                        self.add_counters(x, 1);
                    }
                }
            }
            W4cEachpickEffect::GreatestDiscarderLosesLife => {
                let done = self.w4c_eachpick.done.clone();
                let most = done.iter().map(|d| d.n).max().unwrap_or(0);
                if most > 0 {
                    for d in done.iter().filter(|d| d.n == most) {
                        self.lose_life(d.player, most);
                    }
                }
            }
            W4cEachpickEffect::TokenOfSacrificedPower(def) => {
                // A negative total counts as 0 (CR 107.1b).
                let x = self.w4c_eachpick.done.iter().map(|d| d.n).sum::<i32>().max(0);
                if !self.has_left(p) {
                    self.w4c_eachpick_sized_token(p, def, x); // CR 800.4b
                }
            }
            W4cEachpickEffect::TokenForEachOther { slot, def } => {
                let target = self.players_for(item, legal, Who::TargetPlayer(slot));
                if let [t] = target[..] {
                    for q in self.apnap().filter(|&q| q != t).collect::<Vec<_>>() {
                        self.create_token(q, def);
                    }
                }
            }
            W4cEachpickEffect::ShuffleGraveyards => {
                for q in self.apnap().collect::<Vec<_>>() {
                    for c in self.players[q].graveyard.clone() {
                        self.move_to(c, Zone::Library);
                    }
                    self.shuffle_library(q);
                }
            }
            W4cEachpickEffect::RevealTopLoseLifeToHand => {
                let tops: Vec<(PlayerId, ObjId, i32)> = self
                    .apnap()
                    .filter_map(|q| {
                        let &c = self.players[q].library.last()?;
                        Some((q, c, self.w4cmass_mana_value(c)))
                    })
                    .collect();
                for &(q, _, n) in tops.iter().filter(|t| t.2 > 0) {
                    self.lose_life(q, n);
                }
                for (_, c, _) in tops {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cEachpickEffect::OpponentAndYouCreate { def, sized } => {
                let Some(q) = self.effect_opponent(p, Effect::LaneW4cEachpick(e)) else {
                    return;
                };
                for w in self.apnap().filter(|&w| w == p || w == q).collect::<Vec<_>>() {
                    if sized {
                        self.w4c_eachpick_sized_token(w, def, item.x as i32);
                    } else {
                        for _ in 0..item.x {
                            self.create_token(w, def);
                        }
                    }
                }
            }
            W4cEachpickEffect::OpponentAndYouSacrifice => {
                if let Some(q) = self.effect_opponent(p, Effect::LaneW4cEachpick(e)) {
                    self.w4c_eachpick_start(item, W4cEachpickWhat::SacrificeCreature, Some(q));
                }
            }
            W4cEachpickEffect::OpponentAndYouReturn => {
                if let Some(q) = self.effect_opponent(p, Effect::LaneW4cEachpick(e)) {
                    self.w4c_eachpick_queue(W4cEachpickEffect::ReturnCreatureOf(q as u8));
                    self.w4c_eachpick_queue(W4cEachpickEffect::ReturnCreatureOf(p as u8));
                }
            }
            W4cEachpickEffect::ReturnCreatureOf(q) => {
                let q = q as PlayerId;
                match self.w4c_eachpick_creature_cards(q)[..] {
                    [] => {}
                    [c] => self.move_to_under(c, q),
                    _ => self.w4c_eachpick_question(src, q, W4cEachpickAsk::ReturnCreature),
                }
            }
        }
    }

    // ---- a round ----

    /// `e` happens next, before the rest of what is resolving.
    fn w4c_eachpick_queue(&mut self, e: W4cEachpickEffect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW4cEachpick(e));
        }
    }

    fn w4c_eachpick_question(&mut self, source: ObjId, player: PlayerId, ask: W4cEachpickAsk) {
        let why = LpPbWhy::W4cEachpickPick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    fn w4c_eachpick_start(&mut self, item: &StackItem, what: W4cEachpickWhat, with: Option<PlayerId>) {
        // "For each opponent in turn order" goes on from you.
        let start = match what {
            W4cEachpickWhat::PayLifeOrTopToHand => item.controller,
            _ => self.w4c_bugs11_first(),
        };
        self.w4c_eachpick = W4cEachpickState {
            start,
            with,
            ..W4cEachpickState::default()
        };
        self.w4c_eachpick_go(item, what, Some(start));
    }

    /// Asks `q` and the players after them, up to the first one with a choice to make; after the last
    /// player what they chose happens.
    fn w4c_eachpick_go(&mut self, item: &StackItem, what: W4cEachpickWhat, mut q: Option<PlayerId>) {
        while let Some(r) = q {
            if !self.has_left(r) && self.w4c_eachpick_takes_part(what, item.controller, r) {
                self.w4c_eachpick.left = match what {
                    W4cEachpickWhat::SacrificeTenth => self.creatures(r).count().div_ceil(10),
                    W4cEachpickWhat::ExileTwoUntilSourceLeaves => 2,
                    _ => 1,
                };
                if self.w4c_eachpick_ask(item, what, r) {
                    return;
                }
            }
            q = self.w4c_bugs11_after(self.w4c_eachpick.start, r);
        }
        self.w4c_eachpick_finish(item, what);
    }

    fn w4c_eachpick_takes_part(&self, what: W4cEachpickWhat, p: PlayerId, q: PlayerId) -> bool {
        use W4cEachpickWhat as W;
        match what {
            W::TemptWithTokens(_)
            | W::SacrificeTenth
            | W::OpponentsDiscard
            | W::ReturnGreatest
            | W::PayLifeOrTopToHand => q != p,
            W::ExiledIntoGraveyard { .. } => q == p,
            W::SacrificeCreature => self.w4c_eachpick.with.is_none_or(|w| q == p || q == w),
            W::ExileFromGraveyard { .. }
            | W::MayDiscard
            | W::ColorsExileOthers
            | W::TypesDestroyOthers
            | W::ExileTwoUntilSourceLeaves => true,
        }
    }

    /// Asks `q` for their next choice, with the rest of the round queued behind it. False if there is
    /// nothing (more) for them to choose; what they have no choice about is noted here.
    fn w4c_eachpick_ask(&mut self, item: &StackItem, what: W4cEachpickWhat, q: PlayerId) -> bool {
        use W4cEachpickWhat as W;
        let (src, p) = (item.source, item.controller);
        if self.w4c_eachpick.left == 0 {
            return false;
        }
        let ask = match what {
            W::ColorsExileOthers | W::TypesDestroyOthers => {
                // Lane mass keeps the answer (game/w4c_mass.rs).
                self.w4cmass.asked = Some(src);
                self.w4cmass.chosen_color = None;
                self.w4cmass.chosen_type = None;
                let d = if what == W::ColorsExileOthers {
                    Decision::ChooseColor { card: src }
                } else {
                    let options = self.w4cmass_creature_types();
                    Decision::ChooseCreatureType { card: src, options }
                };
                self.w4c_eachpick.at = q;
                self.w4c_eachpick_queue(W4cEachpickEffect::Next(what));
                self.ask(q, d);
                return true;
            }
            W::TemptWithTokens(_) => W4cEachpickAsk::CreateTokens,
            W::PayLifeOrTopToHand => {
                let Some(&c) = self.players[p].library.last() else {
                    return false;
                };
                let n = self.w4cmass_mana_value(c);
                // CR 119.4, 119.8: anyone can pay 0 life.
                if n > 0 && (self.life_locked(q) || self.players[q].life < n) {
                    self.move_to(c, Zone::Hand);
                    return false;
                }
                self.w4c_eachpick.revealed = Some(c);
                W4cEachpickAsk::PayLife(n)
            }
            _ => {
                let options = self.w4c_eachpick_options(what, src, q);
                if what != W::MayDiscard && options.len() <= self.w4c_eachpick.left {
                    self.w4c_eachpick
                        .picks
                        .extend(options.into_iter().map(|c| (q, c)));
                    return false; // no choice to make
                }
                if options.is_empty() {
                    return false;
                }
                W4cEachpickAsk::Pick(what)
            }
        };
        self.w4c_eachpick.at = q;
        self.w4c_eachpick_queue(W4cEachpickEffect::Next(what));
        self.w4c_eachpick_question(src, q, ask);
        true
    }

    /// `q` has answered: what isn't noted by `w4c_eachpick_answer`.
    fn w4c_eachpick_answered(&mut self, what: W4cEachpickWhat, p: PlayerId, q: PlayerId) {
        match what {
            W4cEachpickWhat::ColorsExileOthers => {
                self.w4cmass.asked = None;
                if let Some(k) = self.w4cmass.chosen_color.take() {
                    self.w4c_eachpick.colors.push((q, k));
                }
                self.w4c_eachpick.left = 0;
            }
            W4cEachpickWhat::TypesDestroyOthers => {
                self.w4cmass.asked = None;
                if let Some(t) = self.w4cmass.chosen_type.take() {
                    self.w4c_eachpick.types.push(t);
                }
                self.w4c_eachpick.left = 0;
            }
            W4cEachpickWhat::PayLifeOrTopToHand => {
                self.w4c_eachpick.left = 0;
                let Some(c) = self.w4c_eachpick.revealed.take() else {
                    return;
                };
                let paid = self.w4c_eachpick.yes.pop() == Some(q);
                if self.obj(c).zone != Zone::Library || self.obj(c).owner != p {
                    return; // its owner left the game
                }
                if paid {
                    let n = self.w4cmass_mana_value(c);
                    if n > 0 {
                        self.pay_life(q, n);
                    }
                    self.move_to(c, Zone::Exile);
                } else {
                    self.move_to(c, Zone::Hand);
                }
            }
            _ => {}
        }
    }

    /// What `q` can still choose.
    fn w4c_eachpick_options(&self, what: W4cEachpickWhat, src: ObjId, q: PlayerId) -> Vec<ObjId> {
        use W4cEachpickWhat as W;
        let mut v: Vec<ObjId> = match what {
            W::ExileFromGraveyard { .. } => self.players[q].graveyard.clone(),
            W::SacrificeTenth | W::SacrificeCreature => self
                .creatures(q)
                .filter(|&x| !self.cant_be_sacrificed(x))
                .collect(),
            W::MayDiscard | W::OpponentsDiscard => self.players[q].hand.clone(),
            W::ReturnGreatest => {
                let most = self.permanents(q).map(|x| self.w4cmass_mana_value(x)).max();
                self.permanents(q)
                    .filter(|&x| !self.types_of(x).land && Some(self.w4cmass_mana_value(x)) == most)
                    .collect()
            }
            W::ExileTwoUntilSourceLeaves => self
                .creatures(q)
                .filter(|&x| !self.is_token(x) && !self.has_subtype(x, "Vehicle"))
                .collect(),
            W::ExiledIntoGraveyard { .. } => {
                let zcc = self.obj(src).zcc;
                self.links
                    .iter()
                    .filter(|l| l.0 == src && l.1 == zcc && self.obj(l.2).zone == Zone::Exile)
                    .map(|l| l.2)
                    .collect()
            }
            W::TemptWithTokens(_) | W::ColorsExileOthers | W::TypesDestroyOthers | W::PayLifeOrTopToHand => {
                Vec::new()
            }
        };
        v.retain(|c| !self.w4c_eachpick.picks.iter().any(|e| e.1 == *c));
        v
    }

    /// Everyone has chosen: it happens for all of them at once.
    fn w4c_eachpick_finish(&mut self, item: &StackItem, what: W4cEachpickWhat) {
        use W4cEachpickWhat as W;
        let (src, p) = (item.source, item.controller);
        let mut picks = std::mem::take(&mut self.w4c_eachpick.picks);
        picks.retain(|e| !self.has_left(e.0)); // CR 800.4a
        let cards: Vec<ObjId> = picks.iter().map(|e| e.1).collect();
        match what {
            W::TemptWithTokens(def) => {
                let mut makers = std::mem::take(&mut self.w4c_eachpick.yes);
                makers.retain(|&q| !self.has_left(q));
                // CR 800.4b: none for you if you left while they were asked.
                let yours = vec![p; if self.has_left(p) { 0 } else { makers.len() }];
                for q in makers.into_iter().chain(yours) {
                    for _ in 0..item.x {
                        self.create_token(q, def);
                    }
                }
            }
            W::ExileFromGraveyard { trigger } => {
                let mut nonland = 0;
                for c in cards {
                    let land = self.def_of(c).types.land;
                    self.move_to(c, Zone::Exile);
                    if !land && self.obj(c).zone == Zone::Exile {
                        nonland += 1;
                    }
                }
                if nonland > 0 {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(trigger),
                        amount: nonland,
                        ..Game::casting(src, p)
                    });
                }
            }
            W::SacrificeTenth | W::SacrificeCreature => {
                self.w4c_eachpick.done = picks
                    .iter()
                    .map(|&(player, x)| Done {
                        player,
                        n: self.power(x),
                        creature: true,
                    })
                    .collect();
                self.w4cmass_leave(cards, Zone::Graveyard);
                for (q, x) in picks {
                    self.sacrificed(x, q);
                }
            }
            W::MayDiscard | W::OpponentsDiscard => {
                self.w4c_eachpick.done = picks
                    .iter()
                    .map(|&(player, c)| Done {
                        player,
                        n: self.w4cmass_mana_value(c),
                        creature: self.def_of(c).types.creature,
                    })
                    .collect();
                for c in cards {
                    self.move_to(c, Zone::Graveyard);
                }
            }
            W::ColorsExileOthers => {
                let chosen = std::mem::take(&mut self.w4c_eachpick.colors);
                let set: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        let c = self.obj(x).controller;
                        let own = chosen.iter().find(|e| e.0 == c).map(|e| e.1 as usize);
                        let is = self.colors_of(x);
                        (0..5).any(|k| is[k] && Some(k) != own)
                    })
                    .collect();
                self.w4cmass_leave(set, Zone::Exile);
            }
            W::TypesDestroyOthers => {
                let types = std::mem::take(&mut self.w4c_eachpick.types);
                let set: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && !types.iter().any(|t| self.has_subtype(x, t)))
                    .collect();
                self.w4cmass_acts(item, &[], set, &[W4cMassAct::DestroyNoRegeneration]);
            }
            W::ReturnGreatest => self.w4cmass_leave(cards, Zone::Hand),
            W::ExileTwoUntilSourceLeaves => {
                // CR 610.3c: if the source has left already, nothing is exiled.
                let zcc = self.obj(src).zcc;
                if self.obj(src).zone != Zone::Battlefield || item.source_zcc.is_some_and(|z| z != zcc) {
                    return;
                }
                self.w4cmass_leave(cards.clone(), Zone::Exile);
                for c in cards {
                    if self.obj(c).zone == Zone::Exile {
                        self.links.push((src, zcc, c));
                    }
                }
            }
            W::ExiledIntoGraveyard { clue } => {
                for c in cards {
                    self.links.retain(|l| !(l.0 == src && l.2 == c));
                    self.move_to(c, Zone::Graveyard);
                    if self.obj(c).zone == Zone::Graveyard {
                        self.run_effect(item, &[], Effect::Investigate { def: clue, n: 1 });
                    }
                }
            }
            W::PayLifeOrTopToHand => {}
        }
    }

    // ---- after a round ----

    /// Each player who did something in the last round draws `n` cards.
    fn w4c_eachpick_doers_draw(&mut self, n: u8) {
        let done = &self.w4c_eachpick.done;
        let draws: Vec<(PlayerId, u32)> = self
            .apnap()
            .filter(|&q| done.iter().any(|d| d.player == q))
            .map(|q| (q, n as u32))
            .collect();
        self.draws_with_dredge(draws, false);
    }

    /// `q` creates an X/X token (`def` is printed 0/0).
    fn w4c_eachpick_sized_token(&mut self, q: PlayerId, def: usize, x: i32) {
        self.create_token(q, def);
        for t in self.last_created.clone() {
            self.obj_mut(t).copy_base_pt = Some((x, x));
        }
    }

    fn w4c_eachpick_creature_cards(&self, q: PlayerId) -> Vec<ObjId> {
        let cards = self.players[q].graveyard.iter().copied();
        cards.filter(|&c| self.def_of(c).types.creature).collect()
    }

    // ---- questions ----

    pub(super) fn w4c_eachpick_legal(&self, ask: W4cEachpickAsk, source: ObjId, q: PlayerId) -> Vec<Action> {
        match ask {
            W4cEachpickAsk::Pick(what) => {
                let options = self.w4c_eachpick_options(what, source, q);
                let mut v: Vec<Action> = options.into_iter().map(Action::Pick).collect();
                if what == W4cEachpickWhat::MayDiscard {
                    v.push(Action::No);
                }
                v
            }
            W4cEachpickAsk::CreateTokens | W4cEachpickAsk::PayLife(_) => vec![Action::Yes, Action::No],
            W4cEachpickAsk::ReturnCreature => {
                let cards = self.w4c_eachpick_creature_cards(q);
                cards.into_iter().map(Action::Pick).collect()
            }
        }
    }

    pub(super) fn w4c_eachpick_answer(&mut self, ask: W4cEachpickAsk, q: PlayerId, a: Action) {
        match (ask, a) {
            (W4cEachpickAsk::ReturnCreature, Action::Pick(c)) => self.move_to_under(c, q),
            (_, Action::Pick(c)) => {
                self.w4c_eachpick.picks.push((q, c));
                self.w4c_eachpick.left -= 1;
            }
            (_, a) => {
                if a == Action::Yes {
                    self.w4c_eachpick.yes.push(q);
                }
                self.w4c_eachpick.left = 0;
            }
        }
    }

    /// The card revealed to everyone, which keeps its identity in `determinize`. The cards picked so
    /// far don't: in a hand they're chosen face down (CR 101.4a), and the player who chose one sees
    /// their own hand anyway.
    pub(super) fn w4c_eachpick_pinned(&self) -> Option<ObjId> {
        self.w4c_eachpick.revealed
    }
}
