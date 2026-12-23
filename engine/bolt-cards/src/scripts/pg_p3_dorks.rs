//! Part 3, family "Mana dorks" (lane PB): creatures whose main job is a mana ability, across the
//! playgroup decks (~/bolt-handoff/merger/phase2/part3.json). Card text: assets/CMD_oracle.json.
//! Tests: tests/pg_p3_dorks.rs. Pure scripts on the engine's existing mana fields (CR 605: a
//! mana ability doesn't use the stack; the auto-payer taps these as sources).
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::ManaCount;
use bolt_core::{LpPbEffect, LpPbGrant, LpPbManaUse, StaticCondition};

/// "{T}: Add one mana of any color."
fn any_color(d: &mut CardDef) {
    d.mana = Some(ManaSource::of(&Color::ALL));
}

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "{T}: Add" `n` mana of one fixed color.
fn fixed(d: &mut CardDef, color: Color, n: u8) {
    d.mana = Some(ManaSource::of(&[color]));
    if n > 1 {
        d.mana_amount = n;
    }
}

/// "{T}: Add" `n` "mana of any one color": one ability per color (as Kami of Whispered Hopes),
/// each adding all of its mana in that color. Returns the abilities' indices.
fn n_of_one_color(d: &mut CardDef, n: u8) -> Vec<usize> {
    Color::ALL
        .into_iter()
        .map(|color| activated(d, "", true, vec![], vec![Effect::AddMana { color, n }]))
        .collect()
}

/// "{T}: Add X mana of any one color, where X is" `count`: one ability per color.
fn count_of_one_color(d: &mut CardDef, count: ManaCount) {
    for color in Color::ALL {
        activated(
            d,
            "",
            true,
            vec![],
            vec![Effect::AddManaPerCount { color, count }],
        );
    }
}

