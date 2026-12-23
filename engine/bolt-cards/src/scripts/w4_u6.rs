//! Cards push 4, lane U6: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u6.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "Any number of target cards" as Kozilek's Command's optional slots (at most twelve): each
        // goes to the library, then one shuffle.
        "Perpetual Timepiece" => s(
            &[
                "{T}: Mill two cards.",
                "{2}, Exile this artifact: Shuffle any number of target cards from your graveyard into your library.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                const UP_TO: u8 = 12;
                let n = activated(d, "{2}", false, vec![], vec![]);
                let card = graveyard_cards(false, Controller::You);
                let mut effects: Vec<Effect> = (0..UP_TO).map(|k| Effect::ToLibrary(k, false)).collect();
                effects.push(Effect::LaneLpPb(bolt_core::LpPbEffect::ShuffleYourLibrary));
                d.activated[n].ability = up_to(vec![card; UP_TO as usize], effects);
                d.activated[n].exile_self = true;
            },
        ),
        // The counter as Emiel the Blessed's: none unless it's a Spider.
        "Aunt May" => s(
            &["Whenever another creature you control enters, you gain 1 life. If it's a Spider, put a +1/+1 counter on it."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                let counter = Effect::CountersSlotMoreIfSubtype { slot: 0, n: 0, subtype: "Spider", subtype_n: 1 };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![gain, counter]);
            },
        ),
        // The restricted mana as Shaman of Forgotten Ways': one ability per color.
        "Abundant Countryside" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a creature spell.",
                "{6}, {T}: Create a 1/1 colorless Shapeshifter creature token with changeling.",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                for c in Color::ALL {
                    activated(d, "", true, vec![], vec![Effect::AddCreatureSpellMana(1, c)]);
                }
                let token = Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_1, n: 1 };
                activated(d, "{6}", true, vec![], vec![token]);
            },
        ),
        // As Scion of Calamity's, optional.
        "Trygon Predator" => s(
            &["Whenever this creature deals combat damage to a player, you may destroy target artifact or enchantment that player controls."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT_OR_ENCHANTMENT };
                may(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        // The discard as Hardened Academic's.
        "Putrid Imp" => s(
            &[
                "Discard a card: This creature gains flying until end of turn.",
                "Threshold — As long as there are seven or more cards in your graveyard, this creature gets +1/+1 and can't block.",
            ],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
                d.activated[n].discard_any_card = true;
                threshold(d, 1, 1, Keywords::CANT_BLOCK);
            },
        ),
        // The energy cost as Dr. Madison Li's; the mana as The Golden Throne's.
        "Conversion Apparatus" => s(
            &[
                "{T}: Add {C}.",
                "{3}, {T}: You get {E}{E}{E} .",
                "{T}, Pay {E}{E}{E}: Add three mana in any combination of colors.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{3}", true, vec![], vec![Effect::Energy(3)]);
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor; 3]);
                d.activated[n].lppa_energy = 3;
            },
        ),
        _ => None,
    }
}

pub const W4_U6_SCRIPTED: &[&str] = &[
    "Perpetual Timepiece",
    "Aunt May",
    "Abundant Countryside",
    "Trygon Predator",
    "Putrid Imp",
    "Conversion Apparatus",
];
