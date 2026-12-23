//! Push 4 core, lane foretell: foretelling and plotting are special actions. Tests: bolt-cards/tests/w4_c_foretell.rs.
use super::*;

impl Game {
    /// `a`, offered and paid for like an activated ability, is a special action: it isn't one, and it
    /// doesn't use the stack (CR 116.2h, 702.143b: foretell; CR 116.2k, 702.170b: plot). Suspend, scripted
    /// as a plot with an effect of its own, isn't handled here.
    pub(super) fn w4c_special_action(a: &Activated) -> bool {
        a.foretell || (a.plot && a.ability.effects.is_empty())
    }

    /// What the mana for `a` of `source` is spent on: mana for "abilities" alone can't pay for a
    /// special action (CR 106.6).
    pub(super) fn w4c_pay_for(a: &Activated, source: ObjId) -> PayFor {
        if Game::w4c_special_action(a) {
            PayFor::Other
        } else {
            PayFor::Ability(source)
        }
    }
}
