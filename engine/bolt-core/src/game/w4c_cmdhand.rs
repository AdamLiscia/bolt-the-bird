//! Cards push 4, core lane cmdhand: a commander that would be put into its owner's hand or library
//! (CR 903.9b), with `Game::commander_choice` on: its owner chooses, by the question a commander in a
//! graveyard or exile already asks (`Decision::CommanderToCommandZone`: `Yes` for the command zone).
//! With `commander_choice` off nothing here runs, and it goes straight to the command zone as before.
//!
//! The engine can't stop in the middle of the code that moves cards, so the commander really moves
//! (`cmdhand_note` notes it) and its owner is asked at the first of:
//! - the next effect of the resolving spell or ability (`continue_resolving`);
//! - any other decision being asked (that one waits, `W4cCmdhandThen::Ask`, so it sees the answer);
//! - anyone getting priority (`give_priority`: before state-based actions, before triggers go on the
//!   stack), which covers costs and other moves outside a resolution;
//! - the end of `Game::apply`, for what gets there another way.
//!
//! A commander in a hand stays there while its owner is asked. One in a library is taken out as the
//! question is asked and waits in the command zone, with its exact place kept
//! (`W4cCmdhandAsked::above`); `No` puts it back there: on top, on the bottom, N-th from the top, or
//! wherever a shuffle put it (which nobody is told).
//!
//! **Moving and then using the library in one effect.** Draws in the same effect queue until the
//! answer (game/t9.rs), so a wheel asks between shuffling and drawing. Effects that look at the top of
//! the library themselves are split in two (`cmdhand_split`): the second half runs as the resolution's
//! next effect. Neither happens unless a commander is waiting.
//!
//! **Triggers** are collected as it moves, for the hand or library, and what would differ had it gone
//! to the command zone is kept (`drop`, `add`) and swapped on `Yes` (Reyhan).
//!
//! **Several commanders at once**: each owner in turn, the active player first (CR 101.4).
//!
//! **The search's guesses** (`Game::determinize`). Everyone knows a commander by its object, so in a hand
//! or library it stays itself (`cmdhand_hidden`), and only its place is a guess: any of its owner's
//! hidden cards could be it (`cmdhand_place`), unless its place is known ([`W4cCmdhandKnown`]).

use super::*;

/// Lane cmdhand's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCmdhandState {
    /// Commanders just put into a hand or library whose owners haven't been asked.
    waiting: Vec<W4cCmdhandWait>,
    /// The one being asked about.
    asked: Option<Box<W4cCmdhandAsked>>,
    /// Second halves of split effects, the last one first to run (`W4cCmdhandEffect::SecondHalf`).
    halves: Vec<W4cCmdhandHalf>,
    /// Commanders in a hand or library whose place someone besides the engine knows.
    known: Vec<W4cCmdhandKnown>,
    /// The random number generator as the running effect began, or else the player's action.
    began: u64,
}

/// Where a commander in a hidden zone is known to be.
#[derive(Clone, Debug)]
struct W4cCmdhandKnown {
    card: ObjId,
    zcc: u32,
    /// Everyone knows, else only its owner.
    everyone: bool,
    place: W4cCmdhandPlace,
}

#[derive(Clone, Debug)]
enum W4cCmdhandPlace {
    /// In its owner's hand. `left`: the cards that left that hand since; while one of them is face
    /// down, it could be the commander.
    Hand { left: Vec<ObjId> },
    /// In its owner's library, with exactly these cards from the bottom up to it. Certain while they
    /// lie as they did.
    Library(Vec<ObjId>),
}

#[derive(Clone, Debug)]
struct W4cCmdhandWait {
    card: ObjId,
    zcc: u32,
    /// Triggers of this move that don't happen if it goes to the command zone instead.
    drop: Vec<StackItem>,
    /// Triggers that do.
    add: Vec<StackItem>,
    /// Everyone saw it go there: it came from a public zone.
    public: bool,
    /// The random number generator as what moved it began (`W4cCmdhandState::began`): unchanged, no
    /// shuffle has hidden its place, whether before the move (cards put on the bottom in a random
    /// order), with it (Progenitus, instead of a graveyard) or after it (Chaos Warp).
    rng: u64,
}

