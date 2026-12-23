//! Cards push 4, core lane doublers: how many counters an effect really puts.
//!
//! Places that put counters of a card's own kind (charge, age, page, ...) each worked out Doubling
//! Season and Vorinclex, Monstrous Raider for themselves, or left them out. They ask here instead.
//! +1/+1 counters have `Game::plus_counter_replacements` (game/lp_hs.rs), with the same order.
//!
//! Known limit: when several of these replacements apply, the affected permanent's controller should
//! choose the order (CR 616.1e). The engine's is fixed: "that many plus one" (Lae'zel, Winding
//! Constrictor), then Doubling
//! Season, then Vorinclex. Tests: bolt-cards tests/w4_c_doublers.rs, tests/w4_c_counters3.rs.

use super::*;

impl Game {
    /// How many counters are put when `by` would put `n` on the permanent `x`, by an effect ("enters
    /// with" included: CR 614.1c, 122.6). Not for +1/+1 counters.
    pub(super) fn w4c_doublers_effect_puts(&self, by: PlayerId, x: ObjId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        self.w4c_doublers_doubled(by, x, n + self.w4c_counters3_one_more(by, x))
    }

    /// `w4c_doublers_effect_puts` without "that many plus one", for counters another replacement adds
    /// to an event it already counted in (Optimization Annex).
    pub(super) fn w4c_doublers_doubled(&self, by: PlayerId, x: ObjId, n: i32) -> i32 {
        let n = n.saturating_mul(self.doubling(self.obj(x).controller));
        self.vorinclex_scale(by, n)
    }

    /// The same for counters put to pay a cost or by damage: Doubling Season says "if an effect would put", so it
    /// doesn't apply; Lae'zel's and Vorinclex's "if you would put" do.
    pub(super) fn w4c_doublers_cost_puts(&self, by: PlayerId, x: ObjId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        self.vorinclex_scale(by, n + self.w4c_counters3_one_more(by, x))
    }

    /// How many counters of one kind the player `q` gets when `by` would give them `n` (CR 122.1).
    /// Doubling Season is about permanents only; Lae'zel ("on yourself"), Winding Constrictor ("if you
    /// would get") and Vorinclex ("on a permanent or player") count.
    pub(super) fn w4c_doublers_player_puts(&self, by: PlayerId, q: PlayerId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        let yours = if by == q { self.s16_laezels(by) } else { 0 };
        self.vorinclex_scale(by, n + yours + self.w4c_counters3_constrictors(q))
    }

    /// "Enters with an additional counter": how many more than the `had` it enters with anyway. All of
    /// them are one event, so a halving rounds down once.
    pub(super) fn w4c_doublers_one_more(&self, by: PlayerId, x: ObjId, had: i32) -> i32 {
        self.w4c_doublers_effect_puts(by, x, had + 1) - self.w4c_doublers_effect_puts(by, x, had)
    }

    /// How many -1/-1 counters an effect of `by`'s puts on `x`, Vizier of Remedies last as in the
    /// other places that put them. (Counters damage puts there aren't an effect's: CR 120.3d.)
    pub(super) fn w4c_doublers_minus_puts(&self, by: PlayerId, x: ObjId, n: i32) -> i32 {
        self.minus_counters_for(x, self.w4c_doublers_effect_puts(by, x, n))
    }

    /// `Game::add_counter_kind` for one more counter `by` puts on `x`: how many the caller is still to
    /// report (none for +1/+1 and lore counters, which do that themselves).
    pub(super) fn w4c_doublers_add_kind(&mut self, by: PlayerId, x: ObjId, k: u8) -> i32 {
        if k == 0 || self.cant_have_counters(x) {
            return self.add_counter_kind(x, k);
        }
        let n = self.w4c_doublers_effect_puts(by, x, 1);
        if k == 14 {
            self.w4c_doublers_put_lore(by, x, n);
            return 0;
        }
        (0..n).map(|_| self.add_counter_kind(x, k)).sum()
    }

    /// `Game::counters_placed` for a player who may not be the resolving ability's controller, as for a
    /// cost paid or a blight done by someone else: "whenever you put" is `by`'s.
    pub(super) fn w4c_doublers_report(&mut self, by: PlayerId, n: i32) {
        if n <= 0 {
            return;
        }
        let before = self.triggered.len();
        self.fire(by, When::YouPutCounters, None);
        for t in &mut self.triggered[before..] {
            t.amount = n;
        }
    }

    /// `by` puts `n` lore counters on the Saga `x` at once, `n` as already doubled or halved. Each
    /// chapter whose number they reach or pass triggers (CR 715.2b).
    pub(super) fn w4c_doublers_put_lore(&mut self, by: PlayerId, x: ObjId, n: i32) {
        if n <= 0 {
            return;
        }
        let had = self.obj(x).lore;
        let now = had.saturating_add(n.min(255) as u8);
        self.obj_mut(x).lore = now;
        self.counters_placed(by, n);
        let controller = self.obj(x).controller;
        for chapter in had.saturating_add(1)..=now {
            let reached: Vec<usize> = self
                .def_of(x)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| t.when == When::Chapter(chapter))
                .map(|(i, _)| i)
                .collect();
            for i in reached {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(i),
                    ..Game::casting(x, controller)
                });
            }
        }
    }

    /// `by` puts `n` loyalty counters on the planeswalker `x` by an effect.
    pub(super) fn w4c_doublers_put_loyalty(&mut self, by: PlayerId, x: ObjId, n: u8) {
        let n = self.w4c_doublers_effect_puts(by, x, n as i32);
        self.obj_mut(x).loyalty += n;
        self.counters_placed(by, n);
    }

    /// `p` gets `n` energy (`w4c_doublers_player_puts`).
    pub(super) fn w4c_doublers_get_energy(&mut self, p: PlayerId, n: i32) {
        let n = self.w4c_doublers_player_puts(p, p, n);
        self.players[p].energy += n.max(0) as u32;
        self.counters_placed(p, n);
    }
}
