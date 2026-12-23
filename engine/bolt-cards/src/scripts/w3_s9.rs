//! Cards push 3, Standard lane S9: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpFEffect, LpPaEffect, LpPbEffect, LpPcEffect, LpPdEffect};

/// "This land enters tapped." "{T}: Add {A} or {B}." "{4}, {T}, Sacrifice this land: Draw a card."
fn tapped_dual_that_draws(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
    let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
    d.activated[n].sacrifice_self = true;
}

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
                d.activated[n].cycling = true;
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
        // As Quarrel.
        "Rocky Rebuke" => s(
            &["Target creature you control deals damage equal to its power to target creature an opponent controls."],
            |d, _| spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]),
        ),
        // As Meditation Pools.
        "Boiling Rock Prison" => s(
            &["This land enters tapped.", "{T}: Add {B} or {R}.", "{4}, {T}, Sacrifice this land: Draw a card."],
            |d, _| tapped_dual_that_draws(d, Color::Black, Color::Red),
        ),
        "Sun-Blessed Peak" => s(
            &["This land enters tapped.", "{T}: Add {R} or {W}.", "{4}, {T}, Sacrifice this land: Draw a card."],
            |d, _| tapped_dual_that_draws(d, Color::Red, Color::White),
        ),
        "Sandman, Shifting Scoundrel" => s(
            &[
                "Sandman's power and toughness are each equal to the number of lands you control.",
                "Sandman can't be blocked by creatures with power 2 or less.",
                "{3}{G}{G}: Return this card and target land card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                d.pt_lands = true;
                d.not_blocked_by_power_at_most = Some(2);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{3}{G}{G}", false, vec![land], vec![Effect::ReturnSelfTapped, Effect::ReturnTapped(0)]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Flying Octobot" => s(
            &["Whenever another Villain you control enters, put a +1/+1 counter on this creature. This ability triggers only once each turn."],
            |d, _| {
                let effects = vec![Effect::OnlyOnceEachTurn, Effect::CountersSelf { n: 1 }];
                on(d, When::AnotherYouControlEntersWithSubtype("Villain"), vec![], effects);
            },
        ),
        "Spider-Suit" => s(
            &["Equipped creature gets +2/+2 and is a Spider Hero in addition to its other types.", "Equip {3}"],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").subtype = Some("Spider");
                attached(d, false, 0, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").subtype = Some("Hero");
                equip(d, "{3}");
            },
        ),
        // As Darksteel Mutation's static (its own keyword kept), with the card types left alone.
        "Spider-Man No More" => s(
            &[
                "Enchant creature",
                "Enchanted creature is a Citizen with base power and toughness 1/1. It has defender and loses all other abilities.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Citizen");
                attached(d, false, 0, 0, Keywords::DEFENDER);
                let st = d.statics.last_mut().expect("just added");
                st.lose_abilities = true;
                st.base_pt = Some((1, 1));
            },
        ),
        "Swarm, Being of Bees" => s(&["Mayhem {B}"], |d, _| {
            d.lp_pb.mayhem = ManaCost::parse("{B}");
        }),
        // As Rescue Leopard.
        "Spider-Gwen, Free Spirit" => s(
            &["Whenever Spider-Gwen becomes tapped, you may discard a card. If you do, draw a card."],
            |d, _| on(d, When::BecomesTapped, vec![], vec![Effect::MayDiscardToDraw]),
        ),
        "Lurking Lizards" => s(
            &["Whenever you cast a spell with mana value 4 or greater, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Steel Wrecking Ball" => s(
            &["When this artifact enters, it deals 5 damage to target creature.", "{1}{R}, Discard this card: Destroy target artifact."],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![damage(5, Recipient::Target(0))]);
                let n = activated(d, "{1}{R}", false, vec![ARTIFACT], vec![Effect::Destroy(0)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Reroute Systems" => s(
            &[
                "Choose one —",
                "• Target artifact or creature gains indestructible until end of turn.",
                "• Reroute Systems deals 2 damage to target tapped creature.",
            ],
            |d, _| {
                let either = Filter { artifacts: true, ..CREATURE };
                let tapped = Filter { tapped_only: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![either], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]),
                        Ability::new(vec![tapped], vec![damage(2, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        // "One or both" as Soul Manipulation.
        "Scour for Scrap" => s(
            &[
                "Choose one or both —",
                "• Search your library for an artifact card, reveal it, put it into your hand, then shuffle.",
                "• Return target artifact card from your graveyard to your hand.",
            ],
            |d, _| {
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let find = search(SearchFor::Artifact, SearchTo::Hand);
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![find]),
                        Ability::new(vec![card], vec![Effect::Bounce(0)]),
                        Ability::new(vec![card], vec![find, Effect::Bounce(0)]),
                    ],
                );
            },
        ),
        "Dubious Delicacy" => s(
            &[
                "When this artifact enters, up to one target creature gets -3/-3 until end of turn.",
                "{2}, {T}, Sacrifice this artifact: You gain 3 life.",
                "{2}, {T}, Sacrifice this artifact: Target opponent loses 3 life.",
            ],
            |d, _| {
                let shrink = Effect::Pump { slot: 0, power: -3, toughness: -3 };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![shrink]) });
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let lose = Effect::LoseLife { who: Who::TargetPlayer(0), n: 3 };
                let n = activated(d, "{2}", true, vec![opponent], vec![lose]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Mischievous Pup.
        "Exosuit Savior" => s(
            &["When this creature enters, return up to one other target permanent you control to its owner's hand."],
            |d, _| {
                let yours = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, other: true, controller: Controller::You, ..Filter::ANY };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![yours], vec![Effect::Bounce(0)]) });
            },
        ),
        "Illvoi Light Jammer" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains hexproof until end of turn.",
                "Equipped creature gets +1/+2.",
                "Equip {3}",
            ],
            |d, _| {
                let effects = vec![Effect::Attach { slot: 0 }, Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }];
                on(d, When::Enters, vec![YOUR_CREATURE], effects);
                attached(d, false, 1, 2, Keywords::NONE);
                equip(d, "{3}");
            },
        ),
        "Sinister Cryologist" => s(
            &["When this creature enters, target creature an opponent controls gets -3/-0 until end of turn.", "Warp {U}"],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Pump { slot: 0, power: -3, toughness: 0 }]);
                d.warp = ManaCost::parse("{U}");
            },
        ),
        "Gravblade Heavy" => s(&["As long as you control an artifact, this creature gets +1/+0 and has deathtouch."], |d, _| {
            static_on(d, Scope::This, false, Keywords::DEATHTOUCH);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.condition = Some(StaticCondition::ControlArtifactsAtLeast(1));
        }),
        // Station as Hearthhull's; the 2+ ability as Inspirit's 1+ (conditional on its counters).
        "Synthesizer Labship" => s(
            &[
                "Station",
                "2+ | At the beginning of combat on your turn, up to one other target artifact you control becomes an artifact creature with base power and toughness 2/2 and gains flying until end of turn.",
                "9+ | Flying, vigilance",
            ],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                d.station_creature_at = 9;
                static_on(d, Scope::This, false, Keywords::FLYING.with(Keywords::VIGILANCE));
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(9));
                let other = Filter { other: true, controller: Controller::You, ..ARTIFACT };
                let animate = Effect::SlotBecomesCreatureUntilEot { slot: 0, power: 2, toughness: 2, subtype: "", keywords: Keywords::FLYING };
                conditional(d, When::BeginCombatYourTurn, Condition::SourceKindCountersAtLeast(2), vec![other], vec![animate]);
                d.triggers.last_mut().expect("just added").ability.min_targets = Some(0);
            },
        ),
        "Virus Beetle" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
        }),
        "Nebula Dragon" => s(&["When this creature enters, it deals 3 damage to any target."], |d, _| {
            on(d, When::Enters, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
        }),
        "Blooming Stinger" => s(
            &["When this creature enters, another target creature you control gains deathtouch until end of turn."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::Enters, vec![another], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
            },
        ),
        "Meltstrider's Gear" => s(
            &["When this Equipment enters, attach it to target creature you control.", "Equipped creature gets +2/+1 and has reach.", "Equip {5}"],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 2, 1, Keywords::REACH);
                equip(d, "{5}");
            },
        ),
        // The land with an Adventure as Midgar's.
        "Jidoor, Aristocratic Capital // Overture" => s(
            &["This land enters tapped.", "{T}: Add {U}.", "Omen: Target opponent mills half their library, rounded down."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let mill = bolt_core::LpNEffect::MillHalfLibrary { who: Who::TargetPlayer(0), round_up: false };
                omen(d, Ability::new(vec![opponent], vec![Effect::LaneLpN(mill)]));
                d.adventure = true;
            },
        ),
        "Battle Menu" => s(
            &[
                "Choose one —",
                "• Attack — Create a 2/2 white Knight creature token.",
                "• Ability — Target creature gets +0/+4 until end of turn.",
                "• Magic — Destroy target creature with power 4 or greater.",
                "• Item — You gain 4 life.",
            ],
            |d, t| {
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white"), n: 1 };
                let big = Filter { creature_min_power: Some(4), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![knight]),
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: 0, toughness: 4 }]),
                        Ability::new(vec![big], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]),
                    ],
                );
            },
        ),
        // As Adeline's power.
        "Snow Villiers" => s(&["Snow Villiers's power is equal to the number of creatures you control."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.scale = Some(Scale::PerCreatureYouControl);
        }),
        "Travel the Overworld" => s(&["Affinity for Towns", "Draw four cards."], |d, _| {
            d.reduction = Some(Reduction::PerYouControl("Town"));
            spell(d, vec![], vec![draw(4)]);
        }),
        "Overkill" => s(&["Target creature gets -0/-9999 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 0, toughness: -9999 }]);
        }),
        "Choco-Comet" => s(
            &[
                "Choco-Comet deals X damage to any target.",
                "Create a 2/2 green Bird creature token with \"Whenever a land you control enters, this token gets +1/+0 until end of turn.\"",
            ],
            |d, t| {
                let bird = Effect::CreateToken { who: Who::You, def: t.bird_landfall, n: 1 };
                spell(d, vec![Filter::ANY], vec![Effect::DamageX { to: Recipient::Target(0) }, bird]);
            },
        ),
        // As Erode's search.
        "Sandworm" => s(
            &["When this creature enters, destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                on(d, When::Enters, vec![land], vec![Effect::DestroyControllerMayFetchBasicTapped(0)]);
            },
        ),
