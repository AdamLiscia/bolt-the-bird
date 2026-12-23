//! Cards push 4, lane U20: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u20.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpFEffect, LpPdCheck};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Obscura Charm" => s(
            &[
                "Choose one —",
                "• Return target multicolored permanent card with mana value 3 or less from your graveyard to the battlefield tapped.",
                "• Counter target instant or sorcery spell.",
                "• Destroy target creature or planeswalker with mana value 3 or less.",
            ],
            |d, _| {
                let card = Filter {
                    permanent_cards: true,
                    max_mana_value: Some(3),
                    lp_pd_check: LpPdCheck::Multicolored,
                    ..graveyard_cards(false, Controller::You)
                };
                let instant_or_sorcery = Filter { spell_instant_or_sorcery: true, ..SPELL };
                let small = Filter { max_mana_value: Some(3), ..CREATURE_OR_PLANESWALKER };
                modes(
                    d,
                    vec![
                        Ability::new(vec![card], vec![Effect::ReanimateTapped(0)]),
                        Ability::new(vec![instant_or_sorcery], vec![Effect::Counter(0)]),
                        Ability::new(vec![small], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Barret, Avalanche Leader" => s(
            &[
                "Avalanche! — Whenever an Equipment you control enters, create a 2/2 red Rebel creature token.",
                "At the beginning of combat on your turn, attach up to one target Equipment you control to target Rebel you control.",
            ],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::LpSEquipmentYouControlEnters, vec![], vec![rebel]);
                // The Rebel is slot 0, so that the Equipment is the one that may be left out.
                let rebel = Filter {
                    subtype: Some("Rebel"),
                    artifacts: true,
                    enchantments: true,
                    lands: true,
                    planeswalkers: true,
                    ..YOUR_CREATURE
                };
                let equipment = Filter { subtype: Some("Equipment"), ..ARTIFACT.controlled_by(Controller::You) };
                let attach = Effect::LaneLpF(LpFEffect::AttachSlotTo { what: 1, to: 0 });
                let mut ability = Ability::new(vec![rebel, equipment], vec![attach]);
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability });
            },
        ),
        "Kaseto, Orochi Archmage" => s(
            &["{G}{U}: Target creature can't be blocked this turn. If that creature is a Snake, it gets +2/+2 until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE },
                    Effect::PumpIfSubtype { slot: 0, subtype: "Snake", power: 2, toughness: 2 },
                ];
                activated(d, "{G}{U}", false, vec![CREATURE], effects);
            },
        ),
        "Restore" => s(&["Put target land card from a graveyard onto the battlefield under your control."], |d, _| {
            let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::Any) };
            spell(d, vec![land], vec![Effect::Reanimate(0)]);
        }),
        // Every multiset of three modes is one mode (10), as Wretched Confluence. A mode chosen twice
        // has two separate "target" words, so both may name the same object: neighbouring slots
        // alternate `other` (a no-op for a spell's targets).
        "Cabaretti Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "• Create a token that's a copy of target creature you control. It gains haste. Sacrifice it at the beginning of the next end step.",
                "• Exile target artifact or enchantment.",
                "• Creatures target player controls get +1/+1 and gain first strike until end of turn.",
            ],
            |d, _| {
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let mut targets: Vec<Filter> = Vec::new();
                            let mut effects = Vec::new();
                            for i in [a, b, c] {
                                let slot = targets.len() as u8;
                                let other = slot % 2 == 1;
                                match i {
                                    0 => {
                                        targets.push(Filter { other, ..YOUR_CREATURE });
                                        effects.push(Effect::CopiesHasteSacrifice { slot, n: 1 });
                                    }
                                    1 => {
                                        targets.push(Filter { other, ..ARTIFACT_OR_ENCHANTMENT });
                                        effects.push(Effect::Exile(slot));
                                    }
                                    _ => {
                                        targets.push(Filter { other, ..Filter::PLAYER });
                                        let who = Who::TargetPlayer(slot);
                                        effects.push(Effect::PumpAll { who, power: 1, toughness: 1 });
                                        effects.push(Effect::GrantAll { who, keywords: Keywords::FIRST_STRIKE });
                                    }
                                }
                            }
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

pub const W4_U20_SCRIPTED: &[&str] = &[
    "Obscura Charm",
    "Barret, Avalanche Leader",
    "Kaseto, Orochi Archmage",
    "Restore",
    "Cabaretti Confluence",
];
