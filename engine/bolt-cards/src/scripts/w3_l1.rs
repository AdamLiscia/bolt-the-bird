//! Cards push 3, lane L1: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Archetype of Aggression (pg_grow_r9_pb).
        "Archetype of Imagination" => s(
            &[
                "Creatures you control have flying.",
                "Creatures your opponents control lose flying and can't have or gain flying.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::FLYING);
                d.lp_pb.g9_opp_lose = Keywords::FLYING;
            },
        ),
        // As Crystal Barricade's first ability.
        "Spirit of the Hearth" => s(&["You have hexproof."], |d, _| {
            d.player_hexproof = true;
        }),
        // As Khenra Charioteer.
        "Bloodcrusher of Khorne" => s(&["Devastating Charge — Other creatures you control have trample."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE)
        }),
        "Wistful Selkie" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        // As Brightclimb Pathway.
        "Branchloft Pathway" => s(&["{T}: Add {G}.", "Back: {T}: Add {W}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.modal_back = true;
            d.back.as_mut().expect("Boulderloft Pathway").mana = Some(ManaSource::of(&[Color::White]));
        }),
        // As Tolarian Winds, with retrace as Spitting Image's.
        "Decaying Time Loop" => s(&["Discard all the cards in your hand, then draw that many cards.", "Retrace"], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false })]);
            d.mana_ext.retrace = true;
        }),
        "Scute Mob" => s(
            &["At the beginning of your upkeep, if you control five or more lands, put four +1/+1 counters on this creature."],
            |d, _| {
                let up = When::Upkeep { your_turn_only: true };
                conditional(d, up, Condition::ControlLandsAtLeast(5), vec![], vec![Effect::CountersSelf { n: 4 }]);
            },
        ),
        // The return as Inspiration from Beyond's (a land, and optional: no rest rule).
        "Eccentric Farmer" => s(
            &["When this creature enters, mill three cards, then you may return a land card from your graveyard to your hand."],
            |d, _| {
                let back = Effect::ReturnFromGraveyard { pick: Pick::Land };
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, back]);
            },
        ),
        // The fight as Bushwhack's; the two fight slots can't overlap (yours, and one you don't control).
        "Ayula, Queen Among Bears" => s(
            &[
                "Whenever another Bear you control enters, choose one \u{2014}",
                "\u{2022} Put two +1/+1 counters on target Bear.",
                "\u{2022} Target Bear you control fights target creature you don't control.",
            ],
            |d, _| {
                let bear = Filter { subtype: Some("Bear"), ..CREATURE };
                let your_bear = Filter { subtype: Some("Bear"), ..YOUR_CREATURE };
                on_modal(
                    d,
                    When::AnotherYouControlEntersWithSubtype("Bear"),
                    None,
                    vec![
                        Ability::new(vec![bear], vec![Effect::Counters { slot: 0, n: 2 }]),
                        Ability::new(vec![your_bear, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W3_L1_SCRIPTED: &[&str] = &[
    "Archetype of Imagination",
    "Spirit of the Hearth",
    "Bloodcrusher of Khorne",
    "Wistful Selkie",
    "Branchloft Pathway",
    "Decaying Time Loop",
    "Scute Mob",
    "Eccentric Farmer",
    "Ayula, Queen Among Bears",
];
