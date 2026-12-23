//! Push 4 core, lane count3: life totals set or exchanged, the players with the most lands, and a few
//! effects that look at a number or at what a card was.
//!
//! - Life: [`W4cCount3Effect::LifeBecomes`] (CR 119.5: the player gains or loses the difference) and the
//!   exchanges (CR 701.12). An exchange happens whole or not at all: not if a life total can't change,
//!   nor if the player who would gain can't gain life (CR 119.7, 119.8).
//! - [`W4cCount3Effect::MostLandsSacrifice`]: each player who controls the most lands, ties included,
//!   chooses lands in turn order; then all of them are sacrificed at once (CR 101.4).
//! - [`W4cCount3Effect::IfSlotWas`]: "If it was a permanent card, ...", asked before the target moves.
//!
//! The two hooks in game.rs are behind [`W4cCount3State::picks`], which only `MostLandsSacrifice` sets.
//! Every other game runs exactly as before.

use super::*;

/// What a life total becomes, counted as the effect starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount3Life {
    /// The number of cards in your library.
    YourLibrary,
    /// The highest life total among all players.
    Highest,
    /// Half your starting life total, rounded up.
    HalfStartingUp,
}

/// What a card or permanent was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount3Was {
    /// A permanent card, lands included.
    PermanentCard,
    /// An artifact, whatever made it one.
    Artifact,
}

/// This lane's effects ([`Effect::LaneW4cCount3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount3Effect {
    /// Your life total becomes that; with `everyone`, each player's does.
    LifeBecomes { everyone: bool, to: W4cCount3Life },
    /// The players in slots `a` and `b` exchange life totals.
    ExchangeLife { a: u8, b: u8 },
    /// You exchange life totals with the player in this slot. If you lost life this way, draw that
    /// many cards.
    ExchangeLifeThenDrawLost(u8),
    /// You create a `def` token as an X/X, X the difference between the life totals of the players in
    /// slots `a` and `b` now. Nothing if either is an illegal target (CR 608.2b).
    TokenLifeDifference { a: u8, b: u8, def: usize },
    /// Each player who controls the most lands sacrifices this many lands of their choice.
    MostLandsSacrifice(u8),
    /// The rest of `MostLandsSacrifice`.
    MostLandsSacrificeNext,
    /// Do `first`; then `then`, if the object in `slot` was that before `first`. Nothing without a legal
    /// object in the slot.
    IfSlotWas {
        slot: u8,
        was: W4cCount3Was,
        first: &'static [Effect],
        then: &'static [Effect],
    },
    /// Search your library for a legendary permanent card with mana value less than the source's power
    /// (as it last was, if it's gone), put it onto the battlefield, then shuffle.
    SearchLegendaryPermanentBelowPower,
    /// Exile all but the bottom card of the library of the player in this slot.
    ExileAllButBottom(u8),
}

impl W4cCount3Effect {
    /// This as an [`Effect`]. The payload is shared, as `W3cAEffect::effect`'s.
    pub fn effect(self) -> Effect {
        static ALL: std::sync::Mutex<Vec<&'static W4cCount3Effect>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&e) = all.iter().find(|e| ***e == self) {
            return Effect::LaneW4cCount3(e);
        }
        let e: &'static W4cCount3Effect = Box::leak(Box::new(self));
        all.push(e);
        Effect::LaneW4cCount3(e)
    }
}

/// This lane's conditions ([`Condition::LaneW4cCount3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount3Cond {
    /// You control permanents of this subtype with at least `n` different names.
    DifferentNames { sub: &'static str, n: u8 },
}

/// [`W4cCount3Effect::MostLandsSacrifice`] in progress.
#[derive(Clone, Debug)]
pub struct W4cCount3Picks {
    /// The players still to choose, in turn order.
    pub waiting: VecDeque<PlayerId>,
    /// How many lands each one sacrifices.
    pub n: u8,
    /// The lands chosen so far.
    pub chosen: Vec<(PlayerId, ObjId)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCount3State {
    pub picks: Option<W4cCount3Picks>,
}

impl Game {
    // ---- Life ----

    /// `p`'s life total becomes `n` (CR 119.5).
    fn w4c_count3_life_becomes(&mut self, p: PlayerId, n: i32) {
        let now = self.players[p].life;
        if n > now {
            self.gain_life(p, n - now);
        } else if n < now {
            self.lose_life(p, now - n);
        }
    }

