//! Lane LIFE: paying life as one event (Font of Agonies, NL 99). Engine-wide: every site where
//! the engine charges life as a payment goes through [`Game::pay_life`], which fires
//! `When::YouPayLife` with the amount paid.
//!
//! - CR 119.4: a player can pay life only if their life total is greater than or equal to the
//!   payment; paying life is losing that much life (so it still goes through `lose_life`, and
//!   everything that cares about losing life sees it exactly as before).
//! - CR 118.3c / 119.4: paying 0 life is not paying life, so it fires nothing.
//! - CR 119.8: if a player's life total can't change, they can't pay life other than 0; the engine
//!   already lets nothing change (`life_locked`), and nothing was paid, so nothing fires.
//! - Losing life that isn't a payment (damage, drain, Dark Confidant, "loses N life unless")
//!   keeps calling `lose_life` directly and never fires `When::YouPayLife`.
//!
//! One call is one payment: a cost that pays several Phyrexian pips (or K'rrik's black pips)
//! with life pays their total once, so Font of Agonies triggers once with that many counters.
//!
//! Sites routed here (all in game.rs unless noted): K'rrik's {B} paid with 2 life
//! (`pay_mana_for`); Mana Confluence's and Spire of Industry's "Pay 1 life" (`pay_mana_for`,
//! `tap_for_mana`); an activated ability's Phyrexian pips, "Pay N life", "Pay X life" and War
//! Room's life (`pay_activation`); a spell's "pay X life" additional cost (Toxic Deluge), Terror of
//! the Peaks' tax, Demon of Death's Gate's alternative cost, Phyrexian pips and Defiler's
//! additional cost, warp's life (Timeline Culler), Bolas's Citadel, Bitter Triumph's life and Force
//! of Will's pitch life (`finish_cast`); shock lands; ward's "Pay N life"; Sylvan Library's
//! "pay 4 life"; "you may pay N life" (`Decision::MayPayLife`, `Decision::MayPayManaAndLife`);
//! cumulative upkeep paid with life (game/lp_g.rs).

use super::*;

impl Game {
    /// `p` pays `n` life (CR 119.4): they lose it, then "whenever you pay life" fires with `n`
    /// as the amount, unless nothing was paid (0 life, or a life total that can't change).
    pub(super) fn pay_life(&mut self, p: PlayerId, n: i32) {
        let paid = n > 0 && !self.life_locked(p);
        if self.w4cp910.on {
            self.w4cp910_life_event(); // each payment is its own event (game/w4c_p910.rs)
        }
        self.lose_life(p, n);
        if self.w4cp910.on {
            self.w4cp910_life_event();
        }
        if paid {
            let before = self.triggered.len();
            self.fire(p, When::YouPayLife, None);
            for t in &mut self.triggered[before..] {
                t.amount = n;
            }
        }
    }
}
