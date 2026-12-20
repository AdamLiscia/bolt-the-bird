//! Cards push 2, lane L5: missing cards of NL precons and league decks, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l5.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Goblin Surprise's token mode.
        "Dragon Fodder" => s(&["Create two 1/1 red Goblin creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 2 }]);
        }),
        // As Thornglint Bridge.
        "Highland Lake" => s(&["This land enters tapped.", "{T}: Add {U} or {R}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
        }),
        // As Shrieking Drake (flash from the keyword).
        "Whitemane Lion" => s(&["When this creature enters, return a creature you control to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ReturnCreatureYouControl])
        }),
        // As Dragonspeaker Shaman.
        "Stinkdrinker Daredevil" => s(&["Giant spells you cast cost {2} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Giant", 2));
        }),
        // "Goblins you control" = the other Goblins plus this Goblin itself.
        "Goblin Warchief" => s(&["Goblin spells you cast cost {1} less to cast.", "Goblins you control have haste."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Goblin", 1));
            static_on(d, Scope::OtherYourSubtype("Goblin"), false, Keywords::HASTE);
            static_on(d, Scope::This, false, Keywords::HASTE);
        }),
        // As `lord`, with the keywords (its own vigilance and trample are printed).
        "Pheres-Band Warchief" => s(&["Other Centaur creatures you control get +1/+1 and have vigilance and trample."], |d, _| {
            d.statics.push(Static {
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: None,
                scope: Scope::OtherYourSubtype("Centaur"),
                your_turn_only: false,
                condition: None,
                power: 1,
                toughness: 1,
                keywords: Keywords::VIGILANCE.with(Keywords::TRAMPLE),
                set_colors: None,
                becomes_land: false,
            });
        }),
        // As Chromatic Sphere's ability, with the draw as Ichor Wellspring's graveyard trigger.
        "Chromatic Star" => s(
            &[
                "{1}, {T}, Sacrifice this artifact: Add one mana of any color.",
                "When this artifact is put into a graveyard from the battlefield, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "{1}", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].sacrifice_self = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        // Landcycling as Elvish Aberration's, twice.
        "Valley Rannet" => s(&["Mountaincycling {2}, forestcycling {2}"], |d, _| {
            for land in ["Mountain", "Forest"] {
                let what = SearchFor::LandTypes { types: land_types(&[land]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(what, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            }
        }),
        // As Campus Guide, for an enchantment card.
        "Moon-Blessed Cleric" => s(
            &["Divine Intervention — When this creature enters, you may search your library for an enchantment card, reveal it, then shuffle and put that card on top."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Enchantment, SearchTo::Top)]),
        ),
        // As Setessan Champion's trigger.
        "Sage of Mysteries" => s(
            &["Constellation — Whenever an enchantment you control enters, target player mills two cards."],
            |d, _| {
                on(d, When::EnchantmentYouControlEnters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        _ => None,
    }
}

pub const W2_L5_SCRIPTED: &[&str] = &[
    "Dragon Fodder",
    "Highland Lake",
    "Whitemane Lion",
    "Stinkdrinker Daredevil",
    "Goblin Warchief",
    "Pheres-Band Warchief",
    "Chromatic Star",
    "Valley Rannet",
    "Moon-Blessed Cleric",
    "Sage of Mysteries",
];
