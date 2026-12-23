//! Push 4 core, lane small: several small mechanics, each in its own section below and using
//! nothing of the others', so that one can be taken out alone (its effect, its `W4cSmallAsk`
//! kinds, its fields of [`W4cSmallState`] and [`W4cSmallExt`], and its hook if it has one).
//!
//! - Exchanging your life total with the source's toughness (Tree of Redemption).
//! - The source explores; each creature of a subtype explores (CR 701.44; Jenny, Hakbal).
//! - Amass for the cards in your hand (Commence the Endgame). Which Army is lane P's question.
//! - "Choose X. You may choose the same mode more than once." (Doomsday Confluence, CR 700.2d):
//!   chosen as the spell is cast, one `Mode` at a time, kept in `StackItem::division` as how often
//!   each mode was chosen (the spell has no targets), so a copy has them too (CR 707.10).
//! - Read ahead (CR 702.155): the Saga's controller chooses the chapter it starts on, before
//!   anyone can act. Chapters below it don't trigger.
//! - Guesses: a secret number (The Toymaker's Trap) or a card in hand (The Seventh Doctor). What was
//!   chosen is only in [`W4cSmallState::guess`] and lane MD's `SecretVote`, which no observation,
//!   decision, legal action of another player or event shows; `Game::determinize` replaces it for
//!   everyone but the player who chose it.
//!
//! Every question is a `Decision::LpPbAsk` with `LpPbWhy::W4cSmall`, answered with existing actions.
//! Every hook is behind [`W4cSmallState::on`], which only the lane's own cards set.

use super::*;

/// The lane's text on a card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cSmallExt {
    /// Turns the lane's hooks on; every card using one sets it.
    pub on: bool,
    /// "Read ahead" (a Saga).
    pub read_ahead: bool,
    /// "Sagas you control have read ahead."
    pub your_sagas_read_ahead: bool,
}

/// The lane's effects ([`Effect::LaneW4cSmall`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSmallEffect {
    /// "Exchange your life total with this creature's toughness."
    ExchangeYourLifeWithToughness,
    /// "It explores": the source.
    SourceExplores,
    /// "Each [subtype] creature you control explores", in the order you choose.
    EachExplores(&'static str),
    /// "You may put a land card from your hand onto the battlefield. If you don't, draw a card."
    MayPutLandElseDraw,
    /// "Amass [subtype] X, where X is the number of cards in your hand."
    AmassHandSize { subtype: &'static str, def: usize },
    /// Doomsday Confluence's chosen modes, in printed order; `dalek`: its token.
    DoomsdayModes { dalek: usize },
    /// "Each player sacrifices a nonartifact creature of their choice."
    EachSacrificesNonartifactCreature,
    /// "Secretly choose a number between 1 and 5 that hasn't been chosen. If you do, an opponent
    /// guesses which number you chose, ..." (The Toymaker's Trap, the rest of its text too).
    SecretNumberGuess,
    /// "Choose a card in your hand. Defending player guesses whether that card's mana value is
    /// greater than" `than`. "If they guessed wrong, you may cast it without paying its mana cost."
    /// `clue`: "If you don't cast a spell this way, investigate."
    GuessCardValue { than: W4cSmallThan, clue: Option<usize> },
}

/// What a guessed card's mana value is compared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSmallThan {
    Fixed(u32),
    ArtifactsYouControl,
}

