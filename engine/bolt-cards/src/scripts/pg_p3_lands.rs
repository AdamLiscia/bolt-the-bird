//! Part 3 land families (lane PD): check, slow, fast and conditional lands, then cycling lands and
//! triomes' cousins. Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_lands.rs.
//!
//! Basic land types come from the type line (`CardDef::subtypes`), so fetches and landcycling find
//! the typed duals; their "{T}: Add" is reminder text, so the script sets the mana.
#![allow(unused_imports)]

use super::*;

fn dual(d: &mut CardDef, a: Color, b: Color) {
    d.mana = Some(ManaSource::of(&[a, b]));
}

fn mono(d: &mut CardDef, a: Color) {
    d.mana = Some(ManaSource::of(&[a]));
}

/// "This land enters tapped unless you control two or more basic lands." (slow lands)
fn slow(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped_unless_basics = 2;
    dual(d, a, b);
}

/// "This land enters tapped unless you control two or fewer other lands." (fast lands)
fn fast(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped_unless_at_most_lands = Some(2);
    dual(d, a, b);
}

/// "This land enters tapped unless you control a planeswalker." (Annexes and Commons)
fn walker(d: &mut CardDef, a: Color, b: Color) {
    d.lp_pd.enters_tapped_unless_planeswalker = true;
    dual(d, a, b);
}

pub fn script(name: &str) -> Option<Script> {
    use Color::{Black as B, Blue as U, Green as G, Red as R, White as W};
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- slow lands ----
        "Radiant Summit" => s(
            &["This land enters tapped unless you control two or more basic lands."],
            |d, _| slow(d, R, W),
        ),
        "Sodden Verdure" => s(
            &["This land enters tapped unless you control two or more basic lands."],
            |d, _| slow(d, G, U),
        ),
        "Scorched Geyser" => s(
            &["This land enters tapped unless you control two or more basic lands."],
            |d, _| slow(d, U, R),
        ),
        "Eclipsed Steppe" => s(
            &["This land enters tapped unless you control two or more basic lands."],
            |d, _| slow(d, W, B),
        ),
        // ---- fast lands ----
        "Blackcleave Cliffs" => s(
            &[
                "This land enters tapped unless you control two or fewer other lands.",
                "{T}: Add {B} or {R}.",
            ],
            |d, _| fast(d, B, R),
        ),
        "Blooming Marsh" => s(
            &[
                "This land enters tapped unless you control two or fewer other lands.",
                "{T}: Add {B} or {G}.",
            ],
            |d, _| fast(d, B, G),
        ),
        "Concealed Courtyard" => s(
            &[
                "This land enters tapped unless you control two or fewer other lands.",
                "{T}: Add {W} or {B}.",
            ],
            |d, _| fast(d, W, B),
        ),
        // ---- planeswalker lands ----
        "Vigorbloom Annex" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {G} or {W}.",
            ],
            |d, _| walker(d, G, W),
        ),
        "Transformative Commons" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {G} or {U}.",
            ],
            |d, _| walker(d, G, U),
        ),
        "Theorix Annex" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {U} or {B}.",
            ],
            |d, _| walker(d, U, B),
        ),
        "Meticulous Commons" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {W} or {B}.",
            ],
            |d, _| walker(d, W, B),
        ),
        "Konstrari Annex" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {R} or {G}.",
            ],
            |d, _| walker(d, R, G),
        ),
        "Innovative Commons" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {U} or {R}.",
            ],
            |d, _| walker(d, U, R),
        ),
        "Formidable Commons" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {B} or {G}.",
            ],
            |d, _| walker(d, B, G),
        ),
        "Fatehold Annex" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {W} or {U}.",
            ],
            |d, _| walker(d, W, U),
        ),
        "Dedicated Commons" => s(
            &[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {R} or {W}.",
            ],
            |d, _| walker(d, R, W),
        ),
        // ---- conditional lands with an ability ----
        "Castle Vantress" => s(
            &[
                "This land enters tapped unless you control an Island.",
                "{T}: Add {U}.",
                "{2}{U}{U}, {T}: Scry 2.",
            ],
            |d, _| {
                d.enters_tapped_unless = Some(["Island", "Island"]);
                mono(d, U);
                activated(d, "{2}{U}{U}", true, vec![], vec![Effect::Scry { n: 2 }]);
            },
        ),
        "Castle Embereth" => s(
            &[
                "This land enters tapped unless you control a Mountain.",
                "{T}: Add {R}.",
                "{1}{R}{R}, {T}: Creatures you control get +1/+0 until end of turn.",
            ],
            |d, _| {
                d.enters_tapped_unless = Some(["Mountain", "Mountain"]);
                mono(d, R);
                let pump = Effect::PumpAll {
                    who: Who::You,
                    power: 1,
                    toughness: 0,
                };
                activated(d, "{1}{R}{R}", true, vec![], vec![pump]);
            },
        ),
        "Agna Qel'a" => s(
            &[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {U}.",
                "{2}{U}, {T}: Draw a card, then discard a card.",
            ],
            |d, _| {
                d.enters_tapped_unless_basics = 1;
                mono(d, U);
                activated(d, "{2}{U}", true, vec![], vec![draw(1), discard(1)]);
            },
        ),
        "Abandoned Air Temple" => s(
            &[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {W}.",
                "{3}{W}, {T}: Put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                d.enters_tapped_unless_basics = 1;
                mono(d, W);
                activated(
                    d,
                    "{3}{W}",
                    true,
                    vec![],
                    vec![Effect::CountersAll { who: Who::You, n: 1 }],
                );
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_P3_LANDS_SCRIPTED: &[&str] = &[
    "Radiant Summit",
    "Sodden Verdure",
    "Scorched Geyser",
    "Eclipsed Steppe",
    "Blackcleave Cliffs",
    "Blooming Marsh",
    "Concealed Courtyard",
    "Vigorbloom Annex",
    "Transformative Commons",
    "Theorix Annex",
    "Meticulous Commons",
    "Konstrari Annex",
    "Innovative Commons",
    "Formidable Commons",
    "Fatehold Annex",
    "Dedicated Commons",
    "Castle Vantress",
    "Castle Embereth",
    "Agna Qel'a",
    "Abandoned Air Temple",
];
