//! Cards push 3, Standard lane S10: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s10.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpOEffect, LpPaEffect, LpPbEffect, LpPcEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Nightmare Sower" => s(
            &["Whenever you cast a spell during an opponent's turn, put a -1/-1 counter on up to one target creature."],
            |d, _| {
                let ability = up_to(vec![CREATURE], vec![Effect::MinusCounter(0)]);
                d.triggers.push(Trigger { when: When::YouCastOnOpponentsTurn, ability });
            },
        ),
        "Impolite Entrance" => s(&["Target creature gains trample and haste until end of turn.", "Draw a card."], |d, _| {
            let keywords = Keywords::TRAMPLE.with(Keywords::HASTE);
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords }, draw(1)]);
        }),
        "Twinflame Travelers" => s(
            &["If a triggered ability of another Elemental you control triggers, it triggers an additional time."],
            |d, _| {
                d.doubles_triggers_of = Some(bolt_core::TriggerDoubler::LpPbOtherSubtypeWhileAtLeast("Elemental", 1));
            },
        ),
        "Bile-Vial Boggart" => s(&["When this creature dies, put a -1/-1 counter on up to one target creature."], |d, _| {
            let ability = up_to(vec![CREATURE], vec![Effect::MinusCounter(0)]);
            d.triggers.push(Trigger { when: When::Dies, ability });
        }),
        // As Pyrrhic Strike: naming a creature to blight casts the last mode.
        "Cinder Strike" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Cinder Strike deals 2 damage to target creature. It deals 4 damage to that creature instead if this spell's additional cost was paid.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![damage(2, Recipient::Target(0))]),
                        Ability::new(vec![CREATURE], vec![damage(4, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W3_S10_SCRIPTED: &[&str] = &[
    "Nightmare Sower",
    "Impolite Entrance",
    "Twinflame Travelers",
    "Bile-Vial Boggart",
    "Cinder Strike",
];
