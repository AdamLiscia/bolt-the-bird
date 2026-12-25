//! Cards push 5, lane L: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_l.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::LpNsEffect;

/// Lane W3cA: count, then do.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Lane W3cA: remember a count for `N::Kept`.
fn keep(n: N) -> Effect {
    W3cAEffect::Keep(n).effect()
}

fn pump(n: N, on: On, power: i32, toughness: i32) -> Effect {
    run(n, Do::Pump { on, power, toughness })
}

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
        // Lane W3cA's devotion count, as damage to each opponent.
        "Fanatic of Mogis" => s(&["When this creature enters, it deals damage to each opponent equal to your devotion to red."], |d, _| {
            let devotion = N::Devotion([false, false, false, true, false]);
            on(d, When::Enters, vec![], vec![run(devotion, Do::Damage(To::Players(W::Opponents)))]);
        }),
        // Aftermath Analyst's mill; Graveblade Marauder's count, lost by each opponent.
        "Black Widow, Daring Operative" => s(
            &[
                "When Black Widow enters, mill three cards.",
                "Whenever Black Widow deals combat damage to a player, each opponent loses life equal to the number of creature cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                let yard = N::Cards(W::You, What::CREATURE);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![run(yard, Do::LoseLife(W::Opponents))]);
            },
        ),
        // Delve; X tapped Zombies (Tokens::zombie, the 2/2 black Zombie).
        "Empty the Pits" => s(&["Delve", "Create X tapped 2/2 black Zombie creature tokens."], |d, t| {
            d.mana_ext.delve = true;
            spell(d, vec![], vec![run(N::X, Do::TokensTapped { def: t.zombie })]);
        }),
        // Gearseeker Serpent's affinity; half the artifacts, rounded down; Bosh, Iron Golem's fling.
        "Imskir Iron-Eater" => s(
            &[
                "Affinity for artifacts",
                "When Imskir enters, you draw X cards and you lose X life, where X is half the number of artifacts you control, rounded down.",
                "{3}{R}, Sacrifice an artifact: Imskir deals damage equal to the sacrificed artifact's mana value to any target.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                const ARTIFACTS: N = N::Permanents(W::You, What { artifact: true, ..What::ANY });
                const HALF: N = N::HalfDown(&ARTIFACTS);
                on(d, When::Enters, vec![], vec![keep(HALF), run(N::Kept, Do::Draw(W::You)), run(N::Kept, Do::LoseLife(W::You))]);
                let fling = run(N::Extra(Stat::ManaValue), Do::Damage(To::Slot(0)));
                let n = activated(d, "{3}{R}", false, vec![Filter::ANY], vec![fling]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        // As Mass Appeal, for Islands.
        "Flow of Ideas" => s(&["Draw a card for each Island you control."], |d, _| {
            spell(d, vec![], vec![run(N::Permanents(W::You, What::sub(&["Island"])), Do::Draw(W::You))]);
        }),
        "Hobbit's Sting" => s(
            &["Hobbit's Sting deals X damage to target creature, where X is the number of creatures you control plus the number of Foods you control."],
            |d, _| {
                const X: N = N::Sum(&[N::Permanents(W::You, What::CREATURE), N::Permanents(W::You, What::sub(&["Food"]))]);
                spell(d, vec![CREATURE], vec![run(X, Do::Damage(To::Slot(0)))]);
            },
        ),
        // Firebird's pump, by Qala's counters; Tigra's growth; Zacama's gain.
        "Qala, Ajani's Pridemate" => s(
            &[
                "Whenever Qala attacks, other attacking creatures you control get +X/+0 until end of turn, where X is the number of counters on Qala.",
                "Whenever you gain life, put a +1/+1 counter on Qala.",
                "{3}{W}: You gain 1 life.",
            ],
            |d, _| {
                let others = On::Each(W::You, What { attacking: true, ..What::CREATURE.other() });
                on(d, When::Attacks, vec![], vec![pump(N::Source(Stat::AnyCounters), others, 1, 0)]);
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
                activated(d, "{3}{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        // Merfolk Skydiver's counter; one on each attacker with a +1/+1 counter.
        "Oran-Rief Ooze" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature you control.",
                "Whenever this creature attacks, put a +1/+1 counter on each attacking creature with a +1/+1 counter on it.",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let countered = On::Each(W::Everyone, What { attacking: true, plus_counter: true, ..What::CREATURE });
                on(d, When::Attacks, vec![], vec![run(N::Fixed(1), Do::Counters(countered))]);
            },
        ),
        // Syr Elenora's power, by cards drawn this turn; Hardbristle Bandit's crime trigger, a may-loot.
        "Duelist of the Mind" => s(
            &[
                "Duelist of the Mind's power is equal to the number of cards you've drawn this turn.",
                "Whenever you commit a crime, you may draw a card. If you do, discard a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(N::Drawn(W::You)), None));
                may(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![draw(1), discard(1)]);
            },
        ),
        // Change of Fortune's discard; lane W3cA's card types among your graveyard's cards.
        "Peer Past the Veil" => s(
            &["Discard your hand. Then draw X cards, where X is the number of card types among cards in your graveyard."],
            |d, _| {
                spell(d, vec![], vec![Effect::YouDiscardHand, run(N::CardTypesInGraveyards(W::You), Do::Draw(W::You))]);
            },
        ),
        // Oppression's two triggers, as damage to the caster.
        "Spellshock" => s(&["Whenever a player casts a spell, this enchantment deals 2 damage to that player."], |d, _| {
            on(d, When::YouCast, vec![], vec![damage(2, Recipient::You)]);
            on(d, When::OpponentCasts, vec![], vec![damage(2, Recipient::OpponentThatPlayer)]);
        }),
        // Destructive Urge's trigger (an Aura's attached creature); a may basic land search.
        "One with Nature" => s(
            &[
                "Enchant creature",
                "Whenever enchanted creature deals combat damage to a player, you may search your library for a basic land card, put that card onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                may(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![land]);
            },
        ),
        // A Scarecrow sacrifice as Treasure-sacrifice costs; Resistance Is Futile's artifact creature card.
        "Scarecrone" => s(
            &["{1}, Sacrifice a Scarecrow: Draw a card.", "{4}, {T}: Return target artifact creature card from your graveyard to the battlefield."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_subtype = Some("Scarecrow");
                let card = Filter { artifact_cards: true, ..graveyard_cards(true, Controller::You) };
                activated(d, "{4}", true, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        // Lane W3cA's counted enters-with; Endless Cockroaches' return.
        "Michelangelo, On the Scene" => s(
            &[
                "Michelangelo enters with a +1/+1 counter on him for each land you control.",
                "When Michelangelo dies, return this card to your hand.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters = Some(N::Permanents(W::You, What { land: true, ..What::ANY }));
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        // As Olivia's Dragoon.
        "Songbird, Sonic Screamer" => s(&["Discard a card: Songbird gains flying until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
            d.activated[n].discard_any_card = true;
        }),
        // Gourmand's Talent's first-life trigger, Tokens::cat (the 1/1 white Cat); Heliod's grant, Clerics only.
        "Attended Healer" => s(
            &[
                "Whenever you gain life for the first time each turn, create a 1/1 white Cat creature token.",
                "{2}{W}: Another target Cleric gains lifelink until end of turn.",
            ],
            |d, t| {
                let first = When::YouGainLifeFirstTime { your_turn_only: false };
                on(d, first, vec![], vec![Effect::CreateToken { who: Who::You, def: t.cat, n: 1 }]);
                let cleric = Filter { other: true, subtype: Some("Cleric"), ..CREATURE };
                activated(d, "{2}{W}", false, vec![cleric], vec![Effect::Grant { slot: 0, keywords: Keywords::LIFELINK }]);
            },
        ),
        // Courser of Kruphix's reveal (information only); One with the Multiverse's top-of-library play.
        "Future Sight" => s(
            &["Play with the top card of your library revealed.", "You may play lands and cast spells from the top of your library."],
            |d, _| {
                d.lands_from_top = true;
                d.top_spells_min_mana_value = Some(0);
            },
        ),
        // Fervent Denial's counter; Izzet Charm's loot.
        "You Find the Villains' Lair" => s(
            &[
                "Choose one —",
                "• Foil Their Scheme — Counter target spell.",
                "• Learn Their Secrets — Draw two cards, then discard two cards.",
            ],
            |d, _| {
                modes(d, vec![Ability::new(vec![SPELL], vec![Effect::Counter(0)]), Ability::new(vec![], vec![draw(2), discard(2)])]);
            },
        ),
        "Cruel Witness" => s(&["Whenever you cast a noncreature spell, surveil 1."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "The Vision and Scarlet Witch" => s(
            &["Whenever you cast a spell, add {R} and put a +1/+1 counter on The Vision and Scarlet Witch."],
            |d, _| {
                on(d, When::YouCast, vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }, Effect::CountersSelf { n: 1 }]);
            },
        ),
        // As Mass Mutiny, on entering.
        "Molten Primordial" => s(
            &["When this creature enters, for each opponent, gain control of up to one target creature that player controls until end of turn. Untap those creatures. They gain haste until end of turn."],
            |d, _| {
                let targets = per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo);
                let mut effects = per_slot(OPP_CREATURE, Effect::GainControlUntilEot);
                effects.extend(per_slot(OPP_CREATURE, Effect::UntapTarget));
                effects.extend(per_slot(OPP_CREATURE, |k| Effect::Grant { slot: k, keywords: Keywords::HASTE }));
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(targets, effects) });
            },
        ),
        // Dragonlord Kolaghan's haste; a may discard-your-hand, then lane W3cA's attacker count.
        "Smellerbee, Rebel Fighter" => s(
            &[
                "Other creatures you control have haste.",
                "Whenever Smellerbee attacks, you may discard your hand. If you do, draw cards equal to the number of attacking creatures.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::HASTE);
                let attackers = N::Permanents(W::Everyone, What { attacking: true, ..What::CREATURE });
                may(d, When::Attacks, vec![], vec![Effect::YouDiscardHand, run(attackers, Do::Draw(W::You))]);
            },
        ),
        // As Genesis Device's search, for a Cave.
        "Scampering Surveyor" => s(
            &["When this creature enters, search your library for a basic land card or Cave card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::LpPaBasicLandOr("Cave"), SearchTo::Battlefield { tapped: true })]);
            },
        ),
        // Reprobation's static, without the type change.
        "Kasmina's Transmutation" => s(
            &["Enchant creature", "Enchanted creature loses all abilities and has base power and toughness 1/1."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.lose_abilities = true;
                st.base_pt = Some((1, 1));
            },
        ),
        // Mistmeadow Witch's flicker, sacrificing the Staff.
        "Voyager Staff" => s(
            &["{2}, Sacrifice this artifact: Exile target creature. Return the exiled card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let n = activated(d, "{2}", false, vec![CREATURE], vec![Effect::Flicker(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Splatter Technique's sweep, 3; Pest Control's lane W4cMass destroy, artifacts at most 3.
        "Brotherhood's End" => s(
            &[
                "Choose one —",
                "• Brotherhood's End deals 3 damage to each creature and each planeswalker.",
                "• Destroy all artifacts with mana value 3 or less.",
            ],
            |d, _| {
                use bolt_core::W4cMassCmp::AtMost;
                use bolt_core::W4cMassKind::Artifact;
                use bolt_core::W4cMassNum::N as Num;
                use bolt_core::W4cMassTest::{ManaValue, OneOf};
                let all = bolt_core::W4cMassEffect::All {
                    who: bolt_core::W4cMassWho::Everyone,
                    tests: &[OneOf(&[Artifact]), ManaValue(AtMost, Num(3))],
                    acts: &[bolt_core::W4cMassAct::Destroy],
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![damage(3, Recipient::EachCreatureAndPlaneswalker)]),
                        Ability::new(vec![], vec![Effect::LaneW4cMass(all)]),
                    ],
                );
            },
        ),
        // Prowess; Veinwitch Coven's may-pay, then a double strike grant.
        "Shu Yun, the Silent Tempest" => s(
            &[
                "Prowess",
                "Whenever you cast a noncreature spell, you may pay {R/W}{R/W}. If you do, target creature gains double strike until end of turn.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let pay = Effect::MayPay(ManaCost::parse("{R/W}{R/W}").expect("a mana cost"));
                on(d, When::YouCastNoncreature, vec![CREATURE], vec![pay, Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
            },
        ),
        // Misdirection's pitch, a black card; Render Speechless's discard, any player.
        "Unmask" => s(
            &[
                "You may exile a black card from your hand rather than pay this spell's mana cost.",
                "Target player reveals their hand. You choose a nonland card from it. That player discards that card.",
            ],
            |d, _| {
                d.mana_ext.pitch_with_life = Some((2, 0)); // black, no life
                spell(d, vec![Filter::PLAYER], vec![Effect::ChooseDiscard { slot: 0 }]);
            },
        ),
        // Scuttletide's crab (crab_0_3_blue); Root Out's investigate.
        "Hard Evidence" => s(&["Create a 0/3 blue Crab creature token.", "Investigate."], |d, t| {
            let crab = Effect::CreateToken { who: Who::You, def: t.grown("crab_0_3_blue"), n: 1 };
            spell(d, vec![], vec![crab, Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        // Cavern-Hoard Dragon's treasures for the player it hit; Turtle Blimp's crew.
        "Hoard Hauler" => s(
            &["Whenever this Vehicle deals combat damage to a player, create a Treasure token for each artifact they control.", "Crew 3"],
            |d, t| {
                let treasures = bolt_core::MpPdEffect::TreasuresPerThatPlayersArtifact { def: t.treasure };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneMpPd(treasures)]);
                let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[k].crew = 3;
            },
        ),
        // A historic-cast trigger (Diligent Excavator's); a may-pay, then a copy of itself.
        "Mishra's Self-Replicator" => s(
            &["Whenever you cast a historic spell, you may pay {1}. If you do, create a token that's a copy of this creature."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("a mana cost"));
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::LpPcYouCastHistoric, vec![], vec![pay, copy]);
            },
        ),
        // Proliferate; Khalni Ambush's fight, the second target optional (as Render Speechless's).
        "Smell Fear" => s(
            &["Proliferate.", "Target creature you control fights up to one target creature you don't control."],
            |d, _| {
                let mut a = Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Proliferate, Effect::FightBetween { a: 0, b: 1 }]);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        // Death Cloud's queue with X = 1.
        "Smallpox" => s(
            &["Each player loses 1 life, discards a card, sacrifices a creature of their choice, then sacrifices a land of their choice."],
            |d, _| {
                let effects = vec![
                    Effect::LoseLife { who: Who::You, n: 1 },
                    Effect::LoseLife { who: Who::EachOpponent, n: 1 },
                    Effect::Discard { who: Who::You, n: 1 },
                    Effect::Discard { who: Who::EachOpponent, n: 1 },
                    Effect::SacrificeCreatures { who: Who::You, n: 1 },
                    Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 },
                    Effect::SacrificeLandsBy(Who::You, 1),
                    Effect::SacrificeLandsBy(Who::EachOpponent, 1),
                ];
                spell(d, vec![], effects);
            },
        ),
        // Epic Struggle's upkeep win, Oversold Cemetery's graveyard count.
        "Mortal Combat" => s(
            &["At the beginning of your upkeep, if twenty or more creature cards are in your graveyard, you win the game."],
            |d, _| {
                let twenty = Condition::GrPdCreatureCardsInYourGraveyardAtLeast(20);
                conditional(d, When::Upkeep { your_turn_only: true }, twenty, vec![], vec![Effect::WinTheGame]);
            },
        ),
        // Polluted Bonds's "that player" for an opponent's land; your own land hits you.
        "Ankh of Mishra" => s(&["Whenever a land enters, this artifact deals 2 damage to that land's controller."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![damage(2, Recipient::You)]);
            on(d, When::LandOpponentControlsEnters, vec![], vec![damage(2, Recipient::OpponentThatPlayer)]);
        }),
        // Damia's skip; a land is played only on its player's own turn (CR 305.1), so "you play a
        // land" is a player playing a land on your turn.
        "Infernal Sovereign" => s(
            &["Skip your draw step.", "Whenever you play a land or cast a spell, you draw a card and you lose 1 life."],
            |d, _| {
                d.skip_draw_step = true;
                let pay = || vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
                conditional(d, When::PlayerPlaysLand, Condition::YourTurn, vec![], pay());
                on(d, When::YouCast, vec![], pay());
            },
        ),
        // Sanctum of Ugin's may-sacrifice-then-search; Spit Flame's graveyard Dragon trigger, here
        // a Demon and no payment.
        "Blood Speaker" => s(
            &[
                "At the beginning of your upkeep, you may sacrifice this creature. If you do, search your library for a Demon card, reveal that card, put it into your hand, then shuffle.",
                "Whenever a Demon you control enters, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                let demon = search(SearchFor::Subtype("Demon"), SearchTo::Hand);
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::SacrificeSource, demon]);
                d.lp_pa.graveyard_subtype_enters_trigger = Some(("Demon", d.triggers.len()));
                on(d, When::Never, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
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
    "Fanatic of Mogis",
    "Black Widow, Daring Operative",
    "Empty the Pits",
    "Imskir Iron-Eater",
    "Flow of Ideas",
    "Hobbit's Sting",
    "Qala, Ajani's Pridemate",
    "Oran-Rief Ooze",
    "Duelist of the Mind",
    "Peer Past the Veil",
    "Spellshock",
    "One with Nature",
    "Scarecrone",
    "Michelangelo, On the Scene",
    "Songbird, Sonic Screamer",
    "Attended Healer",
    "Future Sight",
    "You Find the Villains' Lair",
    "Cruel Witness",
    "The Vision and Scarlet Witch",
    "Molten Primordial",
    "Smellerbee, Rebel Fighter",
    "Scampering Surveyor",
    "Kasmina's Transmutation",
    "Voyager Staff",
    "Brotherhood's End",
    "Shu Yun, the Silent Tempest",
    "Unmask",
    "Hard Evidence",
    "Hoard Hauler",
    "Mishra's Self-Replicator",
    "Smell Fear",
    "Smallpox",
    "Mortal Combat",
    "Ankh of Mishra",
    "Infernal Sovereign",
    "Blood Speaker",
];
