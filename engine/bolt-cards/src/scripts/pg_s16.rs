//! Playgroup decks, Mac lane S round 16: the cards held from rounds 14 and 15 (The Mimeoplasm NL 49,
//! Galadriel NL 470). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_s16.rs. Engine pieces: bolt-core/src/game/s16.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::S16Effect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Faerie Artisans" => s(
            &[
                "Whenever a nontoken creature an opponent controls enters, create a token that's a copy of that creature except it's an artifact in addition to its other types. Then exile all other tokens created with this creature.",
            ],
            |d, _| {
                let it = Filter { triggering: true, nontoken: true, controller: Controller::Any, ..Filter::CREATURE };
                let copy = Effect::LaneS16(S16Effect::ArtifactCopyExileOthers(0));
                on(d, When::CreatureOpponentControlsEnters, vec![it], vec![copy]);
            },
        ),
        "Felidar Retreat" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, choose one \u{2014}",
                "\u{2022} Create a 2/2 white Cat Beast creature token.",
                "\u{2022} Put a +1/+1 counter on each creature you control. Those creatures gain vigilance until end of turn.",
            ],
            |d, t| {
                let cat = Effect::CreateToken { who: Who::You, def: t.cat_beast, n: 1 };
                let counters = vec![
                    Effect::CountersAll { who: Who::You, n: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE },
                ];
                on_modal(
                    d,
                    When::LandYouControlEnters,
                    None,
                    vec![Ability::new(vec![], vec![cat]), Ability::new(vec![], counters)],
                );
            },
        ),
        "Lae'zel, Vlaakith's Champion" => s(
            &[
                "If you would put one or more counters on a creature or planeswalker you control or on yourself, put that many plus one of each of those kinds of counters on that permanent or player instead.",
                "Choose a Background",
            ],
            |d, _| d.zones.your_counters_plus_one = true,
        ),
        "Nezahal, Primal Tide" => s(
            &[
                "This spell can't be countered.",
                "You have no maximum hand size.",
                "Whenever an opponent casts a noncreature spell, draw a card.",
                "Discard three cards: Exile Nezahal. Return it to the battlefield tapped under its owner's control at the beginning of the next end step.",
            ],
            |d, _| {
                d.uncounterable = true;
                d.no_max_hand_size = true;
                on(d, When::OpponentCastsNoncreature, vec![], vec![draw(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::LaneS16(S16Effect::ExileSelfReturnTappedAtEnd)]);
                d.activated[n].discard_cards = 3;
            },
        ),
        "Rally the Galadhrim" => s(
            &["Create a token that's a copy of target creature you control.", "Conspire"],
            |d, _| {
                let yours = Filter { controller: Controller::You, ..Filter::CREATURE };
                spell(d, vec![yours], vec![Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false }]);
                d.zones.conspire = true;
                on(d, When::YouCastThis, vec![], vec![Effect::LaneS16(S16Effect::CopyIfConspired)]);
            },
        ),
        "Titans' Nest" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "Exile a card from your graveyard: Add {C}. Spend this mana only to cast a spell that's one or more colors without {X} in its mana cost.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::LaneS16(S16Effect::AddColorlessForColoredSpells)]);
                d.activated[n].exile_graveyard_card = true;
            },
        ),
        _ => None,
    }
}

pub const PG_S16_SCRIPTED: &[&str] = &[
    "Faerie Artisans",
    "Felidar Retreat",
    "Lae'zel, Vlaakith's Champion",
    "Nezahal, Primal Tide",
    "Rally the Galadhrim",
    "Titans' Nest",
];
