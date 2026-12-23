//! Push 4, core lane bugs5: rules faults in live cards. Tests: bolt-cards/tests/w4_c_bugs5.rs.
use super::*;

impl Game {
    /// The opponents of `p` in APNAP order (CR 101.4): "each opponent faces a villainous choice" (CR
    /// 701.55d), whoever's turn it is.
    pub(super) fn w4b5_apnap_opponents(&self, p: PlayerId) -> Vec<PlayerId> {
        self.apnap().filter(|&q| q != p).collect()
    }
}
