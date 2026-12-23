//! Push 4, lane replace2: Twinning Staff and Fear of Sleep Paralysis. Their fields are in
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
}
