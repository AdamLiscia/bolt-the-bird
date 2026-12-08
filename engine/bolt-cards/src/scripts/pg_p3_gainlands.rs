//! Part 3, family "Gain lands" (lane PB): the enters-tapped dual lands that gain 1 life
//! (~/bolt-handoff/merger/phase2/part3.json). Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_p3_gainlands.rs. Pure scripts on `gain_land` (as Jungle Hollow).
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Akoum Refuge" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {B} or {R}."], |d, _| {
            gain_land(d, Color::Black, Color::Red)
        }),
        "Jwar Isle Refuge" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {U} or {B}."], |d, _| {
            gain_land(d, Color::Blue, Color::Black)
        }),
        "Sejiri Refuge" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {U}."], |d, _| {
            gain_land(d, Color::White, Color::Blue)
        }),
        "Kazandu Refuge" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {R} or {G}."], |d, _| {
            gain_land(d, Color::Red, Color::Green)
        }),
        "Graypelt Refuge" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {W}."], |d, _| {
            gain_land(d, Color::Green, Color::White)
        }),
        "Illegitimate Business" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {B} or {G}."], |d, _| {
            gain_land(d, Color::Black, Color::Green)
        }),
        "TCRI Building" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {U} or {R}."], |d, _| {
            gain_land(d, Color::Blue, Color::Red)
        }),
        "Mutant Town" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {U}."], |d, _| {
            gain_land(d, Color::Green, Color::Blue)
        }),
        "Hell's Kitchen" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {B} or {R}."], |d, _| {
            gain_land(d, Color::Black, Color::Red)
        }),
        "Foot Headquarters" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {B}."], |d, _| {
            gain_land(d, Color::White, Color::Black)
        }),
        "Fisk Tower" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {B}."], |d, _| {
            gain_land(d, Color::White, Color::Black)
        }),
        "Vulcan" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {U}."], |d, _| {
            gain_land(d, Color::White, Color::Blue)
        }),
        "Subterranean Cavern" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {B} or {G}."], |d, _| {
            gain_land(d, Color::Black, Color::Green)
        }),
        "Stark Industries" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {U} or {R}."], |d, _| {
            gain_land(d, Color::Blue, Color::Red)
        }),
        "Risa" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {W}."], |d, _| {
            gain_land(d, Color::Green, Color::White)
        }),
        "Pym Technologies" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {U}."], |d, _| {
            gain_land(d, Color::Green, Color::Blue)
        }),
        "Earth, Sector 001" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {U}."], |d, _| {
            gain_land(d, Color::Green, Color::Blue)
        }),
        "Avengers Hangar" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {U}."], |d, _| {
            gain_land(d, Color::White, Color::Blue)
        }),
        "Crypt of the Eternals" => s(
            &[
                "When this land enters, you gain 1 life.",
                "{T}: Add {C}.",
                "{1}, {T}: Add {U}, {B}, or {R}.",
            ],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![],
                    vec![Effect::GainLife { who: Who::You, n: 1 }],
                );
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                // "{1}, {T}: Add {U}, {B}, or {R}.": one ability per color, each a mana ability.
                for color in [Color::Blue, Color::Black, Color::Red] {
                    activated(d, "{1}", true, vec![], vec![Effect::AddMana { color, n: 1 }]);
                }
            },
        ),
        "Glimmerpost" => s(
            &[
                "When this land enters, you gain 1 life for each Locus on the battlefield.",
                "{T}: Add {C}.",
            ],
            |d, _| {
                let gain = Effect::LaneLpPb(bolt_core::LpPbEffect::GainLifePerSubtypeOnBattlefield("Locus"));
                on(d, When::Enters, vec![], vec![gain]);
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
            },
        ),
        _ => None,
    }
}

pub const PG_P3_GAINLANDS_SCRIPTED: &[&str] = &[
    "Akoum Refuge",
    "Jwar Isle Refuge",
    "Sejiri Refuge",
    "Kazandu Refuge",
    "Graypelt Refuge",
    "Illegitimate Business",
    "TCRI Building",
    "Mutant Town",
    "Hell's Kitchen",
    "Foot Headquarters",
    "Fisk Tower",
    "Vulcan",
    "Subterranean Cavern",
    "Stark Industries",
    "Risa",
    "Pym Technologies",
    "Earth, Sector 001",
    "Avengers Hangar",
    "Crypt of the Eternals",
    "Glimmerpost",
];
