//! Push 4 core, lane foretell: foretelling is a special action. Tests: bolt-cards/tests/w4_c_foretell.rs.
use super::*;

impl Game {
    /// `a`, offered and paid for like an activated ability, is a special action: it isn't one, and it
    /// doesn't use the stack (CR 116.2h, 702.143b: foretell).
    pub(super) fn w4c_special_action(a: &Activated) -> bool {
        a.foretell
    }
}
