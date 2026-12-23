//! Lane HS: the +1/+1 counters a permanent enters with get the same counter replacement effects as
//! counters put on it later. A permanent entering with counters "has counters put on it" as it
//! enters (CR 122.6), so a replacement that modifies how many counters are put on it applies
//! (CR 614.1c): Hardened Scales, Ozolith, the Shattered Spire and Lae'zel (+1), Doubling Season,
//! Corpsejack Menace, The Earth Crystal and Primal Vigor (x2), Vorinclex, Monstrous Raider (x2 for
//! its controller, halved for an opponent).
//!
//! Every enters-with path goes through [`Game::enter_plus_counters`]: `enters_with_x_counters`
//! (Hydras, Walking Ballista), `enters_counters` (Ghave, Reyhan, graft), the additional counters
//! (Master Biomancer, Custodi Soulbinders, Arwen, Giada, Dragonstorm Globe, Grumgully, Metallic
//! Mimic, Communal Brewing), escape, Gluttonous Hellkite, Prime Speaker Zegana, the greatest exiled
//! mana value, endure's Spirit token, and the paths core lane scales added (bloodthirst, devour,
//! riot, unleash, undying, Spark Double ...). Counters put on a permanent already on the battlefield
//! (`Game::add_counters`) use [`Game::plus_counter_replacements`] too, so both apply them in the
//! same order.

use super::*;

/// Lane HS's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpHsState {
    /// The permanents entering now and the +1/+1 counters they were given so far
    /// (game/w4c_scales.rs). Empty whenever a player has priority.
    pub entries: Vec<w4c_scales::EnterCounters>,
    /// While a permanent is given the counters it enters with: its controller, who puts them (CR
    /// 122.6a, game/w4c_bugs27.rs). `None` at any other time.
    pub enter_putter: Option<PlayerId>,
    /// The planeswalker card about to enter with that many additional loyalty counters (Semester's
    /// End). Taken as its loyalty counters are put, so that they are all one event.
    pub enter_loyalty: Option<(ObjId, i32)>,
}

impl Game {
    /// `n` +1/+1 counters `putter` would put on `id`, after every counter replacement effect.
    ///
    /// When two or more apply, the affected permanent's controller chooses the order (CR 616.1);
    /// the engine always takes the order best for them, without asking:
    /// 1. every "that many plus one" (Hardened Scales and Ozolith on a creature its controller
    ///    controls, Lae'zel on a creature or planeswalker the putter controls), unless `with_plus`
    ///    is false;
    /// 2. then every doubler (Doubling Season, Corpsejack Menace, The Earth Crystal, Primal Vigor);
    /// 3. then Vorinclex, Monstrous Raider: doubled for each the putter controls, then halved
    ///    (rounded down) for each an opponent of the putter controls, last.
    ///
    /// So Hardened Scales and Doubling Season make X counters (X+1)x2, never 2X+1.
    pub(super) fn plus_counter_replacements(
        &self,
        id: ObjId,
        n: i32,
        putter: PlayerId,
        with_plus: bool,
    ) -> i32 {
        if n <= 0 {
            return n;
        }
        let controller = self.obj(id).controller;
        let plus = if !with_plus {
            0
        } else if self.types_of(id).creature {
            self.permanents(controller)
                .filter(|&x| self.def_of(x).counters_plus_one && !self.lost_abilities(x))
                .count() as i32
        } else {
            0
        };
        // Lae'zel (lane S16): "that many plus one" on a creature or planeswalker the putter controls.
        let plus = if with_plus {
            plus + self.s16_laezel_plus(putter, id)
        } else {
            plus
        };
        let n = (n + plus) * self.doubling(controller) * self.creature_counter_doubling(id);
        // Vorinclex, Monstrous Raider (lane T): doubled for its controller, halved for an opponent.
        self.vorinclex_scale(putter, n)
    }

    /// The +1/+1 counters `id` enters with, `n` of them from one enter-with effect, after every
    /// counter replacement (`plus_counter_replacements`). Its controller puts them. However many
    /// effects add to one entry, it's one event: Master Biomancer's counters on a Hydra under
    /// Hardened Scales are X+bonus+1, not X+bonus+2 (the running total in game/w4c_scales.rs).
    pub(super) fn enter_plus_counters(&mut self, id: ObjId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        self.w4c_enter_counters(id, n)
    }
}