    /// Whether `p` can gain life: `Game::gain_life`'s own checks.
    fn w4c_count3_can_gain(&self, p: PlayerId) -> bool {
        !self.life_locked(p)
            && !self.lppb_players_cant_gain_life()
            && !self
                .opponents_permanents(p)
                .any(|x| self.def_of(x).opponents_cant_gain_life && !self.lost_abilities(x))
    }

    /// `a` and `b` exchange life totals, if both can (CR 701.12).
    fn w4c_count3_exchange(&mut self, a: PlayerId, b: PlayerId) {
        let (x, y) = (self.players[a].life, self.players[b].life);
        let lower = if x < y { a } else { b };
        if x == y || self.life_locked(a) || self.life_locked(b) || !self.w4c_count3_can_gain(lower) {
            return;
        }
        self.w4c_count3_life_becomes(a, y);
        self.w4c_count3_life_becomes(b, x);
    }

    /// The players in these slots, if both are legal targets.
    fn w4c_count3_two(&self, item: &StackItem, legal: &[bool], a: u8, b: u8) -> Option<(PlayerId, PlayerId)> {
        let player = |n| {
            self.players_for(item, legal, Who::TargetPlayer(n))
                .first()
                .copied()
        };
        Some((player(a)?, player(b)?))
    }

    // ---- The most lands ----

    fn w4c_count3_lands(&self, p: PlayerId) -> usize {
        self.permanents(p).filter(|&x| self.types_of(x).land).count()
    }

    /// The lands `p` may still choose.
    fn w4c_count3_pickable(&self, p: PlayerId) -> Vec<ObjId> {
        let chosen = self.w4c_count3.picks.as_ref().map_or(&[][..], |k| &k.chosen[..]);
        self.permanents(p)
            .filter(|&x| self.types_of(x).land && !self.cant_be_sacrificed(x))
            .filter(|&x| !chosen.iter().any(|e| e.1 == x))
            .collect()
    }

    /// `Decision::SacrificeLands`' answers during `MostLandsSacrifice`.
    pub(super) fn w4c_count3_pick_actions(&self, p: PlayerId) -> Vec<Action> {
        self.w4c_count3_pickable(p)
            .into_iter()
            .map(Action::Pick)
            .collect()
    }

    /// `p` chose `c`, with `left` more to choose.
    pub(super) fn w4c_count3_picked(&mut self, p: PlayerId, c: ObjId, left: u8) {
        if let Some(k) = &mut self.w4c_count3.picks {
            k.chosen.push((p, c));
        }
        if left > 0 {
            self.ask(p, Decision::SacrificeLands { left: left - 1 });
        }
    }

    /// The next player chooses; once all have, everything chosen is sacrificed.
    fn w4c_count3_next_picker(&mut self) {
        while let Some(k) = &mut self.w4c_count3.picks {
            let n = k.n;
            let Some(q) = k.waiting.pop_front() else {
                let mut chosen = std::mem::take(&mut k.chosen);
                self.w4c_count3.picks = None;
                // A player who left meanwhile took their lands along.
                chosen.retain(|&(q, x)| {
                    let o = self.obj(x);
                    o.zone == Zone::Battlefield && o.controller == q && !self.has_left(q)
                });
                for &(_, x) in &chosen {
                    self.move_to(x, Zone::Graveyard);
                }
                for (q, x) in chosen {
                    self.sacrificed(x, q);
                }
                return;
            };
            let mine = self.w4c_count3_pickable(q);
            if mine.len() > n as usize {
                self.w4c_count3_queue(&[W4cCount3Effect::MostLandsSacrificeNext.effect()]);
                self.ask(q, Decision::SacrificeLands { left: n - 1 });
                return;
            }
            if let Some(k) = &mut self.w4c_count3.picks {
                k.chosen.extend(mine.into_iter().map(|x| (q, x)));
            }
        }
    }

    /// `effects` are the next ones of this resolution, in this order.
    fn w4c_count3_queue(&mut self, effects: &[Effect]) {
        let r = self.resolving.as_mut().expect("resolving");
        for &e in effects.iter().rev() {
            r.remaining.push_front(e);
        }
    }

    // ---- Effects and conditions ----

