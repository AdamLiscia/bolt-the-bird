//! Wanted cards, lane C (Spr3adsh33t's World Shaper lands deck) for the CMD pool, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/wanted_c.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Wooded Foothills without the life, after "This land enters tapped." (no mana ability).
        "Mountain Valley" => s(
            &[
                "This land enters tapped.",
                "{T}, Sacrifice this land: Search your library for a Mountain or Forest card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let what = SearchFor::LandTypes {
                    types: land_types(&["Mountain", "Forest"]),
                    basic: false,
                };
                let n = activated(
                    d,
                    "",
                    true,
                    vec![],
                    vec![search(what, SearchTo::Battlefield { tapped: false })],
                );
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Rocky Tar Pit" => s(
            &[
                "This land enters tapped.",
                "{T}, Sacrifice this land: Search your library for a Swamp or Mountain card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let what = SearchFor::LandTypes {
                    types: land_types(&["Swamp", "Mountain"]),
                    basic: false,
                };
                let n = activated(
                    d,
                    "",
                    true,
                    vec![],
                    vec![search(what, SearchTo::Battlefield { tapped: false })],
                );
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Dredge on the card itself, as Life from the Loam (lane G, `Game::dredge_options`).
        "Dakmor Salvage" => s(&["This land enters tapped.", "{T}: Add {B}.", "Dredge 2"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Black]));
            d.zones.lpg_dredge = 2;
        }),
        // Reckless Impulse's exile-to-play with five, then Explore's extra land drop.
        "Escape to the Wilds" => s(
            &[
                "Exile the top five cards of your library. You may play cards exiled this way until the end of your next turn.",
                "You may play an additional land this turn.",
            ],
            |d, _| spell(d, vec![], vec![Effect::ExileTopToPlayAll(5), Effect::ExtraLandThisTurn]),
        ),
        // Grisly Salvage's reveal (taking one is optional), on entering, land cards only.
        "Satyr Wayfinder" => s(
            &["When this creature enters, reveal the top four cards of your library. You may put a land card from among them into your hand. Put the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::Land,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::Graveyard,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // Kicker as Tear Asunder; the kicked-only ETB as `Condition::Kicked` (an intervening "if",
        // CR 603.4); "a land card with a basic land type" is any of the five types, nonbasic
        // included. The sacrificed land is the player's pick (`ActivateWith`, Sylvan Safekeeper).
        "Sprouting Goblin" => s(
            &[
                "Kicker {G}",
                "When this creature enters, if it was kicked, search your library for a land card with a basic land type, reveal it, put it into your hand, then shuffle.",
                "{R}, {T}, Sacrifice a land: Draw a card.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{G}");
                let what = SearchFor::LandTypes {
                    types: land_types(&["Plains", "Island", "Swamp", "Mountain", "Forest"]),
                    basic: false,
                };
                conditional(d, When::Enters, Condition::Kicked, vec![], vec![search(what, SearchTo::Hand)]);
                let n = activated(d, "{R}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        // Reach comes from the oracle's keywords. The cast trigger as Ulamog, the Infinite Gyre;
        // the target as Acidic Slime's; the graveyard return as Jarad's (`from_graveyard`) with
        // Sylvan Safekeeper's land sacrifice.
        "World Breaker" => s(
            &[
                "Devoid",
                "When you cast this spell, exile target artifact, enchantment, or land.",
                "{2}{C}, Sacrifice a land: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                // Devoid: the card's colors are already none (CR 702.114a).
                d.colors = [false; 5];
                let f = Filter {
                    lands: true,
                    ..ARTIFACT_OR_ENCHANTMENT
                };
                on(d, When::CastThisSpell, vec![f], vec![Effect::Exile(0)]);
                let n = activated(d, "{2}{C}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sacrifice_land = true;
            },
        ),
        _ => None,
    }
}

pub const WANTED_C_SCRIPTED: &[&str] = &[
    "Mountain Valley",
    "Rocky Tar Pit",
    "Dakmor Salvage",
    "Escape to the Wilds",
    "Satyr Wayfinder",
    "Sprouting Goblin",
    "World Breaker",
];
