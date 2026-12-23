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
    /// The card being chosen from a graveyard will be an artifact too.
    artifact: bool,
}

impl Game {
    pub(super) fn w4g5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGaps5Effect) {
        match e {
            W4cGaps5Effect::ExtractFromDarknessAsArtifact => {
                self.lpp_effect(item, legal, LpPEffect::ExtractFromDarkness);
                // With no creature card in a graveyard nothing is asked.
                self.w4g5.artifact = self.decision.is_some();
            }
        }
    }

    /// The cards picked from graveyards are about to enter.
    pub(super) fn w4g5_picks_enter(&mut self, chosen: &[ObjId]) {
        if !std::mem::take(&mut self.w4g5.artifact) {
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
