//! Push 4, lane replace2: Twinning Staff and Fear of Sleep Paralysis; lane rooms: Ghostly Dancers. Their fields are in
//! `W4cReplaceExt`, and `Game::w4r.on` switches the hooks on.
//!
//! Twinning Staff: the copies one resolution makes of a spell are one "copy it one or more times". The
//! additional copy goes on the stack with the others that choose new targets (`Game::pending_copies`),
//! once the resolution is done. Known limit: the Staffs are counted then, too.
use super::*;

impl Game {
    /// How many Twinning Staffs `p` controls.
    pub(super) fn w4r2_twins(&self, p: PlayerId) -> usize {
        if !self.w4r.on {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| self.def_of(x).lp_pb.w4c_replace.spell_copies_plus_one && !self.lost_abilities(x))
            .count()
    }

    /// `copy` goes straight onto the stack, with the targets it was made with.
    pub(super) fn w4r2_copied(&mut self, copy: &StackItem) {
        if self.w4r.on {
            self.w4r.placed_copies.push(copy.clone());
        }
    }

    /// Before the pending copies are put onto the stack: Twinning Staff's additional copy of each spell
    /// a player copied. Copies of permanent spells that are objects of their own had theirs already
    /// (game/w3c_c.rs).
    pub(super) fn w4r2_twin_copies(&mut self) {
        if !self.w4r.on {
            return;
        }
        let placed = std::mem::take(&mut self.w4r.placed_copies);
        let mut once: Vec<StackItem> = Vec::new();
        for c in placed.iter().chain(&self.pending_copies) {
            let done = |o: &StackItem| (o.source, o.controller) == (c.source, c.controller);
            if c.kind == StackKind::SpellCopy
                && !self.def_of(c.source).zones.cant_be_copied
                && !self.w3cc.spell_copies.contains(&c.source)
                && !once.iter().any(done)
            {
                once.push(c.clone());
            }
        }
        for c in once {
            for _ in 0..self.w4r2_twins(c.controller) {
                self.pending_copies.push(c.clone());
                self.copied_or_cast_instant_sorcery(c.controller, c.source);
            }
        }
    }

    // ---- Fear of Sleep Paralysis: stun counters that can't be removed ----

    /// Whether stun counters can't be removed from the permanent `id`.
    pub(super) fn w4r2_stun_stays(&self, id: ObjId) -> bool {
        self.w4r.on
            && self.opponents(self.obj(id).controller).any(|q| {
                self.permanents(q)
                    .any(|x| self.def_of(x).lp_pb.w4c_replace.opponents_keep_stun && !self.lost_abilities(x))
            })
    }

    /// `id`, tapped with a stun counter, would become untapped: one is removed instead (CR 122.1d). If
    /// it can't be, `id` just stays tapped.
    pub(super) fn w4r2_lose_stun(&mut self, id: ObjId) {
        if !self.w4r2_stun_stays(id) {
            self.obj_mut(id).stun -= 1;
        }
    }

    /// The stun counters that could be removed from `id`.
    pub(super) fn w4r2_loose_stun(&self, id: ObjId) -> i32 {
        if self.w4r2_stun_stays(id) {
            0
        } else {
            self.obj(id).stun.max(0)
        }
    }

    /// The counters that could be removed from `id`: `w3ch_counters` and `counter_kinds_on` without
    /// stun counters that can't be.
    pub(super) fn w4r2_loose(&self, id: ObjId) -> Vec<(u8, i32)> {
        let mut v = self.w3ch_counters(id);
        if self.w4r2_stun_stays(id) {
            v.retain(|e| e.0 != 2);
        }
        v
    }

    pub(super) fn w4r2_loose_kinds(&self, id: ObjId) -> Vec<u8> {
        let mut v = self.counter_kinds_on(id);
        if self.w4r2_stun_stays(id) {
            v.retain(|&k| k != 2);
        }
        v
    }

    // ---- Ghostly Dancers: return an enchantment card or unlock a door ----

    /// What `p` can do of the two. As long as there's anything, one of it must be chosen.
    pub(super) fn w4r2_return_or_unlock(&self, p: PlayerId) -> Vec<Action> {
        let cards = self.players[p].graveyard.iter().copied();
        let mut v: Vec<Action> = cards
            .filter(|&c| self.def_of(c).types.enchantment)
            .map(Action::Pick)
            .collect();
        for x in self.permanents(p).filter(|&x| self.def_of(x).zones.room) {
            let doors = self.room_doors_of(x);
            let locked = (0..2).filter(|k| doors & (1 << k) == 0);
            v.extend(locked.map(|k| Action::Activate(x, ROOM_UNLOCK + k)));
        }
        v
    }

    pub(super) fn w4r2_returned_or_unlocked(&mut self, a: Action) {
        match a {
            Action::Pick(c) => self.move_to(c, Zone::Hand),
            Action::Activate(room, n) => {
                self.cast_snapshot = None; // nothing is paid (`Game::begins_payment`)
                self.unlock_door(room, (n - ROOM_UNLOCK) as u8);
            }
            _ => {}
        }
    }
}
