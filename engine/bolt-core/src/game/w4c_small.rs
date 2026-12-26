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
//!   anyone can act. The turn it entered, a chapter triggers only with exactly its number of counters.
//! - Amass by the instants and sorceries in a graveyard (The Mouth of Sauron), by the source's last
//!   known power (Rhovanion Rampager), or more if the spell was cast from a graveyard (Tidings of War).
//! - +1/+1 counters for the sacrificed creature's power (Rhovanion Rampager).
//! - Removing a lore counter from each of any number of Sagas (Garnet, Princess of Alexandria).
//! - Triggers ([`W4cSmallWhen`]): an opponent's commander dies (Sauron, Lord of the Rings); you
//!   sacrifice an enchantment, a Saga's final chapter ability resolves (Narci, Fable Singer).
//! - Guesses: a secret number (The Toymaker's Trap) or a card in hand (The Seventh Doctor). What was
//!   chosen is only in [`W4cSmallState::guess`] and lane MD's `SecretVote`, which no observation,
//!   decision, legal action of another player or event shows; `Game::determinize` replaces it for
//!   everyone but the player who chose it.
//!
//! Caps (accepted by the rules review):
//! - Read ahead's chapter is asked just before the next priority, not during the resolution that put
//!   the Saga onto the battlefield.
//! - A doubled "enters" (Yarok) doesn't double it: the chapter is chosen, and triggers, once.
//! - The window for a guessed card offers only casting it free, with its additional costs: X is 0, no
//!   other alternative cost. Not offered there: a prototyped cast, and Redirect Lightning's 5 life
//!   instead of {2} (both are `CastAlternative`, which `Game::spell_cost` prices with mana).
//! - Barbara Wright entering at the same time as a Saga, but moved first, gives it read ahead. She
//!   shouldn't (CR 614.12: only effects that already exist count).
//!
//! Live fault, being fixed elsewhere (lane bugs, with a snapshot of the group that leaves), not a cap:
//! permanents leaving at the same time leave one after another, so a trigger whose source went first
//! misses the rest (CR 603.10a). Nothing here needs that order. To read the snapshot, once it's there:
//! [`Game::w4cs_died`], [`Game::w4cs_leaving`] and [`Game::w4cs_sacrificed`] (whose sources,
//! controllers and types are looked up as each one moves), and `w4cs_sacrifice_next`, which moves a
//! group.
//!
//! If the guesser leaves the game before guessing, whoever chose the secret names another opponent,
//! who guesses instead (CR 800.4g, as in lane P3); so too for a defending player who left before the
//! ability resolved. If whoever chose it leaves, the ability still finishes resolving (CR 608.2m): the
//! guess is made and has its effect, except on the player who left. Should the guesser leave after
//! them, the next player in turn order names the opponent in their place (CR 800.4h).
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
    /// "Amass [subtype] X, where X is the number of instant and sorcery cards in that player's
    /// graveyard": the player in target slot `slot`.
    AmassGraveyardSpells {
        slot: u8,
        subtype: &'static str,
        def: usize,
    },
    /// "Amass [subtype] X, where X is this creature's power": as it last existed if it's gone.
    AmassSourcePower { subtype: &'static str, def: usize },
    /// "Amass [subtype] `n`. If this spell was cast from a graveyard, amass [subtype] `graveyard`
    /// instead." A copy wasn't cast.
    AmassMoreFromGraveyard {
        subtype: &'static str,
        n: u8,
        graveyard: u8,
        def: usize,
    },
    /// "Put a number of +1/+1 counters on this creature equal to the sacrificed creature's power",
    /// after `Effect::MaySacrificeAnother`.
    CountersForSacrificedPower,
    /// "You may remove a lore counter from each of any number of Sagas you control. Put a +1/+1
    /// counter on" the source "for each lore counter removed this way."
    MayRemoveLoreForCounters,
    /// "Each opponent loses X life and you gain X life", X the trigger's amount.
    DrainAmount,
}

