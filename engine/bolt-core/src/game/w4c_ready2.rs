//! Push 4 core, lane ready2: the two small pieces Vision, Synthezoid Avenger needs beside what the
//! other lanes have.
//!
//! - [`When::W4cReady2PlayerCastsNotOnTheirTurn`]: "Whenever a player casts a spell, if it isn't that
//!   player's turn". The turn can't change before the ability resolves, so its "if" (CR 603.4) needs
//!   no second look.
//! - [`W4cReady2Effect::PhaseOutSource`]: "[This] phases out" (CR 702.26), with everything attached to
//!   it, until its controller's next untap step.
//!
//! The hook in game.rs runs only while [`W4cReady2State::on`], which only a card with the trigger
//! turns on.

use super::*;

/// Lane ready2's effects ([`Effect::LaneW4cReady2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cReady2Effect {
    /// The source phases out if it's still the same permanent.
    PhaseOutSource,
}

/// Lane ready2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cReady2State {
    /// Some object in the game has been a card with the lane's trigger (never cleared).
    pub on: bool,
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4c_ready2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_ready2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers
                .iter()
                .any(|t| t.when == When::W4cReady2PlayerCastsNotOnTheirTurn)
        });
    }

    /// `p` cast a spell: everyone's triggers, if it isn't `p`'s turn.
    pub(super) fn w4c_ready2_spell_cast(&mut self, p: PlayerId) {
        if p == self.active {
            return;
        }
        for q in self.seats() {
            self.fire(q, When::W4cReady2PlayerCastsNotOnTheirTurn, None);
        }
    }

    pub(super) fn w4c_ready2_effect(&mut self, item: &StackItem, e: W4cReady2Effect) {
        match e {
            W4cReady2Effect::PhaseOutSource => {
                let x = item.source;
                if self.still_same_source(item) && self.battlefield.contains(&x) {
                    self.phase_out(x, self.obj(x).controller);
                }
            }
        }
    }
}
