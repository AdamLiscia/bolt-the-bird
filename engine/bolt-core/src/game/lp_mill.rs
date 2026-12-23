//! Lane MILL: one path for every mill (CR 701.13), so mill replacement effects apply to all of them.
//!
//! [`Game::mill`] is the only place that mills. Every effect that says "mill" (or the older "put the
//! top N cards of your library into your graveyard"), and dredge (CR 702.52a: "mill N cards
//! instead" of a draw), calls it; it applies the mill replacements (CR 614.1a), then moves the cards
//! one by one through `move_to`, so the per-card bookkeeping there (`creatures_milled_pending`,
//! `lands_milled_pending`, lane N's `lpn_milled`, `Object::milled_turn`) and the graveyard
//! replacements (Dauthi Voidwalker, Yawgmoth's Will, ...) see every card as before, and the "one or
//! more cards are milled" triggers still fire once per mill event.
//!
//! Not mill, so not routed: surveil, scry, explore, reveal-until (Consuming Aberration, Mind Grind),
//! "look at the top N and put the rest into your graveyard", cascade, discover.
//!
//! Mill replacements:
//! - Bruvac the Grandiloquent (`LpMillExt::opponents_mill_doubled`): "If an opponent would mill one
//!   or more cards, they mill twice that many cards instead." Each Bruvac an opponent of the milling
//!   player controls doubles the count once (CR 616.1: each replacement applies once to the event;
//!   doublings commute, so the order the affected player would pick changes nothing and there is no
//!   choice to ask).
//! - The Water Crystal (`W4cWant9Ext::opponents_mill_plus`): plus four, after the doublings. Beside
//!   Bruvac the order matters and isn't asked: a listed cap (game/w4c_want9.rs).

use super::*;

/// The most cards one mill moves once a replacement has multiplied it (a library is far smaller;
/// this only bounds a loop when a milled card goes back into the library instead).
const MILL_CAP: usize = 10_000;

impl Game {
    /// How many cards `p` mills when an effect tells them to mill `n`, after the mill replacements
    /// (CR 614.1a, CR 616.1): Bruvac the Grandiloquent doubles a mill by an opponent of its
    /// controller, once per Bruvac.
    pub(super) fn mill_count(&self, p: PlayerId, n: usize) -> usize {
        if n == 0 {
            return 0; // "one or more cards": nothing to replace
        }
        let bruvacs = self
            .opponents_permanents(p)
            .filter(|&x| self.def_of(x).lp_mill.opponents_mill_doubled && !self.lost_abilities(x))
            .count();
        // The Water Crystal: "that many cards plus four" (game/w4c_want9.rs).
        let plus = if self.w4cw9.mill_seen {
            self.w4cw9_mill_plus(p)
        } else {
            0
        };
        if bruvacs == 0 && plus == 0 {
            return n;
        }
        let mut m = n;
        for _ in 0..bruvacs {
            m = m.saturating_mul(2);
        }
        m = m.saturating_add(plus);
        m.min(n.max(MILL_CAP))
    }

    /// `p` mills `n` cards (CR 701.13a): the top `n` (after [`Game::mill_count`]'s replacements) are
    /// put into their graveyard together, top first. A player can't mill more cards than their
    /// library holds (CR 701.13b): they mill the whole library. Returns the cards milled, in order,
    /// wherever a replacement put them (a caller wanting "the cards milled this way" keeps the
    /// ones in the graveyard).
    pub(super) fn mill(&mut self, p: PlayerId, n: usize) -> Vec<ObjId> {
        let n = self.mill_count(p, n);
        let lib = &self.players[p].library;
        let top: Vec<ObjId> = lib.iter().rev().take(n).copied().collect();
        for &c in &top {
            // A card an earlier one's replacement shuffled back is still in the library, and goes.
            if self.obj(c).zone == Zone::Library {
                self.move_to(c, Zone::Graveyard);
            }
        }
        top
    }
}
