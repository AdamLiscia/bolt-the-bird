//! Seats (multiplayer, ~/bolt-handoff/merger/mp_phase0_design.md §1, §4, §5): how many players a
//! game seats, who is still in it, and the helpers new code uses instead of `opponent(p)`.
//!
//! A two-player game never has a player leave (the first loss ends it), so every helper gives
//! exactly the two-player answer there: `opponents(p)` is `[1 - p]`, `next_seat(p)` is `1 - p`,
//! `apnap()` is `[active, 1 - active]`, and `live_players()` is 2.
//!
//! New code: "each opponent" → `opponents(p)`, "the player it's attacking" → `defending_player(a)`,
//! "the next player" → `next_seat(p)`, "each player in turn order" → `apnap()`.

use super::*;

/// A list of seats, in a fixed order (at most `MAX_SEATS`). It doesn't borrow the game, so a loop
/// over it may change the game.
#[derive(Clone, Copy, Debug)]
pub struct SeatList {
    seats: [u8; MAX_SEATS],
    len: u8,
    next: u8,
}

impl SeatList {
    fn new() -> Self {
        SeatList {
            seats: [0; MAX_SEATS],
            len: 0,
            next: 0,
        }
    }

    fn push(&mut self, p: PlayerId) {
        self.seats[self.len as usize] = p as u8;
        self.len += 1;
    }
}

impl SeatList {
    /// Just `p`.
    pub fn one(p: PlayerId) -> Self {
        let mut s = SeatList::new();
        s.push(p);
        s
    }

    /// The same list, already used up: nobody.
    pub fn skip_all(mut self) -> Self {
        self.next = self.len;
        self
    }
}

impl Iterator for SeatList {
    type Item = PlayerId;