"Spider-Girl, Legacy Hero" => s(&["During your turn, Spider-Girl has flying.", "When Spider-Girl leaves the battlefield, create a 1/1 green and white Human Citizen creature token."], |d, t| {
static_on(d, Scope::This, true, Keywords::FLYING);
let citizen = Effect::CreateToken { who: Who::You, def: t.grown("human_citizen_1_1_green_white"), n: 1 };
on(d, When::LeavesBattlefield, vec![], vec![citizen]);
}),
"Moogles' Valor" => s(&["For each creature you control, create a 1/2 white Moogle creature token with lifelink. Then creatures you control gain indestructible until end of turn."], |d, t| {
let moogles = Effect::CreateTokensPerCreatureYouControl { def: t.grown("moogle_1_2_white_lifelink") };
let guard = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
spell(d, vec![], vec![moogles, guard]);
}),
"Biomechan Engineer" => s(&["When this creature enters, create a Lander token.", "{8}: Draw two cards and create a 2/2 colorless Robot artifact creature token."], |d, t| {
on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.lander, n: 1 }]);
let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_2_2_artifact"), n: 1 };
activated(d, "{8}", false, vec![], vec![draw(2), robot]);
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
    "Rocky Rebuke",
    "Boiling Rock Prison",
    "Sun-Blessed Peak",
    "Sandman, Shifting Scoundrel",
    "Flying Octobot",
    "Spider-Suit",
    "Spider-Man No More",
    "Swarm, Being of Bees",
    "Spider-Gwen, Free Spirit",
    "Lurking Lizards",
    "Steel Wrecking Ball",
    "Synthesizer Labship",
    "Reroute Systems",
    "Scour for Scrap",
    "Dubious Delicacy",
    "Exosuit Savior",
    "Illvoi Light Jammer",
    "Sinister Cryologist",
    "Gravblade Heavy",
    "Virus Beetle",
    "Nebula Dragon",
    "Blooming Stinger",
    "Meltstrider's Gear",
    "Jidoor, Aristocratic Capital // Overture",
    "Battle Menu",
    "Snow Villiers",
    "Travel the Overworld",
    "Overkill",
    "Choco-Comet",
    "Sandworm",
    "Spider-Girl, Legacy Hero",
    "Moogles' Valor",
    "Biomechan Engineer",
];
