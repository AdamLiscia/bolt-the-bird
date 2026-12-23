//! Cards push 3, lane L11: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l11.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, OneTypeMana, S13Effect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Grim Monolith's {C}{C}{C}; Station as Hearthhull's (pg_grow_r9_pb), with no creature
        // threshold (a Spacecraft with no P/T); the 20+ mana as Astral Cornucopia's one-type X
        // (Accomplished Alchemist's choice of color), gated as "Activate only if".
        "The Eternity Elevator" => s(
            &[
                "{T}: Add {C}{C}{C}.",
                "Station",
                "20+ | {T}: Add X mana of any one color, where X is the number of charge counters on The Eternity Elevator.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 3;
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                let add = Effect::LaneS13(S13Effect::AddOneType(OneTypeMana::PerKindCounter));
                let n = activated(d, "", true, vec![], vec![add]);
                d.activated[n].lpa_only_if = Some(Condition::SourceKindCountersAtLeast(20));
            },
        ),
        // As Raging Ravine (pg_d3); the entry as the fastlands' "N or fewer other lands", inverted.
        "Den of the Bugbear" => s(
            &[
                "If you control two or more other lands, this land enters tapped.",
                "{T}: Add {R}.",
                "{3}{R}: Until end of turn, this land becomes a 3/2 red Goblin creature with \"Whenever this creature attacks, create a 1/1 red Goblin creature token that's tapped and attacking.\" It's still a land.",
            ],
            |d, t| {
                d.enters_tapped_unless_at_most_lands = Some(1);
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 2,
                    subtypes: &["Goblin"],
                    keywords: Keywords::NONE,
                    colors: Some([false, false, false, true, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{3}{R}", false, vec![], vec![animate]);
                let goblin = Effect::CreateTokensTappedAndAttacking { def: t.grown("goblin_1_1_red"), n: 1 };
                conditional(d, When::Attacks, Condition::AnimatedByOwnAbility, vec![], vec![goblin]);
            },
        ),
        // Prepare as Studious First-Year; the attack re-prepare as Leech Collector's.
        "Emeritus of Abundance // Regrowth" => s(
            &[
                "This creature enters prepared.",
                "Whenever this creature attacks, if you control eight or more lands, this creature becomes prepared.",
            ],
            |d, _| {
                d.prepare.card = true;
                d.prepare.enters_prepared = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Regrowth".into(),
                    cost: ManaCost::parse("{1}{G}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]),
                });
                let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                conditional(d, When::Attacks, Condition::ControlLandsAtLeast(8), vec![], prepared);
            },
        ),
        "Molten Tributary" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
        }),
        "Curate" => s(&["Surveil 2.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(1)]);
        }),
        "Fervent Denial" => s(&["Counter target spell.", "Flashback {5}{U}{U}"], |d, _| {
            d.flashback = ManaCost::parse("{5}{U}{U}");
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
        }),
        "Lord of Change" => s(
            &["Flying, ward {3}", "Architect of Deception — When this creature enters, draw three cards."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{3}");
                on(d, When::Enters, vec![], vec![draw(3)]);
            },
        ),
        // As Takenuma's sacrifice-land ability, with Discover as Trumpeting Carnosaur's.
        "Hidden Cataract" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "{4}{U}, {T}, Sacrifice this land: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let n = activated(d, "{4}{U}", true, vec![], vec![Effect::Discover(4)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Inkwell Leviathan" => s(&[], |_, _| {}),
        // Myriad as Scurry of Squirrels' (`ManaExt::myriad`); menace from the keyword line.
        "Dalek Squadron" => s(&["Myriad"], |d, _| {
            d.mana_ext.myriad = 1;
        }),
        // As Julian Bashir's seek out.
        "Faerie Vandal" => s(&["Whenever you draw your second card each turn, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // As Spectral Flight.
        "Unflinching Courage" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2 and has trample and lifelink."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::TRAMPLE.with(Keywords::LIFELINK));
            },
        ),
        // As Thornbite Staff's granted ping (pg_lp_pa), with no mana in its cost.
        "Viridian Longbow" => s(
            &["Equipped creature has \"{T}: This creature deals 1 damage to any target.\"", "Equip {3}"],
            |d, _| {
                let ping = Effect::LaneLpPa(LpPaEffect::ExtraDealsDamageToSlot { slot: 0, n: 1 });
                let n = activated(d, "", false, vec![Filter::ANY], vec![ping]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
                equip(d, "{3}");
            },
        ),
        // Chocobo Camp's landfall Bird (`Tokens::bird_landfall`).
        "Chocobo Racetrack" => s(
            &["Landfall — Whenever a land you control enters, create a 2/2 green Bird creature token with \"Whenever a land you control enters, this token gets +1/+0 until end of turn.\""],
            |d, t| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bird_landfall, n: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const W3_L11_SCRIPTED: &[&str] = &[
    "The Eternity Elevator",
    "Den of the Bugbear",
    "Emeritus of Abundance // Regrowth",
    "Molten Tributary",
    "Curate",
    "Fervent Denial",
    "Lord of Change",
    "Hidden Cataract",
    "Inkwell Leviathan",
    "Dalek Squadron",
    "Faerie Vandal",
    "Unflinching Courage",
    "Viridian Longbow",
    "Chocobo Racetrack",
];
