//! Cards push 4, lane U19: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u19.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpBEffect, LpPaEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Renew's graveyard ability at instant speed; "another" as Ironclad Slayer's card with `other`.
        "Spectral Steel" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2.",
                "{1}{W}, Exile this card from your graveyard: Return another target Aura or Equipment card from your graveyard to your hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::NONE);
                let card = Filter {
                    other: true,
                    subtypes_any: &["Aura", "Equipment"],
                    ..graveyard_cards(false, Controller::You)
                };
                let n = activated(d, "{1}{W}", false, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        // Multikicker as Everflowing Chalice; the kicks are the permanent's X, read as it enters.
        "Wolfbriar Elemental" => s(
            &[
                "Multikicker {G}",
                "When this creature enters, create a 2/2 green Wolf creature token for each time it was kicked.",
            ],
            |d, t| {
                d.mana_ext.multikicker = ManaCost::parse("{G}");
                let wolves = Effect::LaneLpB(LpBEffect::CreateTokensSourceX(t.wolf_green));
                on(d, When::Enters, vec![], vec![wolves]);
            },
        ),
        // The animation as Rise and Shine's, for good.
        "Workshop Elders" => s(
            &[
                "Artifact creatures you control have flying.",
                "At the beginning of combat on your turn, you may have target noncreature artifact you control become a 0/0 artifact creature. If you do, put four +1/+1 counters on it.",
            ],
            |d, _| {
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::FLYING);
                let mine = Filter { noncreature: true, controller: Controller::You, ..ARTIFACT };
                let animate = Effect::SlotBecomesCreatureForGood { slot: 0, power: 0, toughness: 0, subtype: "" };
                may(d, When::BeginCombatYourTurn, vec![mine], vec![animate, Effect::Counters { slot: 0, n: 4 }]);
            },
        ),
        // Every multiset of three modes is one mode (10), and neighbouring slots alternate `other` so a
        // mode chosen twice may name the same target, as Wretched Confluence.
        "Maestros Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "• Return target monocolored instant or sorcery card from your graveyard to your hand.",
                "• Target creature gets -3/-3 until end of turn.",
                "• Goad each creature target player controls.",
            ],
            |d, _| {
                let part = |i: usize, slot: u8| -> (Filter, Effect) {
                    let other = slot % 2 == 1;
                    match i {
                        0 => {
                            let card = Filter {
                                other,
                                monocolored: true,
                                instant_or_sorcery: true,
                                ..graveyard_cards(false, Controller::You)
                            };
                            (card, Effect::Bounce(slot))
                        }
                        1 => (Filter { other, ..CREATURE }, Effect::Pump { slot, power: -3, toughness: -3 }),
                        _ => (
                            Filter { other, ..Filter::PLAYER },
                            Effect::LaneLpPa(LpPaEffect::GoadAllOfSlotPlayer(slot)),
                        ),
                    }
                };
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let (targets, effects) =
                                [a, b, c].into_iter().enumerate().map(|(k, i)| part(i, k as u8)).unzip();
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        _ => None,
    }
}

pub const W4_U19_SCRIPTED: &[&str] = &[
    "Spectral Steel",
    "Wolfbriar Elemental",
    "Workshop Elders",
    "Maestros Confluence",
];
