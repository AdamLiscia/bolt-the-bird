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
//! mana value and endure's Spirit token. Counters put on a permanent already on the battlefield
//! (`Game::add_counters`) use [`Game::plus_counter_replacements`] too, so both apply them in the
//! same order.

use super::*;

/// Lane HS's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpHsState {
    /// The entering permanent (object, zone-change count) whose "that many plus one" replacements
    /// were already applied to counters it enters with. However many enter-with effects add to it,
    /// it enters with counters once (one event), so each "plus one" applies once.
    pub enter_plus_applied: Option<(ObjId, u32)>,
}

impl Game {
    /// `n` +1/+1 counters `putter` would put on `id`, after every counter replacement effect.
    ///
    /// When two or more apply, the affected permanent's controller chooses the order (CR 616.1);
    /// the engine always takes the order best for them, without asking:
    /// 1. every "that many plus one" (Hardened Scales and Ozolith on a creature its controller
    ///    controls, Lae'zel on a creature or planeswalker the putter controls), unless `with_plus`
    ///    is false;
    /// 2. then every doubler (Doubling Season, Corpsejack Menace, The Earth Crystal, Primal Vigor,
    ///    Loading Zone);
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
        // Benevolent Hydra (game/w4c_replace.rs). Known cap: the same fixed order, not asked.
        let plus = if with_plus && self.w4r.on {
            plus + self.w4r_another_plus(id)
        } else {
            plus
        };
        let n = (n + plus) * self.doubling(controller) * self.creature_counter_doubling(id);
        let n = n * self.w4r_counter_doubling(id); // Loading Zone (game/w4c_replace.rs)
                                                   // Vorinclex, Monstrous Raider (lane T): doubled for its controller, halved for an opponent.
        self.vorinclex_scale(putter, n)
    }

    /// The +1/+1 counters `id` enters with, `n` of them from one enter-with effect, after every
    /// counter replacement (`plus_counter_replacements`). Its controller puts them. The first call
    /// for this entry applies the "plus one" replacements; a later one for the same entry (another
    /// enter-with effect adding to the same event) applies only the doublers, so Master Biomancer's
    /// counters on a Hydra under Hardened Scales are X+bonus+1, not X+bonus+2. (Halving for an
    /// opponent's Vorinclex rounds each part down.)
    pub(super) fn enter_plus_counters(&mut self, id: ObjId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        let key = (id, self.obj(id).zcc);
        let first = self.lphs.enter_plus_applied != Some(key);
        self.lphs.enter_plus_applied = Some(key);
        let controller = self.obj(id).controller;
        self.plus_counter_replacements(id, n, controller, first)
    }
}