    fn next(&mut self) -> Option<PlayerId> {
        (self.next < self.len).then(|| {
            self.next += 1;
            self.seats[self.next as usize - 1] as PlayerId
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = (self.len - self.next) as usize;
        (n, Some(n))
    }
}

impl ExactSizeIterator for SeatList {}

impl Game {
    /// How many players this game seats.
    pub fn n_players(&self) -> usize {
        self.n_players as usize
    }

    /// Whether `p` has left the game (CR 800.4a: they lost or conceded in a game of more than two
    /// players). Never true in a two-player game: there the first loss ends the game.
    pub fn has_left(&self, p: PlayerId) -> bool {
        self.placements[p] != 0
    }

    /// The seats still in the game, in seat order.
    pub fn seats(&self) -> SeatList {
        self.live_from(0, 0)
    }

    /// The seats still in the game, in turn order starting `skip` seats after `from` (seats that
    /// left are skipped). `skip` 0 includes `from` itself if it is still in.
    fn live_from(&self, from: PlayerId, skip: usize) -> SeatList {
        let n = self.n_players();
        let mut out = SeatList::new();
        for k in skip..n {
            let q = (from + k) % n;
            if !self.has_left(q) {
                out.push(q);
            }
        }
        out
    }

    /// The players still in the game.
    pub fn live_players(&self) -> usize {
        if self.n_players == 2 {
            return 2;
        }
        self.seats().len()
    }

    /// `p`'s opponents still in the game, in turn order starting after `p`.
    pub fn opponents(&self, p: PlayerId) -> SeatList {
        self.live_from(p, 1)
    }

    /// The next player after `p` in turn order who is still in the game (`p` may have left).
    pub fn next_seat(&self, p: PlayerId) -> PlayerId {
        if self.n_players == 2 {
            return 1 - p; // nobody ever leaves a two-player game
        }
        self.opponents(p).next().unwrap_or(p)
    }

    /// Every player still in the game in APNAP order (CR 101.4): the active player, then the
    /// others in turn order. If the active player has left, the others in turn order from them.
    pub fn apnap(&self) -> SeatList {
        self.live_from(self.active, 0)
    }

    /// The player `attacker` is attacking, or who controls the planeswalker or protects the
    /// battle it's attacking. Two players: its controller's opponent.
    pub fn defending_player(&self, attacker: ObjId) -> PlayerId {
        let c = self.obj(attacker).controller;
        if c == self.active && self.combat.is_some() {
            return self.defender();
        }
        self.next_seat(c)
    }

    /// The defending player of this turn's combat (combat-lite: every attacker attacks the same
    /// player, `attack_target`, or their planeswalkers and battles). Two players: the active
    /// player's opponent.
    pub fn defender(&self) -> PlayerId {
        if self.n_players == 2 {
            return 1 - self.active;
        }
        // Multiplayer fuzz invariant: an opponent effect never lands on its own controller.
        debug_assert!(self.attack_target != self.active, "the active player defends");
        self.attack_target
    }

    /// Each seat's place: 1 = won (or shares a draw), 2.. in order of leaving, 0 while the game
    /// goes on and the player is still in it. Players who left together share a place. Only kept
    /// for games of more than two players (two-player results are `result`).
    pub fn placements(&self) -> Vec<u8> {
        self.placements[..self.n_players()]
            .iter()
            .map(|&k| if k == 0 && self.is_over() { 1 } else { k })
            .collect()
    }

    /// `p` concedes (CR 104.3a): they lose and leave the game at once. In a two-player game that
    /// ends it, the other player winning.
    pub fn concede(&mut self, p: PlayerId) {
        if self.is_over() || p >= self.n_players() || self.players[p].lost || self.has_left(p) {
            return;
        }
        self.players[p].lost = true;
        self.events.push(Event::Lost { player: p });
        if self.n_players() == 2 {
            self.result = Some(Outcome::Winner(1 - p));
            self.pending = Pending::GameOver;
            return;
        }
        self.leave_game(&[p]);
        if !self.is_over() {
            self.after_concede();
        }
    }

    /// A conceding player may have been the one to act: the game moves on without them.
    fn after_concede(&mut self) {
        let Some(q) = self.pending.player() else {
            return;
        };
        if !self.has_left(q) {
            return;
        }
        match self.pending {
            Pending::Mulligan(_) | Pending::Bottom(..) => self.after_keep(q),
            Pending::DeclareAttackers(_) => {
                self.combat = None;
                self.give_priority(q); // goes to the next player; the turn ends once all pass
            }
            Pending::DeclareBlockers(_) => {
                let a = self.active;
                self.give_priority(a);
            }
            _ => {
                self.decision = None;
                if self.resolving.is_some() {
                    self.continue_resolving();
                    if self.pending.player().is_some_and(|x| self.has_left(x)) {
                        self.give_priority(q);
                    }
                } else {
                    self.give_priority(q);
                }
            }
        }
    }

    /// Players who just lost together leave the game (CR 800.4a; games of more than two players
    /// only). They take the next place from the bottom, shared. When one player or none is left,
    /// the game ends: the survivor wins, or it's a draw.
    pub(crate) fn leave_game(&mut self, who: &[PlayerId]) {
        let who: Vec<PlayerId> = who.iter().copied().filter(|&p| !self.has_left(p)).collect();
        if who.is_empty() {
            return;
        }
        let place = (self.live_players() + 1 - who.len()) as u8;
        for &p in &who {
            self.placements[p] = place;
            self.players[p].lost = true;
        }
        let live: Vec<PlayerId> = self.seats().collect();
        match live.as_slice() {
            [] => {
                self.result = Some(Outcome::Draw);
                self.pending = Pending::GameOver;
            }
            [w] => {
                self.result = Some(Outcome::Winner(*w));
                self.placements[*w] = 1;
                self.pending = Pending::GameOver;
            }
            _ => self.remove_left_players(&who),
        }
    }

    /// CR 800.4a, for players who just left a game that goes on: their objects leave the game,
    /// control effects giving them others' permanents end, their spells and abilities on the stack
    /// (and waiting to go there) cease to exist, anything of others they still control is exiled.
    /// Then what pointed at them moves on: the attack target, the monarch and the initiative
    /// (CR 724.4, 725.4: to the active player, or the next in turn order if that's who left),
    /// extra turns they would take (CR 800.4?).
    fn remove_left_players(&mut self, who: &[PlayerId]) {
        let gone = |q: PlayerId| who.contains(&q);
        let turn = self.turn;
        // Control effects end: others' permanents go back to their owners.
        for x in self.battlefield.clone() {
            let o = self.obj(x);
            if gone(o.controller) && !gone(o.owner) {
                let owner = o.owner;
                let o = self.obj_mut(x);
                o.controller = owner;
                o.since_turn = turn; // CR 302.6
            }
        }
        // Their spells and abilities on the stack, and triggers waiting to go there.
        let theirs: Vec<StackItem> = self
            .items
            .iter()
            .filter(|i| gone(i.controller))
            .cloned()
            .collect();
        self.items.retain(|i| !gone(i.controller));
        self.triggered.retain(|t| !gone(t.controller));
        for i in theirs {
            if i.kind == StackKind::Spell && self.obj(i.source).zone == Zone::Stack {
                let to = if gone(self.obj(i.source).owner) {
                    Zone::Left
                } else {
                    Zone::Exile
                };
                self.move_to(i.source, to);
            }
        }
        // Everything they own leaves the game (phased-out permanents too: back in the list first).
        let back: Vec<ObjId> = self
            .phased_out
            .iter()
            .filter(|e| gone(self.obj(e.0).owner))
            .map(|e| e.0)
            .collect();
        self.phased_out.retain(|e| !back.contains(&e.0));
        for x in back {
            if self.obj(x).zone == Zone::Battlefield && !self.battlefield.contains(&x) {
                self.battlefield.push(x);
            }
        }
        let owned: Vec<ObjId> = (0..self.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&x| {
                let o = self.obj(x);
                gone(o.owner) && !matches!(o.zone, Zone::Left | Zone::Gone)
            })
            .collect();
        for x in owned {
            self.move_to(x, Zone::Left);
        }
        if let Some(c) = self.combat.as_mut() {
            if gone(self.attack_target) {
                // Creatures attacking a player who left are removed from combat (CR 506.4?).
                c.attackers.clear();
                c.blocks.clear();
                c.at_planeswalker.clear();
            }
        }
        let heir = if gone(self.active) {
            self.next_seat(self.active)
        } else {
            self.active
        };
        if gone(self.attack_target) {
            self.attack_target = self.next_seat(self.active);
        }
        if let Some((q, s)) = self.monarch {
            if gone(q) {
                self.monarch = Some((heir, s));
            }
        }
        if let Some((q, s)) = self.initiative {
            if gone(q) {
                self.initiative = Some((heir, s));
            }
        }
        self.extra_turns.retain(|&q| !gone(q));
        if let Some(q) = self.normal_next {
            if gone(q) {
                self.normal_next = Some(self.next_seat(q));
            }
        }
        if self.chosen_player.is_some_and(gone) {
            self.chosen_player = None;
        }
        // Their objects' leave-the-battlefield triggers (just fired by the moves above) too.
        self.triggered.retain(|t| !gone(t.controller));
    }
}

impl Game {
    /// `fire(q, when, except)` for each of `p`'s opponents ("whenever an opponent draws, casts,
    /// ..."), in turn order after `p`. Each trigger is about `p` (`StackItem::about`: "that
    /// player").
    pub(crate) fn fire_opponents_of(&mut self, p: PlayerId, when: When, except: Option<ObjId>) {
        let many = self.n_players() > 2; // two players: `about` stays None, as before
        for q in self.opponents(p) {
            let n = self.triggered.len();
            self.fire(q, when, except);
            if many {
                for it in &mut self.triggered[n..] {
                    it.about = Some(p);
                }
            }
        }
    }

    /// `p` wins the game (an effect: Laboratory Maniac, CR 104.2b). Each opponent who can lose
    /// loses ("you can't lose the game": Herald of Eternal Dawn); with none left the game is over.
    /// Two players: the opponent loses and `p` wins, unless they can't lose.
    pub(crate) fn win_game(&mut self, p: PlayerId) {
        let losers: Vec<PlayerId> = self
            .opponents(p)
            .filter(|&q| !self.permanents(q).any(|c| self.cant_lose_from(c)) && !self.players[q].lost)
            .collect();
        if losers.is_empty() {
            return;
        }
        for &q in &losers {
            self.players[q].lost = true;
            self.events.push(Event::Lost { player: q });
        }
        if self.n_players() == 2 {
            self.result = Some(Outcome::Winner(p));
            self.pending = Pending::GameOver;
            return;
        }
        self.leave_game(&losers);
    }
}

impl Game {
    /// The player before `p` in turn order who is still in the game: the one whose turn comes
    /// right before `p`'s (two players: `1 - p`).
    pub fn prev_seat(&self, p: PlayerId) -> PlayerId {
        let n = self.n_players();
        (1..n)
            .map(|k| (p + n - k) % n)
            .find(|&q| !self.has_left(q))
            .unwrap_or(p)
    }
}

impl Game {
    /// The permanents `p`'s opponents control ("an opponent controls", "your opponents control"),
    /// in battlefield order. Two players: exactly `permanents(1 - p)`.
    pub fn opponents_permanents(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        self.battlefield
            .iter()
            .copied()
            .filter(move |&id| self.obj(id).controller != p)
    }

    /// The creatures `p`'s opponents control, in battlefield order.
    pub fn opponents_creatures(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        self.opponents_permanents(p)
            .filter(|&id| self.types_of(id).creature)
    }

    /// Whether any opponent of `p` controls a permanent for which `f` holds.
    pub fn opponent_controls(&self, p: PlayerId, f: impl Fn(ObjId) -> bool) -> bool {
        self.opponents_permanents(p).any(f)
    }

    /// The one opponent of `p` in a game with two players in it. Every two-player rule written as
    /// "the opponent" goes through here; with more players still in the game it is a bug (debug
    /// builds panic; release builds give the next player in turn order).
    #[track_caller]
    pub fn the_opponent(&self, p: PlayerId) -> PlayerId {
        debug_assert!(
            self.live_players() == 2,
            "the_opponent({p}) with {} players in the game",
            self.live_players()
        );
        self.next_seat(p)
    }

    /// The player a triggered ability is about ("that player"): the opponent who drew, cast,
    /// attacked, ... (`StackItem::about`), else in a two-player game the controller's opponent.
    #[track_caller]
    pub fn that_player(&self, item: &StackItem) -> PlayerId {
        match item.about {
            Some(q) => q,
            None => self.the_opponent(item.controller),
        }
    }
}

impl Game {
    /// Braids, Arisen Nightmare: opponent `q` (then each after them in turn order, until it's back
    /// to `controller`) may sacrifice a permanent sharing a type with the sacrificed one; each who
    /// doesn't loses 2 life and `controller` draws.
    pub(crate) fn braids_next(&mut self, controller: PlayerId, mut q: PlayerId, types: Types) {
        while q != controller {
            if !self.braids_options(q, Some(types)).is_empty() {
                self.ask(q, Decision::BraidsOpponent { controller, types });
                return;
            }
            self.lose_life(q, 2);
            self.draw(controller);
            q = self.next_seat(q);
        }
    }
}

/// What a `Decision::ChooseOpponent` / `ChoosePlayer` is for (shown to the player as its name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerPurpose {
    /// Combat-lite (design §7): the player this combat's attackers attack.
    AttackTarget,
    /// "Target opponent" / "an opponent" / "choose an opponent" in a resolving spell or ability
    /// (the decision's `source` is it).
    Opponent,
    /// "Choose a player" / "target player" (scripted without a target) in a resolving spell or
    /// ability.
    Player,
}

impl Game {
    /// In effect `e` of a resolving spell or ability controlled by `p`: the opponent `p` chooses
    /// ("target opponent" scripted without a target, "an opponent", "choose an opponent"). With one
    /// opponent left that's them (always so with two players: nothing is asked). Otherwise `p` is
    /// asked (`Decision::ChooseOpponent`) and this returns `None`: the caller returns at once, and
    /// `e` runs again from its start once `p` answers, getting the answer here.
    pub(crate) fn effect_opponent(&mut self, p: PlayerId, e: Effect) -> Option<PlayerId> {
        let mut opps = self.opponents(p);
        if opps.len() <= 1 {
            return opps.next();
        }
        if let Some(q) = self.chosen_player.take() {
            return Some(q);
        }
        match self.resolving.as_mut() {
            Some(r) => {
                r.remaining.push_front(e);
                self.ask(
                    p,
                    Decision::ChooseOpponent {
                        purpose: PlayerPurpose::Opponent,
                    },
                );
                None
            }
            None => Some(self.the_opponent(p)), // not resolving: only ever two players here
        }
    }

