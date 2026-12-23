//! Push 4 core, lane bugs70: a control effect that lasts for good, on a permanent that older effects give to
//! somebody too.
//!
//! # Rules
//! CR 613.7: effects in the same layer apply in timestamp order, so the newest effect that says who controls
//! a permanent decides. One that ends under it changes nothing. CR 611.2a: an effect with no duration lasts
//! until the end of the game. So "gain control of it" is never undone by the end of an older "until end of
//! turn", "for as long as" or "you control enchanted creature", even if the same player had it already.
//! Only its player leaving the game ends it (CR 800.4a); what is still going on under it applies again.
//!
//! # How
//! Every effect without a duration goes through [`Game::lppd_give_control`], which calls
//! [`Game::w4b70_newest`]: the older effects leave the engine's lists, so their end hands nothing back. With
//! more than two players they're kept here ([`Under`]) until they end or the players over them have left. An
//! Aura takes what it's on whenever its controller doesn't have it, so [`Over`] says which mustn't.
//!
//! Temporary effects among themselves: one that starts for the player who has the permanent already, through
//! another temporary one, is noted too ([`Game::w4b70_again`]), or it would go back at the older one's end.
//! And of two or more on one permanent, those that end are taken out together, then the newest that stays
//! says who has it ([`Game::w4b70_cleanup_ends`], [`Game::w4b70_lasting_ends`]).

use super::*;

/// When an effect in [`Under`] ends: as in the list of `Game` it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ends {
    /// `Game::control_until_eot`.
    Turn,
    /// `Game::control_until_your_next_turn`: the turn it began.
    NextTurn(u32),
    /// `Game::control_while`: its player controls this source.
    Controls(ObjId, u32),
    /// `Game::control_while_shielded`.
    Shielded,
    /// `LpPaState::control_while_on_battlefield`: this source is there.
    There(ObjId, u32),
}

/// A temporary control effect on `x` under one or more that last for good. `at` is its place in the trail
/// of `x` (game/w4c_bugs64.rs): who it gives it to, and just before that who had it without it.
#[derive(Clone, Debug)]
struct Under {
    x: ObjId,
    zcc: u32,
    at: usize,
    ends: Ends,
    /// The players of the lasting effects over it.
    over: Vec<PlayerId>,
}

/// A temporary control effect in one of the lists of `Game`: who had it before, who it gives it to (where the
/// list says) and when it ends.
#[derive(Clone, Copy, Debug)]
struct Live {
    before: PlayerId,
    to: Option<PlayerId>,
    ends: Ends,
}

