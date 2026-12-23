//! Cards push 4, engine lane monarch: cards that ask who the monarch is (bolt-core
//! game/w4c_monarch.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_monarch.rs.

use super::*;
use bolt_core::{W4cMonarchEffect, W4cMonarchIf, W4cMonarchWhen};

/// A lane monarch effect; every card using one, or the lane's triggers, turns the lane on.
fn lane(d: &mut CardDef, e: W4cMonarchEffect) -> Effect {
    d.mana_ext.w4c_monarch.card = true;
    Effect::LaneW4cMonarch(e)
}

fn when(d: &mut CardDef, w: W4cMonarchWhen) -> When {
    d.mana_ext.w4c_monarch.card = true;
    When::LaneW4cMonarch(w)
}

const NO_MONARCH: Condition = Condition::LaneW4cMonarch(W4cMonarchIf::NoMonarch);
const YOU_ARE: Condition = Condition::LaneW4cMonarch(W4cMonarchIf::YouAre);
const YOUR_END_STEP: When = When::EndStep { your_turn_only: true };

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "M'Baku, Jabari Chieftain" => s(
            &[
                "At the beginning of your end step, if there is no monarch, target opponent becomes the monarch.",
                "Whenever a creature attacks one of your opponents, if that player is the monarch, that creature gets +1/+1 and gains trample until end of turn.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let crown = lane(d, W4cMonarchEffect::SlotBecomesMonarch(0));
                conditional(d, YOUR_END_STEP, NO_MONARCH, vec![opponent], vec![crown]);
                let attacks = when(d, W4cMonarchWhen::CreatureAttacksOpponentMonarch);
                let still = lane(d, W4cMonarchEffect::StopUnlessThatPlayerIsMonarch);
                let it = Filter { triggering: true, ..CREATURE };
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                let trample = Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE };
                on(d, attacks, vec![it], vec![still, pump, trample]);
            },
        ),
        "Palace Jailer" => s(
            &[
                "When this creature enters, you become the monarch.",
                "When this creature enters, exile target creature an opponent controls until an opponent becomes the monarch.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let exile = lane(d, W4cMonarchEffect::ExileUntilOpponentBecomesMonarch(0));
                on(d, When::Enters, vec![OPP_CREATURE], vec![exile]);
            },
        ),
        "Queen Mother Ramonda" => s(
            &[
                "When Queen Mother Ramonda enters, you become the monarch.",
                "As long as you're the monarch, creatures with power 2 or less can't attack you.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                d.mana_ext.w4c_monarch.card = true;
                d.mana_ext.w4c_monarch.small_cant_attack_monarch = Some(2);
            },
        ),
        "Faramir, Steward of Gondor" => s(
            &[
                "Whenever a legendary creature you control with mana value 4 or greater enters, you become the monarch.",
                "At the beginning of your end step, if you're the monarch, create two 1/1 white Human Soldier creature tokens.",
            ],
            |d, t| {
                let enters = when(d, W4cMonarchWhen::LegendaryCreatureYouControlEnters { min_mana_value: 4 });
                on(d, enters, vec![], vec![Effect::BecomeMonarch]);
                let soldiers = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 2 };
                conditional(d, YOUR_END_STEP, YOU_ARE, vec![], vec![soldiers]);
            },
        ),
        "Crown of Gondor" => s(
            &[
                "Equipped creature gets +1/+1 for each creature you control.",
                "When a legendary creature you control enters, if there is no monarch, you become the monarch.",
                "Equip {4}. This ability costs {3} less to activate if you're the monarch.",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerCreatureYouControl);
                let enters = when(d, W4cMonarchWhen::LegendaryCreatureYouControlEnters { min_mana_value: 0 });
                conditional(d, enters, NO_MONARCH, vec![], vec![Effect::BecomeMonarch]);
                equip(d, "{4}");
                d.mana_ext.w4c_monarch.equip_less_if_monarch = 3;
            },
        ),
        "Knights of the Black Rose" => s(
            &[
                "When this creature enters, you become the monarch.",
                "Whenever an opponent becomes the monarch, if you were the monarch as the turn began, that player loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let taken = when(d, W4cMonarchWhen::OpponentBecomes);
                let began = Condition::LaneW4cMonarch(W4cMonarchIf::YouWereAsTurnBegan);
                let lose = Effect::LoseLife { who: Who::ThatPlayer, n: 2 };
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                conditional(d, taken, began, vec![], vec![lose, gain]);
            },
        ),
        "Custodi Lich" => s(
            &[
                "When this creature enters, you become the monarch.",
                "Whenever you become the monarch, target player sacrifices a creature of their choice.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let becomes = when(d, W4cMonarchWhen::YouBecome);
                let edict = Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 };
                on(d, becomes, vec![Filter::PLAYER], vec![edict]);
            },
        ),
        "Archon of Coronation" => s(
            &[
                "When this creature enters, you become the monarch.",
                "As long as you're the monarch, damage doesn't cause you to lose life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                d.mana_ext.w4c_monarch.card = true;
                d.mana_ext.w4c_monarch.damage_costs_monarch_no_life = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_MONARCH_SCRIPTED: &[&str] = &[
    "M'Baku, Jabari Chieftain",
    "Palace Jailer",
    "Queen Mother Ramonda",
    "Faramir, Steward of Gondor",
    "Crown of Gondor",
    "Knights of the Black Rose",
    "Custodi Lich",
    "Archon of Coronation",
];
