//! Playgroup deck, Mac lane HZ: the last four cards of Adam's Hazel (Hazel of the Rootbloom, NL
//! 3546). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_hz.rs. Engine pieces: bolt-core/src/game/lp_hz.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpHzEffect;

fn lane(e: LpHzEffect) -> Effect {
    Effect::LaneLpHz(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Valley Rotcaller" => s(
            &["Whenever this creature attacks, each opponent loses X life and you gain X life, where X is the number of other Squirrels, Bats, Lizards, and Rats you control."],
            |d, _| {
                // X counted as it resolves; a permanent with two of the types counts once.
                let drain = lane(LpHzEffect::OpponentsLoseYouGainPerOtherYourSubtypes(&["Squirrel", "Bat", "Lizard", "Rat"]));
                on(d, When::Attacks, vec![], vec![drain]);
            },
        ),
        "Thornvault Forager" => s(
            &[
                "{T}: Add {G}.",
                "{T}, Forage: Add two mana in any combination of colors.",
                "{3}{G}, {T}: Search your library for a Squirrel card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                // Two mana of any color, each spent as the player chooses (as Lotus Petal's). The
                // player names the Food or the three graveyard cards (`LpHzExt::forage_named`).
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor, Effect::AddManaAnyColor]);
                d.activated[n].forage = true;
                d.lp_hz.forage_named = true;
                activated(d, "{3}{G}", true, vec![], vec![search(SearchFor::Subtype("Squirrel"), SearchTo::Hand)]);
            },
        ),
        "Nuka-Cola Vending Machine" => s(
            &["{1}, {T}: Create a Food token.", "Whenever you sacrifice a Food, create a tapped Treasure token."],
            |d, t| {
                activated(d, "{1}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                on(d, When::YouSacrificeSubtype("Food"), vec![], vec![Effect::CreateTokensTapped { def: t.treasure, n: 1 }]);
            },
        ),
        "The Unbeatable Squirrel Girl" => s(
            &[
                "Do You Like Squirrels? \u{2014} Whenever The Unbeatable Squirrel Girl enters or attacks, create a 1/1 green Squirrel creature token.",
                "I LOVE Squirrels! \u{2014} {1}{G}{G}{G}: Create X 1/1 green Squirrel creature tokens, where X is the number of Squirrels you control.",
            ],
            |d, t| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.squirrel, n: 1 }]);
                }
                // X counted as it resolves: every Squirrel you control, her included.
                activated(d, "{1}{G}{G}{G}", false, vec![], vec![Effect::CreateTokensPerYouControl { def: t.squirrel, sub: "Squirrel" }]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_HZ_SCRIPTED: &[&str] = &[
    "Valley Rotcaller",
    "Thornvault Forager",
    "Nuka-Cola Vending Machine",
    "The Unbeatable Squirrel Girl",
];
