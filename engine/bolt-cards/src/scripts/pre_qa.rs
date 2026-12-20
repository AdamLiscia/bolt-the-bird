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

/// Vivid lands, as week_wa's: enters tapped with two charge counters; {T}: its color; {T}, remove a
/// charge counter: any color.
fn vivid(d: &mut CardDef, c: Color) {
    d.enters_tapped = true;
    d.zones.enters_with_kind_counters = 2;
    d.mana = Some(ManaSource::of(&Color::ALL));
    d.mana_ext.colored_removes_kind_counter = true;
    d.gr_pd.charge_free_color = Some(c as u8);
}

fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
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
        "Vulturous Zombie" => s(
            &["Whenever a card is put into an opponent's graveyard from anywhere, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::CardToOpponentsGraveyard, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Ikra Shidiqi, the Usurper" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, you gain life equal to that creature's toughness.",
                "Partner",
            ],
            |d, _| {
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                on(d, When::YourCreatureDealsCombatDamageToPlayerIt, vec![it], vec![Effect::GainLifeSlotToughness(0)]);
                // "Partner" is deck building only (CR 702.124).
            },
        ),
        "Spitting Image" => s(&["Create a token that's a copy of target creature.", "Retrace"], |d, _| {
            let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
            spell(d, vec![CREATURE], vec![copy]);
            d.mana_ext.retrace = true;
        }),
        "Festercreep" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "{1}{B}, Remove a +1/+1 counter from this creature: All other creatures get -1/-1 until end of turn.",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                let shrink = Effect::PumpEachOtherCreature { power: -1, toughness: -1 };
                let n = activated(d, "{1}{B}", false, vec![], vec![shrink]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // Strive as Twinflame: one mode per number of targets (1 to 5), each {1}{G} more per extra.
        "Solidarity of Heroes" => s(
            &[
                "Strive \u{2014} This spell costs {1}{G} more to cast for each target beyond the first.",
                "Choose any number of target creatures. Double the number of +1/+1 counters on each of them.",
            ],
            |d, _| {
                d.modes = (1..=5u8)
                    .map(|k| Ability::new(vec![CREATURE; k as usize], (0..k).map(Effect::DoubleCounters).collect()))
                    .collect();
                d.mode_costs = ["{0}", "{1}{G}", "{2}{G}{G}", "{3}{G}{G}{G}", "{4}{G}{G}{G}{G}"]
                    .map(|c| ManaCost::parse(c).expect("cost"))
                    .to_vec();
            },
        ),
        // Storage counters are the land's own kind, as Crucible of the Spirit Dragon; X from 1 to
        // 10, one ability each, each {U} or {B} the player's choice when spent.
        "Dreadship Reef" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{1}, Remove X storage counters from this land: Add X mana in any combination of {U} and/or {B}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                for x in 1..=10usize {
                    let n = activated(d, "{1}", false, vec![], vec![Effect::AddManaEither(Color::Blue, Color::Black); x]);
                    d.activated[n].remove_kind_counters = x as i32;
                }
            },
        ),
        // ---- Round 3: lands ----
        "Vivid Crag" => s(
            &[
                "This land enters tapped with two charge counters on it.",
                "{T}: Add {R}.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| vivid(d, Color::Red),
        ),
        "Vivid Marsh" => s(
            &[
                "This land enters tapped with two charge counters on it.",
                "{T}: Add {B}.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| vivid(d, Color::Black),
        ),
        "Silverquill Campus" => s(&["This land enters tapped.", "{T}: Add {W} or {B}.", "{4}, {T}: Scry 1."], |d, _| {
            tapped_dual(d, Color::White, Color::Black);
            activated(d, "{4}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Woodland Stream" => s(&["This land enters tapped.", "{T}: Add {G} or {U}."], |d, _| {
            tapped_dual(d, Color::Green, Color::Blue);
        }),
        "Memorial to Genius" => s(
            &["This land enters tapped.", "{T}: Add {U}.", "{4}{U}, {T}, Sacrifice this land: Draw two cards."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let n = activated(d, "{4}{U}", true, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Mortuary Mire" => s(
            &[
                "This land enters tapped.",
                "When this land enters, you may put target creature card from your graveyard on top of your library.",
                "{T}: Add {B}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                may(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        "Shivan Gorge" => s(&["{T}: Add {C}.", "{2}{R}, {T}: Shivan Gorge deals 1 damage to each opponent."], |d, _| {
            colorless(d);
            activated(d, "{2}{R}", true, vec![], vec![damage(1, Recipient::EachOpponent)]);
        }),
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
    "Vulturous Zombie",
    "Ikra Shidiqi, the Usurper",
    "Spitting Image",
    "Festercreep",
    "Solidarity of Heroes",
    "Dreadship Reef",
    "Vivid Crag",
    "Vivid Marsh",
    "Silverquill Campus",
    "Woodland Stream",
    "Memorial to Genius",
    "Mortuary Mire",
    "Shivan Gorge",
];
