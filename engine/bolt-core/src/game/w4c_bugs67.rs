//! Push 4 core, lane bugs67: faults found in the review of lane tokens.
use super::*;

impl Game {
    /// CR 602.5d: an ability that's activated only as a sorcery, `p`'s to activate now.
    pub(super) fn w4b67_sorcery_ok(&self, p: PlayerId, a: &Activated) -> bool {
        !a.sorcery
            || (p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty())
    }
}