    pub(super) fn w4c_count3_effect(&mut self, item: &StackItem, legal: &[bool], e: &W4cCount3Effect) {
        let p = item.controller;
        let src = item.source;
        match *e {
            W4cCount3Effect::LifeBecomes { everyone, to } => {
                let seats: Vec<PlayerId> = if everyone { self.apnap().collect() } else { vec![p] };
                let n = match to {
                    W4cCount3Life::YourLibrary => self.players[p].library.len() as i32,
                    W4cCount3Life::Highest => {
                        let lives = self.apnap().map(|q| self.players[q].life);
                        lives.max().unwrap_or(self.players[p].life)
                    }
                    W4cCount3Life::HalfStartingUp => (self.starting_life + 1) / 2,
                };
                for q in seats {
                    self.w4c_count3_life_becomes(q, n);
                }
            }
            W4cCount3Effect::ExchangeLife { a, b } => {
                if let Some((a, b)) = self.w4c_count3_two(item, legal, a, b) {
                    self.w4c_count3_exchange(a, b);
                }
            }
            W4cCount3Effect::ExchangeLifeThenDrawLost(slot) => {
                let who = self.players_for(item, legal, Who::TargetPlayer(slot));
                let Some(&q) = who.first() else {
                    return;
                };
                let before = self.life_lost_now(p);
                self.w4c_count3_exchange(p, q);
                let lost = self.life_lost_now(p) - before;
                if lost > 0 {
                    self.draws_with_dredge(vec![(p, lost as u32)], false);
                }
            }
            W4cCount3Effect::TokenLifeDifference { a, b, def } => {
                let Some((a, b)) = self.w4c_count3_two(item, legal, a, b) else {
                    return;
                };
                let n = (self.players[a].life - self.players[b].life).abs();
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.obj_mut(t).copy_base_pt = Some((n, n));
                }
            }
            W4cCount3Effect::MostLandsSacrifice(n) => {
                let most = self.apnap().map(|q| self.w4c_count3_lands(q)).max().unwrap_or(0);
                if n > 0 && most > 0 {
                    let waiting = self
                        .apnap()
                        .filter(|&q| self.w4c_count3_lands(q) == most)
                        .collect();
                    self.w4c_count3.picks = Some(W4cCount3Picks {
                        waiting,
                        n,
                        chosen: Vec::new(),
                    });
                    self.w4c_count3_next_picker();
                }
            }
            W4cCount3Effect::MostLandsSacrificeNext => self.w4c_count3_next_picker(),
            W4cCount3Effect::IfSlotWas {
                slot,
                was,
                first,
                then,
            } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let was = match was {
                    W4cCount3Was::PermanentCard => self.def_of(x).types.is_permanent(),
                    W4cCount3Was::Artifact => self.types_of(x).artifact,
                };
                if was {
                    self.w4c_count3_queue(then);
                }
                self.w4c_count3_queue(first);
            }
            W4cCount3Effect::SearchLegendaryPermanentBelowPower => {
                let o = self.obj(src);
                let here = o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc);
                let power = if here { self.power(src) } else { o.last_power };
                let what = SearchFor::W4cCount3LegendaryPermanentMvBelow(power);
                let to = SearchTo::Battlefield { tapped: false };
                self.ask(p, Decision::Search { what, to, left: 1 });
            }
            W4cCount3Effect::ExileAllButBottom(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    let cards: Vec<ObjId> = self.players[q].library.iter().skip(1).rev().copied().collect();
                    for c in cards {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
        }
    }

