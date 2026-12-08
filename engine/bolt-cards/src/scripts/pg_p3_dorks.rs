//! Part 3, family "Mana dorks" (lane PB): creatures whose main job is a mana ability, across the
//! playgroup decks (~/bolt-handoff/merger/phase2/part3.json). Card text: assets/CMD_oracle.json.
//! Tests: tests/pg_p3_dorks.rs. Pure scripts on the engine's existing mana fields (CR 605: a
//! mana ability doesn't use the stack; the auto-payer taps these as sources).
#![allow(unused_imports)]

use super::*;

/// "{T}: Add one mana of any color."
fn any_color(d: &mut CardDef) {
    d.mana = Some(ManaSource::of(&Color::ALL));
}

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "{T}: Add" `n` mana of one fixed color.
fn fixed(d: &mut CardDef, color: Color, n: u8) {
    d.mana = Some(ManaSource::of(&[color]));
    if n > 1 {
        d.mana_amount = n;
    }
}

const ANY: &str = "{T}: Add one mana of any color.";

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- one fixed color ----
        "Iron Myr" => s(&["{T}: Add {R}."], |d, _| fixed(d, Color::Red, 1)),
        "Silver Myr" => s(&["{T}: Add {U}."], |d, _| fixed(d, Color::Blue, 1)),
        "Gold Myr" => s(&["{T}: Add {W}."], |d, _| fixed(d, Color::White, 1)),
        "Llanowar Dead" => s(&["{T}: Add {B}."], |d, _| fixed(d, Color::Black, 1)),
        "Wirewood Elf" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        "Goobbue Gardener" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        // Defender and deathtouch are keyword lines.
        "Vine Trellis" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        "Noxious Newt" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        "Fyndhorn Elder" => s(&["{T}: Add {G}{G}."], |d, _| fixed(d, Color::Green, 2)),
        "Greenweaver Druid" => s(&["{T}: Add {G}{G}."], |d, _| fixed(d, Color::Green, 2)),
        "Llanowar Tribe" => s(&["{T}: Add {G}{G}{G}."], |d, _| fixed(d, Color::Green, 3)),
        "Canopy Tactician" => s(
            &["Other Elves you control get +1/+1.", "{T}: Add {G}{G}{G}."],
            |d, _| {
                lord(d, "Elf");
                fixed(d, Color::Green, 3);
            },
        ),
        "Elvish Aberration" => s(&["{T}: Add {G}{G}{G}.", "Forestcycling {2}"], |d, _| {
            fixed(d, Color::Green, 3);
            // Landcycling (CR 702.29e): "{2}, Discard this card: Search your library for a Forest
            // card, reveal it, put it into your hand, then shuffle."
            let forest = SearchFor::LandTypes {
                types: land_types(&["Forest"]),
                basic: false,
            };
            let n = activated(d, "{2}", false, vec![], vec![search(forest, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Llanowar Visionary" => s(
            &["When this creature enters, draw a card.", "{T}: Add {G}."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                fixed(d, Color::Green, 1);
            },
        ),
        "Greenhouse Propagator" => s(
            &[
                "Whenever another creature you control enters, you gain 1 life.",
                "{T}: Add {G}.",
            ],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain]);
                fixed(d, Color::Green, 1);
            },
        ),
        // ---- colorless ----
        "Hedron Crawler" => s(&["{T}: Add {C}."], |d, _| colorless(d)),
        "Manakin" => s(&["{T}: Add {C}."], |d, _| colorless(d)),
        "Plague Myr" => s(&["Infect", "{T}: Add {C}."], |d, _| {
            d.infect = true; // CR 702.90
            colorless(d);
        }),
        // ---- a choice of colors ----
        "Urborg Elf" => s(&["{T}: Add {B}, {G}, or {U}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Green, Color::Blue]));
        }),
        "Maraleaf Pixie" => s(&["{T}: Add {G} or {U}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
        }),
        "Nightshade Dryad" => s(&["{T}: Add {C}.", ANY], |d, _| {
            // Two mana abilities, one mana either way: each mana it makes is {C} or any color.
            d.mana = Some(ManaSource {
                colors: [true; 5],
                colorless: true,
            });
        }),
        "Three Tree Rootweaver" => s(&[ANY], |d, _| any_color(d)),
        "Deathbloom Gardener" => s(&[ANY], |d, _| any_color(d)),
        "Leyline Prowler" => s(&[ANY], |d, _| any_color(d)),
        "Oasis Gardener" => s(&["When this creature enters, you gain 2 life.", ANY], |d, _| {
            on(
                d,
                When::Enters,
                vec![],
                vec![Effect::GainLife { who: Who::You, n: 2 }],
            );
            any_color(d);
        }),
        "Poison Dart Frog" => s(
            &[ANY, "{2}: This creature gains deathtouch until end of turn."],
            |d, _| {
                any_color(d);
                activated(
                    d,
                    "{2}",
                    false,
                    vec![],
                    vec![Effect::GrantSelf {
                        keywords: Keywords::DEATHTOUCH,
                    }],
                );
            },
        ),
        "Frog Butler" => s(
            &[ANY, "{2}: This creature gains reach until end of turn."],
            |d, _| {
                any_color(d);
                activated(
                    d,
                    "{2}",
                    false,
                    vec![],
                    vec![Effect::GrantSelf {
                        keywords: Keywords::REACH,
                    }],
                );
            },
        ),
        "Humble Naturalist" => s(
            &["{T}: Add one mana of any color. Spend this mana only to cast a creature spell."],
            |d, _| {
                any_color(d);
                d.mana_only_for_creatures = true;
            },
        ),
        // CR 106.7: the colors any land an opponent controls could produce (any number of seats).
        "Sylvok Explorer" => s(
            &["{T}: Add one mana of any color that a land an opponent controls could produce."],
            |d, _| d.mana_opponent_land_colors = true,
        ),
        "Quirion Explorer" => s(
            &["{T}: Add one mana of any color that a land an opponent controls could produce."],
            |d, _| d.mana_opponent_land_colors = true,
        ),
        "Joiner Adept" => s(
            &["Lands you control have \"{T}: Add one mana of any color.\""],
            |d, _| {
                d.mana_ext.lands_tap_any_color = true; // as Chromatic Lantern
            },
        ),
        _ => None,
    }
}

pub const PG_P3_DORKS_SCRIPTED: &[&str] = &[
    "Iron Myr",
    "Silver Myr",
    "Gold Myr",
    "Llanowar Dead",
    "Wirewood Elf",
    "Goobbue Gardener",
    "Vine Trellis",
    "Noxious Newt",
    "Fyndhorn Elder",
    "Greenweaver Druid",
    "Llanowar Tribe",
    "Canopy Tactician",
    "Elvish Aberration",
    "Llanowar Visionary",
    "Greenhouse Propagator",
    "Hedron Crawler",
    "Manakin",
    "Plague Myr",
    "Urborg Elf",
    "Maraleaf Pixie",
    "Nightshade Dryad",
    "Three Tree Rootweaver",
    "Deathbloom Gardener",
    "Leyline Prowler",
    "Oasis Gardener",
    "Poison Dart Frog",
    "Frog Butler",
    "Humble Naturalist",
    "Sylvok Explorer",
    "Quirion Explorer",
    "Joiner Adept",
];