    /// `p` answered a `ChooseOpponent` / `ChoosePlayer` with `q`.
    pub(crate) fn player_chosen(&mut self, p: PlayerId, purpose: PlayerPurpose, q: PlayerId) {
        match purpose {
            PlayerPurpose::AttackTarget => {
                self.attack_target = q;
                if self.attack_candidates(p).next().is_some() {
                    self.pending = Pending::DeclareAttackers(p);
                } else {
                    self.give_priority(p);
                }
            }
            PlayerPurpose::Opponent | PlayerPurpose::Player => {
                if let Some((k, then)) = self.after_choice.take() {
                    self.do_after_choice(q, k);
                    if self.decision.is_none() && !self.is_over() {
                        if self.resolving.is_some() {
                            self.continue_resolving();
                        } else {
                            self.give_priority(then);
                        }
                    }
                    return;
                }
                self.chosen_player = Some(q);
                self.continue_resolving();
            }
        }
    }
}

impl Game {
    /// In effect `e` of a resolving spell or ability controlled by `p`, written for one opponent:
    /// "each opponent ..." where each may be asked something. Returns the opponent to run it for
    /// now; when more come after them (turn order after `p`), `e` is queued to run again, for the
    /// next one, once this run (and any decision it asks) is done. Two players: the opponent, once.
    pub(crate) fn effect_each_opponent(&mut self, p: PlayerId, e: Effect) -> Option<PlayerId> {
        let opps: Vec<PlayerId> = self.opponents(p).collect();
        let n = self.n_players();
        let dist = |x: PlayerId| (x + n - p) % n; // turn order after `p`
        let at = match self.opponent_cursor.take() {
            Some(prev) => opps
                .iter()
                .position(|&q| dist(q) > dist(prev))
                .unwrap_or(opps.len()),
            None => 0,
        };
        let q = *opps.get(at)?;
        if at + 1 < opps.len() {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.push_front(e);
                self.opponent_cursor = Some(q);
            }
        }
        Some(q)
    }

