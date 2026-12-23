//! Cards push 4, core lane want4: cards asked for one by one. Engine piece: bolt-core's
//! game/w4c_want4.rs. Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want4.rs.
use super::*;
use bolt_core::{W4cManaCount, W4cManaEffect, W4cManaUse, W4cWant4Effect, W4cWant4When};

const C: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};

fn w4c(e: W4cWant4Effect) -> Effect {
    Effect::LaneW4cWant4(e)
}

#[rustfmt::skip]
pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Elven Passage" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. You may behold an Elf. If you do, untap that land."],
            |d, _| {
                d.mana_ext.behold_subtype = Some("Elf");
                let effects = vec![
                    w4c(W4cWant4Effect::Watch),
                    search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true }),
                    Effect::MayBeholdThen,
                    w4c(W4cWant4Effect::UntapFound),
                ];
                let n = activated(d, "", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
                d.activated[n].life = 1;
            },
        ),
        "Thranduil's Company" => s(
            &[
                "As long as you control another Elf, you may play an additional land on each of your turns.",
                "Landfall — Whenever a land you control enters, put two +1/+1 counters on target creature you control. It gains vigilance until end of turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_want4.land_drop_with_another = Some("Elf");
                let grow = vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], grow);
            },
        ),
        "Tablet of Discovery" => s(
            &[
                "When this artifact enters, mill a card. You may play that card this turn.",
                "{T}: Add {R}.",
                "{T}: Add {R}{R}. Spend this mana only to cast instant and sorcery spells.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![w4c(W4cWant4Effect::MillPlayable)]);
                let red = ManaSource::of(&[Color::Red]);
                d.mana = Some(red);
                let two = Effect::LaneW4cMana(W4cManaEffect::Add {
                    mana: red,
                    n: W4cManaCount::Fixed(2),
                    use_: Some(W4cManaUse::InstantSorceryOrSubtypeSpells(&[])),
                    rider: None,
                });
                activated(d, "", true, vec![], vec![two]);
            },
        ),
        "Arid Archway" => s(
            &[
                "This land enters tapped.",
                "When this land enters, return a land you control to its owner's hand. If another Desert was returned this way, surveil 1.",
                "{T}: Add {C}{C}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let effects = vec![
                    w4c(W4cWant4Effect::Watch),
                    Effect::ReturnLandYouControl,
                    w4c(W4cWant4Effect::SurveilIfDesertReturned),
                ];
                on(d, When::Enters, vec![], effects);
                d.mana = Some(C);
                d.mana_amount = 2;
            },
        ),
        "The Grey Havens" => s(
            &[
                "When The Grey Havens enters, scry 1.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color among legendary creature cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
                d.mana = Some(C);
                d.mana_ext.w4c_want4.graveyard_legend_colors = true;
            },
        ),
        "Jhoira's Familiar" => s(&["Historic spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.w4c_want4.historic_spell_discount = 1;
        }),
        "Diamond Pick-Axe" => s(
            &[
                "Equipped creature gets +1/+1 and has \"Whenever this creature attacks, create a Treasure token.\"",
                "Equip {2}",
            ],
            |d, t| {
                attached(d, false, 1, 1, Keywords::NONE);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::LaneW4cWant4(W4cWant4When::EquippedCreatureAttacks), vec![], vec![treasure]);
                equip(d, "{2}");
            },
        ),
        "Tarrian's Soulcleaver" => s(
            &[
                "Equipped creature has vigilance.",
                "Whenever another artifact or creature is put into a graveyard from the battlefield, put a +1/+1 counter on equipped creature.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::VIGILANCE);
                let when = When::LaneW4cWant4(W4cWant4When::AnotherArtifactOrCreatureToGraveyard);
                on(d, when, vec![], vec![Effect::CountersOnAttached(1)]);
                equip(d, "{2}");
            },
        ),
        "Insidious Roots" => s(
            &[
                "Creature tokens you control have \"{T}: Add one mana of any color.\"",
                "Whenever one or more creature cards leave your graveyard, create a 0/1 green Plant creature token, then put a +1/+1 counter on each Plant you control.",
            ],
            |d, t| {
                d.lp_b.creature_tokens_tap_any_color = true;
                let plant = Effect::CreateToken { who: Who::You, def: t.plant, n: 1 };
                let when = When::LaneW4cWant4(W4cWant4When::CreatureCardsLeaveYourGraveyard);
                on(d, when, vec![], vec![plant, w4c(W4cWant4Effect::CounterOnEachYour("Plant"))]);
            },
        ),
        "Innkeeper's Talent" => s(
            &[
                "At the beginning of combat on your turn, put a +1/+1 counter on target creature you control.",
                "{G}: Level 2",
                "Permanents you control with counters on them have ward {1}.",
                "{3}{G}: Level 3",
                "If you would put one or more counters on a permanent or player, put twice that many of each of those kinds of counters on that permanent or player instead.",
            ],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                for (level, cost) in [(2, "{G}"), (3, "{3}{G}")] {
                    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                let one = ManaCost::parse("{1}").expect("cost");
                d.mana_ext.w4c_want4.countered_ward = Some((2, one));
                d.mana_ext.w4c_want4.doubles_your_counters_at = Some(3);
            },
        ),
        _ => None,
    }
}

pub const W4_C_WANT4_SCRIPTED: &[&str] = &[
    "Elven Passage",
    "Thranduil's Company",
    "Tablet of Discovery",
    "Arid Archway",
    "The Grey Havens",
    "Jhoira's Familiar",
    "Diamond Pick-Axe",
    "Tarrian's Soulcleaver",
    "Insidious Roots",
    "Innkeeper's Talent",
];