#[derive(Clone, Debug)]
struct W4cCmdhandAsked {
    wait: W4cCmdhandWait,
    /// Taken out of a library: how many cards were above it.
    above: Option<usize>,
    then: W4cCmdhandThen,
}

/// What goes on once every waiting commander's owner has answered.
#[derive(Clone, Debug)]
pub(super) enum W4cCmdhandThen {
    /// The resolution goes on.
    Resolve,
    /// This player gets priority.
    Priority(PlayerId),
    /// The decision that came up meanwhile.
    Ask(PlayerId, Box<Decision>),
    /// Whatever else was pending.
    Pending(Pending),
}

/// Lane cmdhand's effect: never on a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdhandEffect {
    /// The second half of an effect split while a commander waited.
    SecondHalf,
}

/// The part of an effect that uses a library a commander may just have been shuffled into.
#[derive(Clone, Debug)]
pub(super) enum W4cCmdhandHalf {
    /// Chaos Warp: this player reveals the top card, and puts a permanent card onto the battlefield.
    ChaosWarp(PlayerId),
    /// This player exiles the top ten cards (Diminishing Returns).
    ExileTen(PlayerId),
    /// `target` mills as many cards as those of `cards` shuffled into a library (Psychic Spiral).
    Mill { target: PlayerId, cards: Vec<ObjId> },
    /// Glimpse of Tomorrow: this player shuffles and reveals this many cards.
    Glimpse(PlayerId, usize),
    /// Warp World: each player shuffles and reveals this many cards.
    WarpWorld(Vec<(PlayerId, usize)>),
    /// Collision of Realms: each player, with the nontoken creatures they moved to their library.
    Collision(Vec<(PlayerId, Vec<ObjId>)>),
}

impl Game {
    // ---- noting a move ----

    /// `move_to`'s hook, before the move's triggers: whether this move is one its owner chooses about,
    /// and if so the game to collect the command zone's triggers on (`cmdhand_note`). A card that stays
    /// in the same zone isn't put there, unless it is `shuffled` in instead of going to a graveyard
    /// (Progenitus, milled: "from anywhere", CR 903.9b), and one returned from the command zone to a
    /// hand (Command Beacon) is where its owner wants it.
    pub(super) fn cmdhand_other_way(
        &self,
        id: ObjId,
        from: Zone,
        to: Zone,
        shuffled: bool,
    ) -> Option<Box<Game>> {
        if !self.commander_choice
            || !matches!(to, Zone::Hand | Zone::Library)
            || (from == to && !shuffled)
            || (from == Zone::Command && to == Zone::Hand)
            || !self.is_commander(id)
        {
            return None;
        }
        let mut other = Box::new(self.clone());
        other.obj_mut(id).zone = Zone::Command;
        Some(other)
    }

    /// `move_to`'s hook, after the move's triggers: `id` waits for its owner's choice. `before` is where
    /// this move's triggers begin in `triggered`; `other` is `cmdhand_other_way`'s game.
    pub(super) fn cmdhand_note(
        &mut self,
        id: ObjId,
        from: Zone,
        last_controller: PlayerId,
        before: usize,
        mut other: Box<Game>,
    ) {
        other.zone_triggers(id, from, Zone::Command, last_controller);
        let mut add: Vec<StackItem> = other.triggered.drain(before..).collect();
        let mut drop = Vec::new();
        for t in &self.triggered[before..] {
            match add.iter().position(|x| x == t) {
                Some(i) => {
                    add.remove(i);
                }
                None => drop.push(t.clone()),
            }
        }
        let zcc = self.obj(id).zcc;
        self.w4c_cmdhand.waiting.push(W4cCmdhandWait {
            card: id,
            zcc,
            drop,
            add,
            public: self.cmdhand_public(id, from),
            rng: self.w4c_cmdhand.began,
        });
    }

