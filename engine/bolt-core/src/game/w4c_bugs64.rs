//! Push 4 core, lane bugs64: what a player who leaves the game controlled (CR 800.4a, 800.4c), in games
//! of more than two players.
//!
//! # Rules
//! CR 800.4a: "When a player leaves the game, all objects (see rule 109) owned by that player leave the
//! game and any effects which give that player control of any objects or players end. Then, if that
//! player controlled any objects on the stack not represented by cards, those objects cease to exist.
//! Then, if there are any objects still controlled by that player, those objects are exiled. This is not
//! a state-based action. It happens as soon as the player leaves the game. If the player who left the
//! game had priority at the time they left, priority passes to the next player in turn order who's still
//! in the game."
//!
//! So, for each object:
//! - Owned by the leaver, whoever controls it: it leaves the game (game/seats.rs).
//! - An effect gave the leaver control of it: that effect ends. Whoever another such effect gives it to
//!   controls it, the newest first; without one, the player who controls it by default.
//! - Controlled by default by the leaver, with no other player's effect on it: exiled. By default is under
//!   whose control it entered (CR 110.2: Reanimate, Bribery), or who cast it (CR 110.2b, 112.2).
//! - Controlled by default by the leaver while another player's effect gives it to them: it stays theirs,
//!   and is exiled as that effect ends (CR 800.4c).
//!
//! # How
//! The engine keeps one controller on an object, and for effects that end the player before. A trail
//! ([`Trail`]) keeps the rest: the default controller, then who each effect gave it to. Entering and casting
//! note the default; [`Game::w4b64_watch`], before the state-based actions, notes each later change,
//! whatever made it. An object without a trail is its owner's by default, and theirs now.

use super::*;

/// Who controlled an object: `by[0]` by default, then each player an effect gave control of it, in order.
#[derive(Clone, Debug)]
struct Trail {
    id: ObjId,
    zcc: u32,
    by: Vec<PlayerId>,
}

/// This lane's state on [`Game`]. Empty in a two-player game, where nobody leaves.
#[derive(Clone, Debug, Default)]
pub struct W4cBugs64State {
    trails: Vec<Trail>,
}

impl Game {
    fn w4b64_trail(&self, id: ObjId) -> Option<usize> {
        let zcc = self.obj(id).zcc;
        self.w4b64.trails.iter().position(|t| (t.id, t.zcc) == (id, zcc))
    }

    /// `id` is `p`'s by default from now on: they cast it, or it entered under their control.
    pub(super) fn w4b64_default(&mut self, id: ObjId, p: PlayerId) {
        if self.n_players() == 2 {
            return;
        }
        self.w4b64.trails.retain(|t| t.id != id);
        if p != self.obj(id).owner {
            let zcc = self.obj(id).zcc;
            self.w4b64.trails.push(Trail { id, zcc, by: vec![p] });
        }
    }

    /// `id` has just gone from `from` to `to`.
    pub(super) fn w4b64_moved(&mut self, id: ObjId, from: Zone, to: Zone) {
        if self.n_players() == 2 {
            return;
        }
        let (zcc, now) = (self.obj(id).zcc, self.obj(id).controller);
        let spell = self
            .w4b64
            .trails
            .iter()
            .position(|t| t.id == id && t.zcc + 1 == zcc);
        match spell {
            _ if to != Zone::Battlefield => self.w4b64.trails.retain(|t| t.id != id),
            // The permanent a spell becomes: by default its caster's (CR 110.2b).
            Some(i) if from == Zone::Stack => self.w4b64.trails[i].zcc = zcc,
            _ => self.w4b64_default(id, now),
        }
    }

    /// Notes who controls `id` now, if that has changed.
    fn w4b64_see(&mut self, id: ObjId) {
        let o = self.obj(id);
        let (zcc, owner, now) = (o.zcc, o.owner, o.controller);
        match self.w4b64_trail(id) {
            Some(i) => {
                let by = &mut self.w4b64.trails[i].by;
                if by.last() != Some(&now) {
                    by.push(now);
                }
            }
            None if now != owner => {
                let by = vec![owner, now];
                self.w4b64.trails.push(Trail { id, zcc, by });
            }
            None => {}
        }
    }