    /// `Condition::LaneW4cCount3`.
    pub(super) fn w4c_count3_condition(&self, c: &W4cCount3Cond, you: PlayerId) -> bool {
        match *c {
            W4cCount3Cond::DifferentNames { sub, n } => {
                let mut names: Vec<&str> = self
                    .permanents(you)
                    .filter(|&x| self.has_subtype(x, sub))
                    .map(|x| self.name_of(x))
                    .filter(|name| !name.is_empty()) // face down: no name (CR 708.2a)
                    .collect();
                names.sort_unstable();
                names.dedup();
                names.len() >= n as usize
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CardDef, CommanderOptions};
    use std::sync::Arc;

    const LEADER: usize = 0;
    const BEAR: usize = 1;
    const TOKEN: usize = 2; // a 0/0 token
    const FEND: usize = 3; // "Your opponents can't gain life."

    fn defs() -> Arc<Vec<CardDef>> {
        let mut leader = CardDef::creature("Leader", "{9}", 1, 1, Keywords::NONE);
        leader.types.legendary = true;
        let mut token = CardDef::creature("Token", "", 0, 0, Keywords::NONE);
        token.token = true;
        let mut fend = CardDef::creature("Fend", "{B}", 1, 1, Keywords::NONE);
        fend.opponents_cant_gain_life = true;
        Arc::new(vec![
            leader,
            CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE),
            token,
            fend,
        ])
    }

    /// Four seats, life totals 40, 25, 10 and 30, 30 Bears in each deck.
    fn game() -> Game {
        let deck = vec![BEAR; 30];
        let decks: Vec<&[usize]> = (0..4).map(|_| deck.as_slice()).collect();
        let cmd: Vec<&[usize]> = (0..4).map(|_| [LEADER].as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs(), &decks, &cmd, options, 7, 0);
        for (p, life) in [40, 25, 10, 30].into_iter().enumerate() {
            g.players[p].life = life;
        }
        g
    }

    fn life(g: &Game) -> Vec<i32> {
        (0..4).map(|p| g.players[p].life).collect()
    }

    /// Profane Transfusion's two effects by player 0 on seats 1 and 2.
    fn transfuse(g: &mut Game, legal: [bool; 2]) {
        let src = g.add_card(0, BEAR, Zone::Graveyard);
        let item = StackItem {
            kind: StackKind::Trigger(0),
            targets: vec![Chosen::Player(1), Chosen::Player(2)],
            ..Game::casting(src, 0)
        };
        g.w4c_count3_effect(&item, &legal, &W4cCount3Effect::ExchangeLife { a: 0, b: 1 });
        let token = W4cCount3Effect::TokenLifeDifference {
            a: 0,
            b: 1,
            def: TOKEN,
        };
        g.w4c_count3_effect(&item, &legal, &token);
    }

    /// The power and toughness of each of player 0's tokens.
    fn tokens(g: &Game) -> Vec<(i32, i32)> {
        g.permanents(0)
            .filter(|&x| g.is_token(x))
            .map(|x| (g.power(x), g.toughness(x)))
            .collect()
    }

    #[test]
    fn two_players_exchange_life_and_the_token_is_the_difference() {
        let mut g = game();
        transfuse(&mut g, [true, true]);
        assert_eq!(life(&g), vec![40, 10, 25, 30]);
        assert_eq!((g.life_lost_now(1), g.life_gained_this_turn[2]), (15, 15));
        assert_eq!(tokens(&g), vec![(15, 15)]);
    }

    #[test]
    fn no_exchange_if_one_cant_gain_life() {
        // Seat 2 would gain, and can't: seat 1 loses nothing (CR 119.7).
        let mut g = game();
        g.add_card(0, FEND, Zone::Battlefield);
        transfuse(&mut g, [true, true]);
        assert_eq!(life(&g), vec![40, 25, 10, 30]);
        assert_eq!(g.life_lost_now(1), 0);
        assert_eq!(tokens(&g), vec![(15, 15)], "the difference is still 15");

        // Seat 1's own: only its opponents can't gain, seat 2 among them.
        let mut g = game();
        g.add_card(1, FEND, Zone::Battlefield);
        transfuse(&mut g, [true, true]);
        assert_eq!(life(&g), vec![40, 25, 10, 30]);

        // Seat 2's own: seat 1 can't gain, but it's the one losing.
        let mut g = game();
        g.add_card(2, FEND, Zone::Battlefield);
        transfuse(&mut g, [true, true]);
        assert_eq!(life(&g), vec![40, 10, 25, 30]);
    }

    #[test]
    fn no_exchange_if_one_life_total_cant_change() {
        for locked in [1, 2] {
            let mut g = game();
            g.life_locked_until[locked] = Some(g.turn + 1);
            transfuse(&mut g, [true, true]);
            assert_eq!(life(&g), vec![40, 25, 10, 30], "seat {locked}");
            assert_eq!(tokens(&g), vec![(15, 15)]);
        }
    }

    #[test]
    fn nothing_with_an_illegal_target() {
        let mut g = game();
        transfuse(&mut g, [true, false]);
        assert_eq!(life(&g), vec![40, 25, 10, 30]);
        assert!(tokens(&g).is_empty());
    }

    #[test]
    fn exile_all_but_the_bottom_card_of_one_library() {
        let mut g = game();
        let sizes = |g: &Game| -> Vec<usize> { (0..4).map(|p| g.players[p].library.len()).collect() };
        let before = sizes(&g);
        let bottom = g.players[2].library[0];
        let src = g.add_card(0, BEAR, Zone::Battlefield);
        let item = StackItem {
            kind: StackKind::Trigger(0),
            targets: vec![Chosen::Player(2)],
            ..Game::casting(src, 0)
        };
        for _ in 0..2 {
            // The second time there's only the bottom card.
            g.w4c_count3_effect(&item, &[true], &W4cCount3Effect::ExileAllButBottom(0));
            assert_eq!(g.players[2].library, vec![bottom]);
            assert_eq!(g.exile.len(), before[2] - 1);
        }
        assert_eq!(sizes(&g), vec![before[0], before[1], 1, before[3]]);
    }
}
