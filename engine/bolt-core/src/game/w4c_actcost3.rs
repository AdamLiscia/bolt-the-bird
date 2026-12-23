//! Cards push 4, core lane actcost3: what a few more cards with this lane's costs do as they resolve, on
//! top of game/w4c_actcost.rs and game/w4c_actcost2.rs. Scripts in
//! bolt-cards/src/scripts/w4_c_actcost3.rs, tests in bolt-cards/tests/w4_c_actcost3.rs.
//!
//! `W4cActcostEffect::ExileTopXPlayFree` (Gix) uses the engine's free-cast window with lands
//! (`Game::free_casts`, `free_casts_lands`). That window closes with a land play, which suits a window
//! for one card; here it goes on with the other cards. The land enters under the control of the player
//! who played it (CR 305.1, 110.2a). Both hooks sit behind [`W4cActcostState::on`] and do nothing unless
//! this effect opened the window.

use super::*;

/// This lane's part of [`W4cActcostState`].
#[derive(Clone, Debug, Default)]
pub struct W4cActcost3State {
    /// The cards of the open window; empty for any other window.
    window: Vec<ObjId>,
    /// A land was just played from it: its player and the cards left.
    goes_on: Option<(PlayerId, Vec<ObjId>)>,
}

impl Game {
    /// Exile the top X cards of the library of the player in `slot`, and open the window.
    pub(in crate::game) fn w4ca3_exile_and_play(&mut self, item: &StackItem, legal: &[bool], slot: u8) {
        let p = item.controller;
        let mut cards = Vec::new();
        for q in self.players_for(item, legal, crate::effect::Who::TargetPlayer(slot)) {
            for _ in 0..item.x {
                let Some(&c) = self.players[q].library.last() else {
                    break;
                };
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone != Zone::Exile {
                    if self.players[q].library.last() == Some(&c) {
                        break; // it went nowhere
                    }
                    continue;
                }
                cards.push(c);
            }
        }
        self.w4ca3_open(p, cards);
    }

    fn w4ca3_open(&mut self, p: PlayerId, cards: Vec<ObjId>) {
        for &c in &cards {
            self.obj_mut(c).cast_free = true;
        }
        self.w4ca.third.window = cards.clone();
        self.free_casts = cards;
        self.free_casts_lands = true;
        self.free_caster = p;
    }

    /// `p` plays the land `c` from a window that is open as something resolves.
    pub(in crate::game) fn w4ca3_land_from_window(&mut self, p: PlayerId, c: ObjId) {
        if !self.w4ca.third.window.contains(&c) || !self.free_casts.contains(&c) {
            return;
        }
        self.enter_under = Some(p);
        let left = self.free_casts.iter().copied().filter(|&x| x != c);
        self.w4ca.third.goes_on = Some((p, left.collect()));
    }

    /// `Game::give_priority`, as a window closes: with a land just played from this lane's, it opens again
    /// for the other cards. Nothing triggers or resolves in between.
    pub(in crate::game) fn w4ca3_window_goes_on(&mut self) -> bool {
        let Some((p, cards)) = self.w4ca.third.goes_on.take() else {
            if self.free_casts.is_empty() {
                self.w4ca.third.window.clear(); // it closed
            }
            if self.w4ca.third.window.is_empty() {
                return false;
            }
            // After a choice made as a land from it entered.
            self.open_free_casts();
            return true;
        };
        let left = cards
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Exile)
            .collect();
        self.w4ca3_open(p, left);
        self.open_free_casts();
        true
    }
}