    /// Notes each change of control since the last look.
    pub(super) fn w4b64_watch(&mut self) {
        if self.n_players() == 2 {
            return;
        }
        let spells = self.items.iter().filter(|i| i.kind == StackKind::Spell);
        let phased = self.phased_out.iter().map(|e| e.0);
        let any = !self.w4b64.trails.is_empty();
        let look: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .chain(phased)
            .chain(spells.map(|i| i.source))
            .filter(|&x| any || self.obj(x).controller != self.obj(x).owner)
            .collect();
        for x in look {
            self.w4b64_see(x);
        }
    }

    /// The effect that gave someone control of `id`, whose controller had been `before`, is over, and
    /// `before` has it again. If they have left the game, it's exiled (CR 800.4c).
    pub(super) fn w4b64_ended(&mut self, id: ObjId, before: PlayerId) {
        if self.n_players() == 2 {
            return;
        }
        if let Some(i) = self.w4b64_trail(id) {
            let by = &mut self.w4b64.trails[i].by;
            let k = by[..by.len() - 1].iter().rposition(|&q| q == before);
            if let Some(k) = k {
                by.truncate(k + 1);
            }
        }
        if self.has_left(before) {
            self.w4b64_exile(id);
        }
    }

    /// `Game::lppd_give_control` forgets the effects on `x` that would have ended: so does its trail.
    pub(super) fn w4b64_forget(&mut self, x: ObjId) {
        if self.n_players() == 2 {
            return;
        }
        self.w4b64_see(x);
        let mut before: Vec<PlayerId> = Vec::new();
        before.extend(self.control_until_eot.iter().filter(|e| e.0 == x).map(|e| e.2));
        before.extend(self.control_while.iter().filter(|e| e.0 == x).map(|e| e.5));
        let turns = self.control_until_your_next_turn.iter();
        before.extend(turns.filter(|e| e.0 == x).map(|e| e.2));
        if let Some(i) = self.w4b64_trail(x) {
            let by = &mut self.w4b64.trails[i].by;
            for q in before {
                if let Some(k) = by[..by.len() - 1].iter().rposition(|&b| b == q) {
                    by.remove(k + 1);
                }
            }
        }
    }

    /// Who `before` in an entry for `id` is once the players who left are gone: the last player before
    /// them who is still here, else the default controller, here or not. `None`: the entry's own effect
    /// was for a player who left, so it's over.
    fn w4b64_before(&self, id: ObjId, zcc: u32, before: PlayerId, to: Option<PlayerId>) -> Option<PlayerId> {
        let trail = self.w4b64.trails.iter().find(|t| (t.id, t.zcc) == (id, zcc));
        let by: &[PlayerId] = trail.map_or(&[], |t| &t.by);
        let k = by[..by.len().saturating_sub(1)]
            .iter()
            .rposition(|&q| q == before);
        let to = to.or(k.map(|k| by[k + 1]));
        if to.is_some_and(|q| self.has_left(q)) {
            return None;
        }
        Some(match k {
            Some(k) => by[..=k]
                .iter()
                .rev()
                .copied()
                .find(|&q| !self.has_left(q))
                .unwrap_or(by[0]),
            None => before,
        })
    }

