//! Push 3 core, lane X: "You may sacrifice another creature or artifact. If you do, ..."
//! (`Effect::LaneW3cX`; Automated Warfare System, Beetle-Headed Merchants, Swarm Culler).
//!
//! Between `Effect::MaySacrificeArtifactOrCreature`, which offers the source too, and
//! `Effect::MaySacrificeAnother`, which offers only creatures. Reached only through its own effect
//! and `Decision::W3cXMaySacrificeAnother`, so every other card plays as before.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cXEffect {
    /// "You may sacrifice another creature or artifact. If you do, ...":
    /// `Decision::W3cXMaySacrificeAnother`; the rest of the effects only if one is sacrificed. With
    /// nothing to sacrifice there's no question, and the rest doesn't happen.
    MaySacrificeAnotherArtifactOrCreature,
}

impl Game {
    /// The artifacts and creatures `p` controls and can sacrifice, never `source`.
    fn w3cx_options(&self, p: PlayerId, source: ObjId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != source && !self.cant_be_sacrificed(x))
            .filter(|&x| {
                let t = self.types_of(x);
                t.artifact || t.creature
            })
            .collect()
    }

    pub(super) fn w3cx_effect(&mut self, item: &StackItem, e: W3cXEffect) {
        match e {
            W3cXEffect::MaySacrificeAnotherArtifactOrCreature => {
                let (p, source) = (item.controller, item.source);
                if self.w3cx_options(p, source).is_empty() {
                    self.w3cx_skip_rest();
                } else {
                    self.ask(p, Decision::W3cXMaySacrificeAnother { source });
                }
            }
        }
    }

    /// `Decision::W3cXMaySacrificeAnother`'s answers: `Pick` each option, or `No`.
    pub(super) fn w3cx_answers(&self, p: PlayerId, source: ObjId) -> Vec<Action> {
        let options = self.w3cx_options(p, source).into_iter();
        options.map(Action::Pick).chain([Action::No]).collect()
    }

    /// `Decision::W3cXMaySacrificeAnother` answered: `Pick` sacrifices it and goes on, `No` skips
    /// the rest.
    pub(super) fn w3cx_decide(&mut self, p: PlayerId, a: Action) {
        if let Action::Pick(c) = a {
            self.move_to(c, Zone::Graveyard);
            self.sacrificed(c, p);
        } else {
            self.w3cx_skip_rest();
        }
    }

    /// "If you do", and you didn't.
    fn w3cx_skip_rest(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }
}
