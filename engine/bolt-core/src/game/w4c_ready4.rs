//! Push 4 core, lane ready4: the colors of an ability's source as it last was, for "activated or
//! triggered ability you control from a colorless source" (Abstruse Archaic): `W4cC2Source::Colorless`,
//! read by lane C2's `Game::w4c2_fits` (game/w4c_c2.rs). Everything else its cards need is other lanes'.
//! Tests in bolt-cards/tests/w4_c_ready4.rs.
//!
//! Nothing here runs unless a card with that target is in the game ([`W4cReady4State::on`]).

use super::*;
use crate::effect::{W4cC2Only, W4cC2Source};

/// Lane ready4's part of the game.
#[derive(Clone, Debug, Default)]
pub struct W4cReady4State {
    pub on: bool,
    /// What left the battlefield: (it, its zone-change count there, whether it was colorless).
    left: Vec<(ObjId, u32, bool)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4r4_note_def(&mut self, def: usize) {
        let asks = |a: &Ability| {
            a.targets
                .iter()
                .any(|f| matches!(f.w4c_c2, W4cC2Only::Stack(s) if s.source == W4cC2Source::Colorless))
        };
        self.w4r4.on |= self.defs[def].activated.iter().any(|a| asks(&a.ability));
    }

    /// `id` is about to leave the battlefield.
    pub(super) fn w4r4_leaving(&mut self, id: ObjId) {
        if self.items.is_empty() && self.triggered.is_empty() && self.w4r4.left.len() > 64 {
            self.w4r4.left.clear();
        }
        let colorless = !self.colors_of(id).contains(&true);
        self.w4r4.left.push((id, self.obj(id).zcc, colorless));
    }

    /// Whether the source of the ability `i` is colorless, or was as it last existed on the battlefield
    /// (CR 113.7a).
    pub(super) fn w4r4_colorless_source(&self, i: &StackItem) -> bool {
        let zcc = i.source_zcc.unwrap_or(self.obj(i.source).zcc);
        let was = |e: &&(ObjId, u32, bool)| e.0 == i.source && (e.1 == zcc || e.1 + 1 == zcc);
        match self.w4r4.left.iter().rfind(was) {
            Some(e) => e.2,
            None => !self.colors_of(i.source).contains(&true),
        }
    }
}
