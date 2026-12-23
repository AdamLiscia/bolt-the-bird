//! Push 4, lane bugs71: what a permanent is as it enters, asked in one place: `Game::types_of`.
//!
//! - A trigger ("whenever a creature enters") checks the permanent on the battlefield (CR 603.6a):
//!   `types_of` there.
//! - A replacement effect ("enters tapped", "enters with", riot) checks it as it would exist on the
//!   battlefield (CR 614.12): `Game::w4b71_enters_as`. The one difference is a Theros God: its own mana
//!   cost isn't in its controller's devotion yet (the Gods' ruling).
//! - An effect that decides before the move (Containment Priest): `Game::w4b71_would_be_creature`.
//!
//! So that `types_of` is right from the first moment, whatever makes the permanent something else as it
//! enters is noted before anything looks: Displaced Dinosaurs, an impending cost, Dance of the Manse.
use super::*;

impl Game {
    /// Its types as it enters, for replacement effects (CR 614.12).
    pub(super) fn w4b71_enters_as(&mut self, id: ObjId) -> Types {
        let before = self.w4b71_entering.replace(id);
        let t = self.types_of(id);
        self.w4b71_entering = before;
        t
    }

    /// `id` enters with impending's time counters, which `lppa_impending_enters` puts on it later in the
    /// same event (CR 702.176a).
    #[cold]
    #[inline(never)]
    pub(super) fn w4b71_entering_impending(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield && self.lppa.impending_cast.contains(&id)
    }

    /// Whether `id` enters, or would enter, as a Dinosaur under `p`: "As a historic permanent you control
    /// enters, it becomes a 7/7 Dinosaur creature" (Displaced Dinosaurs).
    fn w4b71_dinosaur(&self, id: ObjId, p: PlayerId) -> bool {
        let t = self.types_of(id);
        (t.artifact || t.legendary || self.def_of(id).subtypes.iter().any(|s| s == "Saga"))
            && self
                .permanents(p)
                .any(|x| x != id && self.def_of(x).historic_become_dinosaurs && !self.lost_abilities(x))
    }

    /// `id` just entered: Displaced Dinosaurs, before its types are read.
    pub(super) fn w4b71_dinosaurs(&mut self, id: ObjId) {
        if self.w4b71_dinosaur(id, self.obj(id).controller) {
            self.obj_mut(id).eot_creature = Some((u32::MAX, 7, 7, "Dinosaur", Keywords::NONE));
        }
    }

    /// Puts `c` onto the battlefield under `p`'s control as a creature with this form, in addition to its
    /// other types: it enters as one, it doesn't become one afterwards (Dance of the Manse's ruling).
    pub(super) fn w4b71_enter_animated(
        &mut self,
        c: ObjId,
        p: PlayerId,
        form: (u32, i32, i32, &'static str, Keywords),
    ) {
        self.obj_mut(c).eot_creature = Some(form); // seen only on the battlefield
        self.move_to_under(c, p);
        if self.obj(c).zone != Zone::Battlefield {
            self.obj_mut(c).eot_creature = None;
        }
    }

    /// Whether `id`, about to be put onto the battlefield, would be a creature there (CR 614.12). The
    /// player is `enter_under`'s, set by `move_to_under`.
    pub(super) fn w4b71_would_be_creature(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let p = self.enter_under.unwrap_or(o.controller);
        if o.eot_creature.is_some_and(|e| e.0 == u32::MAX) || self.w4b71_dinosaur(id, p) {
            return true;
        }
        let god = self.def_of(id).creature_unless_devotion;
        self.types_of(id).creature && god.is_none_or(|(colors, n)| self.devotion(p, colors) >= n as u32)
    }
}
