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

/// As week_wa's: an enchantment.
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// As week_wa's Vow of Torment: Enchant creature, +2/+2 or +3/+3, a keyword, can't attack you or
/// your planeswalkers.
fn vow(d: &mut CardDef, n: i32, keyword: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, n, n, keyword);
    d.lp_o.enchanted_cant_attack_you = true;
}

/// As week_wa's Dwarven Ruins: enters tapped, {T}: `color`, {T}, sacrifice: two `color`.
fn sac_land(d: &mut CardDef, color: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[color]));
    let n = activated(d, "", true, vec![], vec![Effect::AddMana { color, n: 2 }]);
    d.activated[n].sacrifice_self = true;
}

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
        // ---- batch 2 ----
        // As Viridian Corrupter's, for an enchantment.
        "Monk Realist" => s(&["When this creature enters, destroy target enchantment."], |d, _| {
            on(d, When::Enters, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
        }),
        // Fear is a keyword line; the draw is optional.
        "Shadowmage Infiltrator" => s(
            &["Whenever this creature deals combat damage to a player, you may draw a card."],
            |d, _| may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]),
        ),
        // As Glarb's mill ability, for {1}{U}{B}.
        "Nephalia Drownyard" => s(&["{T}: Add {C}.", "{1}{U}{B}, {T}: Target player mills three cards."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{1}{U}{B}", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
        }),
        "Havenwood Battleground" => s(
            &["This land enters tapped.", "{T}: Add {G}.", "{T}, Sacrifice this land: Add {G}{G}."],
            |d, _| sac_land(d, Color::Green),
        ),
        "Vow of Flight" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2, has flying, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, 2, Keywords::FLYING),
        ),
        "Vow of Wildness" => s(
            &["Enchant creature", "Enchanted creature gets +3/+3, has trample, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, 3, Keywords::TRAMPLE),
        ),
        // "Each upkeep": every player's.
        "Celestial Force" => s(&["At the beginning of each upkeep, you gain 3 life."], |d, _| {
            on(d, When::Upkeep { your_turn_only: false }, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        // As pg_d2's "each opponent discards two cards" mode, without the life loss.
        "Unnerve" => s(&["Each opponent discards two cards."], |d, _| {
            spell(d, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 2 }]);
        }),
        // As Seething Landscape's search, with a {1} cost and no cycling.
        "Grixis Panorama" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}, Sacrifice this land: Search your library for a basic Island, Swamp, or Mountain card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: [false, true, true, true, false], basic: true };
                let n = activated(d, "{1}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // A lord for +2/+0; the enchantment is no Elf, so "other" changes nothing.
        "Pride of the Perfect" => s(&["Elves you control get +2/+0."], |d, _| {
            lord(d, "Elf");
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (2, 0);
        }),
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
    "Monk Realist",
    "Shadowmage Infiltrator",
    "Nephalia Drownyard",
    "Havenwood Battleground",
    "Vow of Flight",
    "Vow of Wildness",
    "Celestial Force",
    "Unnerve",
    "Grixis Panorama",
    "Pride of the Perfect",
];
