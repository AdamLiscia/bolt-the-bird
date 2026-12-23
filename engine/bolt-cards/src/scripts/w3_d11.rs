//! Cards push 3, desktop lane D11: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d11.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPbEffect, LpPdSlot, LpUEffect, MpPcRole};

/// "target land": anyone's.
const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Spawning Bed" => s(
            &[
                "{T}: Add {C}.",
                "{6}, {T}, Sacrifice this land: Create three 1/1 colorless Eldrazi Scion creature tokens. They have \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                colorless(d);
                let n = activated(d, "{6}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Ageless Entity" => s(&["Whenever you gain life, put that many +1/+1 counters on this creature."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelfAmount]);
        }),
        "Meeting of Minds" => s(&["Convoke", "Draw two cards."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![draw(2)]);
        }),
        "Memorial to War" => s(
            &["This land enters tapped.", "{T}: Add {R}.", "{4}{R}, {T}, Sacrifice this land: Destroy target land."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let n = activated(d, "{4}{R}", true, vec![LAND], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Mind Flayer, an artifact instead.
        "Master Thief" => s(
            &["When this creature enters, gain control of target artifact for as long as you control this creature."],
            |d, _| on(d, When::Enters, vec![ARTIFACT], vec![Effect::GainControlWhileSource(0)]),
        ),
        // Power and toughness as Barrowgoyf's, myriad as Goldlust Triad's.
        "Polygoyf" => s(
            &[
                "Trample, myriad",
                "Polygoyf's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.mana_ext.myriad = 1;
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                d.gr_pd.pt_card_types_in_graveyards = true;
            },
        ),
        _ => None,
    }
}

pub const W3_D11_SCRIPTED: &[&str] = &[
    "Spawning Bed",
    "Ageless Entity",
    "Meeting of Minds",
    "Memorial to War",
    "Master Thief",
    "Polygoyf",
];
