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
        self.seats().len()
    }

    /// `p`'s opponents still in the game, in turn order starting after `p`.
    pub fn opponents(&self, p: PlayerId) -> SeatList {
        self.live_from(p, 1)
    }

    /// The next player after `p` in turn order who is still in the game (`p` may have left).
    pub fn next_seat(&self, p: PlayerId) -> PlayerId {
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
        self.next_seat(self.obj(attacker).controller)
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
            _ => {}
        }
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
