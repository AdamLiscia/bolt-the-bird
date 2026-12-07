//! Lane GU: the pieces Adam's Gears of Urza deck (NL 5, Urza, Chief Artificer) needs. Each is
//! reached only through its own effect, variant or flag, so every other card plays as before.
//!
//! - Vedalken Humiliator's untargeted "creatures your opponents control lose all abilities and
//!   have base power and toughness 1/1 until end of turn" ([`LpGuEffect::OpponentsCreaturesLoseAbilitiesBaseEot`]),
//!   in the same type-changing store as Sudden Spoiling's (CR 613.1f, 613.4b).

use super::*;
use crate::effect::LpGuEffect;

impl Game {
    pub(super) fn lpgu_effect(&mut self, item: &StackItem, _legal: &[bool], e: LpGuEffect) {
        let p = item.controller;
        match e {
            LpGuEffect::OpponentsCreaturesLoseAbilitiesBaseEot(power, toughness) => {
                self.creatures_lose_abilities_base_eot(opponent(p), power, toughness);
            }
        }
    }
}
