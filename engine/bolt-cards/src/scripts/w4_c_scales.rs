//! Cards push 4, core lane scales: cards unlocked by this lane's piece (game/w4c_scales.rs: the counters a permanent
//! enters with are one event). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_scales2.rs,
//! tests/w4_c_bugs27.rs (Growth Curve).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat};

pub fn script(name: &str) -> Option<Script> {
    Some(match name {
        "Growth Curve" => s(
            &["Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on that creature."],
            |d, _| {
                spell(
                    d,
                    vec![YOUR_CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)],
                )
            },
        ),
        "Vampire Socialite" => s(
            &[
                "When this creature enters, if an opponent lost life this turn, put a +1/+1 counter on each other Vampire you control.",
                "As long as an opponent lost life this turn, each other Vampire you control enters with an additional +1/+1 counter on it.",
            ],
            |d, _| {
                let grow = Effect::CountersOnOtherYourSubtype("Vampire");
                conditional(
                    d,
                    When::Enters,
                    Condition::OpponentLostLifeThisTurn,
                    vec![],
                    vec![grow],
                );
                const VAMPIRES: W3cAWhat = W3cAWhat {
                    creature: true,
                    ..W3cAWhat::sub(&["Vampire"])
                };
                d.subsystems.w3c_a.others_enter_counters = Some((VAMPIRES, W3cACount::AnOpponentLostLife));
            },
        ),
        _ => return None,
    })
}

pub const W4_C_SCALES_SCRIPTED: &[&str] = &["Growth Curve", "Vampire Socialite"];
