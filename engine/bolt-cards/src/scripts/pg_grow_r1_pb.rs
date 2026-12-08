//! pool-grow round 1, pb's half (the second half alphabetically of grow_rounds.json[0]): cards grown
//! into the CMD pool past its tokens (assets/CMD_oracle_ext.json, appended by pa). Engine pieces in
//! game/lp_pb.rs (`Grow*`); tests in tests/pg_grow_r1_pb.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Pawpatch Formation" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target creature with flying.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Draw a card. Create a Food token.",
            ],
            |d, t| {
                let flier = Filter {
                    creature_needs_flying: true,
                    ..CREATURE
                };
                let food = Effect::CreateToken {
                    who: Who::You,
                    def: t.food,
                    n: 1,
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![flier], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![draw(1), food]),
                    ],
                )
            },
        ),
        "Pongify" => s(
            &["Destroy target creature. It can't be regenerated. Its controller creates a 3/3 green Ape creature token."],
            |d, t| {
                let ape = Effect::CreateToken {
                    who: Who::ControllerOf(0),
                    def: t.grown("ape_3_3_green"),
                    n: 1,
                };
                spell(d, vec![CREATURE], vec![Effect::DestroyNoRegen(0), ape]);
            },
        ),
        "Quietus Spike" => s(
            &[
                "Equipped creature has deathtouch.",
                "Whenever equipped creature deals combat damage to a player, that player loses half their life, rounded up.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::DEATHTOUCH);
                let half = lane(LpPbEffect::GrowLoseHalfLife(Who::OpponentThatPlayer));
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![half]);
                equip(d, "{3}");
            },
        ),
        "Razorkin Needlehead" => s(
            &[
                "This creature has first strike during your turn.",
                "Whenever an opponent draws a card, this creature deals 1 damage to them.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                on(d, When::OpponentDraws, vec![], vec![damage(1, Recipient::OpponentThatPlayer)]);
            },
        ),
        "Retreat to Kazandu" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, choose one \u{2014}",
                "\u{2022} Put a +1/+1 counter on target creature.",
                "\u{2022} You gain 2 life.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::LandYouControlEnters,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]),
                    ],
                )
            },
        ),
        "Rograkh, Son of Rohgahh" => s(&["Partner"], |_, _| {
            // "Partner" is deck building only (CR 702.124).
        }),
        "Ruthless Technomancer" => s(
            &[
                "When this creature enters, you may sacrifice another creature you control. If you do, create a number of Treasure tokens equal to that creature's power.",
                "{2}{B}, Sacrifice X artifacts: Return target creature card with power X or less from your graveyard to the battlefield. X can't be 0.",
            ],
            |d, t| {
                let treasures = lane(LpPbEffect::GrowTokensPerSacrificedPower { def: t.treasure });
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeAnother, treasures]);
                let card = Filter {
                    grow_power_at_most_x: true,
                    ..graveyard_cards(true, Controller::You)
                };
                // X from 1 (`Activated::grow_sacrifice_x_artifacts`): the player picks X, then the
                // artifacts (CR 601.2b, 601.2h).
                let n = activated(d, "{2}{B}", false, vec![card], vec![Effect::Reanimate(0)]);
                d.activated[n].grow_sacrifice_x_artifacts = true;
            },
        ),
        "Sarevok, Deathbringer" => s(
            &[
                "At the beginning of each player's end step, if no permanents left the battlefield this turn, that player loses X life, where X is Sarevok's power.",
                "Choose a Background",
            ],
            |d, _| {
                // CR 603.4: an intervening "if", checked as it triggers and as it resolves. "That
                // player" is the player whose end step it is. "Choose a Background" is deck
                // building (a second commander).
                let each = When::EndStep { your_turn_only: false };
                let lose = vec![Effect::LoseLifeSourcePower(Who::ActivePlayer)];
                conditional(d, each, Condition::GrowNoPermanentLeftThisTurn, vec![], lose);
            },
        ),
        "Scavenger's Talent" => s(
            &[
                "Whenever one or more creatures you control die, create a Food token. This ability triggers only once each turn.",
                "{1}{B}: Level 2",
                "Whenever you sacrifice a permanent, target player mills two cards.",
                "{2}{B}: Level 3",
                "At the beginning of your end step, you may sacrifice three other nonland permanents. If you do, return a creature card from your graveyard to the battlefield with a finality counter on it.",
            ],
            |d, t| {
                // A Class (CR 716): levels gained as a sorcery, as Warlock Class's.
                let food = Effect::CreateToken {
                    who: Who::You,
                    def: t.food,
                    n: 1,
                };
                on(d, When::CreatureYouControlDies, vec![], vec![food]);
                d.lp_pb.dies_once_each_turn = true; // "only once each turn" (game/lp_pb.rs)
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::ClassLevelUp(2)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 2;
                let mill = vec![Effect::Mill {
                    who: Who::TargetPlayer(0),
                    n: 2,
                }];
                conditional(d, When::YouSacrifice, Condition::ClassLevelAtLeast(2), vec![Filter::PLAYER], mill);
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ClassLevelUp(3)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 3;
                let end = When::EndStep { your_turn_only: true };
                let back = vec![lane(LpPbEffect::GrowTalentSacrificeThreeReturn)];
                conditional(d, end, Condition::ClassLevelAtLeast(3), vec![], back);
            },
        ),
        "Season of Gathering" => s(
            &[
                "Choose up to five {P} worth of modes. You may choose the same mode more than once.",
                "{P} \u{2014} Put a +1/+1 counter on a creature you control. It gains vigilance and trample until end of turn.",
                "{P}{P} \u{2014} Choose artifact or enchantment. Destroy all permanents of the chosen type.",
                "{P}{P}{P} \u{2014} Draw cards equal to the greatest power among creatures you control.",
            ],
            |d, _| {
                // As Season of the Burrow: every multiset of modes worth one to five {P} is one mode
                // (15), each instance done in printed order (CR 700.2); nothing is targeted, so
                // the creature and the card type are chosen as it resolves.
                let mut sets = Vec::new();
                for draws in 0..=1u8 {
                    for destroys in 0..=2u8 {
                        for counters in 0..=5u8 {
                            let pips = counters + 2 * destroys + 3 * draws;
                            if pips == 0 || pips > 5 {
                                continue;
                            }
                            let mut effects = Vec::new();
                            for _ in 0..counters {
                                effects.push(lane(LpPbEffect::GrowCounterOntoVigilanceTrample));
                            }
                            for _ in 0..destroys {
                                effects.push(lane(LpPbEffect::GrowDestroyAllChosenArtifactOrEnchantment));
                            }
                            for _ in 0..draws {
                                effects.push(lane(LpPbEffect::GrowDrawGreatestPower));
                            }
                            sets.push(Ability::new(vec![], effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Sazh's Chocobo" => s(
            &["Landfall \u{2014} Whenever a land you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Squirrel Sanctuary" => s(
            &[
                "When this enchantment enters, create a 1/1 green Squirrel creature token.",
                "Whenever a nontoken creature you control dies, you may pay {1}. If you do, return this enchantment to its owner's hand.",
            ],
            |d, t| {
                let squirrel = Effect::CreateToken {
                    who: Who::You,
                    def: t.squirrel,
                    n: 1,
                };
                on(d, When::Enters, vec![], vec![squirrel]);
                let one = ManaCost::parse("{1}").expect("a mana cost");
                // An enchantment: "another" in the When is vacuous.
                let back = vec![Effect::MayPay(one), Effect::BounceSelf];
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], back);
            },
        ),
        "Stormfist Crusader" => s(
            &["At the beginning of your upkeep, each player draws a card and loses 1 life."],
            |d, _| {
                let effects = vec![
                    draw(1),
                    Effect::Draw {
                        who: Who::EachOpponent,
                        n: 1,
                    },
                    Effect::LoseLife { who: Who::You, n: 1 },
                    Effect::LoseLife {
                        who: Who::EachOpponent,
                        n: 1,
                    },
                ];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Sunblast Angel" => s(&["When this creature enters, destroy all tapped creatures."], |d, _| {
            on(d, When::Enters, vec![], vec![lane(LpPbEffect::GrowDestroyAllTappedCreatures)]);
        }),
        "Sword of Fire and Ice" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from red and from blue.",
                "Whenever equipped creature deals combat damage to a player, this Equipment deals 2 damage to any target and you draw a card.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                // WUBRG: blue and red (CR 702.16).
                d.statics.last_mut().expect("just added").protection = [false, true, false, true, false];
                let effects = vec![damage(2, Recipient::Target(0)), draw(1)];
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![Filter::ANY], effects);
                equip(d, "{2}");
            },
        ),
        "Tifa, Martial Artist" => s(
            &[
                "Melee",
                "Whenever one or more creatures you control with power 7 or greater deal combat damage to a player, untap all creatures you control. If it's the first combat phase of your turn, there is an additional combat phase after this phase.",
            ],
            |d, _| {
                // Melee (CR 702.121a): a "whenever this creature attacks" trigger.
                on(d, When::Attacks, vec![], vec![lane(LpPbEffect::GrowMelee)]);
                // Trigger 1, put on the stack by `Game::grow_power7_hits` (game/lp_pb.rs).
                let untap = lane(LpPbEffect::GrowUntapCreaturesExtraCombatIfFirst);
                on(d, When::Never, vec![], vec![untap]);
                d.lp_pb.power7_hits_trigger = Some(1);
            },
        ),
        "Thalia's Lancers" => s(
            &["When this creature enters, you may search your library for a legendary card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::GrowLegendary, SearchTo::Hand)]),
        ),
        "Thrasios, Triton Hero" => s(
            &[
                "{4}: Scry 1, then reveal the top card of your library. If it's a land card, put it onto the battlefield tapped. Otherwise, draw a card.",
                "Partner",
            ],
            |d, _| {
                let reveal = lane(LpPbEffect::GrowRevealTopLandTappedElseDraw);
                activated(d, "{4}", false, vec![], vec![Effect::Scry { n: 1 }, reveal]);
                // "Partner" is deck building only (CR 702.124).
            },
        ),
        "Valley Mightcaller" => s(
            &["Whenever another Frog, Rabbit, Raccoon, or Squirrel you control enters, put a +1/+1 counter on this creature."],
            |d, _| {
                const KIN: &[&str] = &["Frog", "Rabbit", "Raccoon", "Squirrel"];
                on(d, When::AnotherYouControlEntersWithAnySubtype(KIN), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Wedding Ring" => s(
            &[
                "When this artifact enters, if it was cast, target opponent creates a token that's a copy of it.",
                "Whenever an opponent who controls an artifact named Wedding Ring draws a card during their turn, you draw a card.",
                "Whenever an opponent who controls an artifact named Wedding Ring gains life during their turn, you gain that much life.",
            ],
            |d, _| {
                // CR 603.4: "if it was cast" is an intervening if. Triggers 1 and 2 are put on the
                // stack by `Game::grow_wedding` (game/lp_pb.rs), the life trigger's amount the gain.
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let copy = vec![lane(LpPbEffect::GrowTargetPlayerCopiesSource(0))];
                conditional(d, When::Enters, Condition::CastIt, vec![opponent], copy);
                on(d, When::Never, vec![], vec![draw(1)]);
                on(d, When::Never, vec![], vec![Effect::GainLifeAmount]);
                d.lp_pb.wedding_ring = true;
            },
        ),
        "Winter, Misanthropic Guide" => s(
            &[
                "Ward {2}",
                "At the beginning of your upkeep, each player draws two cards.",
                "Delirium \u{2014} As long as there are four or more card types among cards in your graveyard, each opponent's maximum hand size is equal to seven minus the number of those card types.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let draws = vec![
                    draw(2),
                    Effect::Draw {
                        who: Who::EachOpponent,
                        n: 2,
                    },
                ];
                on(d, When::Upkeep { your_turn_only: true }, vec![], draws);
                // Read at cleanup (`Game::max_hand`, CR 514.1).
                d.lp_pb.opponents_hand_seven_minus_types = true;
            },
        ),
        "Winter Moon" => s(
            &["Players can't untap more than one nonbasic land during their untap steps."],
            |d, _| d.lp_pb.untap_one_nonbasic_land = true, // game.rs untap step, game/lp_pb.rs
        ),
        "Ziatora, the Incinerator" => s(
            &["At the beginning of your end step, you may sacrifice another creature. When you do, Ziatora deals damage equal to that creature's power to any target and you create three Treasure tokens."],
            |d, t| {
                // CR 603.12: "when you do" is a reflexive trigger (trigger 1), its amount the
                // sacrificed creature's last-known power.
                let end = When::EndStep { your_turn_only: true };
                let sac = vec![Effect::MaySacrificeAnother, lane(LpPbEffect::GrowReflexiveSacrificedPower(1))];
                on(d, end, vec![], sac);
                let treasures = Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 3,
                };
                let hit = lane(LpPbEffect::SourceDamageSlotAmount(0));
                on(d, When::Never, vec![Filter::ANY], vec![hit, treasures]);
            },
        ),
        _ => None,
    }
}

/// The cards scripted here.
pub const PG_GROW_R1_PB_SCRIPTED: &[&str] = &[
    "Pawpatch Formation",
    "Pongify",
    "Quietus Spike",
    "Razorkin Needlehead",
    "Retreat to Kazandu",
    "Rograkh, Son of Rohgahh",
    "Ruthless Technomancer",
    "Sarevok, Deathbringer",
    "Sazh's Chocobo",
    "Scavenger's Talent",
    "Season of Gathering",
    "Squirrel Sanctuary",
    "Stormfist Crusader",
    "Sunblast Angel",
    "Sword of Fire and Ice",
    "Thalia's Lancers",
    "Thrasios, Triton Hero",
    "Tifa, Martial Artist",
    "Valley Mightcaller",
    "Wedding Ring",
    "Winter Moon",
    "Winter, Misanthropic Guide",
    "Ziatora, the Incinerator",
];
