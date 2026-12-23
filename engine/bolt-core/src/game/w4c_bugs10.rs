//! Cards push 4, core lane bugs10: a permanent that's sacrificed is announced (`Game::sacrificed`),
//! once, as its controller's sacrifice (CR 701.21a), wherever the engine sacrifices one.
//! Tests in bolt-cards/tests/w4_c_bugs10.rs.

use super::*;

/// Lane bugs10's state.
#[derive(Clone, Debug, Default)]
pub struct W4cB10State {
    /// The sacrifices of the one event being announced, all of them, and by whom: set before the first
    /// `Game::sacrificed` of the event and empty again after its last.
    pub together: Vec<(ObjId, PlayerId)>,
}

impl Game {
    /// `id`'s controller sacrifices it.
    pub(super) fn w4cb10_sacrifice(&mut self, id: ObjId) {
        self.w4cb10_sacrifice_all(&[id]);
    }

    /// Each of `ids` is sacrificed by its controller, all at once: they all leave the battlefield,
    /// then each one counts.
    pub(super) fn w4cb10_sacrifice_all(&mut self, ids: &[ObjId]) {
        let who: Vec<(ObjId, PlayerId)> = ids.iter().map(|&c| (c, self.obj(c).controller)).collect();
        for &(c, _) in &who {
            self.move_to(c, Zone::Graveyard);
        }
        self.w4cb10_announce(who);
    }

    /// Permanents sacrificed in one event, which have all left already: each one counts.
    pub(super) fn w4cb10_announce(&mut self, event: Vec<(ObjId, PlayerId)>) {
        self.w4cb10.together = event.clone();
        for (c, p) in event {
            self.sacrificed(c, p);
        }
        self.w4cb10.together.clear();
    }
}
