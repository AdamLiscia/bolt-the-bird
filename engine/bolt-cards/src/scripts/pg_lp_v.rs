//! Playgroup decks, Mac lane V: Edgar Markov's Vampires (NL 96). Conventions: docs/lane-brief.md.
//! Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_v.rs. Engine pieces:
//! bolt-core/src/game/lp_v.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpVEffect;

fn lane(e: LpVEffect) -> Effect {
    Effect::LaneLpV(e)
}

/// A static ability that changes nothing until its fields are set.
fn plain_static(scope: Scope) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

/// Extort (CR 702.101), as lane d1's: "Whenever you cast a spell, you may pay {W/B}. If you do,
/// each opponent loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        // More than two players: each opponent loses 1 and you gain the total (replaces the next
        // two effects, the two-player drain; game/mp_pb.rs).
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

/// Madness (CR 702.35), as lane d1's: discarded, it's exiled and may be cast for `cost`.
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

/// "Creatures you control of the chosen type get +1/+1." (Rally the Ranks, Etchings of the Chosen)
fn chosen_type_anthem(d: &mut CardDef) {
    d.choose_creature_type = true;
    d.statics.push(Static {
        power: 1,
        toughness: 1,
        ..plain_static(Scope::YourCreaturesOfChosenType)
    });
}

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Blind Obedience" => s(&["Extort", "Artifacts and creatures your opponents control enter tapped."], |d, _| {
            extort(d);
            d.opponents_creatures_enter_tapped = true;
            d.mana_ext.opponents_artifacts_enter_tapped = true;
        }),
        "Blood Baron of Vizkopa" => s(
            &[
                "Lifelink, protection from white and from black",
                "As long as you have 30 or more life and an opponent has 10 or less life, this creature gets +6/+6 and has flying.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::LIFELINK);
                d.statics.push(Static {
                    protection: [true, false, true, false, false],
                    ..plain_static(Scope::This)
                });
                d.statics.push(Static {
                    condition: Some(StaticCondition::LpVLifeAtLeastOpponentAtMost(30, 10)),
                    power: 6,
                    toughness: 6,
                    keywords: Keywords::FLYING,
                    ..plain_static(Scope::This)
                });
            },
        ),
        "Bloodline Keeper // Lord of Lineage" => s(
            &[
                "{T}: Create a 2/2 black Vampire creature token with flying.",
                "{B}: Transform this creature. Activate only if you control five or more Vampires.",
                "Back: Other Vampire creatures you control get +2/+2.",
                "Back: {T}: Create a 2/2 black Vampire creature token with flying.",
            ],
            |d, t| {
                let vampire = Effect::CreateToken { who: Who::You, def: t.vampire_flying_black, n: 1 };
                activated(d, "", true, vec![], vec![vampire]);
                let n = activated(d, "{B}", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].lp_v.min_subtype = Some(("Vampire", 5));
                let b = d.back.as_mut().expect("Lord of Lineage");
                b.statics.push(Static {
                    power: 2,
                    toughness: 2,
                    ..plain_static(Scope::OtherYourSubtype("Vampire"))
                });
                activated(b, "", true, vec![], vec![vampire]);
            },
        ),
        "Bloodlord of Vaasgoth" => s(
            &["Bloodthirst 3", "Whenever you cast a Vampire creature spell, it gains bloodthirst 3."],
            |d, _| {
                d.lp_v.bloodthirst = 3;
                let grant = lane(LpVEffect::GrantBloodthirstToExtra(3));
                on(d, When::LpVYouCastSubtypeCreatureSpell("Vampire"), vec![], vec![grant]);
            },
        ),
        "Champion of Dusk" => s(
            &["When this creature enters, you draw X cards and you lose X life, where X is the number of Vampires you control."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::DrawAndLosePerSubtypeYouControl("Vampire")]),
        ),
        "Coat of Arms" => s(
            &["Each creature gets +1/+1 for each other creature on the battlefield that shares at least one creature type with it."],
            |d, _| {
                d.statics.push(Static {
                    power: 1,
                    toughness: 1,
                    scale: Some(Scale::LpVPerOtherCreatureSharingTypeWithIt),
                    ..plain_static(Scope::LpVEachCreature)
                });
            },
        ),
        "Door of Destinies" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Whenever you cast a spell of the chosen type, put a charge counter on this artifact.",
                "Creatures you control of the chosen type get +1/+1 for each charge counter on this artifact.",
            ],
            |d, _| {
                // Charge counters are its own kind (`kind_counters`).
                d.choose_creature_type = true;
                on(d, When::LpVYouCastSpellOfChosenType, vec![], vec![Effect::KindCounterSelf(1)]);
                d.statics.push(Static {
                    power: 1,
                    toughness: 1,
                    scale: Some(Scale::PerKindCounter),
                    ..plain_static(Scope::YourCreaturesOfChosenType)
                });
            },
        ),
        "Edgar Markov" => s(
            &[
                "Eminence \u{2014} Whenever you cast another Vampire spell, if Edgar is in the command zone or on the battlefield, create a 1/1 black Vampire creature token.",
                "Whenever Edgar attacks, put a +1/+1 counter on each Vampire you control.",
            ],
            |d, t| {
                let token = lane(LpVEffect::EminenceToken { def: t.vampire_black });
                on(d, When::LpVEminenceYouCastAnotherSubtype("Vampire"), vec![], vec![token]);
                on(d, When::Attacks, vec![], vec![Effect::CountersOnYourSubtype("Vampire")]);
            },
        ),
        "Elenda, the Dusk Rose" => s(
            &[
                "Whenever another creature dies, put a +1/+1 counter on Elenda.",
                "When Elenda dies, create X 1/1 white Vampire creature tokens with lifelink, where X is Elenda's power.",
            ],
            |d, t| {
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPower { def: t.vampire_lifelink }]);
            },
        ),
        "Etchings of the Chosen" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "Creatures you control of the chosen type get +1/+1.",
                "{1}, Sacrifice a creature of the chosen type: Target creature you control gains indestructible until end of turn.",
            ],
            |d, _| {
                chosen_type_anthem(d);
                let grant = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                let n = activated(d, "{1}", false, vec![YOUR_CREATURE], vec![grant]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].lp_v.sacrifice_of_chosen_type = true;
            },
        ),
        "Guul Draz Assassin" => s(
            &[
                "Level up {1}{B}",
                "LEVEL 2-3",
                "2/2",
                "{B}, {T}: Target creature gets -2/-2 until end of turn.",
                "LEVEL 4+",
                "4/4",
                "{B}, {T}: Target creature gets -4/-4 until end of turn.",
            ],
            |d, _| {
                // Level counters are its kind counters (as Joraga Treespeaker's).
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true; // "Level up only as a sorcery."
                d.mana_ext.level_pt = [(2, 2, 2), (4, 4, 4)];
                let shrink = |x: i32| vec![Effect::Pump { slot: 0, power: -x, toughness: -x }];
                let n = activated(d, "{B}", true, vec![CREATURE], shrink(2));
                d.activated[n].min_kind_counters = 2;
                d.activated[n].lp_v.max_kind_counters = 3;
                let n = activated(d, "{B}", true, vec![CREATURE], shrink(4));
                d.activated[n].min_kind_counters = 4;
            },
        ),
        "Immersturm Predator" => s(
            &[
                "Whenever this creature becomes tapped, exile up to one target card from a graveyard and put a +1/+1 counter on this creature.",
                "Sacrifice another creature: This creature gains indestructible until end of turn. Tap it.",
            ],
            |d, _| {
                let card = graveyard_cards(false, Controller::Any);
                let ability = up_to(vec![card], vec![Effect::Exile(0), Effect::CountersSelf { n: 1 }]);
                d.triggers.push(Trigger { when: When::BecomesTapped, ability });
                let effects = vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }, Effect::TapSelf];
                let n = activated(d, "", false, vec![], effects);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Indulgent Aristocrat" => s(
            &["{2}, Sacrifice a creature: Put a +1/+1 counter on each Vampire you control."],
            |d, _| {
                let n = activated(d, "{2}", false, vec![], vec![Effect::CountersOnYourSubtype("Vampire")]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Legion Lieutenant" => s(&["Other Vampires you control get +1/+1."], |d, _| lord(d, "Vampire")),
        "Legion's Landing // Adanto, the First Fort" => s(
            &[
                "When Legion's Landing enters, create a 1/1 white Vampire creature token with lifelink.",
                "When you attack with three or more creatures, transform Legion's Landing.",
                "Back: {T}: Add {W}.",
                "Back: {2}{W}, {T}: Create a 1/1 white Vampire creature token with lifelink.",
            ],
            |d, t| {
                let vampire = Effect::CreateToken { who: Who::You, def: t.vampire_lifelink, n: 1 };
                on(d, When::Enters, vec![], vec![vampire]);
                on(d, When::YouAttackWithAtLeast(3), vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Adanto, the First Fort");
                b.mana = Some(ManaSource::of(&[Color::White]));
                activated(b, "{2}{W}", true, vec![], vec![vampire]);
            },
        ),
        "Markov Blademaster" => s(
            &["Whenever this creature deals combat damage to a player, put a +1/+1 counter on it."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Nighthawk Scavenger" => s(
            &["Nighthawk Scavenger's power is equal to 1 plus the number of card types among cards in your opponents' graveyards."],
            |d, _| {
                // The printed power "1+*" reads as 0; the bonus is the whole power.
                d.power = 0;
                d.lp_v.power_one_plus_opponents_graveyard_types = true;
            },
        ),
        "Olivia Voldaren" => s(
            &[
                "{1}{R}: Olivia Voldaren deals 1 damage to another target creature. That creature becomes a Vampire in addition to its other types. Put a +1/+1 counter on Olivia Voldaren.",
                "{3}{B}{B}: Gain control of target Vampire for as long as you control Olivia Voldaren.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let effects = vec![
                    damage(1, Recipient::Target(0)),
                    lane(LpVEffect::SlotBecomesSubtypes(0, &["Vampire"])),
                    Effect::CountersSelf { n: 1 },
                ];
                activated(d, "{1}{R}", false, vec![other], effects);
                let vampire = Filter { subtype: Some("Vampire"), ..CREATURE };
                activated(d, "{3}{B}{B}", false, vec![vampire], vec![Effect::GainControlWhileSource(0)]);
            },
        ),
        "Pact of the Serpent" => s(
            &["Choose a creature type. Target player draws X cards and loses X life, where X is the number of creatures they control of the chosen type."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![lane(LpVEffect::ChooseTypeTargetDrawsAndLosesPerCreature)]),
        ),
        "Patron of the Vein" => s(
            &[
                "When this creature enters, destroy target creature an opponent controls.",
                "Whenever a creature an opponent controls dies, exile it and put a +1/+1 counter on each Vampire you control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Destroy(0)]);
                // "Exile it": the card that died, in `extra` (not a target, so a token that's gone
                // still gives the counters).
                let effects = vec![lane(LpVEffect::ExileExtraFromGraveyard), Effect::CountersOnYourSubtype("Vampire")];
                on(d, When::LpVOpponentCreatureDiesIt, vec![], effects);
            },
        ),
        "Rally the Ranks" => s(
            &["As this enchantment enters, choose a creature type.", "Creatures you control of the chosen type get +1/+1."],
            |d, _| chosen_type_anthem(d),
        ),
        "Sanctum Seeker" => s(
            &["Whenever a Vampire you control attacks, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::SubtypeYouControlAttacks("Vampire"), vec![], drain);
            },
        ),
        "Shared Animosity" => s(
            &["Whenever a creature you control attacks, it gets +1/+0 until end of turn for each other attacking creature that shares a creature type with it."],
            |d, _| {
                let pump = lane(LpVEffect::PumpExtraPerOtherAttackerSharingType);
                on(d, When::LpVCreatureYouControlAttacksIt, vec![], vec![pump]);
            },
        ),
        "Stensia Masquerade" => s(
            &[
                "Attacking creatures you control have first strike.",
                "Whenever a Vampire you control deals combat damage to a player, put a +1/+1 counter on it.",
                "Madness {2}{R}",
            ],
            |d, _| {
                static_on(d, Scope::YourAttackingCreatures, false, Keywords::FIRST_STRIKE);
                let when = When::LpVYourSubtypeDealsCombatDamageToPlayerIt("Vampire");
                on(d, when, vec![], vec![lane(LpVEffect::CounterOnExtra)]);
                madness(d, "{2}{R}");
            },
        ),
        "Stromkirk Captain" => s(
            &["Other Vampire creatures you control get +1/+1 and have first strike."],
            |d, _| {
                lord(d, "Vampire");
                d.statics.last_mut().expect("just added").keywords = Keywords::FIRST_STRIKE;
            },
        ),
        "Tithe Drinker" => s(&["Extort"], |d, _| extort(d)),
        "Vampire Nocturnus" => s(
            &[
                "Play with the top card of your library revealed.",
                "As long as the top card of your library is black, this creature and other Vampire creatures you control get +2/+1 and have flying.",
            ],
            |d, _| {
                // Revealing the top card is information only (as Courser of Kruphix).
                for scope in [Scope::This, Scope::OtherYourSubtype("Vampire")] {
                    d.statics.push(Static {
                        condition: Some(StaticCondition::LpVTopOfLibraryBlack),
                        power: 2,
                        toughness: 1,
                        keywords: Keywords::FLYING,
                        ..plain_static(scope)
                    });
                }
            },
        ),
        "Vona, Butcher of Magan" => s(
            &["{T}, Pay 7 life: Destroy target nonland permanent. Activate only during your turn."],
            |d, _| {
                let n = activated(d, "", true, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0)]);
                d.activated[n].life = 7;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Welcoming Vampire" => s(
            &["Whenever one or more other creatures you control with power 2 or less enter, draw a card. This ability triggers only once each turn."],
            |d, _| on(d, When::LpVOtherCreaturesPowerAtMostEnterOnceEachTurn(2), vec![], vec![draw(1)]),
        ),
        _ => None,
    }
}

pub const PG_LP_V_SCRIPTED: &[&str] = &[
    "Blind Obedience",
    "Blood Baron of Vizkopa",
    "Bloodline Keeper // Lord of Lineage",
    "Bloodlord of Vaasgoth",
    "Champion of Dusk",
    "Coat of Arms",
    "Door of Destinies",
    "Edgar Markov",
    "Elenda, the Dusk Rose",
    "Etchings of the Chosen",
    "Guul Draz Assassin",
    "Immersturm Predator",
    "Indulgent Aristocrat",
    "Legion Lieutenant",
    "Legion's Landing // Adanto, the First Fort",
    "Markov Blademaster",
    "Nighthawk Scavenger",
    "Olivia Voldaren",
    "Pact of the Serpent",
    "Patron of the Vein",
    "Rally the Ranks",
    "Sanctum Seeker",
    "Shared Animosity",
    "Stensia Masquerade",
    "Stromkirk Captain",
    "Tithe Drinker",
    "Vampire Nocturnus",
    "Vona, Butcher of Magan",
    "Welcoming Vampire",
];
