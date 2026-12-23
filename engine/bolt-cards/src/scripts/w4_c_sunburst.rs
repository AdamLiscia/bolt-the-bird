//! Push 4 core, lane "sunburst": cards that count the mana spent on a spell (bolt-core's
//! game/w4c_sunburst.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_sunburst.rs.

use super::*;
use bolt_core::game::w4c_sunburst::{W4cSunburstCondition, W4cSunburstEffect};

/// "that spell gains sunburst": fired by the engine with the spell (`Game::w4c_sunburst_cast`).
fn grants_sunburst(d: &mut CardDef) {
    let grant = Effect::LaneW4cSunburst(W4cSunburstEffect::GrantSunburst);
    on(d, When::Never, vec![], vec![grant]);
}

pub fn script(name: &str) -> Option<Script> {
    Some(match name {
        "Crystalline Crawler" => s(
            &[
                "Converge — This creature enters with a +1/+1 counter on it for each color of mana spent to cast it.",
                "Remove a +1/+1 counter from this creature: Add one mana of any color.",
                "{T}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.zones.w4c_sunburst.converge_counters = true;
                d.zones.w4c_sunburst.plus_counter_mana = true;
                d.mana_ext.counter_mana_no_tap = true; // no {T}, one mana at a time
                activated(d, "", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Coin of Mastery" => s(
            &[
                "Each creature you control enters with an additional +1/+1 counter on it for each mana from an artifact source spent to cast it.",
                "{T}: Create a Treasure token.",
            ],
            |d, t| {
                d.zones.w4c_sunburst.counters_for_artifact_mana = true;
                let who = Who::You;
                let def = t.treasure;
                activated(d, "", true, vec![], vec![Effect::CreateToken { who, def, n: 1 }]);
            },
        ),
        "Lux Artillery" => s(
            &[
                "Whenever you cast an artifact creature spell, it gains sunburst.",
                "At the beginning of your end step, if there are thirty or more counters among artifacts and creatures you control, this artifact deals 10 damage to each opponent.",
            ],
            |d, _| {
                d.zones.w4c_sunburst.artifact_creature_spells_gain = true;
                grants_sunburst(d);
                let counters = W4cSunburstCondition::CountersAmongArtifactsAndCreaturesAtLeast(30);
                on(
                    d,
                    When::EndStep { your_turn_only: true },
                    vec![],
                    vec![damage(10, Recipient::EachOpponent)],
                );
                let end = d.triggers.last_mut().expect("just added");
                end.ability.condition = Some(Condition::LaneW4cSunburst(counters));
            },
        ),
        "Pentad Prism" => s(
            &[
                "Sunburst",
                "Remove a charge counter from this artifact: Add one mana of any color.",
            ],
            |d, _| {
                d.zones.w4c_sunburst.sunburst = 1;
                // As Druids' Repository: charge counters are its own kind, one for each mana.
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.mana_per_kind_counter = true;
                d.mana_ext.counter_mana_no_tap = true;
            },
        ),
        "Solar Array" => s(
            &["{T}: Add one mana of any color. When you next cast an artifact spell this turn, that spell gains sunburst."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.zones.w4c_sunburst.next_artifact_spell_gains = true;
                grants_sunburst(d);
            },
        ),
        "Etched Oracle" => s(
            &[
                "Sunburst",
                "{1}, Remove four +1/+1 counters from this creature: Target player draws three cards.",
            ],
            |d, _| {
                d.zones.w4c_sunburst.sunburst = 1;
                let who = Who::TargetPlayer(0);
                let n = activated(d, "{1}", false, vec![Filter::PLAYER], vec![Effect::Draw { who, n: 3 }]);
                d.activated[n].remove_plus_counters = 4;
            },
        ),
        _ => return None,
    })
}

pub const W4_C_SUNBURST_SCRIPTED: &[&str] = &[
    "Crystalline Crawler",
    "Coin of Mastery",
    "Lux Artillery",
    "Pentad Prism",
    "Solar Array",
    "Etched Oracle",
];
