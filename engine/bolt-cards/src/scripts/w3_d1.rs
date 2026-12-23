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

/// Crew N (CR 702.122), as Ribskiff's (pg_p3_ycomb).
fn crew(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[k].crew = n;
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
        // ---- Batch 2 ----
        "Restless Prairie" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G} or {W}.",
                "{2}{G}{W}: This land becomes a 3/3 green and white Llama creature until end of turn. It's still a land.",
                "Whenever this land attacks, other creatures you control get +1/+1 until end of turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
                let llama = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 3,
                    subtypes: &["Llama"],
                    keywords: Keywords::NONE,
                    colors: Some([true, false, false, false, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{G}{W}", false, vec![], vec![llama]);
                let others = Effect::PumpOthersAndGrant { power: 1, toughness: 1, keywords: Keywords::NONE };
                on(d, When::Attacks, vec![], vec![others]);
            },
        ),
        // "Choose one or both": both is the third mode. Its two "target" words may name the same
        // creature (CR 115.3): the second filter differs only
        // so that the slots are two words.
        "Storvald, Frost Giant Jarl" => s(
            &[
                "Ward {3}",
                "Other creatures you control have ward {3}.",
                "Whenever Storvald enters or attacks, choose one or both \u{2014}",
                "\u{2022} Target creature has base power and toughness 7/7 until end of turn.",
                "\u{2022} Target creature has base power and toughness 1/1 until end of turn.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{3}");
                d.lp_pb.g9_others_ward = 3;
                let base = |slot, n| Effect::BasePtEot { slot, power: n, toughness: n };
                let second_word = Filter { creature_min_power: Some(i32::MIN), ..CREATURE };
                let modes = vec![
                    Ability::new(vec![CREATURE], vec![base(0, 7)]),
                    Ability::new(vec![CREATURE], vec![base(0, 1)]),
                    Ability::new(vec![CREATURE, second_word], vec![base(0, 7), base(1, 1)]),
                ];
                on_modal(d, When::Enters, None, modes.clone());
                on_modal(d, When::Attacks, None, modes);
            },
        ),
        "Daring Discovery" => s(
            &["Up to three target creatures can't block this turn.", "Discover 4."],
            |d, _| {
                let mut effects: Vec<Effect> =
                    (0..3).map(|slot| Effect::Grant { slot, keywords: Keywords::CANT_BLOCK }).collect();
                effects.push(Effect::Discover(4));
                d.spell = Some(up_to(vec![CREATURE; 3], effects));
            },
        ),
        // "Any number": eight optional slots, as Clever Concealment's (pg_c).
        "Guardian of Faith" => s(
            &["When this creature enters, any number of other target creatures you control phase out."],
            |d, _| {
                let others = Filter { other: true, ..YOUR_CREATURE };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![others; 8], vec![Effect::PhaseOut { all: false }]),
                });
            },
        ),
        // Bestow as Nighthowler's (pg_lp_n). Double strike comes from the oracle's keywords.
        "Ghostblade Eidolon" => s(
            &["Bestow {5}{W}", "Enchanted creature gets +1/+1 and has double strike."],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{5}{W}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                attached(d, false, 1, 1, Keywords::DOUBLE_STRIKE);
            },
        ),
        // Curator of Destinies' piles.
        "Steam Augury" => s(
            &["Reveal the top five cards of your library and separate them into two piles. An opponent chooses one of those piles. Put that pile into your hand and the other into your graveyard."],
            |d, _| spell(d, vec![], vec![Effect::Piles { n: 5 }]),
        ),
        "Havengul Runebinder" => s(
            &["{2}{U}, {T}, Exile a creature card from your graveyard: Create a 2/2 black Zombie creature token, then put a +1/+1 counter on each Zombie creature you control."],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                let n = activated(d, "{2}{U}", true, vec![], vec![zombie, Effect::CountersOnYourSubtype("Zombie")]);
                d.activated[n].exile_creature_card = true;
            },
        ),
        "Chronomancer" => s(
            &["Atomic Transmutation \u{2014} {1}, {T}, Sacrifice another artifact: Draw a card.", "Unearth {2}{B}"],
            |d, _| {
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "RMS Titanic" => s(
            &[
                "When RMS Titanic deals combat damage to a player, sacrifice it and create that many Treasure tokens.",
                "Crew 3",
            ],
            |d, t| {
                let gold = Effect::CreateTokensAmount { def: t.treasure };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::SacrificeSource, gold]);
                crew(d, 3);
            },
        ),
        "The Flux" => s(
            &[
                "I \u{2014} This Saga deals 4 damage to target creature an opponent controls.",
                "II, III, IV, V \u{2014} Exile the top card of your library. You may play that card this turn.",
                "VI \u{2014} Add six {R}.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![OPP_CREATURE], vec![damage(4, Recipient::Target(0))]));
                for n in 2..=5 {
                    chapter(d, n, Ability::new(vec![], vec![Effect::ExileTopToPlayThisTurn(1)]));
                }
                chapter(d, 6, Ability::new(vec![], vec![Effect::AddMana { color: Color::Red, n: 6 }]));
            },
        ),
        "Dr. Madison Li" => s(
            &[
                "Whenever you cast an artifact spell, you get {E} .",
                "{T}, Pay {E}: Target creature gets +1/+0 and gains trample and haste until end of turn.",
                "{T}, Pay {E}{E}{E}: Draw a card.",
                "{T}, Pay {E}{E}{E}{E}{E}: Return target artifact card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                on(d, When::YouCastArtifact, vec![], vec![Effect::Energy(1)]);
                let keywords = Keywords::TRAMPLE.with(Keywords::HASTE);
                let pump = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords }];
                let n = activated(d, "", true, vec![CREATURE], pump);
                d.activated[n].lppa_energy = 1;
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].lppa_energy = 3;
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "", true, vec![card], vec![Effect::ReanimateTapped(0)]);
                d.activated[n].lppa_energy = 5;
            },
        ),
        "Rakeclaw Gargantuan" => s(
            &["{1}: Target creature with power 5 or greater gains first strike until end of turn."],
            |d, _| {
                let big = Filter { creature_min_power: Some(5), ..CREATURE };
                let quick = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE };
                activated(d, "{1}", false, vec![big], vec![quick]);
            },
        ),
        "Bilbo, Birthday Celebrant" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "{2}{W}{B}{G}, {T}, Exile Bilbo: Search your library for any number of creature cards, put them onto the battlefield, then shuffle. Activate only if you have 111 or more life.",
            ],
            |d, _| {
                d.lp_a.life_gain_plus_one = true;
                // Protean Hulk's search with a total mana value no library reaches.
                let n = activated(d, "{2}{W}{B}{G}", true, vec![], vec![Effect::SearchCreaturesTotalManaValue(1_000_000)]);
                d.activated[n].exile_self = true;
                d.activated[n].lpa_only_if = Some(Condition::LifeAtLeast(111));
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
    "Restless Prairie",
    "Storvald, Frost Giant Jarl",
    "Daring Discovery",
    "Guardian of Faith",
    "Ghostblade Eidolon",
    "Steam Augury",
    "Havengul Runebinder",
    "Chronomancer",
    "RMS Titanic",
    "The Flux",
    "Dr. Madison Li",
    "Rakeclaw Gargantuan",
    "Bilbo, Birthday Celebrant",
];
