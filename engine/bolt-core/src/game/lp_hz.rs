//! Lane HZ: the pieces Adam's Hazel deck (NL 3546) needs. Each is reached only through its own
//! effect or flag, so every other card plays as before.
//!
//! - Valley Rotcaller's drain ([`LpHzEffect::OpponentsLoseYouGainPerOtherYourSubtypes`]): X is
//!   counted as the trigger resolves (CR 608.2h), each other permanent you control with at least
//!   one of the subtypes once.

use super::*;
use crate::effect::LpHzEffect;

impl Game {
    pub(super) fn lphz_effect(&mut self, item: &StackItem, e: LpHzEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpHzEffect::OpponentsLoseYouGainPerOtherYourSubtypes(subs) => {
                let x = self
                    .permanents(p)
                    .filter(|&c| c != src && subs.iter().any(|s| self.has_subtype(c, s)))
                    .count() as i32;
                if x > 0 {
                    self.lose_life(opponent(p), x);
                    self.gain_life(p, x);
                }
            }
        }
    }
}