    /// The next player in APNAP order after `q` (CR 101.4), or `None` once it's back to the active
    /// player: "each player, starting with the active player" chains.
    pub(crate) fn apnap_after(&self, q: PlayerId) -> Option<PlayerId> {
        let n = self.next_seat(q);
        (n != self.active).then_some(n)
    }
}

impl Game {
    /// The player a "deals (combat) damage to a player" trigger is about: `StackItem::about` when
    /// the trigger recorded it, else the defending player of this combat for an attacking
    /// player's trigger, else (two players) the controller's opponent.
    #[track_caller]
    pub fn damaged_player(&self, item: &StackItem) -> PlayerId {
        if let Some(q) = item.about {
            return q;
        }
        if self.combat.is_some() && item.controller == self.active {
            return self.defender();
        }
        self.the_opponent(item.controller)
    }
}

impl Game {
    /// `q` loses the game now, outside the state-based check ("that player loses the game"; the
    /// caller checked "can't lose"). Two players: the other one wins at once. More: `q` leaves.
    pub(crate) fn lose_game_now(&mut self, q: PlayerId) {
        self.players[q].lost = true;
        self.events.push(Event::Lost { player: q });
        if self.n_players() == 2 {
            self.result = Some(Outcome::Winner(1 - q));
            self.pending = Pending::GameOver;
            return;
        }
        self.leave_game(&[q]);
    }

