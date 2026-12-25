//! Cards push 5, lane L: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_l.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpNsEffect;

const NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// Foretell (CR 702.143), as pg_d1's: pay {2} on your turn to exile it from hand, cast it later for
/// its foretell cost.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// Miracle, as pre_sb's.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    on(
        d,
        When::LpNsMiracle,
        vec![],
        vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Temporal Trespass, with Zephyrim's miracle.
        "Temporal Mastery" => s(
            &[
                "Take an extra turn after this one. Exile Temporal Mastery.",
                "Miracle {1}{U}",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::ExtraTurn, Effect::ExileSourceSpell]);
                miracle(d, "{1}{U}");
            },
        ),
        // As Skitterbeam Battalion's prototype.
        "Rust Goliath" => s(&["Prototype {3}{G}{G} — 3/5"], |d, _| {
            let cost = ManaCost::parse("{3}{G}{G}").expect("cost");
            d.mana_ext.prototype = Some((cost, 3, 5, [false, false, false, false, true]));
        }),
        // As Naga Fleshcrafter.
        "Stunt Double" => s(
            &["You may have this creature enter as a copy of any creature on the battlefield."],
            |d, _| {
                d.enter_as_copy = true;
            },
        ),
        // Vanquish the Horde's wrath; pg_d1's foretell.
        "Doomskar" => s(&["Destroy all creatures.", "Foretell {1}{W}{W}"], |d, _| {
            spell(d, vec![], vec![Effect::DestroyAllCreatures]);
            foretell(d, "{1}{W}{W}");
        }),
        // Stoke the Flames' convoke; Mycoloth's devour.
        "Feaster of Fools" => s(&["Convoke", "Devour 2"], |d, _| {
            d.mana_ext.convoke = true;
            d.mana_ext.devour = 2;
        }),
        "Corridor Monitor" => s(
            &["When this creature enters, untap target artifact or creature you control."],
            |d, _| {
                let either = Filter {
                    artifacts: true,
                    ..YOUR_CREATURE
                };
                on(d, When::Enters, vec![either], vec![Effect::UntapTarget(0)]);
            },
        ),
        // Nebula Dragon's enters; Evernight Shade's pump, power only.
        "Tyrant of Kher Ridges" => s(
            &[
                "When this creature enters, it deals 4 damage to any target.",
                "{R}: This creature gets +1/+0 until end of turn.",
            ],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![Filter::ANY],
                    vec![damage(4, Recipient::Target(0))],
                );
                activated(
                    d,
                    "{R}",
                    false,
                    vec![],
                    vec![Effect::PumpSelf {
                        power: 1,
                        toughness: 0,
                    }],
                );
            },
        ),
        // As Banishing Betrayal.
        "Unauthorized Exit" => s(
            &["Return target nonland permanent to its owner's hand. Surveil 1."],
            |d, _| {
                spell(
                    d,
                    vec![NONLAND],
                    vec![Effect::Bounce(0), Effect::Surveil { n: 1 }],
                );
            },
        ),
        // As Coalition Relic's mana.
        "Alloy Myr" => s(&["{T}: Add one mana of any color."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        // As Elvish Piper.
        "Quicksilver Amulet" => s(
            &["{4}, {T}: You may put a creature card from your hand onto the battlefield."],
            |d, _| {
                activated(d, "{4}", true, vec![], vec![Effect::MayPutCreatureFromHand]);
            },
        ),
        // Treasure Cruise's delve; Murder.
        "Murderous Cut" => s(&["Delve", "Destroy target creature."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
        }),
        // Evincar's Justice's buyback; Wipe Away's bounce.
        "Capsize" => s(
            &["Buyback {3}", "Return target permanent to its owner's hand."],
            |d, _| {
                d.kicker = ManaCost::parse("{3}");
                d.zones.buyback_mana = true;
                spell(d, vec![PERMANENT], vec![Effect::Bounce(0)]);
            },
        ),
        // As Artifist Acumen.
        "Warlord's Fury" => s(
            &[
                "Creatures you control gain first strike until end of turn.",
                "Draw a card.",
            ],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::GrantAll {
                            who: Who::You,
                            keywords: Keywords::FIRST_STRIKE,
                        },
                        draw(1),
                    ],
                );
            },
        ),
        "Revitalize" => s(&["You gain 3 life.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }, draw(1)]);
        }),
        // As Blood Moon.
        "Magus of the Moon" => s(&["Nonbasic lands are Mountains."], |d, _| {
            d.nonbasic_lands_are_mountains = true
        }),
        // Mana Tithe; Migration Path's cycling.
        "Censor" => s(
            &[
                "Counter target spell unless its controller pays {1}.",
                "Cycling {U}",
            ],
            |d, _| {
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)]);
                let n = activated(d, "{U}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // As Elenda's first line.
        "Thanos, Death's Consort" => s(
            &["Whenever another creature dies, put a +1/+1 counter on Thanos."],
            |d, _| {
                on(
                    d,
                    When::AnotherCreatureDies,
                    vec![],
                    vec![Effect::CountersSelf { n: 1 }],
                );
            },
        ),
        // Gisa's replacement; Nihil Spellbomb's exile, with a draw.
        "Stone of Erech" => s(
            &[
                "If a creature an opponent controls would die, exile it instead.",
                "{2}, {T}, Sacrifice Stone of Erech: Exile target player's graveyard. Draw a card.",
            ],
            |d, _| {
                d.opponents_creatures_die_exiled = true;
                let exile = Effect::ExileGraveyard {
                    who: Who::TargetPlayer(0),
                };
                let n = activated(d, "{2}", true, vec![Filter::PLAYER], vec![exile, draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Colossus of the Blood Age's damage to each opponent.
        "Red Dragon" => s(&["Fire Breath — When this creature enters, it deals 4 damage to each opponent."], |d, _| {
            on(d, When::Enters, vec![], vec![damage(4, Recipient::EachOpponent)]);
        }),
        // Worldspine Wurm's token (Tokens::wurm_5: a 5/5 green Wurm with trample).
        "Armada Wurm" => s(&["When this creature enters, create a 5/5 green Wurm creature token with trample."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.wurm_5, n: 1 }]);
        }),
        "Priest of Gix" => s(&["When this creature enters, add {B}{B}{B}."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::AddMana { color: Color::Black, n: 3 }]);
        }),
        // As Impulse, three cards.
        "Anticipate" => s(
            &["Look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                spell(d, vec![], vec![look]);
            },
        ),
        // As Stinkdrinker Daredevil.
        "Knight of the Stampede" => s(&["Dinosaur spells you cast cost {2} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Dinosaur", 2));
        }),
        // Goblin Oriflamme's anthem, with menace.
        "Gruul War Chant" => s(&["Attacking creatures you control get +1/+0 and have menace."], |d, _| {
            static_on(d, Scope::YourAttackingCreatures, false, Keywords::MENACE);
            d.statics.last_mut().expect("just added").power = 1;
        }),
        // Green creatures you control (Legion's Initiative's scope); "other" changes nothing, as it has
        // intimidate itself.
        "Bellowing Tanglewurm" => s(&["Other green creatures you control have intimidate."], |d, _| {
            static_on(d, Scope::LpPaYourCreaturesOfColor(4), false, Keywords::INTIMIDATE);
        }),
        // Caldera Pyremaw's trigger.
        "Electrostatic Infantry" => s(&["Whenever you cast an instant or sorcery spell, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // As Lyse Hext's discount.
        "Iron Lad, Young Avenger" => s(&["Noncreature spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.noncreature_spell_discount = 1;
        }),
        // As Guerrilla Gorilla, any artifact or enchantment.
        "Westfold Rider" => s(&["Sacrifice this creature: Destroy target artifact or enchantment. Activate only as a sorcery."], |d, _| {
            let n = activated(d, "", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].sorcery = true;
        }),
        // Wasteland's target, sacrificing the creature.
        "Fulminator Mage" => s(&["Sacrifice this creature: Destroy target nonbasic land."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, nonbasic: true, ..Filter::ANY };
            let n = activated(d, "", false, vec![land], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Tokens::pest is Beledros Witherbloom's 1/1 black and green Pest with the dies gain.
        "Pest Summoning" => s(&["Create two 1/1 black and green Pest creature tokens with \"When this token dies, you gain 1 life.\""], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.pest, n: 2 }]);
        }),
        // Riverwise Augur; Worldspine Wurm's shuffle, then a scry.
        "Cavalier of Gales" => s(
            &[
                "When this creature enters, draw three cards, then put two cards from your hand on top of your library in any order.",
                "When this creature dies, shuffle it into its owner's library, then scry 2.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::DrawThenPutBack { draw: 3, back: 2 }]);
                on(d, When::Dies, vec![], vec![Effect::ShuffleSourceFromGraveyardIntoLibrary, Effect::Scry { n: 2 }]);
            },
        ),
        // Tributary Instructor's mentor; Crystal Barricade's prevention; Skyship Stalker's first strike.
        "Tajic, Legion's Edge" => s(
            &[
                "Mentor",
                "Prevent all noncombat damage that would be dealt to other creatures you control.",
                "{R}{W}: Tajic gains first strike until end of turn.",
            ],
            |d, _| {
                let lesser = Filter { attacking: true, power_less_than_source: true, ..CREATURE };
                on(d, When::Attacks, vec![lesser], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.prevent_noncombat_to_others = true;
                activated(d, "{R}{W}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE }]);
            },
        ),
        // Solemn Recruit's revolt, a Servo; Viscera Seer's scry for {1}.
        "Hidden Stockpile" => s(
            &[
                "Revolt — At the beginning of your end step, if a permanent left the battlefield under your control this turn, create a 1/1 colorless Servo artifact creature token.",
                "{1}, Sacrifice a creature: Scry 1.",
            ],
            |d, t| {
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::CreateToken { who: Who::You, def: t.servo, n: 1 }]);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cFRevolt);
                let n = activated(d, "{1}", false, vec![], vec![Effect::Scry { n: 1 }]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        // As Restless Prairie; Afterthought Sentry's exile, with a Food.
        "Restless Cottage" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B} or {G}.",
                "{2}{B}{G}: This land becomes a 4/4 black and green Horror creature until end of turn. It's still a land.",
                "Whenever this land attacks, create a Food token and exile up to one target card from a graveyard.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
                let horror = Effect::BecomeCreatureUntilEotWith {
                    power: 4,
                    toughness: 4,
                    subtypes: &["Horror"],
                    keywords: Keywords::NONE,
                    colors: Some([false, false, true, false, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{B}{G}", false, vec![], vec![horror]);
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                let ability = up_to(vec![graveyard_cards(false, Controller::Any)], vec![food, Effect::Exile(0)]);
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        // As Dalek Squadron.
        "Wyrm's Crossing Patrol" => s(&["Myriad"], |d, _| {
            d.mana_ext.myriad = 1;
        }),
        // Rally the Galadhrim's copy; Chemister's Insight's jump-start.
        "Quasiduplicate" => s(&["Create a token that's a copy of target creature you control.", "Jump-start"], |d, _| {
            spell(d, vec![YOUR_CREATURE], vec![Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false }]);
            d.zones.w3c_e.ways = vec![bolt_core::W3cEWay::JUMP_START];
        }),
        // Ephemerate's blink, any nontoken permanent.
        "Flicker" => s(&["Exile target nontoken permanent, then return it to the battlefield under its owner's control."], |d, _| {
            let nontoken = Filter { nontoken: true, ..PERMANENT };
            spell(d, vec![nontoken], vec![Effect::BlinkSlot(0)]);
        }),
        // Redress Fate's mass return.
        "Brilliant Restoration" => s(&["Return all artifact and enchantment cards from your graveyard to the battlefield."], |d, _| {
            use bolt_core::W4cMassKind::{Artifact, Enchantment};
            let cards = bolt_core::W4cMassCards {
                all_graveyards: false,
                tests: &[bolt_core::W4cMassTest::OneOf(&[Artifact, Enchantment])],
                tapped: false,
                haste: false,
                black_zombies: false,
            };
            spell(d, vec![], vec![Effect::LaneW4cMass(bolt_core::W4cMassEffect::Reanimate(cards))]);
        }),
        // A land target, then Storm's Wrath's sweep.
        "Star of Extinction" => s(
            &["Destroy target land. Star of Extinction deals 20 damage to each creature and each planeswalker."],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                spell(d, vec![land], vec![Effect::Destroy(0), damage(20, Recipient::EachCreatureAndPlaneswalker)]);
            },
        ),
        // As Spider-Bot, for a Faerie card.
        "Faerie Harbinger" => s(
            &["When this creature enters, you may search your library for a Faerie card, reveal it, then shuffle and put that card on top."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Faerie"), SearchTo::Top)]),
        ),
        // An anthem; Otherworldly Escort's target.
        "Spear of Heliod" => s(
            &["Creatures you control get +1/+1.", "{1}{W}{W}, {T}: Destroy target creature that dealt damage to you this turn."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                let hit_you = Filter { lpo_dealt_damage_to_you_this_turn: true, ..CREATURE };
                activated(d, "{1}{W}{W}", true, vec![hit_you], vec![Effect::Destroy(0)]);
            },
        ),
        // Its mana from its land types (scripted, so set here); snow from the type line.
        "Arctic Treeline" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
        }),
        // As Drown in Ichor, -1/-1.
        "Whisper of the Dross" => s(&["Target creature gets -1/-1 until end of turn. Proliferate."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }, Effect::Proliferate]);
        }),
        // Walk the Aeons' extra turn, twice.
        "Time Stretch" => s(&["Target player takes two extra turns after this one."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::ExtraTurnFor(0), Effect::ExtraTurnFor(0)]);
        }),
        // Act of Aggression on entering; Veteran Beastrider's pump with a drain.
        "Sauron, the Lidless Eye" => s(
            &[
                "When Sauron enters, gain control of target creature an opponent controls until end of turn. Untap it. It gains haste until end of turn.",
                "{1}{B}{R}: Creatures you control get +2/+0 until end of turn. Each opponent loses 2 life.",
            ],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                on(d, When::Enters, vec![OPP_CREATURE], effects);
                let pump = Effect::PumpAll { who: Who::You, power: 2, toughness: 0 };
                activated(d, "{1}{B}{R}", false, vec![], vec![pump, Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
            },
        ),
        // Starlight Snare, with a proliferate.
        "Mesmerizing Dose" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature, then proliferate.",
                "Enchanted creature doesn't untap during its controller's untap step.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached, Effect::Proliferate]);
                d.enchanted_doesnt_untap = true;
            },
        ),
        // Elspeth Tirel's gain, twice: 2 life for each creature you control.
        "Blighted Steppe" => s(
            &["{T}: Add {C}.", "{3}{W}, {T}, Sacrifice this land: You gain 2 life for each creature you control."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let gain = vec![Effect::GainLifePerCreatureYouControl, Effect::GainLifePerCreatureYouControl];
                let n = activated(d, "{3}{W}", true, vec![], gain);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Emmara's token (Tokens::soldier_lifelink).
        "Hunted Witness" => s(&["When this creature dies, create a 1/1 white Soldier creature token with lifelink."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier_lifelink, n: 1 }]);
        }),
        _ => None,
    }
}

