//! Cards push 3, Standard lane S9: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpFEffect, LpPaEffect, LpPbEffect, LpPcEffect, LpPdEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Giantfall" => s(
            &[
                "Choose one —",
                "• Target creature you control deals damage equal to its power to target creature an opponent controls.",
                "• Destroy target artifact.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Warren Torchmaster" => s(
            &["At the beginning of combat on your turn, you may blight 1. When you do, target creature gains haste until end of turn."],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::MayBlightThen(1), Effect::Reflexive(1)]);
                on(d, When::Never, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            },
        ),
        // As Plague Belcher's second ability.
        "Boggart Cursecrafter" => s(
            &["Whenever another Goblin you control dies, this creature deals 1 damage to each opponent."],
            |d, _| {
                d.lp_pb.another_dies_subtypes = Some(&["Goblin"]);
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Thoughtweft Lieutenant" => s(
            &["Whenever this creature or another Kithkin you control enters, target creature you control gets +1/+1 and gains trample until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                ];
                on(d, When::SubtypeYouControlEnters("Kithkin"), vec![YOUR_CREATURE], effects);
            },
        ),
        "Liminal Hold" => s(
            &["When this enchantment enters, exile up to one target nonland permanent an opponent controls until this enchantment leaves the battlefield. You gain 2 life."],
            |d, _| {
                let effects = vec![Effect::ExileUntilSourceLeaves(0), Effect::GainLife { who: Who::You, n: 2 }];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![OPP_NONLAND], effects) });
            },
        ),
        "Glamermite" => s(
            &["When this creature enters, choose one —", "• Tap target creature.", "• Untap target creature."],
            |d, _| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Tap(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::UntapTarget(0)]),
                    ],
                );
            },
        ),
        "Kulrath Zealot" => s(
            &[
                "When this creature enters, exile the top card of your library. Until the end of your next turn, you may play that card.",
                "Basic landcycling {1}{R}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ExileTopToPlayAll(1)]);
                let n = activated(d, "{1}{R}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Surly Farrier" => s(
            &["{T}: Target creature you control gets +1/+1 and gains vigilance until end of turn. Activate only as a sorcery."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE },
                ];
                let n = activated(d, "", true, vec![YOUR_CREATURE], effects);
                d.activated[n].sorcery = true;
            },
        ),
        "Mischievous Sneakling" => s(&["Changeling"], |d, _| {
            d.changeling = true;
        }),
        "Earth King's Lieutenant" => s(
            &[
                "When this creature enters, put a +1/+1 counter on each other Ally creature you control.",
                "Whenever another Ally you control enters, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::CountersOnOtherYourSubtype("Ally")]);
                on(d, When::AnotherYouControlEntersWithSubtype("Ally"), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // The return: as Ayli's Bear trigger, with the last-known power (CR 608.2h).
        "Sandbender Scavengers" => s(
            &[
                "Whenever you sacrifice another permanent, put a +1/+1 counter on this creature.",
                "When this creature dies, you may exile it. When you do, return target creature card with mana value less than or equal to this creature's power from your graveyard to the battlefield.",
            ],
            |d, _| {
                on(d, When::YouSacrifice, vec![], vec![Effect::CountersSelf { n: 1 }]);
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::Reflexive(2)]);
                let card = Filter { mana_value_at_most_source_power: true, ..graveyard_cards(true, Controller::You) };
                on(d, When::Never, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        // Airbend as Avatar's Wrath's lane (`LpPcEffect::AirbendSlot`).
        "Aang, the Last Airbender" => s(
            &[
                "When Aang enters, airbend up to one other target nonland permanent.",
                "Whenever you cast a Lesson spell, Aang gains lifelink until end of turn.",
            ],
            |d, _| {
                let other = Filter { controller: Controller::Any, other: true, ..OPP_NONLAND };
                let airbend = Effect::LaneLpPc(LpPcEffect::AirbendSlot(0));
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![airbend]) });
                on(d, When::YouCastSubtype("Lesson"), vec![], vec![Effect::GrantSelf { keywords: Keywords::LIFELINK }]);
            },
        ),
        "Glider Staff" => s(
            &[
                "When this Equipment enters, airbend up to one target creature.",
                "Equipped creature gets +1/+1 and has flying.",
                "Equip {2}",
            ],
            |d, _| {
                let airbend = Effect::LaneLpPc(LpPcEffect::AirbendSlot(0));
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![airbend]) });
                attached(d, false, 1, 1, Keywords::FLYING);
                equip(d, "{2}");
            },
        ),
        "Mai, Jaded Edge" => s(
            &["Prowess", "Exhaust — {3}: Put a double strike counter on Mai."],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let n = activated(d, "{3}", false, vec![], vec![Effect::KeywordCounterSelf(Keywords::DOUBLE_STRIKE)]);
                d.activated[n].exhaust = true;
            },
        ),
        "Avatar Enthusiasts" => s(&["Whenever another Ally you control enters, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::AnotherYouControlEntersWithSubtype("Ally"), vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Cunning Maneuver" => s(&["Target creature gets +3/+1 until end of turn.", "Create a Clue token."], |d, t| {
            let effects = vec![
                Effect::Pump { slot: 0, power: 3, toughness: 1 },
                Effect::CreateToken { who: Who::You, def: t.clue, n: 1 },
            ];
            spell(d, vec![CREATURE], effects);
        }),
        "Treetop Freedom Fighters" => s(&["When this creature enters, create a 1/1 white Ally creature token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 }]);
        }),
        _ => None,
    }
}

pub const W3_S9_SCRIPTED: &[&str] = &[
    "Giantfall",
    "Warren Torchmaster",
    "Boggart Cursecrafter",
    "Thoughtweft Lieutenant",
    "Liminal Hold",
    "Glamermite",
    "Kulrath Zealot",
    "Surly Farrier",
    "Mischievous Sneakling",
    "Earth King's Lieutenant",
    "Sandbender Scavengers",
    "Aang, the Last Airbender",
    "Glider Staff",
    "Mai, Jaded Edge",
    "Avatar Enthusiasts",
    "Cunning Maneuver",
    "Treetop Freedom Fighters",
];
