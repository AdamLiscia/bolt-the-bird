//! Push 4, lane bugs11c: an opponent who was to choose left the game (CR 800.4g): the controller of
//! the spell or ability chooses another opponent (`Decision::ChooseOpponent`, unasked when only one
//! is left), who makes the whole choice from the start. Called from
//! `Game::w4c_bugs11b_passed_over`, so never in a two-player game.
//!
//! Only for a choice an opponent makes for the controller's effect: piles (Steam Augury), found
//! cards (Gifts Ungiven, Intuition), a card in the controller's graveyard (Dawnbreak Reclaimer).
//! "Each player chooses" goes on without the player who left, and a cost isn't paid (CR 800.4f).
use super::*;

impl Game {
    /// Nobody answers `d`: another opponent of its controller does, if it's such a choice.
    pub(super) fn w4c_bugs11c_another_chooses(&mut self, mut d: Decision) {
        let you = match &mut d {
            Decision::ChoosePile { owner, .. } => *owner,
            Decision::OpponentShufflesOne { caster, .. } => *caster,
            Decision::LpAReclaimerYours { controller, .. } => *controller,
            Decision::LpHAppreciationOpponentChooses { caster, chosen, .. }
            | Decision::LpGRealmsOpponentChooses { caster, chosen, .. } => {
                chosen.clear();
                *caster
            }
            Decision::SplitFoundCards {
                owner, chosen, left, ..
            } => {
                *left += chosen.len() as u8;
                chosen.clear();
                *owner
            }
            _ => return,
        };
        if !self.has_left(you) {
            self.opponent_then(you, AfterChoice::Ask(Box::new(d)));
        }
    }

    /// The same for Intuition, whose choice is in lane PB's state (`G5PickKind::IntuitionGive`).
    pub(super) fn w4c_bugs11c_intuition_again(&mut self) {
        let you = self.lppb.g5.pick.as_ref().map(|k| k.controller);
        if let Some(you) = you.filter(|&p| !self.has_left(p)) {
            self.opponent_then(you, AfterChoice::W4cBugs11cIntuition);
        }
    }

    /// `q` is the opponent who chooses for Intuition now.
    pub(super) fn w4c_bugs11c_intuition(&mut self, q: PlayerId) {
        if let Some(k) = self.lppb.g5.pick.as_mut() {
            k.player = q;
            k.chosen.clear();
        }
        self.g5_pick_next();
    }
}
