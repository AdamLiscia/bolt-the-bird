//! Push 3 core, lane Y: "Whenever another artifact you control enters, ...", with an optional "This
//! ability triggers only once each turn." (`When::W3cYAnotherArtifactYouControlEnters`; Rook
//! Turret, Oreplate Pangolin, Mechan Assembler).
//!
//! `When::ArtifactYouControlEnters` also triggers for the source itself entering. This one doesn't.
//! The artifact travels as `StackItem::extra`, never as a target, so the ability resolves even if
//! it has left.
//!
//! The engine moves permanents that enter at the same time one by one. A source sees those moved
//! after it as they enter; those moved before it are kept in [`W3cYState::entered`] and seen as the
//! source enters (CR 603.6a). That list holds what entered since the last effect began: runs of the
//! same effect in one resolution ("create a Food token and a Treasure token", or five copies of a
//! creature, are scripted as several) count as one, a different effect starts a new list.
//!
//! Everything is behind [`W3cYState::on`], which only a card with this trigger sets.

use super::*;

/// Lane Y's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cYState {
    /// A card with `When::W3cYAnotherArtifactYouControlEnters` is in this game.
    pub on: bool,
    /// The artifacts that entered at the same time so far, each with its controller then.
    pub entered: Vec<(ObjId, PlayerId)>,
    /// The effect that `entered` belongs to.
    pub effect: Option<std::mem::Discriminant<Effect>>,
}

fn is_w3cy(when: When) -> bool {
    matches!(when, When::W3cYAnotherArtifactYouControlEnters { .. })
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`): sets the gate for either face.
    pub(super) fn w3cy_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |d: &CardDef| d.triggers.iter().any(|t| is_w3cy(t.when));
        self.w3cy.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// Effect `e` begins: what enters from now on isn't simultaneous with what entered before,
    /// unless the last effect was the same one.
    pub(super) fn w3cy_effect_begins(&mut self, e: &Effect) {
        let kind = Some(std::mem::discriminant(e));
        if self.w3cy.effect != kind {
            self.w3cy.entered.clear();
            self.w3cy.effect = kind;
        }
    }

    /// Triggers are about to go on the stack: whatever was entering has entered.
    pub(super) fn w3cy_flush(&mut self) {
        self.w3cy.entered.clear();
        self.w3cy.effect = None;
    }

    /// Which triggers of `x` are lane Y's.
    fn w3cy_triggers(&self, x: ObjId) -> Vec<usize> {
        if self.lost_abilities(x) {
            return Vec::new();
        }
        let triggers = self.def_of(x).triggers.iter().enumerate();
        triggers
            .filter(|(_, t)| is_w3cy(t.when))
            .map(|(n, _)| n)
            .collect()
    }

    fn w3cy_push(&mut self, source: ObjId, n: usize, p: PlayerId, entered: ObjId) {
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: Some(entered),
            ..Game::casting(source, p)
        });
    }

    /// `id` entered: the triggers of its controller's other permanents, if it's an artifact. The
    /// caller then lets effects that stop triggers act, and calls `w3cy_entered_after`.
    pub(super) fn w3cy_entered(&mut self, id: ObjId, from: Zone, to: Zone) {
        if to != Zone::Battlefield || from == Zone::Battlefield || !self.types_of(id).artifact {
            return;
        }
        let p = self.obj(id).controller;
        for x in self.permanents(p).filter(|&x| x != id).collect::<Vec<_>>() {
            for n in self.w3cy_triggers(x) {
                self.w3cy_push(x, n, p, id);
            }
        }
    }

    /// `id` entered, and `Game::suppress_zone_triggers` has removed the triggers it doesn't cause
    /// (so a stopped trigger never uses up its turn's one): applies the once-each-turn limit to
    /// those left since `before`, then adds `id`'s own triggers for the artifacts moved before it
    /// in the same simultaneous move.
    pub(super) fn w3cy_entered_after(&mut self, before: usize, id: ObjId, from: Zone, to: Zone) {
        if to != Zone::Battlefield || from == Zone::Battlefield {
            return;
        }
        self.w3cy_limit(before);
        let p = self.obj(id).controller;
        let own = self.w3cy_triggers(id);
        if !own.is_empty() {
            for (x, q) in self.w3cy.entered.clone() {
                if q != p || x == id {
                    continue;
                }
                let start = self.triggered.len();
                for &n in &own {
                    self.w3cy_push(id, n, p, x);
                }
                self.suppress_zone_triggers(start, x, Zone::Gone, Zone::Battlefield);
                self.w3cy_limit(start);
            }
        }
        if self.types_of(id).artifact {
            self.w3cy.entered.push((id, p));
        }
    }

    /// "This ability triggers only once each turn", for the triggers since `before`: each source's
    /// first this turn stays (`Game::first_trigger_this_turn`: per object and ability), whether or
    /// not it goes on to resolve.
    fn w3cy_limit(&mut self, before: usize) {
        for t in self.triggered.split_off(before) {
            let once = match t.kind {
                StackKind::Trigger(n) => self.def_of(t.source).triggers.get(n).is_some_and(|tr| {
                    tr.when == When::W3cYAnotherArtifactYouControlEnters { once_each_turn: true }
                }),
                _ => false,
            };
            let keep = match t.kind {
                StackKind::Trigger(n) if once => self.first_trigger_this_turn(t.source, n),
                _ => true,
            };
            if keep {
                self.triggered.push(t);
            }
        }
    }
}