/// What a `LpPbWhy::W4cSmall` question is. Never says anything secret: every seat sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSmallAsk {
    /// `Pick` which of your creatures explores next.
    ExploreNext,
    /// The nonland card revealed by exploring (public): `Yes` puts it into your graveyard, `No` back.
    Explored(ObjId),
    /// `Pick` a land card from your hand to put onto the battlefield, or `No` (draw a card).
    PutLand,
    /// `Mode(0..=2)`: the next of Doomsday Confluence's X modes, as printed.
    ChooseMode,
    /// `Pick` the nonartifact creature you'll sacrifice.
    Sacrifice,
    /// `Mode(n)`: the Saga starts on chapter `n`.
    ReadAhead(ObjId),
    /// `Mode(n)`: secretly choose the number `n`.
    SecretNumber,
    /// `ChoosePlayer`: the opponent who guesses.
    WhoGuesses,
    /// `Mode(n)`: guess the number `n`.
    GuessNumber,
    /// `Pick` a card in your hand, unseen by the others.
    SecretCard,
    /// `Yes`: guess that the card's mana value is greater than the number. `No`: that it isn't.
    GuessGreater,
    /// `Yes`: cast the card (offered only if they guessed wrong and it can be cast). `No`: don't.
    /// Asked whatever the guess was, so that nobody else learns whether it was right.
    CastGuessed,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cSmallState {
    /// Whether any object has been a card with [`W4cSmallExt::on`].
    pub on: bool,
    /// Exploring: the creatures still to explore, with their zcc.
    exploring: Vec<(ObjId, u32)>,
    /// Doomsday Confluence being cast: the entry, and how often each mode was chosen so far.
    modes: Option<(StackItem, [u8; 3])>,
    /// "Each player sacrifices": the players still to choose, and the creatures chosen.
    sacrifice: Option<(Vec<PlayerId>, Vec<ObjId>)>,
    /// Sagas (with their zcc) whose chapter is still to be chosen.
    read_ahead: Vec<(ObjId, u32)>,
    /// Who gets priority once it is.
    read_ahead_then: PlayerId,
    /// The guess in progress. Secret.
    guess: Option<Guess>,
    /// The numbers chosen before for each Toymaker's Trap (with its zcc). All revealed.
    pub revealed_numbers: Vec<(ObjId, u32, u8)>,
    /// The card a guess lets its owner cast, while that window is open: (card, its zcc, player, the
    /// Clue token if they don't).
    window: Option<(ObjId, u32, PlayerId, Option<usize>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Secret {
    /// Not chosen yet.
    None,
    Number(u8),
    Card(ObjId),
}

#[derive(Clone, Debug)]
struct Guess {
    source: ObjId,
    /// The source's zcc.
    zcc: u32,
    /// Who chose the secret, and who guesses.
    player: PlayerId,
    guesser: PlayerId,
    secret: Secret,
    /// For a card: the number its mana value is compared with, the answer (greater?), the Clue.
    than: u32,
    said: Option<bool>,
    clue: Option<usize>,
}

const NUMBERS: std::ops::RangeInclusive<u8> = 1..=5;

impl Game {
    pub(super) fn w4cs_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cs.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w4c_small.on);
    }

    fn w4cs_ask(&mut self, p: PlayerId, source: ObjId, k: W4cSmallAsk) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W4cSmall(k),
            },
        );
    }

    pub(super) fn w4cs_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSmallEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cSmallEffect::ExchangeYourLifeWithToughness => self.w4cs_exchange_life(item),
            W4cSmallEffect::SourceExplores => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                self.w4cs.exploring = vec![(src, zcc)];
                self.w4cs_explore_next(p, src);
            }
            W4cSmallEffect::EachExplores(sub) => {
                self.w4cs.exploring = self
                    .creatures(p)
                    .filter(|&c| self.has_subtype(c, sub))
                    .map(|c| (c, self.obj(c).zcc))
                    .collect();
                self.w4cs_explore_next(p, src);
            }
            W4cSmallEffect::MayPutLandElseDraw => {
                if self.w4cs_hand_lands(p).is_empty() {
                    self.draw(p);
                } else {
                    self.w4cs_ask(p, src, W4cSmallAsk::PutLand);
                }
            }
            W4cSmallEffect::AmassHandSize { subtype, def } => {
                let n = self.players[p].hand.len().min(u8::MAX as usize) as u8;
                self.run_effect(item, legal, Effect::Amass { subtype, n, def });
            }
            W4cSmallEffect::DoomsdayModes { dalek } => self.w4cs_doomsday(item, dalek),
            W4cSmallEffect::EachSacrificesNonartifactCreature => {
                self.w4cs.sacrifice = Some((self.apnap().collect(), Vec::new()));
                self.w4cs_sacrifice_next(src);
            }
            W4cSmallEffect::SecretNumberGuess => self.w4cs_secret_number(item),
            W4cSmallEffect::GuessCardValue { than, clue } => self.w4cs_secret_card(item, than, clue),
        }
    }

    /// `LpPbWhy::W4cSmall`'s answers.
    pub(super) fn w4cs_legal(&self, p: PlayerId, k: W4cSmallAsk) -> Vec<Action> {
        match k {
            W4cSmallAsk::ExploreNext => self.w4cs.exploring.iter().map(|e| Action::Pick(e.0)).collect(),
            W4cSmallAsk::Explored(_) | W4cSmallAsk::GuessGreater => vec![Action::Yes, Action::No],
            W4cSmallAsk::PutLand => self
                .w4cs_hand_lands(p)
                .into_iter()
                .map(Action::Pick)
                .chain([Action::No])
                .collect(),
            W4cSmallAsk::ChooseMode => (0..3).map(Action::Mode).collect(),
            W4cSmallAsk::Sacrifice => self
                .w4cs_sacrifice_options(p)
                .into_iter()
                .map(Action::Pick)
                .collect(),
            W4cSmallAsk::ReadAhead(saga) => (1..=self.final_chapter(saga)).map(Action::Mode).collect(),
            W4cSmallAsk::SecretNumber => self.w4cs_numbers_left().into_iter().map(Action::Mode).collect(),
            W4cSmallAsk::WhoGuesses => self.opponents(p).map(Action::ChoosePlayer).collect(),
            W4cSmallAsk::GuessNumber => NUMBERS.map(Action::Mode).collect(),
            W4cSmallAsk::SecretCard => self.players[p].hand.iter().copied().map(Action::Pick).collect(),
            W4cSmallAsk::CastGuessed => {
                let mut v = Vec::new();
                if self.w4cs_may_cast_guessed() {
                    v.push(Action::Yes);
                }
                v.push(Action::No);
                v
            }
        }
    }

    /// The questions asked while no spell or ability resolves (`decide` answers them first).
    pub(super) fn w4cs_outside_resolution(k: W4cSmallAsk) -> bool {
        matches!(k, W4cSmallAsk::ChooseMode | W4cSmallAsk::ReadAhead(_))
    }

    pub(super) fn w4cs_decide(&mut self, source: ObjId, p: PlayerId, k: W4cSmallAsk, a: Action) {
        match (k, a) {
            (W4cSmallAsk::ExploreNext, Action::Pick(c)) => {
                if let Some(i) = self.w4cs.exploring.iter().position(|e| e.0 == c) {
                    let e = self.w4cs.exploring.remove(i);
                    self.w4cs_explore(p, source, e);
                }
            }
            (W4cSmallAsk::Explored(card), a) => {
                if a == Action::Yes && self.obj(card).zone == Zone::Library {
                    self.move_to(card, Zone::Graveyard);
                }
                self.w4cs_explore_next(p, source);
            }
            (W4cSmallAsk::PutLand, Action::Pick(c)) => self.move_to(c, Zone::Battlefield),
            (W4cSmallAsk::PutLand, _) => self.draw(p),
            (W4cSmallAsk::ChooseMode, Action::Mode(m)) => self.w4cs_mode_chosen(m),
            (W4cSmallAsk::Sacrifice, Action::Pick(c)) => {
                if let Some(s) = self.w4cs.sacrifice.as_mut() {
                    s.1.push(c);
                }
                self.w4cs_sacrifice_next(source);
            }
            (W4cSmallAsk::ReadAhead(saga), Action::Mode(n)) => {
                self.w4cs_start_on_chapter(saga, n);
                let then = self.w4cs.read_ahead_then;
                self.give_priority(then);
            }
            (W4cSmallAsk::SecretNumber, Action::Mode(n)) => self.w4cs_number_chosen(n),
            (W4cSmallAsk::WhoGuesses, Action::ChoosePlayer(q)) => {
                if let Some(g) = self.w4cs.guess.as_mut() {
                    g.guesser = q;
                }
                self.w4cs_ask(q, source, W4cSmallAsk::GuessNumber);
            }
            (W4cSmallAsk::GuessNumber, Action::Mode(n)) => self.w4cs_number_guessed(Some(n)),
            (W4cSmallAsk::SecretCard, Action::Pick(c)) => self.w4cs_card_chosen(c),
            (W4cSmallAsk::GuessGreater, a) => self.w4cs_card_guessed(a == Action::Yes),
            (W4cSmallAsk::CastGuessed, a) => self.w4cs_cast_guessed(a == Action::Yes),
            _ => {}
        }
    }

    /// `q`, who was to answer the lane's question, left the game (CR 800.4a): what was waiting for
    /// them goes on without them. Called with no decision pending, during a resolution or not.
    pub(super) fn w4cs_left(&mut self, q: PlayerId) {
        self.w4cs.modes = None; // theirs, so the spell left with them
        self.w4cs.exploring.clear();
        if let Some(g) = self.w4cs.guess.clone() {
            if g.player == q {
                self.w4cs.guess = None;
                self.mpmd_close();
            } else if self.resolving.is_some() {
                match g.secret {
                    Secret::Number(_) => self.w4cs_number_guessed(None),
                    _ => {
                        self.mpmd_close();
                        self.w4cs_ask(g.player, g.source, W4cSmallAsk::CastGuessed);
                    }
                }
            }
        }
        if self.w4cs.sacrifice.is_some() && self.resolving.is_some() {
            let source = self.resolving.as_ref().map(|r| r.item.source);
            self.w4cs_sacrifice_next(source.expect("resolving"));
        }
    }

    // ---------------------------------------------------------------- life and toughness

    /// Tree of Redemption (CR 701.12), as lane N's for a target player. If the creature is gone, or
    /// the life total can't become its toughness, nothing is exchanged (CR 701.12a, 119.7, 119.8).
    fn w4cs_exchange_life(&mut self, item: &StackItem) {
        let (src, p) = (item.source, item.controller);
        let zcc = self.obj(src).zcc;
        if self.obj(src).zone != Zone::Battlefield
            || item.source_zcc.is_some_and(|z| z != zcc)
            || self.life_locked(p)
        {
            return;
        }
        let (toughness, life) = (self.toughness(src), self.players[p].life);
        let cant_gain = || {
            self.lppb_players_cant_gain_life()
                || self
                    .opponents_permanents(p)
                    .any(|x| self.def_of(x).opponents_cant_gain_life && !self.lost_abilities(x))
        };
        if toughness > life && cant_gain() {
            return;
        }
        if toughness > life {
            self.gain_life(p, toughness - life);
        } else if toughness < life {
            self.lose_life(p, life - toughness);
        }
        self.lpn.toughness.retain(|e| e.0 != src || e.1 == zcc);
        self.lpn.toughness.push((src, zcc, life));
    }

    // ---------------------------------------------------------------- explore

    /// The next of `W4cSmallState::exploring` explores: `p` chooses which, if several are left.
    fn w4cs_explore_next(&mut self, p: PlayerId, source: ObjId) {
        while self.decision.is_none() {
            match self.w4cs.exploring.len() {
                0 => return,
                1 => {
                    let e = self.w4cs.exploring.remove(0);
                    self.w4cs_explore(p, source, e);
                }
                _ => return self.w4cs_ask(p, source, W4cSmallAsk::ExploreNext),
            }
        }
    }

    /// `c` explores (CR 701.44a). If it has left the battlefield, its last controller still reveals
    /// the card and may put it into their graveyard; no counter is put on anything. With an empty
    /// library it just gets the counter.
    fn w4cs_explore(&mut self, by: PlayerId, source: ObjId, (c, zcc): (ObjId, u32)) {
        let here = self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc;
        let p = if here { self.obj(c).controller } else { by };
        let top = self.players[p].library.last().copied();
        if let Some(x) = top.filter(|&x| self.def_of(x).types.land) {
            self.move_to(x, Zone::Hand);
        } else {
            if here {
                self.add_counters(c, 1);
            }
            if let Some(x) = top {
                self.w4cs_ask(p, source, W4cSmallAsk::Explored(x));
            }
        }
        if self.decision.is_none() {
            self.w4cs_explore_next(by, source);
        }
    }

    fn w4cs_hand_lands(&self, p: PlayerId) -> Vec<ObjId> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| self.def_of(c).types.land).collect()
    }

    // ---------------------------------------------------------------- choose X modes

    /// `item`, a spell about to be paid for, is Doomsday Confluence with X modes still to choose:
    /// asks for the next one (CR 601.2b). `finish_cast` runs again after the last.
    pub(super) fn w4cs_asks_modes(&mut self, item: &StackItem) -> bool {
        let chooses = |e: &Effect| matches!(e, Effect::LaneW4cSmall(W4cSmallEffect::DoomsdayModes { .. }));
        if item.x == 0 || !item.division.is_empty() || !self.ability_of(item).effects.iter().any(chooses) {
            return false;
        }
        self.w4cs.modes = Some((item.clone(), [0; 3]));
        self.w4cs_ask(item.controller, item.source, W4cSmallAsk::ChooseMode);
        true
    }

    fn w4cs_mode_chosen(&mut self, m: u8) {
        let Some((mut item, mut times)) = self.w4cs.modes.take() else {
            return;
        };
        times[m as usize % 3] += 1;
        if times.iter().sum::<u8>() < item.x {
            let (p, card) = (item.controller, item.source);
            self.w4cs.modes = Some((item, times));
            return self.w4cs_ask(p, card, W4cSmallAsk::ChooseMode);
        }
        item.division = times.to_vec();
        self.finish_cast(item);
    }

    /// The chosen modes, in printed order (CR 608.2c), each as often as it was chosen.
    fn w4cs_doomsday(&mut self, item: &StackItem, dalek: usize) {
        let modes = [
            Effect::LaneW4cSmall(W4cSmallEffect::EachSacrificesNonartifactCreature),
            Effect::CreateToken {
                who: Who::You,
                def: dalek,
                n: 1,
            },
            Effect::Discard {
                who: Who::EachOpponent,
                n: 1,
            },
        ];
        let Some(r) = self.resolving.as_mut() else {
            return;
        };
        for (e, &times) in modes.into_iter().zip(&item.division).rev() {
            for _ in 0..times {
                r.remaining.push_front(e);
            }
        }
    }

    fn w4cs_sacrifice_options(&self, q: PlayerId) -> Vec<ObjId> {
        self.creatures(q)
            .filter(|&x| !self.types_of(x).artifact && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// The next player chooses (CR 101.4); after the last, all the creatures are sacrificed together.
    fn w4cs_sacrifice_next(&mut self, source: ObjId) {
        while let Some((left, chosen)) = self.w4cs.sacrifice.as_mut() {
            if left.is_empty() {
                let chosen = std::mem::take(chosen);
                self.w4cs.sacrifice = None;
                let chosen: Vec<(ObjId, PlayerId)> = chosen
                    .into_iter()
                    .filter(|&x| self.obj(x).zone == Zone::Battlefield)
                    .map(|x| (x, self.obj(x).controller))
                    .collect();
                for &(x, _) in &chosen {
                    self.move_to(x, Zone::Graveyard);
                }
                for (x, q) in chosen {
                    self.sacrificed(x, q);
                }
                return;
            }
            let q = left.remove(0);
            if self.has_left(q) {
                continue;
            }
            match self.w4cs_sacrifice_options(q).as_slice() {
                [] => {}
                &[x] => {
                    if let Some(s) = self.w4cs.sacrifice.as_mut() {
                        s.1.push(x); // no choice to make
                    }
                }
                _ => return self.w4cs_ask(q, source, W4cSmallAsk::Sacrifice),
            }
        }
    }

    // ---------------------------------------------------------------- read ahead

    /// `id`, a Saga that just entered, has read ahead (its own, or from a permanent its controller
    /// has): its first lore counters wait for the choice (CR 702.155a, 714.3a). With one chapter
    /// there is nothing to choose.
    pub(super) fn w4cs_reads_ahead(&mut self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        let has = self.def_of(id).lp_pb.w4c_small.read_ahead
            || self.permanents(p).any(|x| {
                x != id && self.def_of(x).lp_pb.w4c_small.your_sagas_read_ahead && !self.lost_abilities(x)
            });
        if !has || self.final_chapter(id) < 2 {
            return false;
        }
        let zcc = self.obj(id).zcc;
        if !self.w4cs.read_ahead.contains(&(id, zcc)) {
            self.w4cs.read_ahead.push((id, zcc)); // once, also if its entering is doubled
        }
        true
    }

    /// Asks for the starting chapter of a Saga that entered, before `then` gets priority.
    pub(super) fn w4cs_ask_read_ahead(&mut self, then: PlayerId) -> bool {
        while !self.w4cs.read_ahead.is_empty() {
            let (id, zcc) = self.w4cs.read_ahead.remove(0);
            let o = self.obj(id);
            if o.zone != Zone::Battlefield || o.zcc != zcc {
                continue;
            }
            let p = o.controller;
            self.w4cs.read_ahead_then = then;
            self.w4cs_ask(p, id, W4cSmallAsk::ReadAhead(id));
            return true;
        }
        false
    }

    /// The Saga gets `n` lore counters at once: only chapter `n` triggers (CR 702.155b).
    fn w4cs_start_on_chapter(&mut self, id: ObjId, n: u8) {
        self.obj_mut(id).lore = n;
        let p = self.obj(id).controller;
        self.counters_placed(p, n as i32);
        let chapters: Vec<usize> = (0..self.def_of(id).triggers.len())
            .filter(|&i| self.def_of(id).triggers[i].when == When::Chapter(n))
            .collect();
        for i in chapters {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(i),
                ..Game::casting(id, p)
            });
        }
    }

    // ---------------------------------------------------------------- guesses

    /// The numbers the guess's source hasn't had chosen yet.
    fn w4cs_numbers_left(&self) -> Vec<u8> {
        let Some(g) = &self.w4cs.guess else {
            return Vec::new();
        };
        NUMBERS
            .filter(|&n| !self.w4cs.revealed_numbers.contains(&(g.source, g.zcc, n)))
            .collect()
    }

    fn w4cs_secret_number(&mut self, item: &StackItem) {
        let (source, player) = (item.source, item.controller);
        self.w4cs.guess = Some(Guess {
            source,
            zcc: item.source_zcc.unwrap_or(self.obj(source).zcc),
            player,
            guesser: player,
            secret: Secret::None,
            than: 0,
            said: None,
            clue: None,
        });
        if self.w4cs_numbers_left().is_empty() {
            self.w4cs.guess = None; // every number has been chosen
            return;
        }
        self.mpmd_open(source, vec![player]);
        self.w4cs_ask(player, source, W4cSmallAsk::SecretNumber);
    }

    fn w4cs_number_chosen(&mut self, n: u8) {
        let Some(g) = self.w4cs.guess.as_mut() else {
            return;
        };
        g.secret = Secret::Number(n);
        let (source, p) = (g.source, g.player);
        self.mpmd_voted(p, SecretChoice::Number(n));
        let them: Vec<PlayerId> = self.opponents(p).collect();
        match them.as_slice() {
            [] => self.w4cs_number_guessed(None),
            &[q] => {
                if let Some(g) = self.w4cs.guess.as_mut() {
                    g.guesser = q;
                }
                self.w4cs_ask(q, source, W4cSmallAsk::GuessNumber);
            }
            _ => self.w4cs_ask(p, source, W4cSmallAsk::WhoGuesses),
        }
    }

    /// The guess is in (`None`: whoever was to guess is gone): the number is revealed, then the rest
    /// of The Toymaker's Trap's text.
    fn w4cs_number_guessed(&mut self, said: Option<u8>) {
        let Some(g) = self.w4cs.guess.take() else {
            return;
        };
        let Secret::Number(n) = g.secret else {
            return self.mpmd_close();
        };
        self.mpmd_reveal();
        self.w4cs.revealed_numbers.push((g.source, g.zcc, n));
        match said {
            Some(k) if k != n => {
                self.lose_life(g.guesser, k as i32);
                if !self.has_left(g.player) {
                    self.draw(g.player);
                }
            }
            Some(_) if self.obj(g.source).zcc == g.zcc => self.sacrifice_chosen(g.player, &[g.source]),
            _ => {}
        }
    }

    /// The defending player of the attack that triggered `item`: also once the attacker has left
    /// combat or the battlefield.
    fn w4cs_defending(&self, item: &StackItem) -> PlayerId {
        let attacked = self
            .combat
            .as_ref()
            .and_then(|c| c.attacked.iter().find(|e| e.0 == item.source))
            .map(|e| e.1);
        item.about
            .or(attacked)
            .unwrap_or_else(|| self.damaged_player(item))
    }

    fn w4cs_secret_card(&mut self, item: &StackItem, than: W4cSmallThan, clue: Option<usize>) {
        let (source, player) = (item.source, item.controller);
        if self.players[player].hand.is_empty() {
            return self.w4cs_clue_next(clue); // no card, no guess, nothing cast
        }
        let than = match than {
            W4cSmallThan::Fixed(n) => n,
            W4cSmallThan::ArtifactsYouControl => self
                .permanents(player)
                .filter(|&x| self.types_of(x).artifact)
                .count() as u32,
        };
        self.w4cs.guess = Some(Guess {
            source,
            zcc: self.obj(source).zcc,
            player,
            guesser: self.w4cs_defending(item),
            secret: Secret::None,
            than,
            said: None,
            clue,
        });
        self.mpmd_open(source, vec![player]);
        self.w4cs_ask(player, source, W4cSmallAsk::SecretCard);
    }

    fn w4cs_card_chosen(&mut self, c: ObjId) {
        let Some(g) = self.w4cs.guess.as_mut() else {
            return;
        };
        g.secret = Secret::Card(c);
        let (source, p, q) = (g.source, g.player, g.guesser);
        self.mpmd_voted(p, SecretChoice::Object(c));
        if self.has_left(q) {
            self.mpmd_close(); // nobody guesses
            self.w4cs_ask(p, source, W4cSmallAsk::CastGuessed);
        } else {
            self.w4cs_ask(q, source, W4cSmallAsk::GuessGreater);
        }
    }

    fn w4cs_card_guessed(&mut self, greater: bool) {
        self.mpmd_close(); // the card isn't revealed
        let Some(g) = self.w4cs.guess.as_mut() else {
            return;
        };
        g.said = Some(greater);
        let (source, p) = (g.source, g.player);
        self.w4cs_ask(p, source, W4cSmallAsk::CastGuessed);
    }

    /// A card's mana value in a hand: X is 0, and a split card has both halves' (CR 202.3).
    fn w4cs_hand_mv(&self, c: ObjId) -> u32 {
        let d = self.def_of(c);
        let both = d.subsystems.split_card || d.aftermath || d.zones.room;
        let other = d
            .omen
            .as_ref()
            .filter(|_| both)
            .map_or(0, |o| o.cost.mana_value());
        d.cost.mana_value() + other
    }

    /// The guess was wrong, and the card can be cast now.
    fn w4cs_may_cast_guessed(&self) -> bool {
        let Some(g) = &self.w4cs.guess else {
            return false;
        };
        let (Secret::Card(c), Some(said)) = (g.secret, g.said) else {
            return false;
        };
        if self.obj(c).zone != Zone::Hand || said == (self.w4cs_hand_mv(c) > g.than) {
            return false;
        }
        let mut then = self.clone();
        then.w4cs_open_window(g.player, c, None);
        !then.free_cast_actions(g.player).is_empty()
    }

    fn w4cs_open_window(&mut self, p: PlayerId, c: ObjId, clue: Option<usize>) {
        self.w4cs.window = Some((c, self.obj(c).zcc, p, clue));
        self.obj_mut(c).cast_free = true;
        self.free_casts = vec![c];
        self.free_caster = p;
        self.free_casts_one = true;
    }

    fn w4cs_cast_guessed(&mut self, cast: bool) {
        self.mpmd_close();
        let Some(g) = self.w4cs.guess.take() else {
            return;
        };
        match g.secret {
            // Cast as the ability finishes resolving (CR 608.2g).
            Secret::Card(c) if cast => self.w4cs_open_window(g.player, c, g.clue),
            _ => self.w4cs_clue_next(g.clue),
        }
    }

    /// "If you don't cast a spell this way, investigate", next in the resolving ability.
    fn w4cs_clue_next(&mut self, clue: Option<usize>) {
        if let (Some(def), Some(r)) = (clue, self.resolving.as_mut()) {
            r.remaining.push_front(Effect::Investigate { def, n: 1 });
        }
    }

    /// In the window a guess opened, only casting without paying the mana cost (CR 118.9a): no
    /// other alternative cost, and X is 0 (CR 107.3b).
    pub(super) fn w4cs_filter_casts(&self, v: &mut Vec<Action>) {
        if self.w4cs.window.is_some() {
            v.retain(|a| {
                !matches!(
                    a,
                    Action::CastX(_, 1..) | Action::CastAlternative(_) | Action::CastFlashback(_)
                )
            });
        }
    }

    /// The free-cast window closes: if it was a guess's and the card is still in hand, it wasn't
    /// cast.
    pub(super) fn w4cs_window_closing(&mut self) {
        let Some((c, zcc, p, clue)) = self.w4cs.window.take() else {
            return;
        };
        let o = self.obj(c);
        if o.zone != Zone::Hand || o.zcc != zcc {
            return;
        }
        if let Some(def) = clue {
            let item = Game::casting(c, p);
            self.run_effect(&item, &[], Effect::Investigate { def, n: 1 });
        }
    }

    /// `Game::determinize` for `viewer`: a card revealed by exploring stays as it is; a card chosen
    /// secretly by someone else is as unknown as the rest of that hand, whatever refers to it; and a
    /// number chosen secretly by someone else becomes any number it could be.
    pub(super) fn w4cs_hide(&mut self, viewer: PlayerId, pinned: &mut Vec<ObjId>, rng: &mut Rng) {
        if let Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cSmall(W4cSmallAsk::Explored(c)),
            ..
        }) = self.decision
        {
            pinned.push(c);
        }
        if let Some((c, _, p, _)) = self.w4cs.window {
            if p != viewer {
                pinned.retain(|&x| x != c);
            }
        }
        let options = self.w4cs_numbers_left();
        let Some(g) = self.w4cs.guess.as_mut().filter(|g| g.player != viewer) else {
            return;
        };
        match g.secret {
            Secret::None => {}
            Secret::Card(c) => pinned.retain(|&x| x != c),
            Secret::Number(_) => {
                let n = options[rng.below(options.len())];
                g.secret = Secret::Number(n);
                if let Some(v) = self.mpmd.vote.as_mut() {
                    for c in &mut v.choices {
                        c.1 = SecretChoice::Number(n);
                    }
                }
            }
        }
    }
}
