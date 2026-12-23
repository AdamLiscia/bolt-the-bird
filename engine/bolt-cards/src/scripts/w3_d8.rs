//! Cards push 3, desktop lane D8: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d8.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpGuCost, LpPaEffect, LpPbEffect, S15Effect};

/// "Sliver creatures you control have [keywords]": this one, and each other Sliver.
fn slivers_have(d: &mut CardDef, keywords: Keywords) {
    static_on(d, Scope::This, false, keywords);
    static_on(d, Scope::OtherYourSubtype("Sliver"), false, keywords);
}

/// "{cost}: Level `n`" of a Class (CR 716), as Wizard Class's.
fn class_level(d: &mut CardDef, cost: &str, level: u8) {
    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
    d.activated[n].sorcery = true;
    d.activated[n].level_up_to = level;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Homunculus Horde's copy, nonlegendary; the haste lasts as long as the token does.
        "Tempestra, Dame of Games" => s(
            &["{2}{R}, {T}, Sacrifice an artifact: Create a token that's a copy of another target creature you control, except it isn't legendary. It gains haste. Sacrifice it at the beginning of the next end step."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![
                    Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: true },
                    Effect::LaneW4cBugs17(bolt_core::W4cBugs17Effect::CreatedGain(Keywords::HASTE)),
                    Effect::SacrificeCreatedAtEnd,
                ];
                let n = activated(d, "{2}{R}", true, vec![another], effects);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        "Thaumatic Compass" => s(
            &[
                "{3}, {T}: Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "At the beginning of your end step, if you control seven or more lands, transform this artifact.",
                "Back: {T}: Add {C}.",
                "Back: {T}: Untap target attacking creature an opponent controls and remove it from combat.",
            ],
            |d, _| {
                activated(d, "{3}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::ControlLandsAtLeast(7), vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Spires of Orazca");
                b.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let attacker = Filter { attacking: true, ..OPP_CREATURE };
                activated(b, "", true, vec![attacker], vec![Effect::RemoveFromCombatAndUntap(0)]);
            },
        ),
        // Kuldotha Forgemaster's cost.
        "Hedron Detonator" => s(
            &[
                "Whenever an artifact you control enters, this creature deals 1 damage to target opponent.",
                "{T}, Sacrifice two artifacts: Exile the top card of your library. You may play that card this turn.",
            ],
            |d, _| {
                let opponent = Filter { controller: Controller::Opponent, ..Filter::PLAYER };
                on(d, When::ArtifactYouControlEnters, vec![opponent], vec![damage(1, Recipient::Target(0))]);
                let n = activated(d, "", true, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                d.lp_gu.named_cost = Some((n, LpGuCost::SacrificeArtifacts(2)));
            },
        ),
        "Purify the Grave" => s(&["Exile target card from a graveyard.", "Flashback {W}"], |d, _| {
            d.flashback = ManaCost::parse("{W}");
            spell(d, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
        }),
        "Morkrut Banshee" => s(
            &["Morbid \u{2014} When this creature enters, if a creature died this turn, target creature gets -4/-4 until end of turn."],
            |d, _| {
                let shrink = Effect::Pump { slot: 0, power: -4, toughness: -4 };
                conditional(d, When::Enters, Condition::CreatureDiedThisTurn, vec![CREATURE], vec![shrink]);
            },
        ),
        "Syphon Sliver" => s(&["Sliver creatures you control have lifelink."], |d, _| slivers_have(d, Keywords::LIFELINK)),
        "Galerider Sliver" => s(&["Sliver creatures you control have flying."], |d, _| slivers_have(d, Keywords::FLYING)),
        "Spirit Cairn" => s(
            &["Whenever a player discards a card, you may pay {W}. If you do, create a 1/1 white Spirit creature token with flying."],
            |d, t| {
                for when in [When::YouDiscard, When::OpponentDiscards] {
                    let pay = Effect::MayPay(ManaCost::parse("{W}").expect("cost"));
                    let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                    on(d, when, vec![], vec![pay, spirit]);
                }
            },
        ),
        "Oona's Grace" => s(&["Target player draws a card.", "Retrace"], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }]);
            d.mana_ext.retrace = true;
        }),
        // Station as Borg Scout Sphere's (trc_tb); the discard as Tolarian Winds'.
        "U.S.S. Enterprise-C, Time-Tossed" => s(
            &[
                "When U.S.S. Enterprise-C enters or dies, you may discard your hand. If you do, draw a card for each card discarded this way.",
                "Station",
                "3+ | Flying",
            ],
            |d, _| {
                for when in [When::Enters, When::ThisPutIntoGraveyardFromBattlefield] {
                    may(d, when, vec![], vec![Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false })]);
                }
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                d.station_creature_at = 3;
                static_on(d, Scope::This, false, Keywords::FLYING);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(3));
            },
        ),
        "Riku of Two Reflections" => s(
            &[
                "Whenever you cast an instant or sorcery spell, you may pay {U}{R}. If you do, copy that spell. You may choose new targets for the copy.",
                "Whenever another nontoken creature you control enters, you may pay {G}{U}. If you do, create a token that's a copy of that creature.",
            ],
            |d, _| {
                let pay = |cost| Effect::MayPay(ManaCost::parse(cost).expect("cost"));
                on(d, When::YouCastInstantOrSorcery, vec![], vec![pay("{U}{R}"), Effect::CopySpellNewTargets]);
                let it = Filter { triggering: true, ..CREATURE };
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                on(d, When::AnotherNontokenCreatureYouControlEnters, vec![it], vec![pay("{G}{U}"), copy]);
            },
        ),
        // Lieutenant as Tyrant's Familiar's (pg_lp_u).
        "Stormsurge Kraken" => s(
            &["Lieutenant \u{2014} As long as you control your commander, this creature gets +2/+2 and has \"Whenever this creature becomes blocked, you may draw two cards.\""],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let bonus = d.statics.last_mut().expect("just added");
                bonus.power = 2;
                bonus.toughness = 2;
                bonus.condition = Some(StaticCondition::LpJControlCommander);
                let mut a = Ability::new(vec![], vec![draw(2)]).optional();
                a.condition = Some(Condition::ControlCommander);
                d.triggers.push(Trigger { when: When::BecomesBlocked, ability: a });
            },
        ),
        // Every nonempty set of the three modes (bit i: mode i), as Rain of Thorns.
        "Methods of the Mighty" => s(
            &[
                "Choose one or more \u{2014}",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Destroy target tapped creature.",
                "\u{2022} Put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                let targets = [ARTIFACT, Filter { tapped_only: true, ..CREATURE }];
                let sets = (1u32..8).map(|m| {
                    let chosen: Vec<Filter> = (0..2).filter(|i| m & (1 << i) != 0).map(|i| targets[i]).collect();
                    let mut effects: Vec<Effect> = (0..chosen.len() as u8).map(Effect::Destroy).collect();
                    if m & 4 != 0 {
                        effects.push(Effect::CountersAll { who: Who::You, n: 1 });
                    }
                    Ability::new(chosen, effects)
                });
                modes(d, sets.collect());
            },
        ),
        "Galepowder Mage" => s(
            &["Whenever this creature attacks, exile another target creature. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let another = Filter { other: true, ..CREATURE };
                on(d, When::Attacks, vec![another], vec![Effect::Flicker(0)]);
            },
        ),
        // Ravenous as Jacked Rabbit's (blc_b); "that player" as Scion of Calamity's.
        "Aberrant" => s(
            &[
                "Ravenous",
                "Heavy Power Hammer \u{2014} Whenever this creature deals combat damage to a player, destroy target artifact or enchantment that player controls.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
                let theirs = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT_OR_ENCHANTMENT };
                on(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        "Thalia's Lieutenant" => s(
            &[
                "When this creature enters, put a +1/+1 counter on each other Human you control.",
                "Whenever another Human you control enters, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::CountersOnOtherYourSubtype("Human")]);
                on(d, When::AnotherYouControlEntersWithSubtype("Human"), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Stronghold Assassin" => s(&["{T}, Sacrifice a creature: Destroy target nonblack creature."], |d, _| {
            let nonblack = Filter { not_color: Some(2), ..CREATURE };
            let n = activated(d, "", true, vec![nonblack], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_creature = true;
        }),
        // The life loss first: "that player" is read from the creature before it leaves.
        "Dalek Drone" => s(
            &["Exterminate! \u{2014} When this creature enters, destroy target creature an opponent controls. That player loses 3 life."],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::ControllerOf(0), n: 3 };
                on(d, When::Enters, vec![OPP_CREATURE], vec![lose, Effect::Destroy(0)]);
            },
        ),
        "Cleric Class" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "{3}{W}: Level 2",
                "Whenever you gain life, put a +1/+1 counter on target creature you control.",
                "{4}{W}: Level 3",
                "When this Class becomes level 3, return target creature card from your graveyard to the battlefield. You gain life equal to that creature's toughness.",
            ],
            |d, _| {
                d.lp_a.life_gain_plus_one = true;
                class_level(d, "{3}{W}", 2);
                let grow = vec![Effect::Counters { slot: 0, n: 1 }];
                conditional(d, When::YouGainLife, Condition::ClassLevelAtLeast(2), vec![YOUR_CREATURE], grow);
                class_level(d, "{4}{W}", 3);
                let card = graveyard_cards(true, Controller::You);
                let back = vec![Effect::Reanimate(0), Effect::GainLifeSlotToughness(0)];
                on(d, When::ClassBecomesLevel(3), vec![card], back);
            },
        ),
        // As Roaring Earth's channel ability.
        "Waker of the Wilds" => s(
            &["{X}{G}{G}: Put X +1/+1 counters on target land you control. That land becomes a 0/0 Elemental creature with haste. It's still a land."],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
                activated(d, "{X}{G}{G}", false, vec![land], vec![Effect::AwakenX { slot: 0, subtype: "Elemental" }]);
            },
        ),
        // The granted ability as Footfall Crater's: a mana ability activated from this Aura.
        "Weirding Wood" => s(
            &["Enchant land", "When this Aura enters, investigate.", "Enchanted land has \"{T}: Add two mana of any one color.\""],
            |d, t| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.clue, n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::AddManaOneColor(2)]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        "Trenchpost" => s(&["{T}: Add {C}.", "{3}, {T}: Target player mills a card for each Locus you control."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let mill = LpPbEffect::PerSubtypeYouControl {
                sub: "Locus",
                mult: 1,
                e: &Effect::Mill { who: Who::TargetPlayer(0), n: 1 },
            };
            activated(d, "{3}", true, vec![Filter::PLAYER], vec![Effect::LaneLpPb(mill)]);
        }),
        // As Ifnir Deadlands (week_wa).
        "Shefet Dunes" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add {W}.",
                "{2}{W}{W}, {T}, Sacrifice a Desert: Creatures you control get +1/+1 until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::White]) });
                d.mana_ext.colored_life_cost = true;
                let n = activated(d, "{2}{W}{W}", true, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
                d.activated[n].sacrifice_subtype = Some("Desert");
                d.activated[n].sorcery = true;
            },
        ),
        "Nantuko Shade" => s(&["{B}: This creature gets +1/+1 until end of turn."], |d, _| {
            activated(d, "{B}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        "Shambling Vent" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W} or {B}.",
                "{1}{W}{B}: Until end of turn, this land becomes a 2/3 white and black Elemental creature with lifelink. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 3,
                    subtypes: &["Elemental"],
                    keywords: Keywords::LIFELINK,
                    colors: Some([true, false, true, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{W}{B}", false, vec![], vec![animate]);
            },
        ),
        "Mage's Attendant" => s(
            &["When this creature enters, create a 1/1 blue Wizard creature token with \"{1}, Sacrifice this token: Counter target noncreature spell unless its controller pays {1}.\""],
            |d, t| {
                let wizard = Effect::CreateToken { who: Who::You, def: t.grown("wizard_1_1_blue_counters"), n: 1 };
                on(d, When::Enters, vec![], vec![wizard]);
            },
        ),
        "Marsh Flitter" => s(
            &[
                "When this creature enters, create two 1/1 black Goblin Rogue creature tokens.",
                "Sacrifice a Goblin: This creature has base power and toughness 3/3 until end of turn.",
            ],
            |d, t| {
                let rogues = Effect::CreateToken { who: Who::You, def: t.grown("goblin_rogue_1_1_black"), n: 2 };
                on(d, When::Enters, vec![], vec![rogues]);
                // Only its base power and toughness change: no types, colors or keywords.
                let base = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 3,
                    subtypes: &[],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                let n = activated(d, "", false, vec![], vec![base]);
                d.activated[n].sacrifice_subtype = Some("Goblin");
            },
        ),
        _ => None,
    }
}

pub const W3_D8_SCRIPTED: &[&str] = &[
    "Tempestra, Dame of Games",
    "Thaumatic Compass",
    "Hedron Detonator",
    "Purify the Grave",
    "Morkrut Banshee",
    "Syphon Sliver",
    "Galerider Sliver",
    "Spirit Cairn",
    "Oona's Grace",
    "U.S.S. Enterprise-C, Time-Tossed",
    "Riku of Two Reflections",
    "Stormsurge Kraken",
    "Methods of the Mighty",
    "Galepowder Mage",
    "Aberrant",
    "Thalia's Lieutenant",
    "Stronghold Assassin",
    "Dalek Drone",
    "Cleric Class",
    "Waker of the Wilds",
    "Weirding Wood",
    "Trenchpost",
    "Shefet Dunes",
    "Nantuko Shade",
    "Shambling Vent",
    "Mage's Attendant",
    "Marsh Flitter",
];
