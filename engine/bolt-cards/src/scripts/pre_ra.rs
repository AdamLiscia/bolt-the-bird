//! NL Commander precons, lane RA: the unsupported cards of Quantum Quandrix (c21), Mind Flayarrrs
//! (clb), Arcane Wizardry (c17), Devour for Power (cmd), Guided By Nature (c14), Heavenly Inferno
//! (cmd), Counterpunch (cmd) and Elven Empire (khc), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pre_ra.rs.
#![allow(unused_imports)]

use super::*;

/// As pg_grow_r6_pc's: an instant or sorcery card in your graveyard.
const GRAVEYARD_INSTANT_OR_SORCERY: Filter = Filter {
    instant_or_sorcery: true,
    ..graveyard_cards(false, Controller::You)
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ETB removal, as Cavalier of Night's "destroy target creature an opponent controls".
        "Ravenous Chupacabra" => s(
            &["When this creature enters, destroy target creature an opponent controls."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Destroy(0)]),
        ),
        // As Archaeomancer.
        "Izzet Chronarch" => s(
            &["When this creature enters, return target instant or sorcery card from your graveyard to your hand."],
            |d, _| on(d, When::Enters, vec![GRAVEYARD_INSTANT_OR_SORCERY], vec![Effect::Bounce(0)]),
        ),
        // As Spirited Companion.
        "Merchant of Secrets" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)])
        }),
        // As pre_qa's changeling Gravedigger line.
        "Gravedigger" => s(
            &["When this creature enters, you may return target creature card from your graveyard to your hand."],
            |d, _| may(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]),
        ),
        // Hexproof is a keyword line; regeneration as Blight Mamba's.
        "Troll Ascetic" => s(&["{1}{G}: Regenerate this creature."], |d, _| {
            activated(d, "{1}{G}", false, vec![], vec![Effect::RegenerateSelf]);
        }),
        // As Soul Warden: "another creature" is any player's.
        "Essence Warden" => s(&["Whenever another creature enters, you gain 1 life."], |d, _| {
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                on(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        // As Sky Diamond.
        "Moss Diamond" => s(&["This artifact enters tapped.", "{T}: Add {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green]));
        }),
        // As Phyrexian Ghoul.
        "Nantuko Husk" => s(&["Sacrifice a creature: This creature gets +2/+2 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        // As Morcant's Loyalist's second line.
        "Elderfang Ritualist" => s(
            &["When this creature dies, return another target Elf card from your graveyard to your hand."],
            |d, _| {
                let elf = Filter { subtype: Some("Elf"), other: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Dies, vec![elf], vec![Effect::Bounce(0)]);
            },
        ),
        "Foul Orchard" => s(&["This land enters tapped.", "{T}: Add {B} or {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
        }),
        // As Evolution Witness's return.
        "Golgari Findbroker" => s(
            &["When this creature enters, return target permanent card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        _ => None,
    }
}

pub const PRE_RA_SCRIPTED: &[&str] = &[
    "Ravenous Chupacabra",
    "Izzet Chronarch",
    "Merchant of Secrets",
    "Gravedigger",
    "Troll Ascetic",
    "Essence Warden",
    "Moss Diamond",
    "Nantuko Husk",
    "Elderfang Ritualist",
    "Foul Orchard",
    "Golgari Findbroker",
];