    /// The player `p` attacked (or would attack) on their turn: this turn's defending player when
    /// it's `p`'s turn (combat-lite), else the next opponent. Two players: `p`'s opponent.
    pub fn defender_of(&self, p: PlayerId) -> PlayerId {
        if p == self.active {
            self.defender()
        } else {
            self.next_seat(p)
        }
    }
}

impl Game {
    /// More than two players: an "each opponent" effect that may ask each of them something (a
    /// sacrifice, a discard, a search) is queued once per opponent, in turn order, as the same
    /// effect for `Who::Seat(q)`, so each opponent's choice is asked in turn (one decision at a
    /// time). Returns whether it was queued (the caller then does nothing now).
    pub(crate) fn split_each_opponent(&mut self, p: PlayerId, e: Effect) -> bool {
        use Effect as E;
        let each = Who::EachOpponent;
        let for_seat = |q: PlayerId| -> Option<Effect> {
            let w = Who::Seat(q as u8);
            Some(match e {
                E::SacrificeCreatures { who, n } if who == each => E::SacrificeCreatures { who: w, n },
                E::Discard { who, n } if who == each => E::Discard { who: w, n },
                E::SacrificeCreatureOrPlaneswalkerElseDiscard { who } if who == each => {
                    E::SacrificeCreatureOrPlaneswalkerElseDiscard { who: w }
                }
                E::SacrificePermanents { who, n } if who == each => E::SacrificePermanents { who: w, n },
                E::SacrificeGreatestPower(who) if who == each => E::SacrificeGreatestPower(w),
                E::SacrificeNontokenArtifact(who) if who == each => E::SacrificeNontokenArtifact(w),
                E::SacrificeNontokenEnchantment(who) if who == each => E::SacrificeNontokenEnchantment(w),
                E::SacrificeNontokenCreature(who) if who == each => E::SacrificeNontokenCreature(w),
                E::SacrificeLandsBy(who, n) if who == each => E::SacrificeLandsBy(w, n),
                E::SearchCreaturesUpToX(who) if who == each => E::SearchCreaturesUpToX(w),
                E::HandToBottomDrawThatMany(who) if who == each => E::HandToBottomDrawThatMany(w),
                _ => return None,
            })
        };
        let opps: Vec<PlayerId> = self.opponents(p).collect();
        let Some(first) = opps.first() else { return false };
        if for_seat(*first).is_none() || self.resolving.is_none() {
            return false;
        }
        let queued: Vec<Effect> = opps.iter().filter_map(|&q| for_seat(q)).collect();
        let r = self.resolving.as_mut().expect("resolving");
        for x in queued.into_iter().rev() {
            r.remaining.push_front(x);
        }
        true
    }
}

