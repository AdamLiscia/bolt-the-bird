//! Push 4 core, lane bugs33: Karmic Justice sees its own destruction. "Whenever a spell or ability an
//! opponent controls destroys a noncreature permanent you control" is a leaves-the-battlefield ability
//! (CR 603.6c, 701.8a), so it looks back in time (CR 603.10a). Ruling of 2023-09-01: "If a spell or
//! ability an opponent controls destroys Karmic Justice, Karmic Justice's ability will trigger."

use super::*;

impl Game {
    /// `id`, about to be destroyed: its controller, whether it's a creature, and whether it has such an
    /// ability itself.
    pub(super) fn w4bugs33_before_destroyed(&self, id: ObjId) -> (PlayerId, bool, bool) {
        let mut triggers = self.def_of(id).triggers.iter();
        let own = triggers.any(|t| t.when == When::OpponentDestroysYourNoncreature);
        (
            self.obj(id).controller,
            self.types_of(id).creature,
            own && self.obj(id).zone == Zone::Battlefield && !self.lost_abilities(id),
        )
    }

    /// `id`, which `p` controlled, had such an ability as it was destroyed: it triggers.
    pub(super) fn w4bugs33_own_destruction(&mut self, id: ObjId, p: PlayerId) {
        let whens: Vec<When> = self.def_of(id).triggers.iter().map(|t| t.when).collect();
        for (n, w) in whens.into_iter().enumerate() {
            if w == When::OpponentDestroysYourNoncreature {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(id, p)
                });
            }
        }
    }
}
