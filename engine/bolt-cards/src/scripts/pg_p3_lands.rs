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

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand (CR 702.29).
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "This land enters tapped." / its mana / "Cycling {cost}".
fn cycler(d: &mut CardDef, colors: &[Color], cost: &str) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(colors));
    cycling(d, cost);
}

/// A Landscape: "{T}: Add {C}." / "{T}, Sacrifice this land: Search your library for a basic
/// [A], [B], or [C] card, put it onto the battlefield tapped, then shuffle." / "Cycling {cost}".
/// `types`, WUBRG order as `SearchFor::LandTypes` (Plains, Island, Swamp, Mountain, Forest).
fn landscape(d: &mut CardDef, types: [bool; 5], cost: &str) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
    let what = SearchFor::LandTypes { types, basic: true };
    let n = activated(
        d,
        "",
        true,
        vec![],
        vec![search(what, SearchTo::Battlefield { tapped: true })],
    );
    d.activated[n].sacrifice_self = true;
    cycling(d, cost);
}

pub fn script(name: &str) -> Option<Script> {
    use Color::{Black as B, Blue as U, Green as G, Red as R, White as W};
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- slow lands ----
        "Radiant Summit" => s(&[
                "This land enters tapped unless you control two or more basic lands.",
            ], |d, _| slow(d, R, W)),
        "Sodden Verdure" => s(&[
                "This land enters tapped unless you control two or more basic lands.",
            ], |d, _| slow(d, G, U)),
        "Scorched Geyser" => s(&[
                "This land enters tapped unless you control two or more basic lands.",
            ], |d, _| slow(d, U, R)),
        "Eclipsed Steppe" => s(&[
                "This land enters tapped unless you control two or more basic lands.",
            ], |d, _| slow(d, W, B)),
        // ---- fast lands ----
        "Blackcleave Cliffs" => s(&[
                "This land enters tapped unless you control two or fewer other lands.",
                "{T}: Add {B} or {R}.",
            ], |d, _| fast(d, B, R)),
        "Blooming Marsh" => s(&[
                "This land enters tapped unless you control two or fewer other lands.",
                "{T}: Add {B} or {G}.",
            ], |d, _| fast(d, B, G)),
        "Concealed Courtyard" => s(&[
                "This land enters tapped unless you control two or fewer other lands.",
                "{T}: Add {W} or {B}.",
            ], |d, _| fast(d, W, B)),
        // ---- planeswalker lands ----
        "Vigorbloom Annex" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {G} or {W}.",
            ], |d, _| walker(d, G, W)),
        "Transformative Commons" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {G} or {U}.",
            ], |d, _| walker(d, G, U)),
        "Theorix Annex" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {U} or {B}.",
            ], |d, _| walker(d, U, B)),
        "Meticulous Commons" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {W} or {B}.",
            ], |d, _| walker(d, W, B)),
        "Konstrari Annex" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {R} or {G}.",
            ], |d, _| walker(d, R, G)),
        "Innovative Commons" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {U} or {R}.",
            ], |d, _| walker(d, U, R)),
        "Formidable Commons" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {B} or {G}.",
            ], |d, _| walker(d, B, G)),
        "Fatehold Annex" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {W} or {U}.",
            ], |d, _| walker(d, W, U)),
        "Dedicated Commons" => s(&[
                "This land enters tapped unless you control a planeswalker.",
                "{T}: Add {R} or {W}.",
            ], |d, _| walker(d, R, W)),
        // ---- conditional lands with an ability ----
        "Castle Vantress" => s(&[
                "This land enters tapped unless you control an Island.",
                "{T}: Add {U}.",
                "{2}{U}{U}, {T}: Scry 2.",
            ], |d, _| {
            d.enters_tapped_unless = Some(["Island", "Island"]);
            mono(d, U);
            activated(d, "{2}{U}{U}", true, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        "Castle Embereth" => s(&[
                "This land enters tapped unless you control a Mountain.",
                "{T}: Add {R}.",
                "{1}{R}{R}, {T}: Creatures you control get +1/+0 until end of turn.",
            ], |d, _| {
            d.enters_tapped_unless = Some(["Mountain", "Mountain"]);
            mono(d, R);
            let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
            activated(d, "{1}{R}{R}", true, vec![], vec![pump]);
        }),
        "Agna Qel'a" => s(&[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {U}.",
                "{2}{U}, {T}: Draw a card, then discard a card.",
            ], |d, _| {
            d.enters_tapped_unless_basics = 1;
            mono(d, U);
            activated(d, "{2}{U}", true, vec![], vec![draw(1), discard(1)]);
        }),
        "Abandoned Air Temple" => s(&[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {W}.",
                "{3}{W}, {T}: Put a +1/+1 counter on each creature you control.",
            ], |d, _| {
            d.enters_tapped_unless_basics = 1;
            mono(d, W);
            activated(d, "{3}{W}", true, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
        }),
        // ---- cycling lands ----
        "Canyon Slough" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[B, R], "{2}")),
        "Fetid Pools" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[U, B], "{2}")),
        "Irrigated Farmland" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[W, U], "{2}")),
        "Festering Thicket" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[B, G], "{2}")),
        "Rain-Slicked Copse" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[G, U], "{2}")),
        "Coastal Peak" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[U, R], "{2}")),
        "Glittering Massif" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[R, W], "{2}")),
        "Umbral Expanse" => s(&[
                "This land enters tapped.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[W, B], "{2}")),
        "Secluded Steppe" => s(&[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "Cycling {W}",
            ], |d, _| cycler(d, &[W], "{W}")),
        "Lonely Sandbar" => s(&[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "Cycling {U}",
            ], |d, _| cycler(d, &[U], "{U}")),
        "Smoldering Crater" => s(&[
                "This land enters tapped.",
                "{T}: Add {R}.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[R], "{2}")),
        "Polluted Mire" => s(&[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[B], "{2}")),
        "Drifting Meadow" => s(&[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[W], "{2}")),
        "Slippery Karst" => s(&[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[G], "{2}")),
        "Remote Isle" => s(&[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "Cycling {2}",
            ], |d, _| cycler(d, &[U], "{2}")),
        "Desert of the Mindful" => s(&[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "Cycling {1}{U}",
            ], |d, _| cycler(d, &[U], "{1}{U}")),
        "Desert of the Glorified" => s(&[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "Cycling {1}{B}",
            ], |d, _| cycler(d, &[B], "{1}{B}")),
        "Desert of the True" => s(&[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "Cycling {1}{W}",
            ], |d, _| cycler(d, &[W], "{1}{W}")),
        "Desert of the Fervent" => s(&[
                "This land enters tapped.",
                "{T}: Add {R}.",
                "Cycling {1}{R}",
            ], |d, _| cycler(d, &[R], "{1}{R}")),
        "Desert of the Indomitable" => s(&[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "Cycling {1}{G}",
            ], |d, _| cycler(d, &[G], "{1}{G}")),
        "Night Market" => s(&[
                "This land enters tapped. As it enters, choose a color.",
                "{T}: Add one mana of the chosen color.",
                "Cycling {3}",
            ], |d, _| {
            d.enters_tapped = true;
            d.choose_color = true;
            d.mana_of_chosen_color = true;
            cycling(d, "{3}");
        }),
        // ---- Landscapes (Plains, Island, Swamp, Mountain, Forest) ----
        "Foreboding Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Swamp, Forest, or Island card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {B}{G}{U}",
            ], |d, _| landscape(d, [false, true, true, false, true], "{B}{G}{U}")),
        "Twisted Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Swamp, Mountain, or Forest card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {B}{R}{G}",
            ], |d, _| landscape(d, [false, false, true, true, true], "{B}{R}{G}")),
        "Perilous Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Island, Mountain, or Plains card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {U}{R}{W}",
            ], |d, _| landscape(d, [true, true, false, true, false], "{U}{R}{W}")),
        "Tranquil Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Forest, Plains, or Island card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {G}{W}{U}",
            ], |d, _| landscape(d, [true, true, false, false, true], "{G}{W}{U}")),
        "Shattered Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Mountain, Plains, or Swamp card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {R}{W}{B}",
            ], |d, _| landscape(d, [true, false, true, true, false], "{R}{W}{B}")),
        "Deceptive Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Plains, Swamp, or Forest card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {W}{B}{G}",
            ], |d, _| landscape(d, [true, false, true, false, true], "{W}{B}{G}")),
        "Contaminated Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Plains, Island, or Swamp card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {W}{U}{B}",
            ], |d, _| landscape(d, [true, true, true, false, false], "{W}{U}{B}")),
        "Bountiful Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Forest, Island, or Mountain card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {G}{U}{R}",
            ], |d, _| landscape(d, [false, true, false, true, true], "{G}{U}{R}")),
        "Seething Landscape" => s(&[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Island, Swamp, or Mountain card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {U}{B}{R}",
            ], |d, _| landscape(d, [false, true, true, true, false], "{U}{B}{R}")),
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
    "Canyon Slough",
    "Fetid Pools",
    "Irrigated Farmland",
    "Festering Thicket",
    "Rain-Slicked Copse",
    "Coastal Peak",
    "Glittering Massif",
    "Umbral Expanse",
    "Secluded Steppe",
    "Lonely Sandbar",
    "Smoldering Crater",
    "Polluted Mire",
    "Drifting Meadow",
    "Slippery Karst",
    "Remote Isle",
    "Desert of the Mindful",
    "Desert of the Glorified",
    "Desert of the True",
    "Desert of the Fervent",
    "Desert of the Indomitable",
    "Night Market",
    "Foreboding Landscape",
    "Twisted Landscape",
    "Perilous Landscape",
    "Tranquil Landscape",
    "Shattered Landscape",
    "Deceptive Landscape",
    "Contaminated Landscape",
    "Bountiful Landscape",
    "Seething Landscape",
];