    /// Players just left the game (`Game::has_left`): the effects that gave them control end.
    pub(super) fn w4b64_effects_end(&mut self) {
        self.w4b64_watch();
        let mut eot = std::mem::take(&mut self.control_until_eot);
        eot.retain_mut(|e| self.w4b64_before(e.0, e.1, e.2, None).map(|q| e.2 = q).is_some());
        self.control_until_eot = eot;
        let mut turns = std::mem::take(&mut self.control_until_your_next_turn);
        turns.retain_mut(|e| {
            self.w4b64_before(e.0, e.1, e.2, Some(e.3))
                .map(|q| e.2 = q)
                .is_some()
        });
        self.control_until_your_next_turn = turns;
        let mut whiles = std::mem::take(&mut self.control_while);
        whiles.retain_mut(|e| {
            self.w4b64_before(e.0, e.1, e.5, Some(e.4))
                .map(|q| e.5 = q)
                .is_some()
        });
        self.control_while = whiles;
        let mut shielded = std::mem::take(&mut self.control_while_shielded);
        shielded.retain_mut(|e| {
            self.w4b64_before(e.0, e.1, e.3, Some(e.2))
                .map(|q| e.3 = q)
                .is_some()
        });
        self.control_while_shielded = shielded;
        let mut there = std::mem::take(&mut self.lppa.control_while_on_battlefield);
        there.retain_mut(|e| {
            self.w4b64_before(e.0, e.1, e.5, Some(e.4))
                .map(|q| e.5 = q)
                .is_some()
        });
        self.lppa.control_while_on_battlefield = there;
        for i in 0..self.w4b64.trails.len() {
            let t = &self.w4b64.trails[i];
            let mut by = vec![t.by[0]];
            by.extend(t.by[1..].iter().filter(|&&q| !self.has_left(q)));
            let (id, now) = (t.id, by[by.len() - 1]);
            self.w4b64.trails[i].by = by;
            if self.obj(id).controller != now {
                self.w4b64_goes_to(id, now);
            }
        }
    }

    /// `x`, a permanent or a spell, is `q`'s again.
    fn w4b64_goes_to(&mut self, x: ObjId, q: PlayerId) {
        let turn = self.turn;
        let from = self.obj(x).controller;
        self.obj_mut(x).controller = q;
        if self.obj(x).zone == Zone::Stack {
            for i in &mut self.items {
                if i.kind == StackKind::Spell && i.source == x {
                    i.controller = q;
                }
            }
            return;
        }
        self.obj_mut(x).since_turn = turn; // CR 302.6
        self.lppc_control_changed(x, from, q); // game/lp_pc.rs
        if let Some(c) = self.combat.as_mut() {
            // CR 506.4, as in `Game::lppd_give_control`.
            c.attackers.retain(|&a| a != x);
            c.blocks.retain(|b| b.0 != x && b.1 != x);
            c.at_planeswalker.retain(|e| e.0 != x);
            c.attacked.retain(|e| e.0 != x);
            c.unblocked_damage.retain(|&a| a != x);
        }
    }

    /// What players who left still control is exiled, once what they own is gone.
    pub(super) fn w4b64_exile_rest(&mut self) {
        let phased = self.phased_out.iter().map(|e| e.0);
        let all = self.battlefield.iter().copied().chain(phased);
        let rest: Vec<ObjId> = all.filter(|&x| self.has_left(self.obj(x).controller)).collect();
        for x in rest {
            if self.obj(x).zone == Zone::Battlefield {
                self.w4b64_exile(x);
            }
        }
    }

    fn w4b64_exile(&mut self, x: ObjId) {
        // A phased-out permanent can be exiled this way (CR 702.26n), and nothing sees it leave.
        let phased = self.phased_out_now(x);
        let before = self.triggered.len();
        if phased {
            self.phased_out.retain(|e| e.0 != x);
            self.battlefield.push(x);
        }
        self.move_to(x, Zone::Exile);
        if phased {
            self.triggered.truncate(before);
        }
    }

    /// The turn order has passed `gone`, who left the game: what phased out under their control phases in
    /// during the next untap step (CR 702.26n), which is `next`'s.
    pub(super) fn w4b64_passed(&mut self, gone: PlayerId, next: PlayerId) {
        for e in &mut self.phased_out {
            if e.1 == gone {
                e.1 = next;
            }
        }
    }
}
