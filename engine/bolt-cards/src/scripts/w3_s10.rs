//! Cards push 3, Standard lane S10: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s10.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpOEffect, LpPaEffect, LpPbEffect, LpPcEffect};

fn earth(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// Earthbend's "When it dies or is exiled, return it to the battlefield tapped", as Ba Sing Se.
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(d, When::Never, vec![], vec![earth(LpPaEffect::ReturnExtraTapped)]);
}

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Station" (CR 702.184): the player names the creature to tap; an artifact creature at `at` or more
/// charge counters (as Hearthhull).
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// "As long as you control seven or more lands, this creature gets +P/+T."
fn seven_lands(d: &mut CardDef, power: i32, toughness: i32) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let more = d.statics.last_mut().expect("just added");
    (more.power, more.toughness) = (power, toughness);
    more.condition = Some(StaticCondition::ControlLandsAtLeast(7));
}

/// "Cycling {cost}" (CR 702.29a).
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

const CREATURE_OR_VEHICLE: Filter = Filter {
    artifacts: true,
    grpc_creature_or_vehicle: true,
    ..CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Nightmare Sower" => s(
            &["Whenever you cast a spell during an opponent's turn, put a -1/-1 counter on up to one target creature."],
            |d, _| {
                let ability = up_to(vec![CREATURE], vec![Effect::MinusCounter(0)]);
                d.triggers.push(Trigger { when: When::YouCastOnOpponentsTurn, ability });
            },
        ),
        "Impolite Entrance" => s(&["Target creature gains trample and haste until end of turn.", "Draw a card."], |d, _| {
            let keywords = Keywords::TRAMPLE.with(Keywords::HASTE);
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords }, draw(1)]);
        }),
        "Twinflame Travelers" => s(
            &["If a triggered ability of another Elemental you control triggers, it triggers an additional time."],
            |d, _| {
                d.doubles_triggers_of = Some(bolt_core::TriggerDoubler::LpPbOtherSubtypeWhileAtLeast("Elemental", 1));
            },
        ),
        "Bile-Vial Boggart" => s(&["When this creature dies, put a -1/-1 counter on up to one target creature."], |d, _| {
            let ability = up_to(vec![CREATURE], vec![Effect::MinusCounter(0)]);
            d.triggers.push(Trigger { when: When::Dies, ability });
        }),
        // As Pyrrhic Strike: naming a creature to blight casts the last mode.
        "Cinder Strike" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Cinder Strike deals 2 damage to target creature. It deals 4 damage to that creature instead if this spell's additional cost was paid.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![damage(2, Recipient::Target(0))]),
                        Ability::new(vec![CREATURE], vec![damage(4, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        "Reckless Ransacking" => s(
            &["Target creature gets +3/+2 until end of turn. Create a Treasure token."],
            |d, t| spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 2 }, token(t.treasure)]),
        ),
        "Prideful Feastling" => s(&["Changeling"], |d, _| d.changeling = true),
        "Tiger-Seal" => s(
            &["At the beginning of your upkeep, tap this creature.", "Whenever you draw your second card each turn, untap this creature."],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::TapSelf]);
                on(d, When::YouDrawSecond, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Earthbender Ascension" => s(
            &[
                "When this enchantment enters, earthbend 2. Then search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "Landfall — Whenever a land you control enters, put a quest counter on this enchantment. When you do, if it has four or more quest counters on it, put a +1/+1 counter on target creature you control. It gains trample until end of turn.",
            ],
            |d, _| {
                let fetch = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                on(d, When::Enters, vec![YOUR_LAND], vec![earth(LpPaEffect::Earthbend { slot: 0, n: 2 }), fetch]);
                on(d, When::LandYouControlEnters, vec![], vec![Effect::QuestCounterSelf, earth(LpPaEffect::Reflexive(2))]);
                conditional(
                    d,
                    When::Never,
                    Condition::SourceQuestCountersAtLeast(4),
                    vec![YOUR_CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }],
                );
                earthbend_return(d);
            },
        ),
        "Sokka, Bold Boomeranger" => s(
            &[
                "When Sokka enters, discard up to two cards, then draw that many cards.",
                "Whenever you cast an artifact or Lesson spell, put a +1/+1 counter on Sokka.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::DiscardUpToThenDrawThatMany(2)]);
                // No card is both an artifact and a Lesson, so one spell never triggers both.
                for when in [When::YouCastArtifact, When::YouCastSubtype("Lesson")] {
                    on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
                }
            },
        ),
        "Airbender's Reversal" => s(
            &["Choose one —", "• Destroy target attacking creature.", "• Airbend target creature you control."],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                let airbend = Effect::LaneLpPc(LpPcEffect::AirbendSlot(0));
                modes(
                    d,
                    vec![
                        Ability::new(vec![attacking], vec![Effect::Destroy(0)]),
                        Ability::new(vec![YOUR_CREATURE], vec![airbend]),
                    ],
                );
            },
        ),
        "Invasion Reinforcements" => s(&["When this creature enters, create a 1/1 white Ally creature token."], |d, t| {
            on(d, When::Enters, vec![], vec![token(t.grown("ally_1_1_white"))]);
        }),
        "Cat-Gator" => s(
            &["When this creature enters, it deals damage equal to the number of Swamps you control to any target."],
            |d, _| {
                let hit = Effect::SourceDamagePerSubtypeYouControl { to: 0, sub: "Swamp" };
                on(d, When::Enters, vec![Filter::ANY], vec![hit]);
            },
        ),
        "Northern Air Temple" => s(
            &[
                "When Northern Air Temple enters, each opponent loses X life and you gain X life, where X is the number of Shrines you control.",
                "Whenever another Shrine you control enters, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                // As Sanctum of Stone Fangs.
                const DRAIN: &Effect = &Effect::LaneLpPb(LpPbEffect::EachOpponentLosesXYouGainX);
                let shrines = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl { sub: "Shrine", mult: 1, e: DRAIN });
                on(d, When::Enters, vec![], vec![shrines]);
                let one = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Shrine"]), vec![], one);
            },
        ),
        "Rockalanche" => s(&["Earthbend X, where X is the number of Forests you control.", "Flashback {5}{G}"], |d, _| {
            const GROW: &Effect = &Effect::Counters { slot: 0, n: 0 };
            let forests = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl { sub: "Forest", mult: 1, e: GROW });
            spell(d, vec![YOUR_LAND], vec![earth(LpPaEffect::Earthbend { slot: 0, n: 0 }), forests]);
            d.flashback = ManaCost::parse("{5}{G}");
            earthbend_return(d);
        }),
        "Jet, Freedom Fighter" => s(
            &[
                "When Jet enters, he deals damage equal to the number of creatures you control to target creature an opponent controls.",
                "When Jet dies, put a +1/+1 counter on each of up to two target creatures.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::DamageEqualCreaturesYouControl(0)]);
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                d.triggers.push(Trigger { when: When::Dies, ability: up_to(vec![CREATURE; 2], grow) });
            },
        ),
        "Compassionate Healer" => s(&["Whenever this creature becomes tapped, you gain 1 life and scry 1."], |d, _| {
            let effects = vec![Effect::GainLife { who: Who::You, n: 1 }, Effect::Scry { n: 1 }];
            on(d, When::BecomesTapped, vec![], effects);
        }),
        "Sandbenders' Storm" => s(
            &["Choose one —", "• Destroy target creature with power 4 or greater.", "• Earthbend 3."],
            |d, _| {
                let big = Filter { creature_min_power: Some(4), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![big], vec![Effect::Destroy(0)]),
                        Ability::new(vec![YOUR_LAND], vec![earth(LpPaEffect::Earthbend { slot: 0, n: 3 })]),
                    ],
                );
                earthbend_return(d);
            },
        ),
        "Iguana Parrot" => s(&["Prowess"], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        "Azula Always Lies" => s(
            &[
                "Choose one or both —",
                "• Target creature gets -1/-1 until end of turn.",
                "• Put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                // Two "target creature"s: the second filter differs (any mana value), so one creature
                // may be both (CR 115.3).
                let second = Filter { min_mana_value: Some(0), ..CREATURE };
                let shrink = Effect::Pump { slot: 0, power: -1, toughness: -1 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![shrink]),
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                        Ability::new(vec![CREATURE, second], vec![shrink, Effect::Counters { slot: 1, n: 1 }]),
                    ],
                );
            },
        ),
        "Hog-Monkey" => s(
            &[
                "At the beginning of combat on your turn, target creature you control with a +1/+1 counter on it gains menace until end of turn.",
                "Exhaust — {5}: Put two +1/+1 counters on this creature.",
            ],
            |d, _| {
                let grown = Filter { plus_counter: true, ..YOUR_CREATURE };
                on(d, When::BeginCombatYourTurn, vec![grown], vec![Effect::Grant { slot: 0, keywords: Keywords::MENACE }]);
                let n = activated(d, "{5}", false, vec![], vec![Effect::CountersSelf { n: 2 }]);
                d.activated[n].exhaust = true;
            },
        ),
        "Deserter's Disciple" => s(
            &["{T}: Another target creature you control with power 2 or less can't be blocked this turn."],
            |d, _| {
                let small = Filter { other: true, creature_max_power: Some(2), ..YOUR_CREATURE };
                activated(d, "", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Deepchannel Duelist" => s(
            &["At the beginning of your end step, untap target Merfolk you control.", "Other Merfolk you control get +1/+1."],
            |d, _| {
                let merfolk = Filter {
                    subtype: Some("Merfolk"),
                    artifacts: true,
                    enchantments: true,
                    lands: true,
                    planeswalkers: true,
                    ..YOUR_CREATURE
                };
                on(d, When::EndStep { your_turn_only: true }, vec![merfolk], vec![Effect::UntapTarget(0)]);
                lord(d, "Merfolk");
            },
        ),
        "White Lotus Reinforcements" => s(&["Other Allies you control get +1/+1."], |d, _| lord(d, "Ally")),
        "Yuyan Archers" => s(&["When this creature enters, you may discard a card. If you do, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::MayDiscardToDraw]);
        }),
        "Saber-Tooth Moose-Lion" => s(&["Forestcycling {2}"], |d, _| {
            let forest = search(SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false }, SearchTo::Hand);
            let n = activated(d, "{2}", false, vec![], vec![forest]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Foggy Bottom Swamp" => s(
            &["This land enters tapped.", "{T}: Add {B} or {G}.", "{4}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Daily Bugle Building" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "Smear Campaign — {1}, {T}: Target legendary creature gains menace until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                colorless(d);
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                let legend = Filter { legendary_only: true, ..CREATURE };
                let n = activated(d, "{1}", true, vec![legend], vec![Effect::Grant { slot: 0, keywords: Keywords::MENACE }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Wild Pack Squad" => s(
            &["At the beginning of combat on your turn, up to one target creature gains first strike and vigilance until end of turn."],
            |d, _| {
                let keywords = Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE);
                let ability = up_to(vec![CREATURE], vec![Effect::Grant { slot: 0, keywords }]);
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability });
            },
        ),
        "Green Goblin, Revenant" => s(
            &["Whenever Green Goblin attacks, discard a card. Then draw a card for each card you've discarded this turn."],
            |d, _| on(d, When::Attacks, vec![], vec![discard(1), Effect::DrawPerCardYouDiscardedThisTurn]),
        ),
        "Venom, Evil Unleashed" => s(
            &["{2}{B}, Exile this card from your graveyard: Put two +1/+1 counters on target creature. It gains deathtouch until end of turn. Activate only as a sorcery."],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH };
                renew(d, "{2}{B}", vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }, grant]);
            },
        ),
        "Professional Wrestler" => s(
            &["When this creature enters, create a Treasure token.", "This creature can't be blocked by more than one creature."],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.treasure)]);
                d.zones.lph_max_one_blocker = true;
            },
        ),
        "Bagel and Schmear" => s(
            &[
                "Share — {W}, {T}, Sacrifice this artifact: Put a +1/+1 counter on up to one target creature. Draw a card. Activate only as a sorcery.",
                "Nosh — {2}, {T}, Sacrifice this artifact: You gain 3 life and draw a card.",
            ],
            |d, _| {
                let n = activated(d, "{W}", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, draw(1)]);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }, draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Subway Train" => s(
            &[
                "When this Vehicle enters, you may pay {G}. If you do, search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "Crew 2",
            ],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{G}").expect("a mana cost"));
                on(d, When::Enters, vec![], vec![pay, search(SearchFor::BasicLand, SearchTo::Hand)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Nova Hellkite" => s(
            &["When this creature enters, it deals 1 damage to target creature an opponent controls.", "Warp {2}{R}"],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![damage(1, Recipient::Target(0))]);
                d.warp = ManaCost::parse("{2}{R}");
            },
        ),
        "Dual-Sun Adepts" => s(&["{5}: Creatures you control get +1/+1 until end of turn."], |d, _| {
            activated(d, "{5}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        "Ultimate Green Goblin" => s(
            &["At the beginning of your upkeep, discard a card, then create a Treasure token.", "Mayhem {2}{B/R}"],
            |d, t| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![discard(1), token(t.treasure)]);
                d.lp_pb.mayhem = ManaCost::parse("{2}{B/R}");
            },
        ),
        "Spider-Islanders" => s(&["Mayhem {1}{R}"], |d, _| d.lp_pb.mayhem = ManaCost::parse("{1}{R}")),
        "Specimen Freighter" => s(
            &[
                "When this Spacecraft enters, return up to two target non-Spacecraft creatures to their owners' hands.",
                "Station",
                "9+ | Flying",
                "Whenever this Spacecraft attacks, defending player mills four cards.",
            ],
            |d, _| {
                let other = Filter { not_subtype: Some("Spacecraft"), ..CREATURE };
                let ability = up_to(vec![other; 2], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                station(d, 9);
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::DefendingPlayer, n: 4 }]);
            },
        ),
        "Codecracker Hound" => s(
            &[
                "When this creature enters, look at the top two cards of your library. Put one into your hand and the other into your graveyard.",
                "Warp {2}{U}",
            ],
            |d, _| {
                let look =
                    Effect::LookAtTop { n: 2, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                on(d, When::Enters, vec![], vec![look]);
                d.warp = ManaCost::parse("{2}{U}");
            },
        ),
        "Susurian Dirgecraft" => s(
            &[
                "When this Spacecraft enters, each opponent sacrifices a nontoken creature of their choice.",
                "Station",
                "7+ | Flying",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::OpponentSacrificesOfKind(0)]);
                station(d, 7);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        "Galvanizing Sawship" => s(&["Station", "3+ | Flying, haste"], |d, _| {
            station(d, 3);
            d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::HASTE);
        }),
        "Edge Rover" => s(&["When this creature dies, each player creates a Lander token."], |d, t| {
            let make = |who| Effect::CreateToken { who, def: t.lander, n: 1 };
            on(d, When::Dies, vec![], vec![make(Who::You), make(Who::EachOpponent)]);
        }),
        // Marchesa, the Black Rose's death trigger, drawing at once.
        "Meltstrider Eulogist" => s(
            &["Whenever a creature you control with a +1/+1 counter on it dies, draw a card."],
            |d, _| {
                d.lp_pa.counter_creature_dies_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        "Bygone Colossus" => s(&["Warp {3}"], |d, _| d.warp = ManaCost::parse("{3}")),
        "Weftblade Enhancer" => s(
            &["When this creature enters, put a +1/+1 counter on each of up to two target creatures.", "Warp {2}{W}"],
            |d, _| {
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE; 2], grow) });
                d.warp = ManaCost::parse("{2}{W}");
            },
        ),
        "Illvoi Operative" => s(
            &["Whenever you cast your second spell each turn, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouCastSecondSpell, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Bombard" => s(&["Bombard deals 4 damage to target creature."], |d, _| {
            spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
        }),
        "Sami's Curiosity" => s(&["You gain 2 life. Create a Lander token."], |d, t| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, token(t.lander)]);
        }),
        "Diplomatic Relations" => s(
            &["Target creature you control gets +1/+0 and gains vigilance until end of turn. It deals damage equal to its power to target creature an opponent controls."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE },
                    Effect::Bite { from: 0, to: 1 },
                ];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], effects);
            },
        ),
        "Zell Dincht" => s(
            &[
                "You may play an additional land on each of your turns.",
                "Zell Dincht gets +1/+0 for each land you control.",
                "At the beginning of your end step, return a land you control to its owner's hand.",
            ],
            |d, _| {
                d.extra_land_drops = 1;
                static_on(d, Scope::This, false, Keywords::NONE);
                let lands = d.statics.last_mut().expect("just added");
                lands.power = 1;
                lands.scale = Some(Scale::PerLandYouControl);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::ReturnLandYouControl]);
            },
        ),
        "Relm's Sketching" => s(&["Create a token that's a copy of target artifact, creature, or land."], |d, _| {
            let target = Filter { lands: true, artifacts: true, ..CREATURE };
            let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None };
            spell(d, vec![target], vec![copy]);
        }),
        "Coral Sword" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains first strike until end of turn.",
                "Equipped creature gets +1/+0.",
                "Equip {1}",
            ],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE };
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }, grant]);
                attached(d, false, 1, 0, Keywords::NONE);
                equip(d, "{1}");
            },
        ),
        "Judge Magister Gabranth" => s(
            &["Whenever another creature or artifact you control dies, put a +1/+1 counter on Judge Magister Gabranth."],
            |d, _| {
                let when = When::AnotherCreatureOrArtifactYouControlToGraveyardFromBattlefield;
                on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Magitek Infantry" => s(
            &[
                "This creature gets +1/+0 as long as you control another artifact.",
                "{2}{W}: Search your library for a card named Magitek Infantry, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let more = d.statics.last_mut().expect("just added");
                more.power = 1;
                more.condition = Some(StaticCondition::ControlArtifactsAtLeast(2)); // itself and another
                let find = search(SearchFor::Named(&["Magitek Infantry"]), SearchTo::Battlefield { tapped: true });
                activated(d, "{2}{W}", false, vec![], vec![find]);
            },
        ),
        "Dragoon's Wyvern" => s(&["When this creature enters, create a 1/1 colorless Hero creature token."], |d, t| {
            on(d, When::Enters, vec![], vec![token(t.hero)]);
        }),
        "Scorpion Sentinel" => s(&["As long as you control seven or more lands, this creature gets +3/+0."], |d, _| {
            seven_lands(d, 3, 0);
        }),
        "Gigantoad" => s(&["As long as you control seven or more lands, this creature gets +2/+2."], |d, _| {
            seven_lands(d, 2, 2);
        }),
        "Qutrub Forayer" => s(
            &[
                "When this creature enters, choose one —",
                "• Destroy target creature that was dealt damage this turn.",
                "• Exile up to two target cards from a single graveyard.",
            ],
            |d, _| {
                let hurt = Filter { was_dealt_damage: true, ..CREATURE };
                let card = graveyard_cards(false, Controller::Any);
                let mut cards = up_to(vec![card; 2], vec![Effect::Exile(0), Effect::Exile(1)]);
                cards.same_graveyard = true;
                on_modal(d, When::Enters, None, vec![Ability::new(vec![hurt], vec![Effect::Destroy(0)]), cards]);
            },
        ),
        "Haste Magic" => s(
            &["Target creature gets +3/+1 and gains haste until end of turn. Exile the top card of your library. You may play it until your next end step."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 3, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                    Effect::GrowPc(GrowPcEffect::ExileTopPlayableUntilNextEndStep),
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // The spell itself is on the stack as the turn ends, so it's exiled too (CR 724.1b).
        "Ultima" => s(&["Destroy all artifacts and creatures. End the turn."], |d, _| {
            let all = Effect::DestroyAllMatching { artifacts: true, enchantments: false, creature_mv: (0, 255) };
            spell(d, vec![], vec![all, Effect::ExileSourceSpell, Effect::EndTheTurn]);
        }),
        "Thunder Magic" => s(
            &[
                "Tiered",
                "• Thunder — {0} — Thunder Magic deals 2 damage to target creature.",
                "• Thundara — {3} — Thunder Magic deals 4 damage to target creature.",
                "• Thundaga — {5}{R} — Thunder Magic deals 8 damage to target creature.",
            ],
            |d, _| {
                let hit = |n| Ability::new(vec![CREATURE], vec![damage(n, Recipient::Target(0))]);
                modes(d, vec![hit(2), hit(4), hit(8)]);
                d.mode_costs = ["{0}", "{3}", "{5}{R}"].map(|c| ManaCost::parse(c).expect("a mana cost")).to_vec();
            },
        ),
        "Instant Ramen" => s(
            &["When this artifact enters, draw a card.", "{2}, {T}, Sacrifice this artifact: You gain 3 life."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Crossroads Village" => s(
            &["This land enters tapped. As it enters, choose a color.", "{T}: Add one mana of the chosen color."],
            |d, _| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.mana_of_chosen_color = true;
            },
        ),
        "Vector, Imperial Capital" => s(&["This land enters tapped.", "{T}: Add {B} or {R}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
        }),
        "Summon: Primal Garuda" => s(
            &[
                "I — Aerial Blast — This creature deals 4 damage to target tapped creature an opponent controls.",
                "II, III — Slipstream — Another target creature you control gets +1/+0 and gains flying until end of turn.",
            ],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..OPP_CREATURE };
                chapter(d, 1, Ability::new(vec![tapped], vec![damage(4, Recipient::Target(0))]));
                let another = Filter { other: true, ..YOUR_CREATURE };
                for n in [2, 3] {
                    let effects = vec![
                        Effect::Pump { slot: 0, power: 1, toughness: 0 },
                        Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                    ];
                    chapter(d, n, Ability::new(vec![another], effects));
                }
            },
        ),
        "Phantom Train" => s(
            &["Sacrifice another artifact or creature: Put a +1/+1 counter on this Vehicle. It becomes a Spirit artifact creature in addition to its other types until end of turn."],
            |d, _| {
                let effects = vec![Effect::CountersSelf { n: 1 }, Effect::CrewedSelf, Effect::SubtypeUntilEotSelf("Spirit")];
                let n = activated(d, "", false, vec![], effects);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Lindblum, Industrial Regency // Mage Siege" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R}.",
                "Omen: Create a 0/1 black Wizard creature token with \"Whenever you cast a noncreature spell, this token deals 1 damage to each opponent.\"",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                omen(d, Ability::new(vec![], vec![token(t.wizard_ping)]));
                d.adventure = true;
            },
        ),
        "Shefet Archfiend" => s(
            &["When this creature enters, all other creatures get -2/-2 until end of turn.", "Cycling {2}"],
            |d, _| {
                on(d, When::Enters, vec![], vec![earth(LpPaEffect::OtherCreaturesGetUntilEot(-2, -2))]);
                cycling(d, "{2}");
            },
        ),
        "Haunted Hellride" => s(
            &["Whenever you attack, target creature you control gets +1/+0 and gains deathtouch until end of turn. Untap it.", "Crew 1"],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH },
                    Effect::UntapTarget(0),
                ];
                on(d, When::YouAttack, vec![YOUR_CREATURE], effects);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        "Lightshield Parry" => s(&["Target creature gets +2/+2 until end of turn.", "Cycling {2}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
            cycling(d, "{2}");
        }),
        "Skybox Ferry" => s(&["Crew 2", "Cycling {2}"], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 2;
            cycling(d, "{2}");
        }),
        "Nimble Thopterist" => s(
            &["When this creature enters, create a 1/1 colorless Thopter artifact creature token with flying."],
            |d, t| on(d, When::Enters, vec![], vec![token(t.thopter)]),
        ),
        "Beastrider Vanguard" => s(
            &["{4}{G}: Look at the top three cards of your library. You may reveal a permanent card from among them and put it into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Permanent,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::LpGuBottomAnyOrder,
                };
                activated(d, "{4}{G}", false, vec![], vec![look]);
            },
        ),
        "Silken Strength" => s(
            &[
                "Enchant creature or Vehicle",
                "When this Aura enters, untap enchanted permanent.",
                "Enchanted permanent gets +1/+2 and has reach.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE_OR_VEHICLE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::UntapAttached]);
                attached(d, false, 1, 2, Keywords::REACH);
            },
        ),
        "Roadside Assistance" => s(
            &[
                "Enchant creature or Vehicle",
                "When this Aura enters, create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\"",
                "Enchanted permanent gets +1/+1 and has lifelink.",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE_OR_VEHICLE], vec![]));
                on(d, When::Enters, vec![], vec![token(t.pilot)]);
                attached(d, false, 1, 1, Keywords::LIFELINK);
            },
        ),
        "Flood the Engine" => s(
            &[
                "Enchant creature or Vehicle",
                "When this Aura enters, tap enchanted permanent.",
                "Enchanted permanent loses all abilities and doesn't untap during its controller's untap step.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE_OR_VEHICLE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                attached(d, false, 0, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").lose_abilities = true;
                d.enchanted_doesnt_untap = true;
            },
        ),
        "Wild Roads" => s(
            &[
                "This land enters tapped unless you control a Mount or Vehicle.",
                "{T}: Add {G}.",
                "{1}{G}, {T}, Sacrifice this land: Create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\" Activate only as a sorcery.",
            ],
            |d, t| {
                d.enters_tapped_unless = Some(["Mount", "Vehicle"]);
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let n = activated(d, "{1}{G}", true, vec![], vec![token(t.pilot)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Darksteel Colossus" => s(
            &["If Darksteel Colossus would be put into a graveyard from anywhere, reveal Darksteel Colossus and shuffle it into its owner's library instead."],
            |d, _| d.shuffle_instead_of_graveyard = true,
        ),
        "Nullpriest of Oblivion" => s(
            &["Kicker {3}{B}", "When this creature enters, if it was kicked, return target creature card from your graveyard to the battlefield."],
            |d, _| {
                d.kicker = ManaCost::parse("{3}{B}");
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::Kicked);
            },
        ),
        "Crawling Barrens" => s(
            &[
                "{T}: Add {C}.",
                "{4}: Put two +1/+1 counters on this land. Then you may have it become a 0/0 Elemental creature until end of turn. It's still a land.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 0,
                    toughness: 0,
                    subtypes: &["Elemental"],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{4}", false, vec![], vec![Effect::CountersSelf { n: 2 }, Effect::MayContinue, animate]);
            },
        ),
        "Battle-Rattle Shaman" => s(
            &["At the beginning of combat on your turn, you may have target creature get +2/+0 until end of turn."],
            |d, _| {
                let effects = vec![Effect::MayContinue, Effect::Pump { slot: 0, power: 2, toughness: 0 }];
                on(d, When::BeginCombatYourTurn, vec![CREATURE], effects);
            },
        ),
        "Syr Alin, the Lion's Claw" => s(
            &["Whenever Syr Alin attacks, other creatures you control get +1/+1 until end of turn."],
            |d, _| {
                let others = Effect::PumpOthersAndGrant { power: 1, toughness: 1, keywords: Keywords::NONE };
                on(d, When::Attacks, vec![], vec![others]);
            },
        ),
        "Venom Connoisseur" => s(
            &["Alliance — Whenever another creature you control enters, this creature gains deathtouch until end of turn. If this is the second time this ability has resolved this turn, all creatures you control gain deathtouch until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GrantSelf { keywords: Keywords::DEATHTOUCH },
                    Effect::StopUnlessNthResolutionThisTurn(2),
                    Effect::GrantAll { who: Who::You, keywords: Keywords::DEATHTOUCH },
                ];
                on(d, When::AnotherCreatureYouControlEnters, vec![], effects);
            },
        ),
        "Angelic Edict" => s(&["Exile target creature or enchantment."], |d, _| {
            spell(d, vec![Filter { enchantments: true, ..CREATURE }], vec![Effect::Exile(0)]);
        }),
        "Crow of Dark Tidings" => s(&["When this creature enters or dies, mill two cards."], |d, _| {
            for when in [When::Enters, When::Dies] {
                on(d, when, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
            }
        }),
        "Felidar Cub" => s(&["Sacrifice this creature: Destroy target enchantment."], |d, _| {
            let enchantment =
                Filter { players: false, creatures: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
            let n = activated(d, "", false, vec![enchantment], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Station as Evendo, Waking Haven's; the 12+ ability as Hearthhull's.
        "Kavaron, Memorial World" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R}.",
                "Station",
                "12+ | {1}{R}, {T}, Sacrifice a land: Create a 2/2 colorless Robot artifact creature token, then creatures you control get +1/+0 and gain haste until end of turn.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                station(d, 0); // never a creature
                let team = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                let haste = Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE };
                let n = activated(d, "{1}{R}", true, vec![], vec![token(t.grown("robot_2_2_artifact")), team, haste]);
                d.activated[n].sacrifice_land = true;
                d.activated[n].min_kind_counters = 12;
            },
        ),
        // Cap: "triggers only once each turn" is checked as the ability resolves, not as it triggers (as Octobot), so
        // if the turn's first trigger is countered, a second one still draws.
        "Mary Jane Watson" => s(
            &["Whenever a Spider you control enters, draw a card. This ability triggers only once each turn."],
            |d, _| on(d, When::SubtypeYouControlEnters("Spider"), vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]),
        ),
        _ => None,
    }
}

