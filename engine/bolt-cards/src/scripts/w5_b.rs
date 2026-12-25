//! Cards push 5, lane B: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_b.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Sidisi, Brood Tyrant" => s(
            &[
                "Whenever Sidisi enters or attacks, mill three cards.",
                "Whenever one or more creature cards are put into your graveyard from your library, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                on(d, When::CreatureCardsMilledToYourGraveyard, vec![], vec![zombie]);
            },
        ),
        "Caustic Caterpillar" => s(&["{1}{G}, Sacrifice this creature: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "{1}{G}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // "Partner" is deck building only (CR 702.124).
        "Tormod, the Desecrator" => s(
            &["Whenever one or more cards leave your graveyard, create a tapped 2/2 black Zombie creature token.", "Partner"],
            |d, t| {
                let zombie = Effect::CreateTokensTapped { def: t.zombie, n: 1 };
                on(d, When::CardsLeaveYourGraveyard, vec![], vec![zombie]);
            },
        ),
        "Geralf's Messenger" => s(
            &["This creature enters tapped.", "When this creature enters, target opponent loses 2 life."],
            |d, _| {
                d.enters_tapped = true;
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opponent], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        "Piranha Marsh" => s(
            &["This land enters tapped.", "When this land enters, target player loses 1 life.", "{T}: Add {B}."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }]);
            },
        ),
        "Petrified Field" => s(
            &["{T}: Add {C}.", "{T}, Sacrifice this land: Return target land card from your graveyard to your hand."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let land_card = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "", true, vec![land_card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Dark Prophecy" => s(&["Whenever a creature you control dies, you draw a card and you lose 1 life."], |d, _| {
            on(d, When::CreatureYouControlDies, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        // "a land enters": a land you control, and a land an opponent controls.
        "Lifegift" => s(&["Whenever a land enters, you may gain 1 life."], |d, _| {
            for when in [When::LandYouControlEnters, When::LandOpponentControlsEnters] {
                may(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        _ => None,
    }
}

pub const W5_B_SCRIPTED: &[&str] = &[
    "Sidisi, Brood Tyrant",
    "Caustic Caterpillar",
    "Tormod, the Desecrator",
    "Geralf's Messenger",
    "Piranha Marsh",
    "Petrified Field",
    "Dark Prophecy",
    "Lifegift",
];
