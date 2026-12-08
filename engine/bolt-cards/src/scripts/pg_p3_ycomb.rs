//! Part 3, Mac lane PA: the missing cards of Y Combinator (NL 98, Brimaz, Blight of Oreskos):
//! toxic, incubate and proliferate. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_p3_ycomb.rs. Engine pieces: bolt-core/src/game/lp_pa.rs.

use super::*;
use bolt_core::{LpBEffect, LpPaEffect};

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// "Incubate N" with the Incubator token.
fn incubate(t: &Tokens, n: i32) -> Effect {
    lane(LpPaEffect::IncubateN { def: t.incubator, n })
}

/// "target Incubator token you control"
fn your_incubator() -> Filter {
    Filter {
        subtype: Some("Incubator"),
        tokens_only: true,
        ..ARTIFACT.controlled_by(Controller::You)
    }
}

fn mites(t: &Tokens, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def: t.phyrexian_mite,
        n,
    }
}

/// A static on `scope` giving +`power`/+`toughness` and `keywords`.
fn static_pt(
    d: &mut CardDef,
    scope: Scope,
    your_turn_only: bool,
    power: i32,
    toughness: i32,
    keywords: Keywords,
) {
    static_on(d, scope, your_turn_only, keywords);
    let st = d.statics.last_mut().expect("just pushed");
    st.power = power;
    st.toughness = toughness;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Annex Sentry" => s(
            &[
                "Toxic 1",
                "When this creature enters, exile target artifact or creature an opponent controls with mana value 3 or less until this creature leaves the battlefield.",
            ],
            |d, _| {
                d.toxic = 1;
                let f = Filter { artifacts: true, max_mana_value: Some(3), ..OPP_CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Apostle of Invasion" => s(
            &["Corrupted \u{2014} As long as an opponent has three or more poison counters, this creature has double strike."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::DOUBLE_STRIKE);
                d.statics.last_mut().expect("just pushed").condition = Some(StaticCondition::OpponentPoisonAtLeast(3));
            },
        ),
        "Aron, Benalia's Ruin" => s(
            &["{W}{B}, {T}, Sacrifice another creature: Put a +1/+1 counter on each creature you control."],
            |d, _| {
                let n = activated(d, "{W}{B}", true, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Attentive Skywarden" => s(
            &["Whenever this creature deals combat damage to a player or battle, transform up to one target Incubator token you control."],
            |d, _| {
                // There are no battles in Commander decks here: combat damage to a player.
                let ability = up_to(vec![your_incubator()], vec![lane(LpPaEffect::TransformSlot(0))]);
                d.triggers.push(Trigger { when: When::DealsCombatDamageToPlayer, ability });
            },
        ),
        "Basilica Shepherd" => s(
            &["When this creature enters, create two 1/1 colorless Phyrexian Mite artifact creature tokens with toxic 1 and \"This token can't block.\""],
            |d, t| on(d, When::Enters, vec![], vec![mites(t, 2)]),
        ),
        "Bilious Skulldweller" | "Jawbone Duelist" | "Pestilent Syphoner" => s(&["Toxic 1"], |d, _| d.toxic = 1),
        "Sheoldred's Headcleaver" => s(&["Toxic 2"], |d, _| d.toxic = 2),
        "Bitterthorn, Nissa's Animus" => s(
            &[
                "Living weapon",
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature attacks, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "Equip {3}",
            ],
            |d, t| {
                // Living weapon (CR 702.92): a 0/0 black Phyrexian Germ, then attach to it.
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                may(d, When::EquippedAttacks, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                equip(d, "{3}");
            },
        ),
        "Blight Titan" => s(
            &["Whenever this creature enters or attacks, mill two cards, then incubate X, where X is the number of creature cards in your graveyard."],
            |d, t| {
                for when in [When::Enters, When::Attacks] {
                    let effects = vec![
                        Effect::Mill { who: Who::You, n: 2 },
                        lane(LpPaEffect::IncubateCreatureCardsInGraveyard(t.incubator)),
                    ];
                    on(d, when, vec![], effects);
                }
            },
        ),
        "Blightbelly Rat" => s(&["Toxic 1", "When this creature dies, proliferate."], |d, _| {
            d.toxic = 1;
            on(d, When::Dies, vec![], vec![Effect::Proliferate]);
        }),
        "Bloated Processor" => s(
            &[
                "Sacrifice another Phyrexian: Put a +1/+1 counter on this creature.",
                "When this creature dies, incubate X, where X is its power.",
            ],
            |d, t| {
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].sacrifice_subtype = Some("Phyrexian");
                d.activated[n].sacrifice_another = true;
                on(d, When::Dies, vec![], vec![lane(LpPaEffect::IncubateSourcePower(t.incubator))]);
            },
        ),
        "Bone Shredder" => s(
            &["Echo {2}{B}", "When this creature enters, destroy target nonartifact, nonblack creature."],
            |d, _| {
                let echo = ManaCost::parse("{2}{B}").expect("cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(echo)]);
                let f = Filter { nonartifact: true, not_color: Some(Color::Black as u8), ..CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::Destroy(0)]);
            },
        ),
        "Brimaz, Blight of Oreskos" => s(
            &[
                "Whenever you cast a Phyrexian creature or artifact creature spell, incubate X, where X is that spell's mana value.",
                "At the beginning of each end step, if a Phyrexian died under your control this turn, proliferate.",
            ],
            |d, t| {
                // "Phyrexian creature or artifact creature spell": a Phyrexian creature spell
                // (artifact or not; the spell in `extra`).
                d.lp_pa.cast_subtype_creature_trigger = Some((d.triggers.len(), "Phyrexian"));
                on(d, When::Never, vec![], vec![Effect::LaneLpB(LpBEffect::IncubateSpellManaValue(t.incubator))]);
                let died = Condition::LpPaSubtypeDiedUnderYouThisTurn("Phyrexian");
                conditional(d, When::EndStep { your_turn_only: false }, died, vec![], vec![Effect::Proliferate]);
            },
        ),
        "Chittering Skitterling" => s(
            &["Corrupted \u{2014} Sacrifice an artifact or creature: Draw a card. Activate only if an opponent has three or more poison counters and only once each turn."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                let a = &mut d.activated[n];
                a.sacrifice_artifact_or_creature = true;
                a.opponent_min_poison = 3;
                a.once_each_turn = true;
            },
        ),
        "Compleated Huntmaster" => s(
            &["{1}, {T}, Sacrifice another creature or artifact: Incubate 3."],
            |d, t| {
                let n = activated(d, "{1}", true, vec![], vec![incubate(t, 3)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Darksteel Splicer" => s(
            &[
                "Whenever this creature or another nontoken Phyrexian you control enters, create X 3/3 colorless Phyrexian Golem artifact creature tokens, where X is the number of opponents you have.",
                "Golems you control have indestructible.",
            ],
            |d, t| {
                let golems = lane(LpPaEffect::CreateTokenPerOpponent(t.golem));
                on(d, When::NontokenYouControlEntersWithSubtype("Phyrexian"), vec![], vec![golems]);
                // The Splicer is no Golem: "Golems you control" are the others.
                static_on(d, Scope::OtherYourSubtype("Golem"), false, Keywords::INDESTRUCTIBLE);
            },
        ),
        "Drown in Ichor" => s(&["Target creature gets -4/-4 until end of turn. Proliferate."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -4, toughness: -4 }, Effect::Proliferate]);
        }),
        "Duelist of Deep Faith" => s(&["Toxic 1", "During your turn, this creature has first strike."], |d, _| {
            d.toxic = 1;
            static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
        }),
        "Essence of Orthodoxy" => s(
            &["Whenever this creature or another Phyrexian you control enters, incubate 2."],
            |d, t| on(d, When::SubtypeYouControlEnters("Phyrexian"), vec![], vec![incubate(t, 2)]),
        ),
        "Flesh-Eater Imp" => s(&["Infect", "Sacrifice a creature: This creature gets +1/+1 until end of turn."], |d, _| {
            d.infect = true;
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Grafted Butcher" => s(
            &[
                "When this creature enters, Phyrexians you control gain menace until end of turn.",
                "Other Phyrexians you control get +1/+1.",
                "{3}{B}, Sacrifice an artifact or creature: Return this card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                let menace = Effect::GrantSubtypeYouControlEot { sub: "Phyrexian", keywords: Keywords::MENACE };
                on(d, When::Enters, vec![], vec![menace]);
                static_pt(d, Scope::OtherYourSubtype("Phyrexian"), false, 1, 1, Keywords::NONE);
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::ReturnSelfFromGraveyard]);
                let a = &mut d.activated[n];
                a.from_graveyard = true;
                a.sorcery = true;
                a.sacrifice_artifact_or_creature = true;
            },
        ),
        "Mirrex" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Activate only if this land entered this turn.",
                "{3}, {T}: Create a 1/1 colorless Phyrexian Mite artifact creature token with toxic 1 and \"This token can't block.\"",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pa.any_color_if_entered_this_turn = true;
                activated(d, "{3}", true, vec![], vec![mites(t, 1)]);
            },
        ),
        "Mite Overseer" => s(
            &[
                "During your turn, creature tokens you control get +1/+0 and have first strike.",
                "{3}{W/P}: Create a 1/1 colorless Phyrexian Mite artifact creature token with toxic 1 and \"This token can't block.\"",
            ],
            |d, t| {
                static_pt(d, Scope::YourCreatureTokens, true, 1, 0, Keywords::FIRST_STRIKE);
                let n = activated(d, "{3}{W}", false, vec![], vec![mites(t, 1)]);
                d.activated[n].phyrexian = [1, 0, 0, 0, 0];
            },
        ),
        "Myr Convert" => s(&["Toxic 1", "{T}, Pay 2 life: Add one mana of any color."], |d, _| {
            d.toxic = 1;
            d.mana = Some(ManaSource::of(&Color::ALL));
            d.mana_ext.mana_life_cost = 2;
        }),
        "Necrogen Communion" => s(
            &[
                "Enchant creature you control",
                "Enchanted creature has toxic 2.",
                "When enchanted creature dies, return that card to the battlefield under your control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                d.lp_pa.attached_toxic = 2;
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ReturnExtraUnderYourControl)]);
            },
        ),
        "Nimraiser Paladin" => s(
            &["Toxic 2", "When this creature enters, return target creature card with mana value 3 or less from your graveyard to your hand."],
            |d, _| {
                d.toxic = 2;
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Norn's Choirmaster" => s(&["Whenever a commander you control enters or attacks, proliferate."], |d, _| {
            on(d, When::LpAYourCommanderEntersOrAttacks, vec![], vec![Effect::Proliferate])
        }),
        "Norn's Inquisitor" => s(
            &[
                "When this creature enters, incubate 2.",
                "Whenever a permanent you control transforms into a Phyrexian, put a +1/+1 counter on it.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![incubate(t, 2)]);
                d.lp_pa.transforms_into_phyrexian_trigger = Some(d.triggers.len());
                let it = Filter { triggering: true, any_permanent: true, ..CREATURE };
                on(d, When::Never, vec![it], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Progenitor Exarch" => s(
            &["When this creature enters, incubate 3 X times.", "{T}: Transform target Incubator token you control."],
            |d, t| {
                on(d, When::Enters, vec![], vec![lane(LpPaEffect::IncubateNXTimes { def: t.incubator, n: 3 })]);
                activated(d, "", true, vec![your_incubator()], vec![lane(LpPaEffect::TransformSlot(0))]);
            },
        ),
        "Prosthetic Injector" => s(&["Equipped creature gets +0/+2 and has toxic 1.", "Equip {1}"], |d, _| {
            attached(d, false, 0, 2, Keywords::NONE);
            d.lp_pa.attached_toxic = 1;
            equip(d, "{1}");
        }),
        "Ribskiff" => s(&["Toxic 2", "When this Vehicle enters, draw a card.", "Crew 3"], |d, _| {
            d.toxic = 2;
            on(d, When::Enters, vec![], vec![draw(1)]);
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 3;
        }),
        "Scheming Aspirant" => s(&["Whenever you proliferate, each opponent loses 2 life and you gain 2 life."], |d, _| {
            let effects = vec![
                Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                Effect::GainLife { who: Who::You, n: 2 },
            ];
            on(d, When::YouProliferate, vec![], effects);
        }),
        "Sunfall" => s(
            &["Exile all creatures. Incubate X, where X is the number of creatures exiled this way."],
            |d, t| spell(d, vec![], vec![lane(LpPaEffect::ExileAllCreaturesIncubate(t.incubator))]),
        ),
        "The Seedcore" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast Phyrexian creature spells.",
                "Corrupted \u{2014} {T}: Target 1/1 creature gets +2/+1 until end of turn. Activate only if an opponent has three or more poison counters.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.any_color_for_subtype_creature = Some("Phyrexian");
                let one_one = Filter { lppa_one_one: true, ..CREATURE };
                let n = activated(d, "", true, vec![one_one], vec![Effect::Pump { slot: 0, power: 2, toughness: 1 }]);
                d.activated[n].opponent_min_poison = 3;
            },
        ),
        "Throne of Geth" => s(&["{T}, Sacrifice an artifact: Proliferate."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::Proliferate]);
            d.activated[n].sacrifice_artifact = true;
        }),
        "White Sun's Twilight" => s(
            &["You gain X life. Create X 1/1 colorless Phyrexian Mite artifact creature tokens with toxic 1 and \"This token can't block.\" If X is 5 or more, destroy all other creatures."],
            |d, t| {
                // Destroying first is the same: the new Mites are the "other" creatures spared.
                let effects = vec![
                    lane(LpPaEffect::GainLifeX),
                    Effect::DestroyAllCreaturesIfXAtLeast(5),
                    Effect::CreateTokensX { def: t.phyrexian_mite },
                ];
                spell(d, vec![], effects);
            },
        ),
        "Elesh Norn // The Argent Etchings" => s(
            &[
                "Whenever a source an opponent controls deals damage to you or a permanent you control, that source's controller loses 2 life unless they pay {1}.",
                "{2}{W}, Sacrifice three other creatures: Exile Elesh Norn, then return it to the battlefield transformed under its owner's control. Activate only as a sorcery.",
                "Back: I \u{2014} Incubate 2 five times, then transform all Incubator tokens you control.",
                "Back: II \u{2014} Creatures you control get +1/+1 and gain double strike until end of turn.",
                "Back: III \u{2014} Destroy all other permanents except for artifacts, lands, and Phyrexians. Exile this Saga, then return it to the battlefield .",
            ],
            |d, t| {
                // "Loses 2 life unless they pay {1}": `about` is the source's controller.
                d.lp_pa.opp_source_damage_trigger = Some(d.triggers.len());
                let tax = vec![Effect::UnlessOpponentPays(1), Effect::LoseLife { who: Who::ThatPlayer, n: 2 }];
                on(d, When::Never, vec![], tax);
                let n = activated(d, "{2}{W}", false, vec![], vec![Effect::ExileSelfReturn { transformed: true }]);
                d.activated[n].sorcery = true;
                d.activated[n].sacrifice_n_creatures = 3;
                d.activated[n].lppa_sacrifice_others = true;
                let b = d.back.as_mut().expect("The Argent Etchings");
                let mut one: Vec<Effect> = (0..5).map(|_| lane(LpPaEffect::IncubateN { def: t.incubator, n: 2 })).collect();
                one.push(lane(LpPaEffect::TransformYourIncubators));
                chapter(b, 1, Ability::new(vec![], one));
                let two = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::DOUBLE_STRIKE },
                ];
                chapter(b, 2, Ability::new(vec![], two));
                let three = vec![
                    lane(LpPaEffect::DestroyOthersExceptArtifactsLandsPhyrexians),
                    Effect::ExileSelfReturn { transformed: false },
                ];
                chapter(b, 3, Ability::new(vec![], three));
            },
        ),
        "Filigree Vector" => s(
            &[
                "When this creature enters, put a +1/+1 counter on each of any number of target creatures and a charge counter on each of any number of target artifacts.",
                "{1}, {T}, Sacrifice another artifact: Proliferate.",
            ],
            |d, _| {
                // Two "any number of target" words: `No` ends the creatures and moves on to the
                // artifacts (`LpPaExt::target_word_break`).
                const UP_TO: u8 = 10;
                let mut targets = vec![CREATURE; UP_TO as usize];
                targets.extend(vec![ARTIFACT; UP_TO as usize]);
                let mut effects: Vec<Effect> = (0..UP_TO).map(|i| Effect::Counters { slot: i, n: 1 }).collect();
                effects.extend((UP_TO..2 * UP_TO).map(|i| lane(LpPaEffect::ChargeCounter(i))));
                d.lp_pa.target_word_break = Some((d.triggers.len(), UP_TO));
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(targets, effects) });
                let n = activated(d, "{1}", true, vec![], vec![Effect::Proliferate]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Phyrexian Censor" => s(
            &["Each player can't cast more than one non-Phyrexian spell each turn.", "Non-Phyrexian creatures enter tapped."],
            |d, _| {
                d.lp_pa.nonphyrexian_spell_limit = true;
                d.lp_pa.nonphyrexian_creatures_enter_tapped = true;
            },
        ),
        "Ria Ivor, Bane of Bladehold" => s(
            &[
                "Battle cry",
                "At the beginning of combat on your turn, the next time target creature would deal combat damage to one or more players this combat, prevent that damage. If damage is prevented this way, create that many 1/1 colorless Phyrexian Mite artifact creature tokens with toxic 1 and \"This token can't block.\"",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![lane(LpPaEffect::BattleCry)]);
                let shield = lane(LpPaEffect::PreventNextCombatDamageToPlayersForTokens { slot: 0, mite: t.phyrexian_mite });
                on(d, When::BeginCombatYourTurn, vec![CREATURE], vec![shield]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_ycomb.rs`).
pub const PG_P3_YCOMB_SCRIPTED: &[&str] = &[
    "Elesh Norn // The Argent Etchings",
    "Filigree Vector",
    "Phyrexian Censor",
    "Ria Ivor, Bane of Bladehold",
    "Annex Sentry",
    "Apostle of Invasion",
    "Aron, Benalia's Ruin",
    "Attentive Skywarden",
    "Basilica Shepherd",
    "Bilious Skulldweller",
    "Bitterthorn, Nissa's Animus",
    "Blight Titan",
    "Blightbelly Rat",
    "Bloated Processor",
    "Bone Shredder",
    "Brimaz, Blight of Oreskos",
    "Chittering Skitterling",
    "Compleated Huntmaster",
    "Darksteel Splicer",
    "Drown in Ichor",
    "Duelist of Deep Faith",
    "Essence of Orthodoxy",
    "Flesh-Eater Imp",
    "Grafted Butcher",
    "Jawbone Duelist",
    "Mirrex",
    "Mite Overseer",
    "Myr Convert",
    "Necrogen Communion",
    "Nimraiser Paladin",
    "Norn's Choirmaster",
    "Norn's Inquisitor",
    "Pestilent Syphoner",
    "Progenitor Exarch",
    "Prosthetic Injector",
    "Ribskiff",
    "Scheming Aspirant",
    "Sheoldred's Headcleaver",
    "Sunfall",
    "The Seedcore",
    "Throne of Geth",
    "White Sun's Twilight",
];
