//! Cards push 3, Standard lane S9: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpFEffect, LpPaEffect, LpPbEffect, LpPcEffect, LpPdEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Unwelcome Sprite" => s(&["Whenever you cast a spell during an opponent's turn, surveil 2."], |d, _| {
            on(d, When::YouCastOnOpponentsTurn, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        "Giantfall" => s(
            &[
                "Choose one —",
                "• Target creature you control deals damage equal to its power to target creature an opponent controls.",
                "• Destroy target artifact.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Warren Torchmaster" => s(
            &["At the beginning of combat on your turn, you may blight 1. When you do, target creature gains haste until end of turn."],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::MayBlightThen(1), Effect::Reflexive(1)]);
                on(d, When::Never, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            },
        ),
        // As Plague Belcher's second ability.
        "Boggart Cursecrafter" => s(
            &["Whenever another Goblin you control dies, this creature deals 1 damage to each opponent."],
            |d, _| {
                d.lp_pb.another_dies_subtypes = Some(&["Goblin"]);
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Thoughtweft Lieutenant" => s(
            &["Whenever this creature or another Kithkin you control enters, target creature you control gets +1/+1 and gains trample until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                ];
                on(d, When::SubtypeYouControlEnters("Kithkin"), vec![YOUR_CREATURE], effects);
            },
        ),
        "Liminal Hold" => s(
            &["When this enchantment enters, exile up to one target nonland permanent an opponent controls until this enchantment leaves the battlefield. You gain 2 life."],
            |d, _| {
                let effects = vec![Effect::ExileUntilSourceLeaves(0), Effect::GainLife { who: Who::You, n: 2 }];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![OPP_NONLAND], effects) });
            },
        ),
        _ => None,
    }
}

pub const W3_S9_SCRIPTED: &[&str] = &[
    "Unwelcome Sprite",
    "Giantfall",
    "Warren Torchmaster",
    "Boggart Cursecrafter",
    "Thoughtweft Lieutenant",
    "Liminal Hold",
];
