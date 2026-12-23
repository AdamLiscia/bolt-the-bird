//! Push 4 core, lane parked2: "search your library for up to X basic land cards, put them onto the
//! battlefield tapped, then shuffle" (Sporocyst), X being the ability's own. Lane count2's
//! `W4cCount2Effect::SearchBasics` with tapped lands: once both are merged this can become a variant of it.
//!
//! No state and no flag: only [`Effect::LaneW4cParked2`] reaches this file.

use super::*;

/// Lane parked2's effects (`Effect::LaneW4cParked2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cParked2Effect {
    /// You search for up to X basic land cards, which enter tapped; then shuffle.
    SearchXBasicsTapped,
}

impl Game {
    pub(super) fn w4c_parked2_effect(&mut self, item: &StackItem, e: W4cParked2Effect) {
        match e {
            W4cParked2Effect::SearchXBasicsTapped => {
                // "Up to 0": nothing can be found, but the library is searched and shuffled.
                let what = if item.x == 0 {
                    SearchFor::Named(&[])
                } else {
                    SearchFor::BasicLand
                };
                let to = SearchTo::Battlefield { tapped: true };
                let left = item.x.max(1);
                self.ask(item.controller, Decision::Search { what, to, left });
            }
        }
    }
}
