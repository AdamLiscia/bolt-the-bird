//! Cards push 5, lane AE: the next most-used Commander cards (pool round 6), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ae.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};

/// "[on] get +X*power/+X*toughness until end of turn", X counted on resolution (w3_c_a's).
fn pump(n: N, on: On, power: i32, toughness: i32) -> Effect {
    W3cAEffect::Run(n, Do::Pump { on, power, toughness }).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Shadow from its oracle keywords; "attacks each combat" as Ulamog's Crusher's.
        "Dauthi Slayer" => s(&["This creature attacks each combat if able."], |d, _| d.must_attack = true),
        // The modes as Sylvan Scavenging's; the card is exactly mana value 1.
        "Abiding Grace" => s(
            &[
                "At the beginning of your end step, choose one —",
                "• You gain 1 life.",
                "• Return target creature card with mana value 1 from your graveyard to the battlefield.",
            ],
            |d, _| {
                let one = Filter { min_mana_value: Some(1), max_mana_value: Some(1), ..graveyard_cards(true, Controller::You) };
                on_modal(
                    d,
                    When::EndStep { your_turn_only: true },
                    None,
                    vec![
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
                        Ability::new(vec![one], vec![Effect::Reanimate(0)]),
                    ],
                )
            },
        ),
        "Branchblight Stalker" => s(&["Toxic 2"], |d, _| d.toxic = 2),
        // Fear from its oracle keywords; the casts as Managorger Hydra's, the sacrifice as Daemogoth Titan's.
        "Desecration Elemental" => s(&["Whenever a player casts a spell, sacrifice a creature."], |d, _| {
            for when in [When::YouCast, When::OpponentCasts] {
                on(d, when, vec![], vec![Effect::SacrificeCreatures { who: Who::You, n: 1 }]);
            }
        }),
        // As Ashroot Animist's, any player's attacking creature.
        "Syr Faren, the Hengehammer" => s(
            &["Whenever Syr Faren attacks, another target attacking creature gets +X/+X until end of turn, where X is Syr Faren's power."],
            |d, _| {
                let other = Filter { other: true, attacking: true, ..CREATURE };
                on(d, When::Attacks, vec![other], vec![Effect::PumpBySourcePower(0)]);
            },
        ),
        "Jhessian Thief" => s(
            &["Prowess", "Whenever this creature deals combat damage to a player, draw a card."],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // Deathtouch from its oracle keywords; the reduction as Karador's.
        "Writhing Necromass" => s(&["This spell costs {1} less to cast for each creature card in your graveyard."], |d, _| {
            d.reduction = Some(Reduction::PerCreatureCardInYourGraveyard);
        }),
        "Orcish Cannonade" => s(
            &["Orcish Cannonade deals 2 damage to any target and 3 damage to you.", "Draw a card."],
            |d, _| spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0)), damage(3, Recipient::You), draw(1)]),
        ),
        // One counter event for the printed "two counters".
        "Stealth Mission" => s(
            &["Put two +1/+1 counters on target creature you control. That creature can't be blocked this turn."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        // The life gained counted after the gain, as Blossoming Bogbeast's.
        "Fortifying Draught" => s(
            &["You gain 2 life. Target creature gets +X/+X until end of turn, where X is the amount of life you gained this turn."],
            |d, _| {
                let effects = vec![Effect::GainLife { who: Who::You, n: 2 }, pump(N::LifeGained(W::You), On::Slot(0), 1, 1)];
                spell(d, vec![CREATURE], effects);
            },
        ),
        _ => None,
    }
}

pub const W5_AE_SCRIPTED: &[&str] = &[
    "Dauthi Slayer",
    "Abiding Grace",
    "Branchblight Stalker",
    "Desecration Elemental",
    "Syr Faren, the Hengehammer",
    "Jhessian Thief",
    "Writhing Necromass",
    "Orcish Cannonade",
    "Stealth Mission",
    "Fortifying Draught",
];
