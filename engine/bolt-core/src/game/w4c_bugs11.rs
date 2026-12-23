//! Push 4, lane bugs11: rules that were right for two players only. Nothing here changes a
//! two-player game unless its comment says so.
use super::*;
use crate::card::MpPcRole;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Lane bugs11's state.
#[derive(Clone, Debug, Default)]
pub struct W4cBugs11State {
    /// How many seats "each player in turn" chains have gone to since a player was last asked
    /// something or an effect began (`Game::w4c_bugs11_after`).
    steps: Steps,
    /// The turn each player's last turn but this one began, 0 if none (echo).
    pub turn_before: Seats<u32>,
    /// More than two players: each hit of an attacker's combat damage on a player this turn: the
    /// attacker, its `zcc`, the player, the turn.
    pub hits: Vec<(ObjId, u32, PlayerId, u32)>,
}

/// Atomic (not a `Cell`) so `Game` stays `Sync`, as `DefenderProbe`; relaxed, single-threaded use.
#[derive(Debug, Default)]
struct Steps(AtomicUsize);

impl Steps {
    fn get(&self) -> usize {
        self.0.load(Relaxed)
    }

    fn set(&self, n: usize) {
        self.0.store(n, Relaxed);
    }
}

impl Clone for Steps {
    fn clone(&self) -> Self {
        Steps(AtomicUsize::new(self.get()))
    }
}

impl Game {
    /// The player after `q`, still in the game, in turn order from `start` (CR 101.4), or `None`
    /// once every player has had their turn. `start` or `q` may have left the game (CR 800.4j).
    pub(super) fn w4c_bugs11_next(&self, start: PlayerId, q: PlayerId) -> Option<PlayerId> {
        let n = self.next_seat(q);
        (self.turn_dist(start, n) > self.turn_dist(start, q)).then_some(n)
    }

    /// `w4c_bugs11_next` for chains that go on by themselves while nobody has a choice to make:
    /// every one of them takes its next player here. The guard: without a question in between, no
    /// chain goes to more seats than there are. More is a mistake in the caller that would never
    /// end: a panic in a debug build; a release build ends the chain.
    pub(super) fn w4c_bugs11_after(&self, start: PlayerId, q: PlayerId) -> Option<PlayerId> {
        let steps = self.w4c_bugs11.steps.get() + 1;
        self.w4c_bugs11.steps.set(steps);
        if steps > self.n_players() {
            debug_assert!(false, "a chain from player {start} passes {q} for ever");
            return None;
        }
        self.w4c_bugs11_next(start, q)
    }

    /// A player is asked something, or an effect begins: the guard counts afresh.
    pub(super) fn w4c_bugs11_chain_pauses(&self) {
        self.w4c_bugs11.steps.set(0);
    }

    /// The player "each player" starts with: the active player, or the next one in turn order if
    /// they have left (CR 101.4, 800.4j).
    pub(super) fn w4c_bugs11_first(&self) -> PlayerId {
        self.apnap().next().unwrap_or(self.active)
    }

    /// More than two players: the number of the turn in which `p`, who has left the game, would
    /// have begun their next turn (CR 800.4m): the first turn after the extra ones that isn't
    /// before their seat.
    pub(super) fn w4c_bugs11_next_turn_of_left(&self, p: PlayerId) -> u32 {
        let n = self.n_players();
        let lap = |d: usize| if d == 0 { n } else { d };
        let mut from = self.active;
        let mut t = self.turn + self.extra_turns.len() as u32;
        for _ in 0..n {
            t += 1;
            let to = self.next_seat(from);
            if lap(self.turn_dist(from, p)) < lap(self.turn_dist(from, to)) {
                break;
            }
            from = to;
        }
        t
    }

    /// The last turn of "until the end of your next turn" for `p` (CR 611.2c), and the turn "until
    /// your next turn" ends as. Worked out now: an extra turn or a player leaving later on isn't
    /// seen (a known gap). Two players: this turn's number plus two, or plus one on the other
    /// player's turn, as before.
    pub(super) fn w4c_bugs11_your_next_turn(&self, p: PlayerId) -> u32 {
        if self.n_players() > 2 {
            self.next_turn_of(p)
        } else if self.active == p {
            self.turn + 2
        } else {
            self.turn + 1
        }
    }