impl Game {
    /// Starts an "each player, in turn" chain with `start`: the player after them (`None` when
    /// they are the only one). Two players: the other one.
    pub(crate) fn chain_begin(&mut self, start: PlayerId) -> Option<PlayerId> {
        self.chain_start = start;
        let n = self.next_seat(start);
        (n != start).then_some(n)
    }

    /// The player after `q` in the chain `chain_begin` started, or `None` once it's back at the
    /// start. Two players: `None` (the chain is the start and the other player).
    pub(crate) fn chain_after(&self, q: PlayerId) -> Option<PlayerId> {
        if self.n_players() == 2 {
            return None;
        }
        let n = self.next_seat(q);
        (n != self.chain_start && n != q).then_some(n)
    }
}

/// Multiplayer: what is done for the opponent a player chooses outside an effect that can simply
/// run again (`Game::effect_opponent`): in a decision's answer, or while casting.
#[derive(Clone, Debug, PartialEq)]
pub enum AfterChoice {
    /// The chosen opponent is asked this (an opponent chooses a pile, shuffles one back, ...).
    Ask(Box<Decision>),
    /// "An opponent gains N life" (Invigorate's alternative cost).
    GainLife(i32),
    /// "An opponent creates a [def] token".
    Token(usize),
    /// "An opponent gains control of [this]" (Wishclaw Talisman): the object.
    GiveControl(ObjId),
    /// "An opponent chooses `picks` of the found cards" (Burning-Rune Demon, Doomsday Excruciator
    /// style splits): the searcher, the cards, and whether the picked ones go to the hand.
    SplitFound {
        owner: PlayerId,
        cards: Vec<ObjId>,
        picks: u8,
        to_hand: bool,
    },
}

