//! Push 4 core, lane bugs82: "whenever (another / a) [subtype] you control enters" and "whenever this or
//! another nontoken [subtype] you control enters".
//!
//! They look at the permanent as it is on the battlefield (CR 603.6a): changelings (CR 702.73a) and
//! types other effects give count, and it needn't be a creature (Bitterblossom is a Faerie).

use super::*;

impl Game {
    /// `id` entered: the triggers of its controller's permanents that are about its subtype.
    pub(super) fn w4b82_subtype_entered(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        let controller = self.obj(id).controller;
        let token = self.is_token(id);
        let mut hits: Vec<(ObjId, usize)> = Vec::new();
        for any in self.permanents(controller) {
            if self.lost_abilities(any) {
                continue; // CR 113.10
            }
            for (n, t) in self.def_of(any).triggers.iter().enumerate() {
                let hit = match t.when {
                    // "This or another nontoken ...": itself, token or not and whatever its types are.
                    When::NontokenYouControlEntersWithSubtype(sub) => {
                        any == id || (!token && self.has_subtype(id, sub))
                    }
                    When::SubtypeYouControlEnters(sub) => self.has_subtype(id, sub),
                    When::AnotherYouControlEntersWithSubtype(sub) => any != id && self.has_subtype(id, sub),
                    _ => false,
                };
                if hit {
                    hits.push((any, n));
                }
            }
        }
        for (any, n) in hits {
            // "that creature": a first `triggering` slot (Be'lakor; lane K).
            let targets = self.w3ck_triggering_slot(any, n, id);
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets,
                ..Game::casting(any, controller)
            });
        }
    }
}
