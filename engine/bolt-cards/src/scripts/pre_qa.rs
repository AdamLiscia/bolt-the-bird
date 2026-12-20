//! NL Commander precons, lane QA: the unsupported cards of Corrupting Influence (onc), Temur Roar
//! (tdc), World Shaper (eoc), Sultai Arisen (tdc) and Breed Lethality (c16), card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/pre_qa.rs.
#![allow(unused_imports)]

use super::*;

/// Outlast {cost} (CR 702.107): {cost}, {T}: put a +1/+1 counter on this creature, as a sorcery.
fn outlast(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, true, vec![], vec![Effect::CountersSelf { n: 1 }]);
    d.activated[n].sorcery = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Breed Lethality ----
        "Darksteel Ingot" => s(&["{T}: Add one mana of any color."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Abzan Falconer" => s(
            &[
                "Outlast {W}",
                "Each creature you control with a +1/+1 counter on it has flying.",
            ],
            |d, _| {
                outlast(d, "{W}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::FLYING);
            },
        ),
        "Tuskguard Captain" => s(
            &[
                "Outlast {G}",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                outlast(d, "{G}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        // ---- Corrupting Influence ----
        "Blight Mamba" => s(&["Infect", "{1}{G}: Regenerate this creature."], |d, _| {
            d.infect = true;
            activated(d, "{1}{G}", false, vec![], vec![Effect::RegenerateSelf]);
        }),
        "Ichorclaw Myr" => s(
            &[
                "Infect",
                "Whenever this creature becomes blocked, it gets +2/+2 until end of turn.",
            ],
            |d, _| {
                d.infect = true;
                on(
                    d,
                    When::BecomesBlocked,
                    vec![],
                    vec![Effect::PumpSelf {
                        power: 2,
                        toughness: 2,
                    }],
                );
            },
        ),
        "Venomous Brutalizer" => s(
            &[
                "Toxic 3",
                "When this creature enters, you may pay {1}{G}. If you do, proliferate.",
            ],
            |d, _| {
                d.toxic = 3;
                let cost = ManaCost::parse("{1}{G}").expect("a mana cost");
                on(
                    d,
                    When::Enters,
                    vec![],
                    vec![Effect::MayPay(cost), Effect::Proliferate],
                );
            },
        ),
        "Caress of Phyrexia" => s(
            &["Target player draws three cards, loses 3 life, and gets three poison counters."],
            |d, _| {
                let p = Who::TargetPlayer(0);
                spell(
                    d,
                    vec![Filter::PLAYER],
                    vec![
                        Effect::Draw { who: p, n: 3 },
                        Effect::LoseLife { who: p, n: 3 },
                        Effect::PoisonCounters { who: p, n: 3 },
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const PRE_QA_SCRIPTED: &[&str] = &[
    "Darksteel Ingot",
    "Abzan Falconer",
    "Tuskguard Captain",
    "Blight Mamba",
    "Ichorclaw Myr",
    "Venomous Brutalizer",
    "Caress of Phyrexia",
];
