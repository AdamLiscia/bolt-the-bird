//! Push 4 core, lane bugs79: loyalty counters a spell or ability puts on a planeswalker (CR 122.6) go
//! through every replacement effect a loyalty cost's counters do (`Game::pay_loyalty`).

use super::*;

impl Game {
    /// `p` puts `n` loyalty counters on `id` (CR 614.1a, 616.1), in the order
    /// `plus_counter_replacements` documents (game/lp_hs.rs): Lae'zel's plus one, then Doubling
    /// Season, then Vorinclex. The same path as lane want1's Empower Jace.
    pub(super) fn bugs79_put_loyalty(&mut self, p: PlayerId, id: ObjId, n: i32) {
        if n <= 0 || self.obj(id).zone != Zone::Battlefield || self.cant_have_counters(id) {
            return;
        }
        let n = (n + self.s16_laezel_plus(p, id)) * self.doubling(self.obj(id).controller);
        let n = self.vorinclex_scale(p, n);
        if n <= 0 {
            return; // an opponent's Vorinclex: half of one, rounded down
        }
        self.obj_mut(id).loyalty += n;
        self.counters_placed(p, n);
        self.counter_put_on(id);
    }

    /// The loyalty counters planeswalker `id` enters with, `n` before replacement effects: its
    /// controller puts them (CR 122.6a), Lae'zel's plus one, Doubling Season, Vorinclex.
    pub(super) fn bugs79_loyalty_entering(&self, id: ObjId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        let p = self.obj(id).controller;
        self.vorinclex_scale(p, (n + self.s16_laezel_plus(p, id)) * self.doubling(p))
    }

    /// `id`, a clone, entered as a copy of a planeswalker: with `n` loyalty counters before replacement
    /// effects (CR 306.5b, 707.5).
    pub(super) fn bugs79_entered_as_walker(&mut self, id: ObjId, n: i32) {
        let n = self.bugs79_loyalty_entering(id, n);
        self.obj_mut(id).loyalty = n;
        self.counters_placed(self.obj(id).controller, n);
    }
}
