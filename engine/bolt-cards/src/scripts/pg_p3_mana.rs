//! Lane PB: mana-shaped parks (parked_mechanics.md): restricted multi-mana and spend-restricted
//! sources (CR 106.6), "when you spend this mana" triggers. Engine pieces in game/lp_pb.rs; tests
//! in tests/pg_p3_mana.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::card::{LpPbManaUse, LpPbSpend};
use bolt_core::LpPbEffect;

const ANY: ManaSource = ManaSource {
    colors: [true; 5],
    colorless: false,
};
const G: ManaSource = ManaSource {
    colors: [false, false, false, false, true],
    colorless: false,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Vedalken Engineer" => s(
            &["{T}: Add two mana of any one color. Spend this mana only to cast artifact spells or activate abilities of artifacts."],
            |d, _| {
                // As Gilded Lotus: two entries of any color (the engine's "any one color").
                d.mana = Some(ANY);
                d.mana_amount = 2;
                d.lp_pb.mana_only_for = Some(LpPbManaUse::ArtifactSpellsOrAbilities);
            },
        ),
        "Nardole, Resourceful Cyborg" => s(
            &[
                "{T}: Add {U} for each counter on Nardole. Spend this mana only to cast noncreature spells.",
                "Doctor's companion",
            ],
            |d, _| {
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                d.lp_pb.mana_per_counter = true;
                d.lp_pb.mana_only_for = Some(LpPbManaUse::NoncreatureSpells);
            },
        ),
        "Overgrown Zealot" => s(
            &[
                "{T}: Add one mana of any color.",
                "{T}: Add two mana of any one color. Spend this mana only to turn permanents face up.",
            ],
            |d, _| {
                d.mana = Some(ANY);
                d.lp_pb.face_up_extra_any = true; // the second ability (game/lp_pb.rs)
            },
        ),
        "Nexos" => s(
            &["Strategic Coordinator — Basic lands you control have \"{T}: Add {C}{C}. Spend this mana only on costs that contain {X}.\""],
            |d, _| d.lp_pb.basics_cc_for_x = true,
        ),
        "Primal Beyond" => s(
            &[
                "As this land enters, you may reveal an Elemental card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast an Elemental spell or activate an ability of an Elemental.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Elemental", "Elemental"]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.any_color_for_subtype = Some("Elemental");
            },
        ),
        "Scaled Nurturer" => s(
            &["{T}: Add {G}. When you spend this mana to cast a Dragon creature spell, you gain 2 life."],
            |d, _| {
                d.mana = Some(G);
                d.lp_pb.spend_trigger = Some(LpPbSpend::DragonCreatureSpell);
                on(d, When::LpPbManaSpent, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Gilanra, Caller of Wirewood" => s(
            &["{T}: Add {G}. When you spend this mana to cast a spell with mana value 6 or greater, draw a card.", "Partner"],
            |d, _| {
                d.mana = Some(G);
                d.lp_pb.spend_trigger = Some(LpPbSpend::SpellMvAtLeast(6));
                on(d, When::LpPbManaSpent, vec![], vec![draw(1)]);
            },
        ),
        "Chocobo Camp" => s(
            &[
                "This land enters tapped unless you control a legendary creature.",
                "{T}: Add {G}. When you next cast a Bird creature spell this turn, it enters with an additional +1/+1 counter on it.",
                "{2}{G}{G}, {T}: Create a 2/2 green Bird creature token with \"Whenever a land you control enters, this token gets +1/+0 until end of turn.\"",
            ],
            |d, t| {
                d.mana_ext.enters_tapped_unless_legendary_creature = true;
                d.mana = Some(G);
                d.lp_pb.next_bird_counter = true;
                activated(d, "{2}{G}{G}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bird_landfall, n: 1 }]);
            },
        ),
        "Splinter's Technique" => s(
            &["Sneak {1}{B}", "Search your library for a card, put that card into your hand, then shuffle."],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{1}{B}");
                spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
            },
        ),
        "New Generation's Technique" => s(
            &[
                "Sneak {2}{G}",
                "Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{2}{G}");
                let two = Effect::Search {
                    what: SearchFor::BasicLand,
                    to: SearchTo::Battlefield { tapped: true },
                    n: 2,
                    kicked_n: None,
                };
                spell(d, vec![], vec![two]);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_MANA_SCRIPTED: &[&str] = &[
    "Vedalken Engineer",
    "Nardole, Resourceful Cyborg",
    "Overgrown Zealot",
    "Primal Beyond",
    "Scaled Nurturer",
    "Gilanra, Caller of Wirewood",
    "Chocobo Camp",
];