/// The order of one permanent's effects, newest first, as places in `live`: each gives it to who the next
/// newer one had it from, back from its controller `now`, if possible to its owner. Those of one list are in
/// order already.
fn newest_first(live: &[Live], now: PlayerId, owner: PlayerId) -> Vec<usize> {
    fn go(live: &[Live], cur: PlayerId, last: Option<PlayerId>, path: &mut Vec<usize>) -> bool {
        if path.len() == live.len() {
            return last.is_none_or(|q| q == cur);
        }
        for i in (0..live.len()).rev() {
            let kind = std::mem::discriminant(&live[i].ends);
            let newer = (i + 1..live.len())
                .any(|k| std::mem::discriminant(&live[k].ends) == kind && !path.contains(&k));
            if path.contains(&i) || newer || live[i].to.is_some_and(|p| p != cur) {
                continue;
            }
            path.push(i);
            if go(live, live[i].before, last, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    if live.len() > 8 || !(go(live, now, Some(owner), &mut path) || go(live, now, None, &mut path)) {
        path = (0..live.len()).rev().collect(); // something no list knows of happened in between
    }
    path
}

/// An Aura with "you control enchanted creature" on `x`, and the players of the lasting effects newer than it.
#[derive(Clone, Debug)]
struct Over {
    x: ObjId,
    zcc: u32,
    aura: ObjId,
    aura_zcc: u32,
    by: Vec<PlayerId>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs70State {
    /// Only with more than two players: in a two-player game nobody leaves.
    under: Vec<Under>,
    auras: Vec<Over>,
}

impl Game {
    fn w4b70_here(&self, x: ObjId, zcc: u32) -> bool {
        self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc
    }

    /// Whether a "for as long as" effect on `x` that gives it to `p` is over.
    fn w4b70_over(&self, x: ObjId, ends: Ends, p: PlayerId) -> bool {
        match ends {
            Ends::Turn | Ends::NextTurn(_) => false,
            Ends::Shielded => self.obj(x).shield_counters == 0,
            Ends::There(src, z) => !self.w4b70_here(src, z),
            Ends::Controls(src, z) => !self.w4b70_here(src, z) || self.obj(src).controller != p,
        }
    }

    /// Whether an effect that gives something to `p` ends in this turn's cleanup step.
    fn w4b70_over_this_turn(&self, ends: Ends, p: PlayerId) -> bool {
        match ends {
            Ends::Turn => true,
            Ends::NextTurn(began) => p == self.active && self.turn > began,
            _ => false,
        }
    }

    /// The temporary effects on `x`, by list, each list oldest first.
    fn w4b70_live(&self, x: ObjId) -> Vec<Live> {
        let here = (x, self.obj(x).zcc);
        let mut live = Vec::new();
        for e in &self.lppa.control_while_on_battlefield {
            if (e.0, e.1) == here {
                let (before, to, ends) = (e.5, Some(e.4), Ends::There(e.2, e.3));
                live.push(Live { before, to, ends });
            }
        }
        for e in &self.control_while_shielded {
            if (e.0, e.1) == here {
                let (before, to, ends) = (e.3, Some(e.2), Ends::Shielded);
                live.push(Live { before, to, ends });
            }
        }
        for e in &self.control_while {
            if (e.0, e.1) == here {
                let (before, to, ends) = (e.5, Some(e.4), Ends::Controls(e.2, e.3));
                live.push(Live { before, to, ends });
            }
        }
        for e in &self.control_until_your_next_turn {
            if (e.0, e.1) == here {
                let (before, to, ends) = (e.2, Some(e.3), Ends::NextTurn(e.4));
                live.push(Live { before, to, ends });
            }
        }
        for e in &self.control_until_eot {
            if (e.0, e.1) == here {
                let (before, to, ends) = (e.2, None, Ends::Turn);
                live.push(Live { before, to, ends });
            }
        }
        live
    }

    /// Takes the temporary effects on `x` out of the lists.
    fn w4b70_take(&mut self, x: ObjId) -> Vec<Live> {
        let live = self.w4b70_live(x);
        self.lppa.control_while_on_battlefield.retain(|e| e.0 != x);
        self.control_while_shielded.retain(|e| e.0 != x);
        self.control_while.retain(|e| e.0 != x);
        self.control_until_your_next_turn.retain(|e| e.0 != x);
        self.control_until_eot.retain(|e| e.0 != x);
        live
    }

    /// Puts an effect on `x` for `to`, who had it from `before`, into its list, as the newest there.
    fn w4b70_put(&mut self, x: ObjId, ends: Ends, before: PlayerId, to: PlayerId) {
        let zcc = self.obj(x).zcc;
        match ends {
            Ends::Turn => self.control_until_eot.push((x, zcc, before)),
            Ends::NextTurn(began) => self
                .control_until_your_next_turn
                .push((x, zcc, before, to, began)),
            Ends::Controls(src, z) => self.control_while.push((x, zcc, src, z, to, before)),
            Ends::Shielded => self.control_while_shielded.push((x, zcc, to, before)),
            Ends::There(src, z) => {
                let there = &mut self.lppa.control_while_on_battlefield;
                there.push((x, zcc, src, z, to, before));
            }
        }
    }

    /// `p` gains control of `x` until `ends`. If a temporary effect gives it to them already, nothing changes
    /// now, but this one may outlast it. If they have it otherwise, or don't have it, it does nothing here.
    pub(super) fn w4b70_again(&mut self, x: ObjId, p: PlayerId, ends: Ends) {
        let on = self.obj(x).zone == Zone::Battlefield && self.obj(x).controller == p;
        if !on || self.w4b70_over(x, ends, p) || self.w4b70_live(x).is_empty() {
            return;
        }
        if self.n_players() > 2 {
            self.w4b64_see(x);
            if let Some(i) = self.w4b64_trail(x) {
                self.w4b64.trails[i].by.push(p); // the trail sees only changes
            }
        }
        self.w4b70_put(x, ends, p, p);
    }

    /// The same for an Aura with "you control enchanted creature", once.
    pub(super) fn w4b70_again_aura(&mut self, aura: ObjId) {
        let (zcc, p) = (self.obj(aura).zcc, self.obj(aura).controller);
        let Some((x, z)) = self.obj(aura).attached_to else {
            return;
        };
        let listed = self
            .control_while
            .iter()
            .any(|e| (e.0, e.2, e.3) == (x, aura, zcc));
        if self.w4b70_here(x, z) && !listed {
            self.w4b70_again(x, p, Ends::Controls(aura, zcc));
        }
    }

    /// In the cleanup step, before the lists hand anything back one by one.
    pub(super) fn w4b70_cleanup_ends(&mut self) {
        self.w4b70_ends(|g, _, ends, p| g.w4b70_over_this_turn(ends, p));
    }

    /// At the state-based actions, before the lists hand anything back one by one.
    pub(super) fn w4b70_lasting_ends(&mut self) {
        self.w4b70_ends(|g, x, ends, p| g.w4b70_over(x, ends, p));
    }

    /// On each permanent with two or more temporary effects, those that are `over` end together, and the
    /// newest that stays says who has it (CR 613.7), else who had it before them all. One alone is left to
    /// its list.
    fn w4b70_ends(&mut self, over: impl Fn(&Game, ObjId, Ends, PlayerId) -> bool) {
        let mut xs: Vec<ObjId> = Vec::new();
        xs.extend(self.lppa.control_while_on_battlefield.iter().map(|e| e.0));
        xs.extend(self.control_while_shielded.iter().map(|e| e.0));
        xs.extend(self.control_while.iter().map(|e| e.0));
        xs.extend(self.control_until_your_next_turn.iter().map(|e| e.0));
        xs.extend(self.control_until_eot.iter().map(|e| e.0));
        if xs.len() < 2 {
            return;
        }
        xs.sort_unstable_by_key(|x| x.0);
        xs.dedup();
        for x in xs {
            let live = self.w4b70_live(x);
            if live.len() < 2 || self.obj(x).zone != Zone::Battlefield {
                continue;
            }
            let now = self.obj(x).controller;
            // Newest first: (who had it before, who it gives it to, when it ends).
            let mut cur = now;
            let mut chain = Vec::new();
            for i in newest_first(&live, now, self.obj(x).owner) {
                chain.push((live[i].before, live[i].to.unwrap_or(cur), live[i].ends));
                cur = live[i].before;
            }
            let g: &Game = self;
            let ended: Vec<bool> = chain.iter().map(|&(_, to, ends)| over(g, x, ends, to)).collect();
            if !ended.contains(&true) {
                continue;
            }
            // Out of the trail, the newest first, so that each still has its neighbour.
            if let Some(i) = self.w4b64_trail(x) {
                let by = &mut self.w4b64.trails[i].by;
                for (&(before, to, _), _) in chain.iter().zip(&ended).filter(|e| *e.1) {
                    if let Some(k) = (1..by.len()).rev().find(|&k| (by[k - 1], by[k]) == (before, to)) {
                        by.remove(k);
                    }
                }
            }
            self.w4b70_take(x);
            for (&(_, to, ends), _) in chain.iter().zip(&ended).rev().filter(|e| !*e.1) {
                self.w4b70_put(x, ends, cur, to);
                cur = to;
            }
            if self.has_left(cur) {
                self.w4b64_exile(x); // CR 800.4c
            } else {
                self.lppd_set_control(x, cur);
            }
        }
    }

    /// `q` is about to gain control of `x` for good, or has it already: nothing older decides any more.
    pub(super) fn w4b70_newest(&mut self, x: ObjId, q: PlayerId) {
        self.w4b70_over_auras(x, q);
        let zcc = self.obj(x).zcc;
        let old = self.w4b70_take(x);
        if self.n_players() == 2 {
            return;
        }
        self.w4b64_see(x);
        for u in self.w4b70.under.iter_mut().filter(|u| u.x == x && u.zcc == zcc) {
            u.over.push(q);
        }
        let Some(i) = self.w4b64_trail(x) else {
            return;
        };
        let mut placed = false;
        // The newest first: of two that fit the same place, it's the later one's.
        for Live { before, to, ends } in old.into_iter().rev() {
            let by = &self.w4b64.trails[i].by;
            let under = &self.w4b70.under;
            let at = (1..by.len()).rev().find(|&k| {
                by[k - 1] == before
                    && to.is_none_or(|p| by[k] == p)
                    && !under.iter().any(|u| u.x == x && u.zcc == zcc && u.at == k)
            });
            if let Some(at) = at {
                let over = vec![q];
                self.w4b70.under.push(Under {
                    x,
                    zcc,
                    at,
                    ends,
                    over,
                });
                placed = true;
            }
        }
        if placed && self.obj(x).controller == q {
            // Another effect for the same player: the trail sees only changes.
            self.w4b64.trails[i].by.push(q);
        }
    }

    /// The Auras on `x` are older than an effect that gives it to `q` for good.
    fn w4b70_over_auras(&mut self, x: ObjId, q: PlayerId) {
        self.w4b70_watch_auras();
        let zcc = self.obj(x).zcc;
        let phased = self.phased_out.iter().map(|e| e.0);
        let on: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .chain(phased)
            .filter(|&a| self.def_of(a).controls_enchanted && self.obj(a).attached_to == Some((x, zcc)))
            .collect();
        for aura in on {
            let aura_zcc = self.obj(aura).zcc;
            // Its place among the effects is where it became attached (CR 613.7e), so one record is enough.
            match self.w4b70.auras.iter_mut().find(|r| r.aura == aura) {
                Some(r) => r.by.push(q),
                None => self.w4b70.auras.push(Over {
                    x,
                    zcc,
                    aura,
                    aura_zcc,
                    by: vec![q],
                }),
            }
        }
    }

    /// Hook of `Game::aura_control`: forgets the Auras that are gone or attached to something else.
    pub(super) fn w4b70_watch_auras(&mut self) {
        if self.w4b70.auras.is_empty() {
            return;
        }
        let mut auras = std::mem::take(&mut self.w4b70.auras);
        auras.retain(|r| {
            self.w4b70_here(r.x, r.zcc)
                && self.w4b70_here(r.aura, r.aura_zcc)
                && self.obj(r.aura).attached_to == Some((r.x, r.zcc))
        });
        self.w4b70.auras = auras;
    }

    /// Whether a newer effect that lasts for good decides who controls what `aura` is on.
    pub(super) fn w4b70_aura_under(&self, aura: ObjId) -> bool {
        self.w4b70.auras.iter().any(|r| r.aura == aura)
    }

    /// Takes out the effects in `under` that are over: `ended` says which, with each one's player.
    fn w4b70_end(&mut self, ended: impl Fn(&Game, &Under, PlayerId) -> bool) {
        let mut k = 0;
        while k < self.w4b70.under.len() {
            let u = &self.w4b70.under[k];
            let (x, zcc, at) = (u.x, u.zcc, u.at);
            let trails = &self.w4b64.trails;
            let trail = trails
                .iter()
                .position(|t| (t.id, t.zcc) == (x, zcc) && at < t.by.len());
            let Some(i) = trail.filter(|_| self.w4b70_here(x, zcc)) else {
                self.w4b70.under.remove(k);
                continue;
            };
            if !ended(self, u, self.w4b64.trails[i].by[at]) {
                k += 1;
                continue;
            }
            self.w4b70.under.remove(k);
            self.w4b64.trails[i].by.remove(at);
            for u in &mut self.w4b70.under {
                if u.x == x && u.zcc == zcc && u.at > at {
                    u.at -= 1;
                }
            }
        }
    }

    /// At the state-based actions: the "for as long as" effects in `under` that are over.
    pub(super) fn w4b70_watch(&mut self) {
        if self.w4b70.under.is_empty() {
            return;
        }
        self.w4b70_end(|g, u, p| g.w4b70_over(u.x, u.ends, p));
    }

    /// In the cleanup step: the effects in `under` that last until the end of this turn.
    pub(super) fn w4b70_turn_ends(&mut self) {
        if self.w4b70.under.is_empty() {
            return;
        }
        self.w4b70_end(|g, u, p| g.w4b70_over_this_turn(u.ends, p));
    }

    /// Players just left the game, and the trails still name them: their effects end (CR 800.4a), and one
    /// that no lasting effect is over any more goes back to its list.
    pub(super) fn w4b70_left(&mut self) {
        let mut auras = std::mem::take(&mut self.w4b70.auras);
        auras.retain_mut(|r| {
            r.by.retain(|&q| !self.has_left(q));
            !r.by.is_empty()
        });
        self.w4b70.auras = auras;
        let mut old = std::mem::take(&mut self.w4b70.under);
        old.sort_by_key(|u| u.at); // the lists are oldest first
        for mut u in old {
            let Some(i) = self.w4b64_trail(u.x) else {
                continue;
            };
            let by = &self.w4b64.trails[i].by;
            if self.obj(u.x).zcc != u.zcc || self.has_left(by[u.at]) {
                continue;
            }
            // The trail without them, as `Game::w4b64_effects_end` is about to make it.
            let stay: Vec<PlayerId> = by[1..u.at]
                .iter()
                .copied()
                .filter(|&q| !self.has_left(q))
                .collect();
            let (to, before) = (by[u.at], stay.last().copied().unwrap_or(by[0]));
            u.at = stay.len() + 1;
            u.over.retain(|&q| !self.has_left(q));
            if !u.over.is_empty() {
                self.w4b70.under.push(u);
                continue;
            }
            self.w4b70_put(u.x, u.ends, before, to);
        }
    }
}
