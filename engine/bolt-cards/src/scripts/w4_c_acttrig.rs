//! Cards push 4, core lane acttrig: triggers on what players do (surveil, scry, search, shuffle, get
//! energy), evolve and exert (game/w4c_acttrig.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_acttrig.rs.

use super::*;
use bolt_core::{W4cActtrigEffect, W4cActtrigWhen};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Whispering Snitch" => s(
            &["Whenever you surveil for the first time each turn, this creature deals 1 damage to each opponent and you gain 1 life."],
            |d, _| {
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::YouSurveilFirstTimeEachTurn),
                    vec![],
                    vec![damage(1, Recipient::EachOpponent), Effect::GainLife { who: Who::You, n: 1 }],
                );
            },
        ),
        "Thoughtbound Phantasm" => s(
            &[
                "Whenever you surveil, put a +1/+1 counter on this creature.",
                "As long as this creature has three or more +1/+1 counters on it, it can attack as though it didn't have defender.",
            ],
            |d, _| {
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::YouSurveil),
                    vec![],
                    vec![Effect::CountersSelf { n: 1 }],
                );
                d.lp_pb.w4c_acttrig.ignores_defender_with_counters = Some(3);
            },
        ),
        "River Song" => s(
            &[
                "Meet in Reverse \u{2014} You draw cards from the bottom of your library rather than the top.",
                "Spoilers \u{2014} Whenever an opponent scries, surveils, or searches their library, put a +1/+1 counter on River Song. Then River Song deals damage to that player equal to its power.",
            ],
            |d, _| {
                d.lp_pb.w4c_acttrig.draws_from_bottom = true;
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::OpponentScriesSurveilsOrSearches),
                    vec![],
                    vec![
                        Effect::CountersSelf { n: 1 },
                        Effect::LaneW4cActtrig(W4cActtrigEffect::PowerDamageToThatPlayer),
                    ],
                );
            },
        ),
        "Widespread Panic" => s(
            &["Whenever a spell or ability causes its controller to shuffle their library, that player puts a card from their hand on top of their library."],
            |d, _| {
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::ShufflesOwnLibrary),
                    vec![],
                    vec![Effect::LaneW4cActtrig(W4cActtrigEffect::ThatPlayerPutsHandCardOnTop)],
                );
            },
        ),
        "Brotherhood Scribe" => s(
            &[
                "Metalcraft \u{2014} {T}: You get {E} . Activate only if you control three or more artifacts.",
                "Whenever you get one or more {E} during your turn, creatures you control get +1/+1 until end of turn.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::Energy(1)]);
                d.activated[n].min_artifacts = 3;
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::YouGetEnergyOnYourTurn),
                    vec![],
                    vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }],
                );
            },
        ),
        "Watchful Radstag" => s(
            &["Evolve", "Whenever this creature evolves, create a token that's a copy of it."],
            |d, _| {
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::Evolve),
                    vec![],
                    vec![Effect::LaneW4cActtrig(W4cActtrigEffect::EvolveCounter)],
                );
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::Evolves),
                    vec![],
                    vec![Effect::LaneW4cActtrig(W4cActtrigEffect::CopySource)],
                );
            },
        ),
        "Glorybringer" => s(
            &["You may exert this creature as it attacks. When you do, it deals 4 damage to target non-Dragon creature an opponent controls."],
            |d, _| {
                // The offer to exert comes with the trigger (game/w4c_acttrig.rs).
                let prey = Filter { not_subtype: Some("Dragon"), ..OPP_CREATURE };
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::Exerted),
                    vec![prey],
                    vec![damage(4, Recipient::Target(0))],
                );
            },
        ),
        "Clockwork Droid" => s(
            &["You may exert this creature as it attacks. When you do, it can't be blocked this turn and you scry 1."],
            |d, _| {
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::Exerted),
                    vec![],
                    vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }, Effect::Scry { n: 1 }],
                );
            },
        ),
        "Mirko, Obsessive Theorist" => s(
            &[
                "Whenever you surveil, put a +1/+1 counter on Mirko.",
                "At the beginning of your end step, you may return target creature card with power less than Mirko's from your graveyard to the battlefield with a finality counter on it.",
            ],
            |d, _| {
                on(
                    d,
                    When::W4cActtrig(W4cActtrigWhen::YouSurveil),
                    vec![],
                    vec![Effect::CountersSelf { n: 1 }],
                );
                let lesser = Filter {
                    power_less_than_source: true,
                    ..graveyard_cards(true, Controller::You)
                };
                may(
                    d,
                    When::EndStep { your_turn_only: true },
                    vec![lesser],
                    vec![Effect::LaneW4cActtrig(W4cActtrigEffect::ReturnWithFinality(0))],
                );
            },
        ),
        _ => None,
    }
}

pub const W4_C_ACTTRIG_SCRIPTED: &[&str] = &[
    "Whispering Snitch",
    "Thoughtbound Phantasm",
    "River Song",
    "Widespread Panic",
    "Brotherhood Scribe",
    "Watchful Radstag",
    "Glorybringer",
    "Clockwork Droid",
    "Mirko, Obsessive Theorist",
];