/// "This creature gets +P/+T [and has K] as long as" `condition` (CR 604.2).
fn static_if(d: &mut CardDef, condition: StaticCondition, power: i32, toughness: i32, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(condition),
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

const ANY: &str = "{T}: Add one mana of any color.";

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- one fixed color ----
        "Iron Myr" => s(&["{T}: Add {R}."], |d, _| fixed(d, Color::Red, 1)),
        "Silver Myr" => s(&["{T}: Add {U}."], |d, _| fixed(d, Color::Blue, 1)),
        "Gold Myr" => s(&["{T}: Add {W}."], |d, _| fixed(d, Color::White, 1)),
        "Llanowar Dead" => s(&["{T}: Add {B}."], |d, _| fixed(d, Color::Black, 1)),
        "Wirewood Elf" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        "Goobbue Gardener" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        // Defender and deathtouch are keyword lines.
        "Vine Trellis" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        "Noxious Newt" => s(&["{T}: Add {G}."], |d, _| fixed(d, Color::Green, 1)),
        "Fyndhorn Elder" => s(&["{T}: Add {G}{G}."], |d, _| fixed(d, Color::Green, 2)),
        "Greenweaver Druid" => s(&["{T}: Add {G}{G}."], |d, _| fixed(d, Color::Green, 2)),
        "Llanowar Tribe" => s(&["{T}: Add {G}{G}{G}."], |d, _| fixed(d, Color::Green, 3)),
        "Canopy Tactician" => s(
            &["Other Elves you control get +1/+1.", "{T}: Add {G}{G}{G}."],
            |d, _| {
                lord(d, "Elf");
                fixed(d, Color::Green, 3);
            },
        ),
        "Elvish Aberration" => s(&["{T}: Add {G}{G}{G}.", "Forestcycling {2}"], |d, _| {
            fixed(d, Color::Green, 3);
            // Landcycling (CR 702.29e): "{2}, Discard this card: Search your library for a Forest
            // card, reveal it, put it into your hand, then shuffle."
            let forest = SearchFor::LandTypes {
                types: land_types(&["Forest"]),
                basic: false,
            };
            let n = activated(d, "{2}", false, vec![], vec![search(forest, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Llanowar Visionary" => s(
            &["When this creature enters, draw a card.", "{T}: Add {G}."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                fixed(d, Color::Green, 1);
            },
        ),
        "Greenhouse Propagator" => s(
            &[
                "Whenever another creature you control enters, you gain 1 life.",
                "{T}: Add {G}.",
            ],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain]);
                fixed(d, Color::Green, 1);
            },
        ),
        // ---- colorless ----
        "Hedron Crawler" => s(&["{T}: Add {C}."], |d, _| colorless(d)),
        "Manakin" => s(&["{T}: Add {C}."], |d, _| colorless(d)),
        "Plague Myr" => s(&["Infect", "{T}: Add {C}."], |d, _| {
            d.infect = true; // CR 702.90
            colorless(d);
        }),
        // ---- a choice of colors ----
        "Urborg Elf" => s(&["{T}: Add {B}, {G}, or {U}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Green, Color::Blue]));
        }),
        "Maraleaf Pixie" => s(&["{T}: Add {G} or {U}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
        }),
        "Nightshade Dryad" => s(&["{T}: Add {C}.", ANY], |d, _| {
            // Two mana abilities, one mana either way: each mana it makes is {C} or any color.
            d.mana = Some(ManaSource {
                colors: [true; 5],
                colorless: true,
            });
        }),
        "Three Tree Rootweaver" => s(&[ANY], |d, _| any_color(d)),
        "Deathbloom Gardener" => s(&[ANY], |d, _| any_color(d)),
        "Leyline Prowler" => s(&[ANY], |d, _| any_color(d)),
        "Oasis Gardener" => s(&["When this creature enters, you gain 2 life.", ANY], |d, _| {
            on(
                d,
                When::Enters,
                vec![],
                vec![Effect::GainLife { who: Who::You, n: 2 }],
            );
            any_color(d);
        }),
        "Poison Dart Frog" => s(
            &[ANY, "{2}: This creature gains deathtouch until end of turn."],
            |d, _| {
                any_color(d);
                activated(
                    d,
                    "{2}",
                    false,
                    vec![],
                    vec![Effect::GrantSelf {
                        keywords: Keywords::DEATHTOUCH,
                    }],
                );
            },
        ),
        "Frog Butler" => s(
            &[ANY, "{2}: This creature gains reach until end of turn."],
            |d, _| {
                any_color(d);
                activated(
                    d,
                    "{2}",
                    false,
                    vec![],
                    vec![Effect::GrantSelf {
                        keywords: Keywords::REACH,
                    }],
                );
            },
        ),
        "Humble Naturalist" => s(
            &["{T}: Add one mana of any color. Spend this mana only to cast a creature spell."],
            |d, _| {
                any_color(d);
                d.mana_only_for_creatures = true;
            },
        ),
        // CR 106.7: the colors any land an opponent controls could produce (any number of seats).
        "Sylvok Explorer" => s(
            &["{T}: Add one mana of any color that a land an opponent controls could produce."],
            |d, _| d.mana_opponent_land_colors = true,
        ),
        "Quirion Explorer" => s(
            &["{T}: Add one mana of any color that a land an opponent controls could produce."],
            |d, _| d.mana_opponent_land_colors = true,
        ),
        "Joiner Adept" => s(
            &["Lands you control have \"{T}: Add one mana of any color.\""],
            |d, _| {
                d.mana_ext.lands_tap_any_color = true; // as Chromatic Lantern
            },
        ),
        // ---- chunk 2: more abilities, conditional and counted mana ----
        "Skull Prophet" => s(&["{T}: Add {B} or {G}.", "{T}: Mill two cards."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
            activated(d, "", true, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
        }),
        "Snapping Voidcraw" => s(&["Devoid", "{T}: Add {C}{C}.", "{3}{C}, {T}: Draw a card."], |d, _| {
            d.colors = [false; 5]; // Devoid (CR 702.114a)
            colorless(d);
            d.mana_amount = 2;
            activated(d, "{3}{C}", true, vec![], vec![draw(1)]);
        }),
        "Werebear" => s(
            &["{T}: Add {G}.", "Threshold — This creature gets +3/+3 as long as there are seven or more cards in your graveyard."],
            |d, _| {
                fixed(d, Color::Green, 1);
                threshold(d, 3, 3, Keywords::NONE);
            },
        ),
        "Wose Pathfinder" => s(
            &[ANY, "{6}{G}, {T}: Another target creature gets +3/+3 and gains trample until end of turn."],
            |d, _| {
                any_color(d);
                let another = Filter { other: true, ..CREATURE };
                let pump = vec![
                    Effect::Pump { slot: 0, power: 3, toughness: 3 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                ];
                activated(d, "{6}{G}", true, vec![another], pump);
            },
        ),
        "Zookeeper Mechan" => s(
            &["{T}: Add {R}.", "{6}{R}: Target creature you control gets +4/+0 until end of turn. Activate only as a sorcery."],
            |d, _| {
                fixed(d, Color::Red, 1);
                let n = activated(d, "{6}{R}", false, vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 4, toughness: 0 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Draconic Disciple" => s(
            &[ANY, "{7}, {T}, Sacrifice this creature: Create a 5/5 red Dragon creature token with flying."],
            |d, t| {
                any_color(d);
                let dragon = Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 1 };
                let n = activated(d, "{7}", true, vec![], vec![dragon]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Atzocan Seer" => s(
            &[ANY, "Sacrifice this creature: Return target Dinosaur card from your graveyard to your hand."],
            |d, _| {
                any_color(d);
                let dino = Filter { subtype: Some("Dinosaur"), ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "", false, vec![dino], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Rift Sower" => s(&[ANY, "Suspend 2—{G}"], |d, _| {
            any_color(d);
            // Suspend (CR 702.62): from your hand any time you could cast it, exiled as the cost
            // with two time counters (as Glimpse of Tomorrow); cast from suspend, it has haste.
            let n = activated(d, "{G}", false, vec![], vec![Effect::SuspendSource(2)]);
            d.activated[n].plot = true;
            d.activated[n].sorcery = true;
        }),
        "Undercellar Myconid" => s(
            &["Whenever this creature enters or dies, create a 1/1 green Saproling creature token.", ANY],
            |d, t| {
                for when in [When::Enters, When::Dies] {
                    on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
                }
                any_color(d);
            },
        ),
        "Drumhunter" => s(
            &[
                "At the beginning of your end step, if you control a creature with power 5 or greater, you may draw a card.",
                "{T}: Add {C}.",
            ],
            |d, _| {
                // An intervening "if" (CR 603.4); "you may draw" is the controller's choice.
                let mut ability = Ability::new(vec![], vec![draw(1)]).optional();
                ability.condition = Some(Condition::ControlPowerAtLeast(5));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
                colorless(d);
            },
        ),
        "Bugenhagen, Wise Elder" => s(
            &["At the beginning of your upkeep, if you control a creature with power 7 or greater, draw a card.", ANY],
            |d, _| {
                conditional(d, When::Upkeep { your_turn_only: true }, Condition::ControlPowerAtLeast(7), vec![], vec![draw(1)]);
                any_color(d);
            },
        ),
        "Radha, Heir to Keld" => s(&["Whenever Radha attacks, you may add {R}{R}.", "{T}: Add {G}."], |d, _| {
            may(d, When::Attacks, vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]);
            fixed(d, Color::Green, 1);
        }),
        "Transdimensional Bovine" => s(&["{T}: Add two mana of any one color."], |d, _| {
            n_of_one_color(d, 2);
        }),
        "Ilysian Caryatid" => s(
            &["{T}: Add one mana of any color. If you control a creature with power 4 or greater, add two mana of any one color instead."],
            |d, _| {
                any_color(d);
                // "Instead" with a creature of power 4 or more: two of one color (the one-mana
                // ability stays, a worse choice then).
                for n in n_of_one_color(d, 2) {
                    d.activated[n].min_power_creature = 4;
                }
            },
        ),
        "Whisperer of the Wilds" => s(
            &["{T}: Add {G}.", "Ferocious — {T}: Add {G}{G}. Activate only if you control a creature with power 4 or greater."],
            |d, _| {
                fixed(d, Color::Green, 1);
                d.ferocious_mana_amount = 2; // as Fanatic of Rhonas
            },
        ),
        "Raucous Audience" => s(
            &["{T}: Add {G}. If you control a creature with power 4 or greater, add {G}{G} instead."],
            |d, _| {
                fixed(d, Color::Green, 1);
                d.ferocious_mana_amount = 2;
            },
        ),
        "Leafkin Druid" => s(&["{T}: Add {G}. If you control four or more creatures, add {G}{G} instead."], |d, _| {
            fixed(d, Color::Green, 1);
            let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Green, n: 2 }]);
            d.activated[n].lpa_only_if = Some(Condition::LpJControlCreaturesAtLeast(4));
        }),
        "Wirewood Channeler" => s(
            &["{T}: Add X mana of any one color, where X is the number of Elves on the battlefield."],
            |d, _| count_of_one_color(d, ManaCount::OnBattlefieldSubtype("Elf")),
        ),
        "Harabaz Druid" => s(
            &["{T}: Add X mana of any one color, where X is the number of Allies you control."],
            |d, _| count_of_one_color(d, ManaCount::YouControlSubtype("Ally")),
        ),
        "Mona Lisa, Science Geek" => s(&["{T}: Add X mana of any one color, where X is Mona Lisa's power."], |d, _| {
            for c in Color::ALL {
                activated(d, "", true, vec![], vec![Effect::AddManaSourcePower(c)]);
            }
        }),
        "Karametra's Acolyte" => s(&["{T}: Add an amount of {G} equal to your devotion to green."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::AddManaDevotion(Color::Green)]);
        }),
        "Apprentice Wizard" => s(&["{U}, {T}: Add {C}{C}{C}."], |d, _| {
            activated(d, "{U}", true, vec![], vec![Effect::AddColorless(3)]);
        }),
        "Hardbristle Bandit" => s(
            &[ANY, "Whenever you commit a crime, untap this creature. This ability triggers only once each turn."],
            |d, _| {
                any_color(d);
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![Effect::UntapSelf]);
            },
        ),
        // ---- chunk 3: restricted mana (CR 106.6), `LpPbExt::mana_only_for` (game/lp_pb.rs) ----
        "Hargilde, Kindly Runechanter" => s(
            &[
                "{T}: Add {C}{C}. Spend this mana only to cast artifact spells or activate abilities of artifacts.",
                "Partner—Friends forever",
            ],
            |d, _| {
                // "Partner—Friends forever" is deck building only (CR 702.124i).
                colorless(d);
                d.mana_amount = 2;
                d.lp_pb.mana_only_for = Some(LpPbManaUse::ArtifactSpellsOrAbilities);
            },
        ),
        "Oaken Siren" => s(
            &["{T}: Add {U}. Spend this mana only to cast an artifact spell or activate an ability of an artifact source."],
            |d, _| {
                fixed(d, Color::Blue, 1);
                d.lp_pb.mana_only_for = Some(LpPbManaUse::ArtifactSpellsOrAbilities);
            },
        ),
        "Smokebraider" => s(
            &["{T}: Add two mana in any combination of colors. Spend this mana only to cast Elemental spells or activate abilities of Elementals."],
            |d, _| {
                any_color(d);
                d.mana_amount = 2;
                d.lp_pb.mana_only_for = Some(LpPbManaUse::SubtypeSpellsOrAbilities("Elemental"));
            },
        ),
        "Flamebraider" => s(
            &["{T}: Add two mana in any combination of colors. Spend this mana only to cast Elemental spells or activate abilities of Elemental sources."],
            |d, _| {
                any_color(d);
                d.mana_amount = 2;
                d.lp_pb.mana_only_for = Some(LpPbManaUse::SubtypeSpellsOrAbilities("Elemental"));
            },
        ),
        "Ixalli's Lorekeeper" => s(
            &["{T}: Add one mana of any color. Spend this mana only to cast a Dinosaur spell or activate an ability of a Dinosaur source."],
            |d, _| {
                any_color(d);
                d.lp_pb.mana_only_for = Some(LpPbManaUse::SubtypeSpellsOrAbilities("Dinosaur"));
            },
        ),
        "Chandra's Embercat" => s(
            &["{T}: Add {R}. Spend this mana only to cast an Elemental spell or a Chandra planeswalker spell."],
            |d, _| {
                fixed(d, Color::Red, 1);
                d.lp_pb.mana_only_for = Some(LpPbManaUse::ElementalOrChandraPlaneswalkerSpell);
            },
        ),
        "Hydraulic Helper" => s(&["{T}: Add {U}. This mana can't be spent to cast a nonartifact spell."], |d, _| {
            fixed(d, Color::Blue, 1);
            d.zones.mana_not_for_nonartifact_spells = true; // as Powerstone
        }),
        "Quirion Elves" => s(
            &["As this creature enters, choose a color.", "{T}: Add {G}.", "{T}: Add one mana of the chosen color."],
            |d, _| {
                // As a Thriving land: {G} or the chosen color. The choice offered leaves out green,
                // which would only repeat its {G} ability (the mana it can make is the same).
                d.choose_color = true;
                d.thriving_color = Some(Color::Green);
            },
        ),
        // ---- S-batch: one small count, condition, trigger or grant each (game/lp_pb.rs) ----
        "Deathbloom Ritualist" => s(
            &["{T}: Add X mana of any one color, where X is the number of creature cards in your graveyard."],
            |d, _| count_of_one_color(d, ManaCount::LpPbCreatureCardsInYourGraveyard),
        ),
        "Overgrown Battlement" => s(&["{T}: Add {G} for each creature you control with defender."], |d, _| {
            let count = ManaCount::LpPbYourCreaturesWithDefender;
            activated(d, "", true, vec![], vec![Effect::AddManaPerCount { color: Color::Green, count }]);
        }),
        "Axebane Guardian" => s(
            &["{T}: Add X mana in any combination of colors, where X is the number of creatures you control with defender."],
            |d, _| {
                let add = LpPbEffect::AddAnyColorsPerCount(ManaCount::LpPbYourCreaturesWithDefender);
                activated(d, "", true, vec![], vec![Effect::LaneLpPb(add)]);
            },
        ),
        "Kydele, Chosen of Kruphix" => s(&["{T}: Add {C} for each card you've drawn this turn.", "Partner"], |d, _| {
            // "Partner" is deck building only (CR 702.124).
            let add = LpPbEffect::AddColorlessPerCount(ManaCount::LpPbCardsDrawnThisTurn);
            activated(d, "", true, vec![], vec![Effect::LaneLpPb(add)]);
        }),
        "Spider Manifestation" => s(
            &["{T}: Add {R} or {G}.", "Whenever you cast a spell with mana value 4 or greater, untap this creature."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
                on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Lullmage's Familiar" => s(&["{T}: Add {G} or {U}.", "Whenever you cast a kicked spell, you gain 2 life."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
            on(d, When::LpPbYouCastKicked, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        "Drover of the Mighty" => s(&["This creature gets +2/+2 as long as you control a Dinosaur.", ANY], |d, _| {
            static_if(d, StaticCondition::LpPbControlSubtype("Dinosaur"), 2, 2, Keywords::NONE);
            any_color(d);
        }),
        "Deathcap Cultivator" => s(
            &[
                "{T}: Add {B} or {G}.",
                "Delirium — This creature has deathtouch as long as there are four or more card types among cards in your graveyard.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
                static_if(d, StaticCondition::LpPbDelirium, 0, 0, Keywords::DEATHTOUCH);
            },
        ),
        "Citanul Hierophants" => s(&["Creatures you control have \"{T}: Add {G}.\""], |d, _| {
            d.lp_pb.grants_mana = Some(LpPbGrant::YourCreaturesGreen);
        }),
        "Manaweft Sliver" => s(&["Sliver creatures you control have \"{T}: Add one mana of any color.\""], |d, _| {
            d.lp_pb.grants_mana = Some(LpPbGrant::YourSubtypeAnyColor("Sliver"));
        }),
        "Gemhide Sliver" => s(&["All Slivers have \"{T}: Add one mana of any color.\""], |d, _| {
            d.lp_pb.grants_mana = Some(LpPbGrant::EverySubtypeAnyColor("Sliver"));
        }),
        "Great Divide Guide" => s(&["Each land and Ally you control has \"{T}: Add one mana of any color.\""], |d, _| {
            d.lp_pb.grants_mana = Some(LpPbGrant::YourLandsAndSubtypeAnyColor("Ally"));
        }),
        _ => None,
    }
}

pub const PG_P3_DORKS_SCRIPTED: &[&str] = &[
    "Iron Myr",
    "Silver Myr",
    "Gold Myr",
    "Llanowar Dead",
    "Wirewood Elf",
    "Goobbue Gardener",
    "Vine Trellis",
    "Noxious Newt",
    "Fyndhorn Elder",
    "Greenweaver Druid",
    "Llanowar Tribe",
    "Canopy Tactician",
    "Elvish Aberration",
    "Llanowar Visionary",
    "Greenhouse Propagator",
    "Hedron Crawler",
    "Manakin",
    "Plague Myr",
    "Urborg Elf",
    "Maraleaf Pixie",
    "Nightshade Dryad",
    "Three Tree Rootweaver",
    "Deathbloom Gardener",
    "Leyline Prowler",
    "Oasis Gardener",
    "Poison Dart Frog",
    "Frog Butler",
    "Humble Naturalist",
    "Sylvok Explorer",
    "Quirion Explorer",
    "Joiner Adept",
    "Skull Prophet",
    "Snapping Voidcraw",
    "Werebear",
    "Wose Pathfinder",
    "Zookeeper Mechan",
    "Draconic Disciple",
    "Atzocan Seer",
    "Rift Sower",
    "Undercellar Myconid",
    "Drumhunter",
    "Bugenhagen, Wise Elder",
    "Radha, Heir to Keld",
    "Transdimensional Bovine",
    "Ilysian Caryatid",
    "Whisperer of the Wilds",
    "Raucous Audience",
    "Leafkin Druid",
    "Wirewood Channeler",
    "Harabaz Druid",
    "Mona Lisa, Science Geek",
    "Karametra's Acolyte",
    "Apprentice Wizard",
    "Hardbristle Bandit",
    "Hargilde, Kindly Runechanter",
    "Oaken Siren",
    "Smokebraider",
    "Flamebraider",
    "Ixalli's Lorekeeper",
    "Chandra's Embercat",
    "Hydraulic Helper",
    "Quirion Elves",
    "Deathbloom Ritualist",
    "Overgrown Battlement",
    "Axebane Guardian",
    "Kydele, Chosen of Kruphix",
    "Spider Manifestation",
    "Lullmage's Familiar",
    "Drover of the Mighty",
    "Deathcap Cultivator",
    "Citanul Hierophants",
    "Manaweft Sliver",
    "Gemhide Sliver",
    "Great Divide Guide",
];
