//! Cards week 12-20, lane WB: the still-unsupported cards of four playgroup decks (Temur Roar,
//! Magda, World Shaper, Jurassic Park), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/week_wb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- World Shaper (Spr3adsh33t) ----
        // As Pernicious Deed's X sweep, the nonland form (planeswalkers and battles included).
        "Gaze of Granite" => s(
            &["Destroy each nonland permanent with mana value X or less."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![Effect::LaneLpPa(LpPaEffect::DestroyEachMvAtMostX {
                        nonland: true,
                    })],
                )
            },
        ),
        // ---- Magda (Time) ----
        // Maze's End's "Return this ... to its owner's hand" cost; no target and it adds mana, so it's
        // a mana ability (CR 605.1a) that resolves at once, only as a sorcery.
        "Grinning Ignus" => s(
            &["{R}, Return this creature to its owner's hand: Add {C}{C}{R}. Activate only as a sorcery."],
            |d, _| {
                let mana = vec![
                    Effect::AddColorless(2),
                    Effect::AddMana {
                        color: Color::Red,
                        n: 1,
                    },
                ];
                let n = activated(d, "{R}", false, vec![], mana);
                d.activated[n].sorcery = true;
                d.activated[n].lppb_return_self = true;
            },
        ),
        // As Fervor's haste and Sylvan Safekeeper's "Sacrifice a land" cost (the player picks the land).
        "Hammer of Purphoros" => s(
            &[
                "Creatures you control have haste.",
                "{2}{R}, {T}, Sacrifice a land: Create a 3/3 colorless Golem enchantment artifact creature token.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                let golem = Effect::CreateToken { who: Who::You, def: t.grown("golem_3_3_enchantment_artifact"), n: 1 };
                let n = activated(d, "{2}{R}", true, vec![], vec![golem]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        // Landfall on `When::LandYouControlEnters`; the dies trigger as pg_lp_a's "this or another Angel
        // you control dies" (Omnath's last known information deals the damage).
        "Omnath, Locus of Rage" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, create a 5/5 red and green Elemental creature token.",
                "Whenever Omnath or another Elemental you control dies, Omnath deals 3 damage to any target.",
            ],
            |d, t| {
                let elemental = Effect::CreateToken { who: Who::You, def: t.grown("elemental_5_5_red_green"), n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![elemental]);
                let when = When::ThisOrAnotherYouControlDiesWithSubtype("Elemental");
                on(d, when, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        // ---- Temur Roar (Adam) ----
        // Kicker and the intervening "if it was kicked" as Wanted lane C's kicker ETBs.
        "Verix Bladewing" => s(
            &[
                "Kicker {3}",
                "When Verix Bladewing enters, if it was kicked, create Karox Bladewing, a legendary 4/4 red Dragon creature token with flying.",
            ],
            |d, t| {
                d.kicker = ManaCost::parse("{3}");
                let karox = Effect::CreateToken { who: Who::You, def: t.grown("karox_bladewing"), n: 1 };
                conditional(d, When::Enters, Condition::Kicked, vec![], vec![karox]);
            },
        ),
        _ => None,
    }
}

pub const WEEK_WB_SCRIPTED: &[&str] = &[
    "Gaze of Granite",
    "Grinning Ignus",
    "Hammer of Purphoros",
    "Omnath, Locus of Rage",
    "Verix Bladewing",
];
