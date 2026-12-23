//! Push 4 core, lane bugs93: "player P puts N counters of kind K on X", in one place.
//!
//! Every counter that isn't a +1/+1 counter (those go through `Game::add_counters`, game/lp_hs.rs) is put by
//! [`Game::w4b93_put`] (permanents) or counted by [`Game::w4b93_player_counters`] (players: energy, experience,
//! rad, poison), so the replacement effects that care about counters are asked in one place:
//!
//! 1. Lae'zel, Vlaakith's Champion: one more, on a creature or planeswalker the putter controls or on the
//!    putter;
//! 2. Doubling Season: twice as many on a permanent its controller controls, if an effect puts them. A cost
//!    or a turn-based action isn't an effect, but "enters with" is (CR 614.1c, 614.16);
//! 3. Vorinclex, Monstrous Raider: twice as many for the putter, half as many, rounded down, for an opponent.
//!
//! The order is the one `plus_counter_replacements` documents (CR 616.1). An effect that changes the counters
//! a player puts, whatever their kind, belongs in `vorinclex_scale` (game/poison.rs).

use super::*;

/// The kinds of `Game::counter_kinds_on` the engine puts by number.
pub(super) const MINUS: u8 = 1;
pub(super) const STUN: u8 = 2;
pub(super) const KIND: u8 = 9;
pub(super) const LORE: u8 = 14;

impl Game {
    /// How many counters of one kind land on the permanent `id` when `p` would put `n` there. `effect`: a
    /// spell, an ability or a replacement effect puts them, not a cost or a turn-based action.
    pub(super) fn w4b93_scaled(&self, p: PlayerId, id: ObjId, n: i32, effect: bool) -> i32 {
        if n <= 0 {
            return n;
        }
        let n = n.saturating_add(self.s16_laezel_plus(p, id));
        let n = if effect {
            n.saturating_mul(self.doubling(self.obj(id).controller))
        } else {
            n
        };
        self.vorinclex_scale(p, n)
    }

    /// How many counters of one kind player `q` gets when `p` would give them `n`.
    pub(super) fn w4b93_player_counters(&self, p: PlayerId, q: PlayerId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        let more = if p == q { self.s16_laezels(p) } else { 0 };
        self.vorinclex_scale(p, n.saturating_add(more))
    }

    /// `p` puts `n` counters of kind `k` (`counter_kinds_on`'s codes, and `w3ch_counters`') on the permanent
    /// `id`, by an effect, with every replacement and trigger; how many were put.
    pub(super) fn w4b93_put(&mut self, p: PlayerId, id: ObjId, k: u8, n: i32) -> i32 {
        self.w4b93_put_by(p, id, k, n, true)
    }

    /// `w4b93_put`, for a cost or a turn-based action with `effect` false.
    pub(super) fn w4b93_put_by(&mut self, p: PlayerId, id: ObjId, k: u8, n: i32, effect: bool) -> i32 {
        if n <= 0 || self.obj(id).zone != Zone::Battlefield || self.cant_have_counters(id) {
            return 0;
        }
        if k == 0 {
            let before = self.obj(id).counters;
            self.add_counters(id, n); // its own replacements and triggers (game/lp_hs.rs)
            return self.obj(id).counters - before;
        }
        let n = self.w4b93_scaled(p, id, n, effect);
        let put = self.w4b93_add(id, k, n);
        if put > 0 {
            self.counters_placed(p, put);
            self.counter_put_on(id);
        }
        put
    }

    /// Exactly `n` counters of kind `k` on `id`, less those Vizier of Remedies and Melira stop, for a caller
    /// that has already asked the replacements and reports them itself.
    pub(super) fn w4b93_add(&mut self, id: ObjId, k: u8, n: i32) -> i32 {
        if n <= 0 || self.cant_have_counters(id) {
            return 0;
        }
        match k {
            MINUS => {
                let n = self.minus_counters_for(id, n);
                self.obj_mut(id).counters -= n;
                n
            }
            KIND => {
                let before = self.obj(id).kind_counters;
                self.obj_mut(id).kind_counters = before.saturating_add(n);
                self.kind_counters_reached(id, before);
                n
            }
            LORE => {
                self.w4b93_add_lore(id, n);
                n
            }
            _ => (0..n.min(1 << 16)).map(|_| self.add_counter_kind(id, k)).sum(),
        }
    }

    /// `n` lore counters on a Saga at once: each chapter it reaches triggers (CR 715.2b).
    fn w4b93_add_lore(&mut self, id: ObjId, n: i32) {
        let before = self.obj(id).lore;
        let now = before.saturating_add(n.clamp(0, 255) as u8);
        self.obj_mut(id).lore = now;
        let p = self.obj(id).controller;
        let mut chapters: Vec<(u8, usize)> = Vec::new();
        for (i, t) in self.def_of(id).triggers.iter().enumerate() {
            match t.when {
                When::Chapter(c) if before < c && c <= now => chapters.push((c, i)),
                _ => {}
            }
        }
        chapters.sort_unstable();
        for (_, i) in chapters {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(i),
                ..Game::casting(id, p)
            });
        }
    }

    /// `p` gets `n` energy counters.
    pub(super) fn w4b93_energy(&mut self, p: PlayerId, n: i32) {
        let n = self.w4b93_player_counters(p, p, n).max(0);
        self.players[p].energy = self.players[p].energy.saturating_add(n as u32);
        self.counters_placed(p, n);
    }

    /// `p` gives `q` `n` rad counters; `source`'s trigger number `trigger` is their upkeep ability.
    pub(super) fn w4b93_rad(&mut self, p: PlayerId, q: PlayerId, n: i32, source: ObjId, trigger: usize) {
        let n = self.w4b93_player_counters(p, q, n);
        if n > 0 {
            let r = &mut self.t8.rad[q];
            r.0 = r.0.saturating_add(n);
            r.1 = Some((source, trigger));
            self.counters_placed(p, n);
        }
    }

    /// `p` gives `q` `n` poison counters.
    pub(super) fn w4b93_poison(&mut self, p: PlayerId, q: PlayerId, n: i32, source: ObjId) {
        let n = self.w4b93_player_counters(p, q, n);
        self.gain_poison(q, n, Some(source));
        self.counters_placed(p, n);
    }
}