    /// An effect or a player's action begins: what is random from here on hides where it puts a
    /// commander.
    pub(super) fn cmdhand_begins(&mut self) {
        self.w4c_cmdhand.began = self.rng.state();
    }

    /// Whether a commander waits for its owner to be asked.
    pub(super) fn cmdhand_waits(&self) -> bool {
        !self.w4c_cmdhand.waiting.is_empty()
    }

    // ---- asking ----

    /// Asks about the next waiting commander, `then` to follow the last answer. Returns true if the
    /// question is now pending; false if there's nothing (left) to ask.
    pub(super) fn cmdhand_ask(&mut self, then: W4cCmdhandThen) -> bool {
        loop {
            // It moved on, or its owner left (CR 800.4a): nothing to choose.
            let mut waiting = std::mem::take(&mut self.w4c_cmdhand.waiting);
            waiting.retain(|w| {
                let o = self.obj(w.card);
                o.zcc == w.zcc && matches!(o.zone, Zone::Hand | Zone::Library) && !self.has_left(o.owner)
            });
            let order: Vec<PlayerId> = self.apnap().collect();
            let next = (0..waiting.len()).min_by_key(|&i| {
                let owner = self.obj(waiting[i].card).owner;
                order.iter().position(|&q| q == owner)
            });
            let Some(i) = next.filter(|_| !self.is_over()) else {
                return false;
            };
            let wait = waiting.remove(i);
            self.w4c_cmdhand.waiting = waiting;
            let (card, owner) = (wait.card, self.obj(wait.card).owner);
            // Out of the library: it waits in the command zone, its place kept.
            let lib = &mut self.players[owner].library;
            let above = lib.iter().position(|&x| x == card).map(|pos| {
                lib.remove(pos);
                lib.len() - pos
            });
            if above.is_some() {
                self.zone_list(owner, Zone::Command).push(card);
                self.obj_mut(card).zone = Zone::Command;
            }
            let asked = W4cCmdhandAsked {
                wait,
                above,
                then: then.clone(),
            };
            if self.commander_auto_return[owner] {
                self.cmdhand_settle(asked, true);
                continue;
            }
            self.w4c_cmdhand.asked = Some(Box::new(asked));
            // Not through `ask`, whose hooks would put it off.
            self.decision = Some(Decision::CommanderToCommandZone { card });
            self.pending = Pending::Decide(owner);
            return true;
        }
    }

    /// Carries out the owner's choice.
    fn cmdhand_settle(&mut self, asked: W4cCmdhandAsked, command: bool) {
        let W4cCmdhandAsked { wait, above, .. } = asked;
        let card = wait.card;
        let owner = self.obj(card).owner;
        if !command {
            if let Some(above) = above {
                self.zone_list(owner, Zone::Command).retain(|&x| x != card);
                let lib = &mut self.players[owner].library;
                let at = lib.len().saturating_sub(above); // the top is the end
                lib.insert(at, card);
                if self.rng.state() == wait.rng {
                    let below = lib[..=at].to_vec();
                    self.w4c_cmdhand.known.retain(|k| k.card != card);
                    self.w4c_cmdhand.known.push(W4cCmdhandKnown {
                        card,
                        zcc: wait.zcc,
                        everyone: wait.public,
                        place: W4cCmdhandPlace::Library(below),
                    });
                }
                self.obj_mut(card).zone = Zone::Library;
            }
            return;
        }
        // It goes to the command zone instead: one move, so nothing sees it leave the hand.
        let from = if above.is_some() {
            Zone::Library
        } else {
            Zone::Hand
        };
        if above.is_none() {
            self.zone_list(owner, Zone::Hand).retain(|&x| x != card);
            self.zone_list(owner, Zone::Command).push(card);
        }
        let o = self.obj_mut(card);
        o.zone = Zone::Command;
        o.zcc += 1;
        self.events.push(Event::Moved {
            card,
            from,
            to: Zone::Command,
        });
        for t in &wait.drop {
            if let Some(i) = self.triggered.iter().rposition(|x| x == t) {
                self.triggered.remove(i);
            }
        }
        self.triggered.extend(wait.add);
    }

