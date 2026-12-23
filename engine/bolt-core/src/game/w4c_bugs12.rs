//! Push 4, lane bugs12: rules fixes. State and helpers; the hooks are one-liners where each fault was.
use super::*;

/// Lane bugs12's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs12State {
    /// A creature is being tapped because it's declared as an attacker (CR 508.1f).
    pub(super) attack_tap: bool,
}

impl Game {
    /// CR 508.1f: taps `c` as it's declared as an attacker.
    pub(super) fn w4b12_tap_attacker(&mut self, c: ObjId) {
        self.w4b12.attack_tap = true;
        self.become_tapped(c);
        self.w4b12.attack_tap = false;
    }
}
