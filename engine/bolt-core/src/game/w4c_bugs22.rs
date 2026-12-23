//! Push 4, lane bugs22: "for as long as you control [the source]" and "for as long as [the source]
//! remains on the battlefield" end the moment they stop being true (CR 611.2b). `state_based_actions`
//! looked only before its loop, so when the loop itself removed the source (lethal damage, an Aura
//! that falls off, a player who leaves), whoever had taken the permanent kept it while the next
//! player had priority.
use super::*;

impl Game {
    /// Whether an effect of `Game::control_while` or `LpPaState::control_while_on_battlefield` is over,
    /// and the permanent still there to go back.
    pub(super) fn w4b22_control_over(&self) -> bool {
        let here = |x: ObjId, zcc: u32| self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc;
        self.control_while
            .iter()
            .any(|&(x, zcc, source, source_zcc, p, _)| {
                here(x, zcc) && !(here(source, source_zcc) && self.obj(source).controller == p)
            })
            || self
                .lppa
                .control_while_on_battlefield
                .iter()
                .any(|&(x, zcc, source, source_zcc, ..)| here(x, zcc) && !here(source, source_zcc))
    }
}
