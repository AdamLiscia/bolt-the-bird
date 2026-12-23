//! Cards push 4, lane PC7: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc7.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpOEffect, LpPaEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Morph as Nantuko Vigilante (w3_l12), the exchange as Spawnbroker (pg_p3_wizards).
        "Chromeshell Crab" => s(
            &[
                "Morph {4}{U}",
                "When this creature is turned face up, you may exchange control of target creature you control and target creature an opponent controls.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{4}{U}");
                let swap = Effect::LaneLpPa(LpPaEffect::ExchangeControl(0, 1));
                may(d, When::TurnedFaceUp, vec![YOUR_CREATURE, OPP_CREATURE], vec![swap]);
            },
        ),
        // Entwine as Tooth and Nail (pg_d3), the commander as Command Beacon (pg_c). Cap from that recipe:
        // with two commanders in the command zone it takes the first one.
        "Road of Return" => s(
            &[
                "Choose one —",
                "• Return target permanent card from your graveyard to your hand.",
                "• Put your commander into your hand from the command zone.",
                "Entwine {2}",
            ],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let (back, commander) = (Effect::Bounce(0), Effect::CommanderFromCommandZoneToHand);
                modes(
                    d,
                    vec![
                        Ability::new(vec![card], vec![back]),
                        Ability::new(vec![], vec![commander]),
                        Ability::new(vec![card], vec![back, commander]), // entwined
                    ],
                );
                d.entwine = ManaCost::parse("{2}");
            },
        ),
        // As it attacks, every attacking creature is one its controller controls (CR 508.1a).
        "Victory's Herald" => s(
            &["Whenever this creature attacks, attacking creatures gain flying and lifelink until end of turn."],
            |d, _| {
                let keywords = Keywords::FLYING.with(Keywords::LIFELINK);
                on(d, When::Attacks, vec![], vec![Effect::LaneLpO(LpOEffect::GrantYourAttackersEot(keywords))]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC7_SCRIPTED: &[&str] = &[
    "Chromeshell Crab",
    "Road of Return",
    "Victory's Herald",
];