    /// `decide`'s hook: the answer about a hand or library, if that's the question. Returns false for
    /// one about a graveyard or exile.
    pub(super) fn cmdhand_decide(&mut self, a: Action) -> bool {
        let Some(asked) = self.w4c_cmdhand.asked.take() else {
            return false;
        };
        let then = asked.then.clone();
        self.cmdhand_settle(*asked, a == Action::Yes);
        if self.cmdhand_ask(then.clone()) {
            return true;
        }
        match then {
            W4cCmdhandThen::Resolve => self.continue_resolving(),
            W4cCmdhandThen::Priority(p) | W4cCmdhandThen::Pending(Pending::Priority(p)) => {
                self.give_priority(p);
            }
            W4cCmdhandThen::Pending(pending) => self.pending = pending,
            W4cCmdhandThen::Ask(p, d) => {
                let d = self.cmdhand_without_gone(*d);
                self.ask(p, d);
                self.cmdhand_drop_empty();
                if self.decision.is_none() {
                    if self.resolving.is_some() {
                        self.continue_resolving();
                    } else {
                        self.give_priority(self.active); // who was asked has left the game
                    }
                }
            }
        }
        true
    }

    /// `d`, a decision about the order of cards in a library, without a commander that went to the
    /// command zone instead (Scroll Rack).
    fn cmdhand_without_gone(&self, mut d: Decision) -> Decision {
        if let Decision::ScryOrder { kept: cards, .. } | Decision::BottomOrder { cards } = &mut d {
            cards.retain(|&c| self.obj(c).zone != Zone::Command);
        }
        d
    }

    /// During a resolution, a decision left with nothing to choose from (discard a card, and the
    /// commander was the only one in hand) isn't asked: as much as possible is done (CR 609.3).
    fn cmdhand_drop_empty(&mut self) {
        if self.resolving.is_some() && self.decision.is_some() && self.legal_actions().is_empty() {
            self.decision = None;
        }
    }

    /// `ask`'s hook: `d` waits until the waiting commanders' owners have answered (returns true:
    /// nothing more to do for `ask`).
    pub(super) fn cmdhand_stashes(&mut self, p: PlayerId, d: &Decision) -> bool {
        if !self.cmdhand_waits() {
            return false;
        }
        if self.cmdhand_ask(W4cCmdhandThen::Ask(p, Box::new(d.clone()))) {
            return true;
        }
        // All answered by themselves (`commander_auto_return`): `d` as it now is, unless it's empty.
        let d = self.cmdhand_without_gone(d.clone());
        let pending = self.pending;
        self.decision = Some(d.clone());
        self.pending = Pending::Decide(p);
        self.cmdhand_drop_empty();
        let empty = self.decision.take().is_none();
        self.pending = pending;
        if !empty {
            self.ask(p, d);
        }
        true
    }

    /// `apply`'s hook, once the action is done: a commander still waiting is asked about now, and what
    /// was pending comes after.
    pub(super) fn cmdhand_after_action(&mut self) {
        if self.w4c_cmdhand.asked.is_some() || self.is_over() {
            return;
        }
        let pending = self.pending;
        let then = match (self.decision.take(), pending) {
            (Some(d), Pending::Decide(p)) => W4cCmdhandThen::Ask(p, Box::new(d)),
            (d, _) => {
                self.decision = d;
                W4cCmdhandThen::Pending(pending)
            }
        };
        if self.cmdhand_ask(then.clone()) {
            return;
        }
        if let W4cCmdhandThen::Ask(_, d) = then {
            self.decision = Some(*d);
        }
    }