pub const W3_S10_SCRIPTED: &[&str] = &[
    "Nightmare Sower",
    "Impolite Entrance",
    "Twinflame Travelers",
    "Bile-Vial Boggart",
    "Cinder Strike",
    "Reckless Ransacking",
    "Prideful Feastling",
    "Tiger-Seal",
    "Earthbender Ascension",
    "Sokka, Bold Boomeranger",
    "Airbender's Reversal",
    "Invasion Reinforcements",
    "Cat-Gator",
    "Northern Air Temple",
    "Rockalanche",
    "Jet, Freedom Fighter",
    "Compassionate Healer",
    "Sandbenders' Storm",
    "Iguana Parrot",
    "Azula Always Lies",
    "Hog-Monkey",
    "Deserter's Disciple",
    "Deepchannel Duelist",
    "White Lotus Reinforcements",
    "Yuyan Archers",
    "Saber-Tooth Moose-Lion",
    "Foggy Bottom Swamp",
    "Daily Bugle Building",
    "Wild Pack Squad",
    "Green Goblin, Revenant",
    "Venom, Evil Unleashed",
    "Professional Wrestler",
    "Bagel and Schmear",
    "Subway Train",
    "Nova Hellkite",
    "Dual-Sun Adepts",
    "Ultimate Green Goblin",
    "Spider-Islanders",
    "Specimen Freighter",
    "Codecracker Hound",
    "Susurian Dirgecraft",
    "Galvanizing Sawship",
    "Edge Rover",
    "Meltstrider Eulogist",
    "Bygone Colossus",
    "Weftblade Enhancer",
    "Illvoi Operative",
    "Bombard",
    "Sami's Curiosity",
    "Diplomatic Relations",
    "Zell Dincht",
    "Relm's Sketching",
    "Coral Sword",
    "Judge Magister Gabranth",
    "Magitek Infantry",
    "Dragoon's Wyvern",
    "Scorpion Sentinel",
    "Gigantoad",
    "Qutrub Forayer",
    "Haste Magic",
    "Ultima",
    "Thunder Magic",
    "Instant Ramen",
    "Crossroads Village",
    "Vector, Imperial Capital",
    "Summon: Primal Garuda",
    "Phantom Train",
    "Lindblum, Industrial Regency // Mage Siege",
    "Shefet Archfiend",
    "Haunted Hellride",
    "Lightshield Parry",
    "Skybox Ferry",
    "Nimble Thopterist",
    "Beastrider Vanguard",
    "Silken Strength",
    "Roadside Assistance",
    "Flood the Engine",
    "Wild Roads",
    "Darksteel Colossus",
    "Nullpriest of Oblivion",
    "Crawling Barrens",
    "Battle-Rattle Shaman",
    "Syr Alin, the Lion's Claw",
    "Venom Connoisseur",
    "Angelic Edict",
    "Crow of Dark Tidings",
    "Felidar Cub",
    "Kavaron, Memorial World",
    "Mary Jane Watson",
];