    /// Echo (CR 702.30a): whether `src` came under `p`'s control since the beginning of `p`'s last
    /// upkeep. Two players: since the turn before the other player's, as before.
    pub(super) fn w4c_bugs11_echo_due(&self, src: ObjId, p: PlayerId) -> bool {
        let since = self.obj(src).since_turn;
        if self.n_players() > 2 {
            since >= self.w4c_bugs11.turn_before[p]
        } else {
            since + 2 >= self.turn
        }
    }

    /// More than two players: attacker `source` dealt combat damage to `q`.
    pub(super) fn w4c_bugs11_hit(&mut self, source: ObjId, q: PlayerId) {
        let (zcc, turn) = (self.obj(source).zcc, self.turn);
        self.w4c_bugs11.hits.retain(|h| h.3 == turn);
        self.w4c_bugs11.hits.push((source, zcc, q, turn));
    }

    /// More than two players: how many of `p`'s opponents were dealt combat damage this turn, by
    /// anyone (Tymna the Weaver).
    pub(super) fn w4c_bugs11_opponents_hit(&self, p: PlayerId) -> usize {
        let hits = &self.w4c_bugs11.hits;
        self.opponents(p)
            .filter(|&q| hits.iter().any(|h| h.2 == q && h.3 == self.turn))
            .count()
    }

    /// More than two players: a "number of opponents" that the card's script has as 1
    /// (`MpPcRole::W4cBugs11...`).
    pub(super) fn w4c_bugs11_per_opponent(&self, item: &StackItem, e: Effect) -> Effect {
        let p = item.controller;
        let all = self.opponents(p).len() as u8;
        match (self.def_of(item.source).mp_pc.role, e) {
            (MpPcRole::W4cBugs11InvestigatePerOpponent, Effect::Investigate { def, .. }) => {
                Effect::Investigate { def, n: all }
            }
            (MpPcRole::W4cBugs11TokenPerOpponent, Effect::CreateToken { who, def, .. }) => {
                Effect::CreateToken { who, def, n: all }
            }
            (MpPcRole::W4cBugs11PerOpponentHit, Effect::MayPayLife(_)) => {
                Effect::MayPayLife(self.w4c_bugs11_opponents_hit(p) as i32)
            }
            (MpPcRole::W4cBugs11PerOpponentHit, Effect::Draw { who, .. }) => Effect::Draw {
                who,
                n: self.w4c_bugs11_opponents_hit(p) as u8,
            },
            (_, e) => e,
        }
    }

    /// Whether attacker `x` counts as "attacking you" for `p`: it attacks them, not another player,
    /// a planeswalker or a battle (CR 506.2, 508.1b). Two players: every attacker, as before.
    pub(super) fn w4c_bugs11_attacks(&self, x: ObjId, p: PlayerId) -> bool {
        self.n_players() == 2 || self.lpo_attacked_player(x) == Some(p)
    }

    /// More than two players: whether `x` attacks `p` or a planeswalker `p` controls (Soul Snare).
    pub(super) fn w4c_bugs11_attacks_you_or_yours(&self, x: ObjId, p: PlayerId) -> bool {
        self.lpo_attacked_player(x) == Some(p)
            || self.combat.as_ref().is_some_and(|c| {
                c.attackers.contains(&x)
                    && c.at_planeswalker
                        .iter()
                        .any(|&(a, w)| a == x && self.obj(w).controller == p && self.types_of(w).planeswalker)
            })
    }