    // ---- who knows where it is (`determinize`) ----

    /// Whether everyone saw `id` leave `from`, which it just did: not a hand, a library, or a card
    /// face down in exile.
    fn cmdhand_public(&self, id: ObjId, from: Zone) -> bool {
        let was = (id, self.obj(id).zcc.wrapping_sub(1));
        match from {
            Zone::Hand | Zone::Library => false,
            Zone::Exile => {
                !self.obj(id).face_down
                    && !self.face_down_exiled.contains(&was)
                    && !self.foretold.contains(&was)
            }
            _ => true,
        }
    }

    /// `move_to`'s hook: `id` just went from or to a hand.
    pub(super) fn cmdhand_moved(&mut self, id: ObjId, from: Zone, to: Zone) {
        let commander = to == Zone::Hand && self.is_commander(id);
        if from == to || (self.w4c_cmdhand.known.is_empty() && !commander) {
            return;
        }
        let owner = self.obj(id).owner;
        let mut known = std::mem::take(&mut self.w4c_cmdhand.known);
        let before = known.iter().position(|k| k.card == id).map(|i| known.remove(i));
        if from == Zone::Hand {
            // Another card of that hand, put where nobody else sees which it is: it may have been the
            // commander.
            known.retain(|k| {
                let hand = matches!(k.place, W4cCmdhandPlace::Hand { .. });
                to != Zone::Library || !hand || self.obj(k.card).owner != owner
            });
            for k in known.iter_mut().filter(|k| self.obj(k.card).owner == owner) {
                if let W4cCmdhandPlace::Hand { left } = &mut k.place {
                    if !left.contains(&id) {
                        left.push(id);
                    }
                }
            }
        }
        let zcc = self.obj(id).zcc;
        let seen = commander
            && match before {
                // Drawn while everyone knew it was on top.
                Some(W4cCmdhandKnown {
                    zcc: z,
                    everyone: true,
                    place: W4cCmdhandPlace::Library(below),
                    ..
                }) if from == Zone::Library => {
                    z + 1 == zcc && below[..below.len() - 1] == self.players[owner].library[..]
                }
                _ => self.cmdhand_public(id, from),
            };
        if seen {
            known.push(W4cCmdhandKnown {
                card: id,
                zcc,
                everyone: true,
                place: W4cCmdhandPlace::Hand { left: Vec::new() },
            });
        }
        self.w4c_cmdhand.known = known;
    }

    /// `p`'s library was shuffled: nobody knows where in it a commander is.
    pub(super) fn cmdhand_shuffled(&mut self, p: PlayerId) {
        if self.w4c_cmdhand.known.is_empty() {
            return;
        }
        let mut known = std::mem::take(&mut self.w4c_cmdhand.known);
        known.retain(|k| matches!(k.place, W4cCmdhandPlace::Hand { .. }) || self.obj(k.card).owner != p);
        self.w4c_cmdhand.known = known;
    }

    /// `ask`'s hook: `p` is asked something. If that shows them a commander in a library (scry, a
    /// search), the others can't be sure of its place any more, nor its owner if it's someone else.
    pub(super) fn cmdhand_looked(&mut self, p: PlayerId) {
        let library = |k: &W4cCmdhandKnown| matches!(k.place, W4cCmdhandPlace::Library(_));
        if !self.w4c_cmdhand.known.iter().any(library) {
            return;
        }
        let (legal, asked) = (self.legal_actions(), format!("{:?}", self.decision));
        let mut known = std::mem::take(&mut self.w4c_cmdhand.known);
        known.retain_mut(|k| {
            let shown = legal.contains(&Action::Pick(k.card)) || asked.contains(&format!("{:?}", k.card));
            if !shown || !library(k) {
                return true;
            }
            k.everyone = false;
            self.obj(k.card).owner == p
        });
        self.w4c_cmdhand.known = known;
    }