pub const W5_L_SCRIPTED: &[&str] = &[
    "Temporal Mastery",
    "Rust Goliath",
    "Stunt Double",
    "Doomskar",
    "Feaster of Fools",
    "Corridor Monitor",
    "Tyrant of Kher Ridges",
    "Unauthorized Exit",
    "Alloy Myr",
    "Quicksilver Amulet",
    "Murderous Cut",
    "Capsize",
    "Warlord's Fury",
    "Revitalize",
    "Magus of the Moon",
    "Censor",
    "Thanos, Death's Consort",
    "Stone of Erech",
    "Red Dragon",
    "Armada Wurm",
    "Priest of Gix",
    "Anticipate",
    "Knight of the Stampede",
    "Gruul War Chant",
    "Bellowing Tanglewurm",
    "Electrostatic Infantry",
    "Iron Lad, Young Avenger",
    "Westfold Rider",
    "Fulminator Mage",
    "Pest Summoning",
    "Cavalier of Gales",
    "Tajic, Legion's Edge",
    "Hidden Stockpile",
    "Restless Cottage",
    "Wyrm's Crossing Patrol",
    "Quasiduplicate",
    "Flicker",
    "Brilliant Restoration",
    "Star of Extinction",
    "Faerie Harbinger",
    "Spear of Heliod",
    "Arctic Treeline",
    "Whisper of the Dross",
    "Time Stretch",
    "Sauron, the Lidless Eye",
    "Mesmerizing Dose",
    "Blighted Steppe",
    "Hunted Witness",
];
