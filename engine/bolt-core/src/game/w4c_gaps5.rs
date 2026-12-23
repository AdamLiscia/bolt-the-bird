//! Push 4 core, lane gaps5: "put a creature card from a graveyard onto the battlefield under your control.
//! It's an artifact in addition to its other types."
//!
//! The mill and the choice are lane P's (`LpPEffect::ExtractFromDarkness`). This file only makes the card an
//! artifact as it enters, not afterwards, so whatever looks for an artifact entering sees one. It lasts as
//! long as the permanent stays (a `TypeChange` until `u32::MAX`, layer 4).

use super::*;
use crate::effect::LpPEffect;

/// Lane gaps5's effects ([`crate::Effect::LaneW4cGaps5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps5Effect {
    /// "Each player mills two cards. Then you put a creature card from a graveyard onto the battlefield
    /// under your control. It's an artifact in addition to its other types."
    ExtractFromDarknessAsArtifact,
}

#[derive(Clone, Debug, Default)]
pub struct W4cGaps5State {
    /// The card this resolution puts onto the battlefield from a graveyard is an artifact too:
    /// (`Game::resolutions_this_turn`, turn). A caster who leaves the game never answers, so it's tied to
    /// the one resolution.
    artifact: Option<(u32, u32)>,
}

impl Game {
    pub(super) fn w4g5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGaps5Effect) {
        match e {
            W4cGaps5Effect::ExtractFromDarknessAsArtifact => {
                self.w4g5.artifact = Some((self.resolutions_this_turn, self.turn));
                self.lpp_effect(item, legal, LpPEffect::ExtractFromDarkness);
            }
        }
    }

    /// The cards picked from graveyards are about to enter.
    pub(super) fn w4g5_picks_enter(&mut self, chosen: &[ObjId]) {
        if self.w4g5.artifact.take() != Some((self.resolutions_this_turn, self.turn)) {
            return;
        }
        for &c in chosen {
            // For the object it becomes (CR 400.7).
            let zcc = self.obj(c).zcc + 1;
            self.obj_mut(c).type_changes.push(TypeChange {
                zcc,
                turn: u32::MAX,
                artifact: true,
                ..TypeChange::default()
            });
        }
    }
}