impl Game {
    /// "An opponent [of your choice] ...", outside an effect that can run again: `chooser` picks
    /// the opponent when more than one is in the game (`Decision::ChooseOpponent`), then `k` is
    /// done for them. One opponent: done at once (two players: exactly as before).
    pub(crate) fn opponent_then(&mut self, chooser: PlayerId, k: AfterChoice) {
        let opps = self.opponents(chooser);
        if opps.len() <= 1 {
            if let Some(q) = self.opponents(chooser).next() {
                self.do_after_choice(q, k);
            }
            return;
        }
        let then = self.active;
        self.after_choice = Some((k, then));
        let purpose = PlayerPurpose::Opponent;
        self.ask(chooser, Decision::ChooseOpponent { purpose });
    }

    /// As `opponent_then`, while casting (no decision can be asked yet): asked before the next
    /// priority. One opponent: done at once.
    pub(crate) fn opponent_then_later(&mut self, chooser: PlayerId, k: AfterChoice) {
        let opps = self.opponents(chooser);
        if opps.len() <= 1 {
            if let Some(q) = self.opponents(chooser).next() {
                self.do_after_choice(q, k);
            }
            return;
        }
        self.choices_due.push((chooser, k));
    }

    fn do_after_choice(&mut self, q: PlayerId, k: AfterChoice) {
        match k {
            AfterChoice::Ask(d) => self.ask(q, *d),
            AfterChoice::GainLife(n) => self.gain_life(q, n),
            AfterChoice::Token(def) => self.create_token(q, def),
            AfterChoice::GiveControl(src) => {
                let turn = self.turn;
                let o = self.obj_mut(src);
                o.controller = q;
                o.since_turn = turn; // CR 302.6
            }
            AfterChoice::SplitFound {
                owner,
                cards,
                picks,
                to_hand,
            } => self.split_found_next(q, owner, cards, Vec::new(), picks, to_hand),
        }
    }
}

impl Game {
    /// Tempt with Bunnies, more than two players: every opponent answered. The rest of the spell
    /// ("each opponent may draw ... For each opponent who does, you draw ...") runs once for each
    /// opponent who accepted: their parts for them alone (`Who::Seat`), yours once per acceptor.
    pub(crate) fn tempt_expand(&mut self) {
        let who = std::mem::take(&mut self.tempt_who);
        let Some(r) = self.resolving.as_mut() else {
            return;
        };
        let rest: Vec<Effect> = r.remaining.drain(..).collect();
        let mut out: Vec<Effect> = Vec::new();
        for e in rest {
            let each = Who::EachOpponent;
            let per = |q: PlayerId| -> Option<Effect> {
                let w = Who::Seat(q as u8);
                match e {
                    Effect::Draw { who, n } if who == each => Some(Effect::Draw { who: w, n }),
                    Effect::CreateToken { who, def, n } if who == each => {
                        Some(Effect::CreateToken { who: w, def, n })
                    }
                    _ => None,
                }
            };
            if per(0).is_some() {
                out.extend(who.iter().filter_map(|&q| per(q)));
            } else {
                out.extend(std::iter::repeat_n(e, who.len()));
            }
        }
        r.remaining.extend(out);
    }
}