    /// Whether `viewer` knows for certain where the commander `c`, in a hand or library, is.
    fn cmdhand_certain(&self, viewer: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        let known = self.w4c_cmdhand.known.iter();
        known
            .filter(|k| k.card == c && k.zcc == o.zcc && (k.everyone || o.owner == viewer))
            .any(|k| match &k.place {
                W4cCmdhandPlace::Hand { left } => {
                    let d = &self.defs[o.def];
                    let hidden = self.hidden_face_down(viewer);
                    let could_be_it = |e: &(ObjId, FaceDownSlot)| left.contains(&e.0) && e.1.admits(d);
                    let exiled = left.iter().any(|&x| {
                        let e = self.obj(x);
                        let may_look = e.playable.is_some_and(|p| p.0 == viewer);
                        e.zone == Zone::Exile && self.exiled_face_down(x) && !may_look
                    });
                    o.zone == Zone::Hand && !exiled && !hidden.iter().any(could_be_it)
                }
                W4cCmdhandPlace::Library(below) => {
                    o.zone == Zone::Library && self.players[o.owner].library.starts_with(below)
                }
            })
    }

    /// The commanders in a hand or library that `viewer` can't see, but for those in `pinned` already.
    pub(super) fn cmdhand_hidden(&self, viewer: PlayerId, pinned: &[ObjId]) -> Vec<ObjId> {
        let all = self.commanders.iter().chain(self.partners.iter());
        all.flatten()
            .copied()
            .filter(|&c| {
                let o = self.obj(c);
                let hidden = o.zone == Zone::Library || (o.zone == Zone::Hand && o.owner != viewer);
                hidden && !pinned.contains(&c)
            })
            .collect()
    }

    /// Puts each of `commanders` (`cmdhand_hidden`'s) where any of its owner's hidden cards is, each
    /// equally likely; one whose place `viewer` knows, or whose owner is being asked, stays. A zone in
    /// `shown` keeps its cards, and none of the other `pinned` cards moves.
    pub(super) fn cmdhand_place(
        &mut self,
        viewer: PlayerId,
        commanders: &[ObjId],
        pinned: &[ObjId],
        shown: &[(PlayerId, Zone)],
        rng: &mut Rng,
    ) {
        let w = &self.w4c_cmdhand;
        let mut asked: Vec<ObjId> = w.waiting.iter().map(|w| w.card).collect();
        asked.extend(w.asked.iter().map(|a| a.wait.card));
        let mut moving = commanders.to_vec();
        moving.retain(|&c| !asked.contains(&c) && !self.cmdhand_certain(viewer, c));
        for (i, &c) in moving.iter().enumerate() {
            let (owner, zone) = (self.obj(c).owner, self.obj(c).zone);
            let held = owner == viewer || shown.iter().any(|s| s.0 == owner);
            let mut places: Vec<(Zone, usize)> = Vec::new();
            for z in [Zone::Hand, Zone::Library] {
                if held && z != zone {
                    continue;
                }
                let list = self.zone_list(owner, z);
                // Not one placed before it; one still to be placed may give way (partners).
                let free = |x: &ObjId| !pinned.contains(x) || moving[i..].contains(x);
                places.extend((0..list.len()).filter(|&k| free(&list[k])).map(|k| (z, k)));
            }
            let (z, k) = places[rng.below(places.len())];
            let from = self.zone_list(owner, zone);
            let at = from.iter().position(|&x| x == c).expect("it's in its zone");
            let other = self.zone_list(owner, z)[k];
            self.zone_list(owner, zone)[at] = other;
            self.zone_list(owner, z)[k] = c;
            self.obj_mut(other).zone = zone;
            self.obj_mut(c).zone = z;
            self.w4c_cmdhand.known.retain(|k| k.card != c);
        }
    }

