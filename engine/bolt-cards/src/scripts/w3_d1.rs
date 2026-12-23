//! Cards push 3, desktop lane D1: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G9Hook, LpPaEffect, LpPbEffect};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

/// Evoke (CR 702.74), as pg_d1's.
fn evoke(d: &mut CardDef, cost: &str) {
    d.alt_cost = Some((ManaCost::parse(cost).expect("cost"), 0));
    d.mana_ext.evoke = true;
    on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Batch 1 ----
        "Monk Idealist" => s(
            &["When this creature enters, return target enchantment card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { enchantment_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // Evolve as Gyre Sage's (blc_b).
        "Ray Fillet, Wave Warrior" => s(
            &["Evolve", "Whenever a creature you control with a counter on it deals combat damage to a player, draw a card."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
                on(d, When::YourCreatureWithCounterDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Niblis of Frost" => s(
            &[
                "Prowess",
                "Whenever you cast an instant or sorcery spell, tap target creature an opponent controls. That creature doesn't untap during its controller's next untap step.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                on(d, When::YouCastInstantOrSorcery, vec![OPP_CREATURE], vec![Effect::TapFreeze(0)]);
            },
        ),
        // Basic landcycling as Ash Barrens' (pg_d1).
        "Traumatic Visions" => s(&["Counter target spell.", "Basic landcycling {1}{U}"], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            let n = activated(d, "{1}{U}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Aethersnipe" => s(
            &["When this creature enters, return target nonland permanent to its owner's hand.", "Evoke {1}{U}{U}"],
            |d, _| {
                on(d, When::Enters, vec![NONLAND_PERMANENT], vec![Effect::Bounce(0)]);
                evoke(d, "{1}{U}{U}");
            },
        ),
        "Dragonlord Ojutai" => s(
            &[
                "Dragonlord Ojutai has hexproof as long as it's untapped.",
                "Whenever Dragonlord Ojutai deals combat damage to a player, look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order.",
            ],
            |d, _| {
                d.lp_pd.hexproof_while_untapped = true;
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![look]);
            },
        ),
        // The sacrifice as Skirk Prospector's (any Beast, itself included).
        "Ravenous Baloth" => s(&["Sacrifice a Beast: You gain 4 life."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]);
            d.activated[n].sacrifice_subtype = Some("Beast");
        }),
        // Scytheclaw Raptor's hook (pg_grow_r9_pb): the caster is "that player".
        "Glademuse" => s(
            &["Whenever a player casts a spell, if it's not their turn, that player draws a card."],
            |d, _| {
                let n = d.triggers.len();
                on(d, When::Never, vec![], vec![Effect::Draw { who: Who::ThatPlayer, n: 1 }]);
                d.lp_pb.g9_hook = Some((G9Hook::PlayerCastsOffTurn, n));
            },
        ),
        // "Target player may ...": the target searches their own library, `No` finding nothing.
        "Timin, Youthful Geist" => s(
            &["Partner with Rhoda, Geist Avenger", "At the beginning of each combat, tap up to one target creature."],
            |d, _| {
                let find = Effect::SlotPlayerSearches {
                    slot: 0,
                    what: SearchFor::Named(&["Rhoda, Geist Avenger"]),
                    to: SearchTo::Hand,
                };
                on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
                d.triggers.push(Trigger {
                    when: When::BeginCombatEachTurn,
                    ability: up_to(vec![CREATURE], vec![Effect::Tap(0)]),
                });
            },
        ),
        "Deepfathom Skulker" => s(
            &[
                "Devoid",
                "Whenever a creature you control deals combat damage to a player, you may draw a card.",
                "{3}{C}: Target creature can't be blocked this turn.",
            ],
            |d, _| {
                d.colors = [false; 5];
                may(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                let slip = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                activated(d, "{3}{C}", false, vec![CREATURE], vec![slip]);
            },
        ),
        // Every multiset of three modes is one mode (10), as Mystic Confluence (w2_l3).
        "Righteous Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Create a 2/2 white Knight creature token with vigilance.",
                "\u{2022} Exile target enchantment.",
                "\u{2022} You gain 5 life.",
            ],
            |d, t| {
                let knight = t.grown("knight_2_2_white_vigilance");
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let mut targets: Vec<Filter> = Vec::new();
                            let mut effects = Vec::new();
                            for i in [a, b, c] {
                                match i {
                                    0 => effects.push(Effect::CreateToken { who: Who::You, def: knight, n: 1 }),
                                    1 => {
                                        let slot = targets.len() as u8;
                                        targets.push(Filter { other: slot % 2 == 1, ..ENCHANTMENT });
                                        effects.push(Effect::Exile(slot));
                                    }
                                    _ => effects.push(Effect::GainLife { who: Who::You, n: 5 }),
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

pub const W3_D1_SCRIPTED: &[&str] = &[
    "Monk Idealist",
    "Ray Fillet, Wave Warrior",
    "Niblis of Frost",
    "Traumatic Visions",
    "Aethersnipe",
    "Dragonlord Ojutai",
    "Ravenous Baloth",
    "Glademuse",
    "Timin, Youthful Geist",
    "Deepfathom Skulker",
    "Righteous Confluence",
];