    /// More than two players: `e` as lane bugs11's cards with a role mean it; whether it was done
    /// here. Zenith Chronicler, when an opponent casts: each player but the caster draws, in turn
    /// order (CR 101.4).
    pub(super) fn w4c_bugs11_effect(&mut self, item: &StackItem, e: Effect) -> bool {
        let caster = match (self.def_of(item.source).mp_pc.role, e, item.about) {
            (MpPcRole::W4cBugs11EachPlayerButCaster, Effect::Draw { who: Who::You, .. }, Some(q)) => q,
            _ => return false,
        };
        let draws: Vec<(PlayerId, u32)> = self.apnap().filter(|&q| q != caster).map(|q| (q, 1)).collect();
        self.draws_with_dredge(draws, false);
        true
    }

    /// The players `src` dealt combat damage to this turn (Steel Hellkite), when it dealt any. Two
    /// players: its controller's opponent, as before.
    pub(super) fn w4c_bugs11_hit_by(&self, src: ObjId) -> Vec<PlayerId> {
        if self.n_players() == 2 {
            return vec![self.defender_of(self.obj(src).controller)];
        }
        let (zcc, turn) = (self.obj(src).zcc, self.turn);
        let hits = &self.w4c_bugs11.hits;
        self.seats()
            .filter(|&q| hits.contains(&(src, zcc, q, turn)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` seats with libraries of lands, player 1's turn 4.
    fn game(n: usize) -> Game {
        let boss = CardDef::creature("Boss", "{1}{W}", 2, 2, Keywords::NONE);
        let defs = Arc::new(vec![CardDef::basic_land("Plains", crate::Color::White), boss]);
        let deck = [0; 40];
        let decks: Vec<&[usize]> = vec![&deck; n];
        let cmd: Vec<&[usize]> = vec![&[1]; n];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 1, 0);
        g.auto_pass = false;
        g.start_turn(4, 1);
        g
    }

    fn walk(g: &Game, start: PlayerId) -> Vec<PlayerId> {
        g.w4c_bugs11_chain_pauses();
        let mut v = vec![start];
        while let Some(q) = g.w4c_bugs11_after(start, *v.last().unwrap()) {
            v.push(q);
            assert!(v.len() <= MAX_SEATS);
        }
        v
    }

    #[test]
    fn a_chain_goes_to_every_player_once_whoever_has_left() {
        assert_eq!(walk(&game(2), 1), [1, 0]);
        assert_eq!(walk(&game(2), 0), [0, 1]);
        assert_eq!(walk(&game(4), 1), [1, 2, 3, 0]);
        for gone in 0..4 {
            let mut g = game(4);
            g.concede(gone);
            let all: Vec<PlayerId> = g.apnap().collect();
            assert_eq!(all.len(), 3);
            assert_eq!(g.w4c_bugs11_first(), all[0]);
            // From the active player (player 1), in the game or not.
            let mut from_active = walk(&g, 1);
            from_active.retain(|&q| q != gone);
            assert_eq!(from_active, all, "player {gone} left");
            // `apnap_after` and the `chain_start` form go the same way.
            g.chain_start = 1;
            for start in 0..4 {
                g.w4c_bugs11_chain_pauses();
                let next = g.w4c_bugs11_next(1, start);
                assert_eq!(g.apnap_after(start), next);
                assert_eq!(g.chain_after(start), next);
            }
        }
    }

    #[test]
    fn a_player_who_left_has_a_next_turn_number() {
        let mut g = game(4); // player 1's turn 4
        g.concede(3);
        assert_eq!(g.next_turn_of(2), 5);
        assert_eq!(g.next_turn_of(3), 6, "player 0's turn comes after their seat");
        let mut g = game(4);
        g.concede(1);
        assert_eq!(g.next_turn_of(1), 8, "after players 2, 3 and 0");
    }

    /// A caller that keeps passing the same player would never end.
    #[test]
    #[cfg_attr(debug_assertions, should_panic(expected = "for ever"))]
    fn a_chain_that_never_ends_is_stopped() {
        let g = game(4);
        g.w4c_bugs11_chain_pauses();
        let mut steps = 0;
        while g.w4c_bugs11_after(0, 1).is_some() {
            steps += 1;
            assert!(steps < 10);
        }
        assert_eq!(steps, 4);
    }
}