    /// While owners are asked about commanders on their way to a library: for `viewer`'s guess, each
    /// whose place they don't know goes anywhere in it. The one being asked about would go back there
    /// on `No` (`above`); the others are in it already.
    pub(super) fn cmdhand_waiting_place(&mut self, viewer: PlayerId, rng: &mut Rng) {
        let now = self.rng.state();
        let hidden =
            |g: &Game, w: &W4cCmdhandWait| now != w.rng || (!w.public && g.obj(w.card).owner != viewer);
        if let Some(mut asked) = self.w4c_cmdhand.asked.take() {
            if asked.above.is_some() && hidden(self, &asked.wait) {
                let owner = self.obj(asked.wait.card).owner;
                asked.above = Some(rng.below(self.players[owner].library.len() + 1));
            }
            self.w4c_cmdhand.asked = Some(asked);
        }
        let waiting = self.w4c_cmdhand.waiting.iter();
        let cards: Vec<ObjId> = waiting.filter(|w| hidden(self, w)).map(|w| w.card).collect();
        for c in cards {
            let owner = self.obj(c).owner;
            let lib = &self.players[owner].library;
            let Some(at) = lib.iter().position(|&x| x == c) else {
                continue;
            };
            let free = |&k: &usize| k == at || !self.is_commander(lib[k]);
            let places: Vec<usize> = (0..lib.len()).filter(free).collect();
            let k = places[rng.below(places.len())];
            self.players[owner].library.swap(at, k);
        }
    }

    // ---- effects in two halves ----

    /// Splits the running effect here if a commander waits: `half` runs as the resolution's next
    /// effect, after the owners' answers. Returns `half` if the effect just goes on.
    pub(super) fn cmdhand_split(&mut self, half: W4cCmdhandHalf) -> Option<W4cCmdhandHalf> {
        if self.cmdhand_waits() {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining
                    .push_front(Effect::LaneW4cCmdhand(W4cCmdhandEffect::SecondHalf));
                self.w4c_cmdhand.halves.push(half);
                return None;
            }
        }
        Some(half)
    }

    /// Runs `half` now, or after the answers if a commander waits.
    pub(super) fn cmdhand_then(&mut self, half: W4cCmdhandHalf) {
        if let Some(half) = self.cmdhand_split(half) {
            self.cmdhand_half(half);
        }
    }

    pub(super) fn cmdhand_effect(&mut self, e: W4cCmdhandEffect) {
        match e {
            W4cCmdhandEffect::SecondHalf => {
                if let Some(half) = self.w4c_cmdhand.halves.pop() {
                    self.cmdhand_half(half);
                }
            }
        }
    }

    fn cmdhand_half(&mut self, half: W4cCmdhandHalf) {
        match half {
            W4cCmdhandHalf::ChaosWarp(owner) => {
                if let Some(&top) = self.players[owner].library.last() {
                    if self.types_of(top).is_permanent() {
                        self.move_to(top, Zone::Battlefield);
                    }
                }
            }
            W4cCmdhandHalf::ExileTen(p) => {
                for _ in 0..10 {
                    if let Some(&c) = self.players[p].library.last() {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            W4cCmdhandHalf::Mill { target, cards } => {
                let n = cards
                    .iter()
                    .filter(|&&c| self.obj(c).zone == Zone::Library)
                    .count();
                self.mill(target, n);
            }
            W4cCmdhandHalf::Glimpse(p, n) => self.glimpse_reveal(p, n),
            W4cCmdhandHalf::WarpWorld(counts) => self.lpl_warp_reveal(counts),
            W4cCmdhandHalf::Collision(moved) => {
                let reveal = moved
                    .into_iter()
                    .filter(|(_, cards)| cards.iter().any(|&c| self.obj(c).zone == Zone::Library))
                    .map(|(p, _)| p)
                    .collect();
                self.lpl_collision_reveal(reveal);
            }
        }
    }
}