/// The lane's triggers ([`When::LaneW4cSmall`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSmallWhen {
    /// "Whenever a commander an opponent controls dies", whoever owns it.
    OpponentsCommanderDies,
    /// "Whenever you sacrifice an enchantment", a finished Saga (CR 715.4) too.
    YouSacrificeEnchantment,
    /// "Whenever the final chapter ability of a Saga you control resolves"; the trigger's amount is
    /// that Saga's mana value.
    YourFinalChapterResolves,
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
    /// `Pick` a Saga to remove a lore counter from, or `No`: no more.
    RemoveLore,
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
    /// The Sagas chosen so far to remove a lore counter from.
    lore: Vec<ObjId>,
    /// Sagas that left with an ability still to resolve: (Saga, the zcc it had, its final chapter
    /// abilities, its mana value).
    sagas_left: Vec<(ObjId, u32, Vec<usize>, i32)>,
    /// The objects that were enchantments as they last left the battlefield (CR 603.10a).
    left_enchantments: Vec<ObjId>,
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
    /// Who chose the secret, and who guesses, once that's known.
    player: PlayerId,
    guesser: Option<PlayerId>,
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
            W4cSmallEffect::AmassGraveyardSpells { slot, subtype, def } => {
                let Some(&q) = self.players_for(item, legal, Who::TargetPlayer(slot)).first() else {
                    return;
                };
                let cards = self.players[q].graveyard.iter();
                let spells = cards.filter(|&&c| {
                    let t = self.def_of(c).types;
                    t.instant || t.sorcery
                });
                let n = spells.count().min(u8::MAX as usize) as u8;
                self.run_effect(item, legal, Effect::Amass { subtype, n, def });
            }
            W4cSmallEffect::AmassSourcePower { subtype, def } => {
                let power = if self.w4cs_source_here(item) {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                let n = power.clamp(0, u8::MAX as i32) as u8;
                self.run_effect(item, legal, Effect::Amass { subtype, n, def });
            }
            W4cSmallEffect::AmassMoreFromGraveyard {
                subtype,
                n,
                graveyard,
                def,
            } => {
                let more = item.kind == StackKind::Spell && self.obj(src).graveyard_origin;
                let n = if more { graveyard } else { n };
                self.run_effect(item, legal, Effect::Amass { subtype, n, def });
            }
            W4cSmallEffect::CountersForSacrificedPower => {
                let n = self.lppb.sacrificed_power;
                if n > 0 && self.w4cs_source_here(item) {
                    self.add_counters(src, n);
                }
            }
            W4cSmallEffect::MayRemoveLoreForCounters => {
                self.w4cs.lore.clear();
                self.w4cs_lore_next(p, src);
            }
            W4cSmallEffect::DrainAmount => {
                let x = item.amount;
                if x > 0 {
                    for q in self.opponents(p) {
                        self.lose_life(q, x);
                    }
                    self.gain_life(p, x);
                }
            }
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
            W4cSmallAsk::WhoGuesses => {
                // The ability's controller's opponents, whoever names one (CR 800.4h).
                let whose = self.w4cs.guess.as_ref().map_or(p, |g| g.player);
                self.opponents(whose).map(Action::ChoosePlayer).collect()
            }
            W4cSmallAsk::GuessNumber => NUMBERS.map(Action::Mode).collect(),
            W4cSmallAsk::SecretCard => self.players[p].hand.iter().copied().map(Action::Pick).collect(),
            W4cSmallAsk::RemoveLore => self
                .w4cs_lore_options(p)
                .into_iter()
                .map(Action::Pick)
                .chain([Action::No])
                .collect(),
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
                let by = self.obj(saga).controller;
                self.w4cs_start_on_chapter(by, saga, n);
                let then = self.w4cs.read_ahead_then;
                self.give_priority(then);
            }
            (W4cSmallAsk::SecretNumber, Action::Mode(n)) => self.w4cs_number_chosen(n),
            (W4cSmallAsk::WhoGuesses, Action::ChoosePlayer(q)) => {
                if let Some(g) = self.w4cs.guess.as_mut() {
                    g.guesser = Some(q);
                }
                self.w4cs_ask_guesser();
            }
            (W4cSmallAsk::GuessNumber, Action::Mode(n)) => self.w4cs_number_guessed(n),
            (W4cSmallAsk::SecretCard, Action::Pick(c)) => self.w4cs_card_chosen(c),
            (W4cSmallAsk::GuessGreater, a) => self.w4cs_card_guessed(a == Action::Yes),
            (W4cSmallAsk::CastGuessed, a) => self.w4cs_cast_guessed(a == Action::Yes),
            (W4cSmallAsk::RemoveLore, Action::Pick(c)) => {
                self.w4cs.lore.push(c);
                self.w4cs_lore_next(p, source);
            }
            (W4cSmallAsk::RemoveLore, _) => self.w4cs_remove_lore(source),
            _ => {}
        }
    }

    /// `q`, who was to answer the lane's question, left the game (CR 800.4a): what was waiting for
    /// them goes on without them. Called with no decision pending, during a resolution or not.
    pub(super) fn w4cs_left(&mut self, q: PlayerId) {
        self.w4cs.modes = None; // theirs, so the spell left with them
        self.w4cs.exploring.clear();
        self.w4cs.lore.clear();
        if self.w4cs.window.is_some_and(|w| w.2 == q) {
            self.w4cs.window = None;
        }
        if let (Some(g), true) = (&self.w4cs.guess, self.resolving.is_some()) {
            if g.secret == Secret::None || g.said.is_some() {
                self.w4cs.guess = None; // `q` was to choose the secret, or to cast the card
                self.mpmd_close();
            } else {
                self.w4cs_ask_guesser(); // `q` was to guess, or to name who does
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
                || (self.w5cmod2.on && self.w5cmod2_no_gain(p)) // Roiling Vortex (game/w5c_mod2.rs)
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
    /// has): its first lore counters wait for the choice (CR 702.155b, 715.3b). With one chapter
    /// there is nothing to choose.
    pub(super) fn w4cs_reads_ahead(&mut self, id: ObjId) -> bool {
        if !self.w4cs_has_read_ahead(id) || self.final_chapter(id) < 2 {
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

    /// Read ahead, the Saga's own or from a permanent its controller has. Having it twice changes
    /// nothing (CR 702.155c).
    fn w4cs_has_read_ahead(&self, id: ObjId) -> bool {
        self.def_of(id).lp_pb.w4c_small.read_ahead
            || self.permanents(self.obj(id).controller).any(|x| {
                x != id && self.def_of(x).lp_pb.w4c_small.your_sagas_read_ahead && !self.lost_abilities(x)
            })
    }

    /// `by` puts `n` lore counters at once on `id`: if it's a Saga with read ahead that entered this
    /// turn, puts them (true); chapters it passes don't trigger (CR 702.155a).
    pub(super) fn w4cs_put_lore(&mut self, by: PlayerId, id: ObjId, n: i32) -> bool {
        let covered =
            self.is_saga(id) && self.obj(id).entered_turn == self.turn && self.w4cs_has_read_ahead(id);
        if covered && n > 0 {
            self.w4cs_start_on_chapter(by, id, n.min(u8::MAX as i32) as u8);
        }
        covered
    }

    /// The Saga, on the turn it entered, gets `n` lore counters at once, put by `by`: only the chapter
    /// with exactly as many as it has then triggers, if there is one (CR 702.155a). That ability is the
    /// Saga's controller's, whoever put the counters.
    fn w4cs_start_on_chapter(&mut self, by: PlayerId, id: ObjId, n: u8) {
        let lore = self.obj(id).lore.saturating_add(n);
        self.obj_mut(id).lore = lore;
        self.counters_placed(by, n as i32);
        let p = self.obj(id).controller;
        let chapters: Vec<usize> = (0..self.def_of(id).triggers.len())
            .filter(|&i| self.def_of(id).triggers[i].when == When::Chapter(lore))
            .collect();
        for i in chapters {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(i),
                ..Game::casting(id, p)
            });
        }
    }

    // ---------------------------------------------------------------- lore counters

    /// Whether the resolving `item`'s source is still the same object on the battlefield.
    fn w4cs_source_here(&self, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc)
    }

    /// `p`'s Sagas with a lore counter, not chosen yet.
    fn w4cs_lore_options(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.is_saga(x) && self.obj(x).lore > 0 && !self.w4cs.lore.contains(&x))
            .collect()
    }

    fn w4cs_lore_next(&mut self, p: PlayerId, source: ObjId) {
        if self.w4cs_lore_options(p).is_empty() {
            self.w4cs_remove_lore(source);
        } else {
            self.w4cs_ask(p, source, W4cSmallAsk::RemoveLore);
        }
    }

    /// One lore counter off each chosen Saga, then the source's +1/+1 counters, if it's still there.
    fn w4cs_remove_lore(&mut self, source: ObjId) {
        const LORE: u8 = 14; // the counter kind's number (`Game::w3ch_remove`)
        let mut n = 0;
        for saga in std::mem::take(&mut self.w4cs.lore) {
            n += self.w3ch_remove(saga, LORE, 1);
        }
        let here = self
            .resolving
            .as_ref()
            .is_some_and(|r| self.w4cs_source_here(&r.item));
        if n > 0 && here {
            self.add_counters(source, n);
        }
    }

    // ---------------------------------------------------------------- triggers

    /// `id` was put into a graveyard from the battlefield, last controlled by `p` (CR 700.4). A
    /// commander dies first; its owner may then move it to the command zone (CR 903.9a).
    pub(super) fn w4cs_died(&mut self, id: ObjId, p: PlayerId) {
        if self.is_commander(id) {
            let when = When::LaneW4cSmall(W4cSmallWhen::OpponentsCommanderDies);
            self.fire_opponents_of(p, when, None);
        }
    }

    /// `id` is about to leave the battlefield: whether it's an enchantment there (Secret Arcade, a copy
    /// of one) is noted, as its sacrifice looks back in time (CR 603.10a).
    pub(super) fn w4cs_leaving(&mut self, id: ObjId) {
        self.w4cs.left_enchantments.retain(|&x| x != id);
        if self.types_of(id).enchantment {
            self.w4cs.left_enchantments.push(id);
        }
    }

    /// `p` sacrificed `id` (it has moved).
    pub(super) fn w4cs_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        if self.w4cs.left_enchantments.contains(&id) {
            let when = When::LaneW4cSmall(W4cSmallWhen::YouSacrificeEnchantment);
            self.fire(p, when, None);
        }
    }

    /// The final chapter abilities of a Saga with the characteristics `d` (CR 715.2e), and its mana
    /// value.
    fn w4cs_final_chapters(d: &CardDef) -> (Vec<usize>, i32) {
        let chapters = || {
            d.triggers.iter().enumerate().filter_map(|(i, t)| match t.when {
                When::Chapter(n) => Some((i, n)),
                _ => None,
            })
        };
        let last = chapters().map(|c| c.1).max();
        let finals = chapters().filter(|c| Some(c.1) == last).map(|c| c.0);
        (finals.collect(), d.cost.mana_value() as i32)
    }

    /// `id` has just left the battlefield. A Saga with an ability still to resolve is remembered as it
    /// last existed (CR 608.2h): a copy is its own card again from here on.
    pub(super) fn w4cs_saga_left(&mut self, id: ObjId) {
        if !self.is_saga(id) {
            return;
        }
        let resolving = self.resolving.as_ref().map(|r| &r.item);
        let mut waiting = self.items.iter().chain(&self.triggered).chain(resolving);
        if waiting.any(|i| i.source == id && matches!(i.kind, StackKind::Trigger(_))) {
            let (finals, mana_value) = Game::w4cs_final_chapters(self.def_of(id));
            let was = self.obj(id).zcc - 1;
            self.w4cs.sagas_left.retain(|e| e.0 != id);
            self.w4cs.sagas_left.push((id, was, finals, mana_value));
        }
    }

    /// `item` resolved: if it was the final chapter ability of a Saga, or a copy of one (CR 707.10b:
    /// the same source), Narci's trigger. A Saga that's gone counts as it last existed, for the
    /// ability's controller.
    pub(super) fn w4cs_chapter_resolved(&mut self, item: &StackItem) {
        let StackKind::Trigger(i) = item.kind else {
            return;
        };
        let source = item.source;
        let here = self.w4cs_source_here(item);
        // An entry that was still waiting as the Saga left has the zcc of the card it became.
        let left = |e: &&(ObjId, u32, Vec<usize>, i32)| {
            e.0 == source && item.source_zcc.is_none_or(|z| z == e.1 || z == e.1 + 1)
        };
        let (finals, mana_value) = if here {
            Game::w4cs_final_chapters(self.def_of(source))
        } else if let Some(e) = self.w4cs.sagas_left.iter().find(left) {
            (e.2.clone(), e.3)
        } else {
            Game::w4cs_final_chapters(&self.defs[self.obj(source).def])
        };
        if !finals.contains(&i) {
            return;
        }
        let p = if here {
            self.obj(source).controller
        } else {
            item.controller
        };
        let before = self.triggered.len();
        let when = When::LaneW4cSmall(W4cSmallWhen::YourFinalChapterResolves);
        self.fire(p, when, None);
        for t in &mut self.triggered[before..] {
            t.amount = mana_value;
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
            guesser: None,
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
        let p = g.player;
        self.mpmd_voted(p, SecretChoice::Number(n));
        self.w4cs_ask_guesser();
    }

    /// The secret is chosen: asks whoever guesses. If that's nobody yet, or a player who has left (CR
    /// 800.4g), whoever chose it names an opponent first, unless there's only one. If they have left
    /// too, the next player in turn order names one of that player's opponents (CR 800.4h).
    fn w4cs_ask_guesser(&mut self) {
        let Some(g) = self.w4cs.guess.clone() else {
            return;
        };
        let guess = match g.secret {
            Secret::Number(_) => W4cSmallAsk::GuessNumber,
            _ => W4cSmallAsk::GuessGreater,
        };
        if let Some(q) = g.guesser.filter(|&q| !self.has_left(q)) {
            return self.w4cs_ask(q, g.source, guess);
        }
        let them: Vec<PlayerId> = self.opponents(g.player).collect();
        match them.as_slice() {
            [] => {
                self.w4cs.guess = None; // the game is over
                self.mpmd_close();
            }
            &[q] => {
                if let Some(g) = self.w4cs.guess.as_mut() {
                    g.guesser = Some(q);
                }
                self.w4cs_ask(q, g.source, guess);
            }
            _ => {
                let gone = self.has_left(g.player);
                let by = if gone { self.next_seat(g.player) } else { g.player };
                self.w4cs_ask(by, g.source, W4cSmallAsk::WhoGuesses);
            }
        }
    }

    /// The guess is in: the number is revealed, then the rest of The Toymaker's Trap's text.
    fn w4cs_number_guessed(&mut self, said: u8) {
        let Some(g) = self.w4cs.guess.take() else {
            return;
        };
        let Secret::Number(n) = g.secret else {
            return self.mpmd_close();
        };
        self.mpmd_reveal();
        self.w4cs.revealed_numbers.push((g.source, g.zcc, n));
        if said != n {
            if let Some(q) = g.guesser {
                self.lose_life(q, said as i32);
            }
            if !self.has_left(g.player) {
                self.draw(g.player);
            }
        } else if self.obj(g.source).zcc == g.zcc {
            self.sacrifice_chosen(g.player, &[g.source]);
        }
    }

    /// Attacker `c`'s "whenever this attacks" triggers are `triggered[before..]`: a guess's keeps its
    /// defending player, who stays the one it's about after `c` left combat, or they left the game (CR
    /// 508.5).
    pub(super) fn w4cs_note_defender(&mut self, before: usize, c: ObjId) {
        if self.n_players() == 2 {
            return;
        }
        let guesses = |e: &Effect| matches!(e, Effect::LaneW4cSmall(W4cSmallEffect::GuessCardValue { .. }));
        let ours: Vec<bool> = self
            .def_of(c)
            .triggers
            .iter()
            .map(|t| t.ability.effects.iter().any(guesses))
            .collect();
        if !ours.contains(&true) {
            return;
        }
        let q = self.defending_player(c);
        for t in &mut self.triggered[before..] {
            if matches!(t.kind, StackKind::Trigger(n) if t.source == c && ours.get(n) == Some(&true)) {
                t.about = Some(q);
            }
        }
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
            guesser: Some(self.damaged_player(item)),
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
        let p = g.player;
        self.mpmd_voted(p, SecretChoice::Object(c));
        self.w4cs_ask_guesser();
    }

    fn w4cs_card_guessed(&mut self, greater: bool) {
        self.mpmd_close(); // the card isn't revealed
        let Some(g) = self.w4cs.guess.as_mut() else {
            return;
        };
        g.said = Some(greater);
        let (source, p) = (g.source, g.player);
        if self.has_left(p) {
            self.w4cs.guess = None; // they cast nothing, and get no Clue
            return;
        }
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
    /// other alternative cost, and X is 0 (CR 107.3b). Additional costs stay (CR 118.9d).
    pub(super) fn w4cs_filter_casts(&self, v: &mut Vec<Action>) {
        if self.w4cs.window.is_some() {
            v.retain(|a| match *a {
                Action::CastAlternative(_) | Action::CastFlashback(_) => false,
                Action::CastWith(c, x) => !self.w4cs_paid_with(c, x),
                Action::CastX(c, 1..) => !self.w4cs_x_is_zero(c, CastMode::default()),
                _ => true,
            });
        }
    }

    /// Whether `Action::CastWith(c, x)` pays an alternative cost, as `Game::spell_cost` has it: a card
    /// exiled or a creature sacrificed rather than the mana cost (Solitude, Flare of Fortitude), or
    /// energy (Nissa, Worldsoul Speaker). Every other `CastWith` pays an additional cost.
    fn w4cs_paid_with(&self, c: ObjId, x: ObjId) -> bool {
        let d = self.def_of(c);
        d.pitch_not_your_turn.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some()
            || d.gr_pc.pitch_blue > 0
            || d.gr_pc.pitch_mv_is_x
            || (d.extra_cost.is_none() && d.types.is_permanent() && self.def_of(x).permanents_for_energy > 0)
    }

    /// Whether X must be 0 for `c` cast in `mode`: a guess's card, and that mana cost has {X} (CR
    /// 107.3b).
    pub(super) fn w4cs_x_is_zero(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        let cost = match &d.omen {
            Some(o) if mode.mode == Some(OMEN_MODE) => o.cost,
            _ => d.cost,
        };
        cost.x > 0 && self.w4cs.window.is_some_and(|w| w.0 == c)
    }

    /// Whether `c`, a guess's card cast in `mode`, costs no mana but its additional costs, though
    /// `mode.x` isn't 0: x is how often multikicker or squad is paid, the life paid or the cards
    /// discarded, not an {X} in its mana cost (CR 107.3b, 118.9d).
    pub(super) fn w4cs_free(&self, c: ObjId, mode: CastMode) -> bool {
        self.w4cs.window.is_some_and(|w| w.0 == c)
            && self.obj(c).cast_free
            && !mode.alt
            && !mode.flashback
            && !self.w4cs_x_is_zero(c, mode)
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
