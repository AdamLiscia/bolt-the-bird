//! NL Commander precons, lane QB: the unsupported cards of Scions & Spellcraft (fic), Fae Dominion
//! (woc), Vampiric Bloodlust (c17) and Draconic Destruction (scd), card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/pre_qb.rs.
#![allow(unused_imports)]

use super::*;

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// "This land enters tapped." and "{T}: Add {A} or {B}."
fn tapland(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

/// Cycling {N}, as Migration Path's.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Taplands ----
        "Cinder Barrens" => s(&["This land enters tapped.", "{T}: Add {B} or {R}."], |d, _| {
            tapland(d, Color::Black, Color::Red)
        }),
        "Urborg Volcano" => s(&["This land enters tapped.", "{T}: Add {B} or {R}."], |d, _| {
            tapland(d, Color::Black, Color::Red)
        }),
        "Forsaken Sanctuary" => s(&["This land enters tapped.", "{T}: Add {W} or {B}."], |d, _| {
            tapland(d, Color::White, Color::Black)
        }),
        "Stone Quarry" => s(&["This land enters tapped.", "{T}: Add {R} or {W}."], |d, _| {
            tapland(d, Color::Red, Color::White)
        }),
        "Shivan Oasis" => s(&["This land enters tapped.", "{T}: Add {R} or {G}."], |d, _| {
            tapland(d, Color::Red, Color::Green)
        }),
        "Timber Gorge" => s(&["This land enters tapped.", "{T}: Add {R} or {G}."], |d, _| {
            tapland(d, Color::Red, Color::Green)
        }),
        "Kabira Crossroads" => s(
            &[
                "This land enters tapped.",
                "When this land enters, you gain 2 life.",
                "{T}: Add {W}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                on(
                    d,
                    When::Enters,
                    vec![],
                    vec![Effect::GainLife { who: Who::You, n: 2 }],
                );
            },
        ),
        // ---- Simple spells and creatures ----
        "Ambition's Cost" => s(&["You draw three cards and lose 3 life."], |d, _| {
            spell(d, vec![], vec![draw(3), Effect::LoseLife { who: Who::You, n: 3 }])
        }),
        "Furnace Whelp" => s(&["{R}: This creature gets +1/+0 until end of turn."], |d, _| {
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
        }),
        "Lingering Souls" => s(
            &[
                "Create two 1/1 white Spirit creature tokens with flying.",
                "Flashback {1}{B}",
            ],
            |d, t| {
                d.flashback = ManaCost::parse("{1}{B}");
                spell(
                    d,
                    vec![],
                    vec![Effect::CreateToken {
                        who: Who::You,
                        def: t.spirit,
                        n: 2,
                    }],
                )
            },
        ),
        "Sweltering Suns" => s(
            &["Sweltering Suns deals 3 damage to each creature.", "Cycling {3}"],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![damage(
                        3,
                        Recipient::EachCreature {
                            without_flying: false,
                        },
                    )],
                );
                cycling(d, "{3}");
            },
        ),
        "Return to Nature" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Exile target card from a graveyard.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(
                            vec![graveyard_cards(false, Controller::Any)],
                            vec![Effect::Exile(0)],
                        ),
                    ],
                )
            },
        ),
        // ---- Vampiric Bloodlust ----
        // X counted on resolution; you gain the total lost (DrainX).
        "Malakir Bloodwitch" => s(
            &[
                "Flying, protection from white",
                "When this creature enters, each opponent loses life equal to the number of Vampires you control. You gain life equal to the life lost this way.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, false, false, false];
                on(d, When::Enters, vec![], vec![Effect::LaneLpPb(bolt_core::LpPbEffect::PerSubtypeYouControl { sub: "Vampire", mult: 1, e: &Effect::DrainX })]);
            },
        ),
        "Skeletal Vampire" => s(
            &[
                "When this creature enters, create two 1/1 black Bat creature tokens with flying.",
                "{3}{B}{B}, Sacrifice a Bat: Create two 1/1 black Bat creature tokens with flying.",
                "Sacrifice a Bat: Regenerate this creature.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bat, n: 2 }]);
                let n = activated(d, "{3}{B}{B}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bat, n: 2 }]);
                d.activated[n].sacrifice_subtype = Some("Bat");
                let n = activated(d, "", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].sacrifice_subtype = Some("Bat");
            },
        ),
        // As Stromkirk Captain's lane-V line.
        "Rakish Heir" => s(
            &["Whenever a Vampire you control deals combat damage to a player, put a +1/+1 counter on it."],
            |d, _| {
                let when = When::LpVYourSubtypeDealsCombatDamageToPlayerIt("Vampire");
                on(d, when, vec![], vec![Effect::LaneLpV(bolt_core::LpVEffect::CounterOnExtra)]);
            },
        ),
        // ---- Draconic Destruction ----
        "Runehorn Hellkite" => s(
            &["{5}{R}, Exile this card from your graveyard: Each player discards their hand, then draws seven cards."],
            |d, _| {
                let n = activated(d, "{5}{R}", false, vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(7)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Unleash Fury" => s(&["Double the power of target creature until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::DoublePower(0)])
        }),
        // ---- Scions & Spellcraft ----
        // As Black Mage's Rod (lane B): the granted attack trigger kept on the Equipment.
        "Sage's Nouliths" => s(
            &[
                "Job select",
                "Equipped creature gets +1/+0, has \"Whenever this creature attacks, untap target attacking creature,\" and is a Cleric in addition to its other types.",
                "Hagneia \u{2014} Equip {3}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(bolt_core::LpBEffect::CreateTokenAttachSource(t.hero))]);
                attached(d, false, 1, 0, Keywords::NONE);
                let attacking = Filter { attacking: true, ..CREATURE };
                on(d, When::EquippedAttacks, vec![attacking], vec![Effect::UntapTarget(0)]);
                d.lp_b.equipped_subtype = Some("Cleric");
                equip(d, "{3}");
            },
        ),
        // Royal Guard as Kyodai's (pool-grow r5).
        "Thancred Waters" => s(
            &[
                "Royal Guard \u{2014} When Thancred Waters enters, another target legendary permanent you control gains indestructible for as long as you control Thancred Waters.",
                "Whenever you cast a noncreature spell, Thancred Waters gains indestructible until end of turn.",
            ],
            |d, _| {
                let legend = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    other: true,
                    legendary_only: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let guard = Effect::LaneLpPb(bolt_core::LpPbEffect::G5(bolt_core::G5Effect::IndestructibleWhileYouControlSource(0)));
                on(d, When::Enters, vec![legend], vec![guard]);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        // ---- Round 4 ----
        "Wall of Blossoms" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)])
        }),
        "Rustvale Bridge" => s(&["This land enters tapped.", "{T}: Add {R} or {W}."], |d, _| {
            tapland(d, Color::Red, Color::White)
        }),
        "Silverbluff Bridge" => s(&["This land enters tapped.", "{T}: Add {U} or {R}."], |d, _| {
            tapland(d, Color::Blue, Color::Red)
        }),
        "Doomed Necromancer" => s(
            &["{B}, {T}, Sacrifice this creature: Return target creature card from your graveyard to the battlefield."],
            |d, _| {
                let n = activated(d, "{B}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Dauntless Escort" => s(&["Sacrifice this creature: Creatures you control gain indestructible until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Bloodbraid Elf" => s(&["Cascade"], |d, _| on(d, When::CastThisSpell, vec![], vec![Effect::Cascade])),
        "Cackling Counterpart" => s(
            &["Create a token that's a copy of target creature you control.", "Flashback {5}{U}{U}"],
            |d, _| {
                d.flashback = ManaCost::parse("{5}{U}{U}");
                spell(d, vec![YOUR_CREATURE], vec![Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None }]);
            },
        ),
        "Enthusiastic Mechanaut" => s(&["Artifact spells you cast cost {1} less to cast."], |d, _| {
            d.lp_gu.artifact_spell_discount = 1;
        }),
        "Worm Harvest" => s(&["Create a 1/1 black and green Worm creature token for each land card in your graveyard.", "Retrace"], |d, t| {
            spell(d, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::TokensPerLandCardInYourGraveyard(t.worm_black_green))]);
            d.mana_ext.retrace = true;
        }),
        "Debtors' Knell" => s(
            &["At the beginning of your upkeep, put target creature card from a graveyard onto the battlefield under your control."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![graveyard_cards(true, Controller::Any)], vec![Effect::Reanimate(0)]),
        ),
        "Ronom Unicorn" => s(&["Sacrifice this creature: Destroy target enchantment."], |d, _| {
            let n = activated(d, "", false, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Obsessive Stitcher" => s(
            &[
                "{T}: Draw a card, then discard a card.",
                "{2}{U}{B}, {T}, Sacrifice this creature: Return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![draw(1), discard(1)]);
                let n = activated(d, "{2}{U}{B}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Ravos, Soultender" => s(
            &[
                "Other creatures you control get +1/+1.",
                "At the beginning of your upkeep, you may return target creature card from your graveyard to your hand.",
                "Partner",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                may(d, When::Upkeep { your_turn_only: true }, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
            },
        ),
        // As Enigma Drake (pool-grow r10, lane PA).
        "Spellheart Chimera" => s(
            &["Spellheart Chimera's power is equal to the number of instant and sorcery cards in your graveyard."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::LpPaInstantSorceryInYourGraveyard));
            },
        ),
        "Esper Panorama" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: Search your library for a basic Plains, Island, or Swamp card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: [true, true, true, false, false], basic: true };
                let n = activated(d, "{1}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Eternal Dragon" => s(
            &["{3}{W}{W}: Return this card from your graveyard to your hand. Activate only during your upkeep.", "Plainscycling {2}"],
            |d, _| {
                let n = activated(d, "{3}{W}{W}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].lpa_only_if = Some(Condition::LpGuYourUpkeep);
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(plains, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            },
        ),
        "Greater Tanuki" => s(
            &["Channel \u{2014} {2}{G}, Discard this card: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let n = activated(d, "{2}{G}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Glint-Eye Nephilim" => s(
            &["Whenever this creature deals combat damage to a player, draw that many cards.", "{1}, Discard a card: This creature gets +1/+1 until end of turn."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::DrawAmount]);
                let n = activated(d, "{1}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Evacuation" => s(&["Return all creatures to their owners' hands."], |d, _| {
            spell(d, vec![], vec![Effect::BounceAllCreatures { tokens: true }, Effect::BounceAllCreatures { tokens: false }])
        }),
        // Charge counters are the Cannon's own kind (as Hoofprints of the Stag's).
        "Lux Cannon" => s(
            &["{T}: Put a charge counter on this artifact.", "{T}, Remove three charge counters from this artifact: Destroy target permanent."],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1)]);
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let n = activated(d, "", true, vec![permanent], vec![Effect::Destroy(0)]);
                d.activated[n].remove_kind_counters = 3;
            },
        ),
        "Selesnya Guildmage" => s(
            &["{3}{G}: Create a 1/1 green Saproling creature token.", "{3}{W}: Creatures you control get +1/+1 until end of turn."],
            |d, t| {
                activated(d, "{3}{G}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
                activated(d, "{3}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
            },
        ),
        "Necrogenesis" => s(
            &["{2}: Exile target creature card from a graveyard. Create a 1/1 green Saproling creature token."],
            |d, t| {
                let card = graveyard_cards(true, Controller::Any);
                activated(d, "{2}", false, vec![card], vec![Effect::Exile(0), Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
            },
        ),
        "Murder of Crows" => s(&["Whenever another creature dies, you may draw a card. If you do, discard a card."], |d, _| {
            may(d, When::AnotherCreatureDies, vec![], vec![draw(1), discard(1)])
        }),
        "Ankle Shanker" => s(
            &["Whenever this creature attacks, creatures you control gain first strike and deathtouch until end of turn."],
            |d, _| {
                let k = Keywords::FIRST_STRIKE.with(Keywords::DEATHTOUCH);
                on(d, When::Attacks, vec![], vec![Effect::GrantAll { who: Who::You, keywords: k }]);
            },
        ),
        "Kilo, Apogee Mind" => s(&["Whenever Kilo becomes tapped, proliferate."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![Effect::Proliferate])
        }),
        // As Ultron's trigger (lane PB).
        "Surge Conductor" => s(&["Whenever another nontoken artifact you control enters, proliferate."], |d, _| {
            d.lp_pb.on_nontoken_artifact = true;
            on(d, When::LpPbAnotherNontokenArtifactEnters, vec![], vec![Effect::Proliferate]);
        }),
        "Aether Gale" => s(&["Return six target nonland permanents to their owners' hands."], |d, _| {
            let nonland = Filter { players: false, creatures: false, planeswalkers: false, nonland_permanents: true, ..Filter::ANY };
            spell(d, vec![nonland; 6], (0..6).map(Effect::Bounce).collect());
        }),
        "Soul-Guide Lantern" => s(
            &[
                "When this artifact enters, exile target card from a graveyard.",
                "{T}, Sacrifice this artifact: Exile each opponent's graveyard.",
                "{1}, {T}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
                let n = activated(d, "", true, vec![], vec![Effect::ExileGraveyard { who: Who::EachOpponent }]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Abzan Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Exile target creature with power 3 or greater.",
                "\u{2022} You draw two cards and you lose 2 life.",
                "\u{2022} Distribute two +1/+1 counters among one or two target creatures.",
            ],
            |d, _| {
                let big = Filter { creature_min_power: Some(3), ..CREATURE };
                let mut split = up_to(vec![CREATURE; 2], vec![Effect::DividedCounters]);
                split.min_targets = Some(1);
                split.divide = 2;
                modes(
                    d,
                    vec![
                        Ability::new(vec![big], vec![Effect::Exile(0)]),
                        Ability::new(vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]),
                        split,
                    ],
                )
            },
        ),
        // Evoke as Wavesifter's.
        "Shriekmaw" => s(&["When this creature enters, destroy target nonartifact, nonblack creature.", "Evoke {1}{B}"], |d, _| {
            let f = Filter { nonartifact: true, not_color: Some(Color::Black as u8), ..CREATURE };
            on(d, When::Enters, vec![f], vec![Effect::Destroy(0)]);
            d.alt_cost = Some((ManaCost::parse("{1}{B}").expect("cost"), 0));
            d.mana_ext.evoke = true;
            on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
        }),
        "Etherium-Horn Sorcerer" => s(&["{1}{U}{R}: Return this creature to its owner's hand.", "Cascade"], |d, _| {
            activated(d, "{1}{U}{R}", false, vec![], vec![Effect::BounceSelf]);
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        "Hunted Lammasu" => s(&["When this creature enters, target opponent creates a 4/4 black Horror creature token."], |d, t| {
            let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
            let horror = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.grown("horror_4_4_black"), n: 1 };
            on(d, When::Enters, vec![opp], vec![horror]);
        }),
        "Golem Foundry" => s(
            &[
                "Whenever you cast an artifact spell, you may put a charge counter on this artifact.",
                "Remove three charge counters from this artifact: Create a 3/3 colorless Golem artifact creature token.",
            ],
            |d, t| {
                may(d, When::YouCastArtifact, vec![], vec![Effect::KindCounterSelf(1)]);
                let golem = Effect::CreateToken { who: Who::You, def: t.grown("golem_3_3_artifact"), n: 1 };
                let n = activated(d, "", false, vec![], vec![golem]);
                d.activated[n].remove_kind_counters = 3;
            },
        ),
        "Titan Forge" => s(
            &[
                "{3}, {T}: Put a charge counter on this artifact.",
                "{T}, Remove three charge counters from this artifact: Create a 9/9 colorless Golem artifact creature token.",
            ],
            |d, t| {
                activated(d, "{3}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                let golem = Effect::CreateToken { who: Who::You, def: t.grown("golem_9_9_artifact"), n: 1 };
                let n = activated(d, "", true, vec![], vec![golem]);
                d.activated[n].remove_kind_counters = 3;
            },
        ),
        // Charge counters as Inspirit's (`KindCountersOn`).
        "Coretapper" => s(
            &["{T}: Put a charge counter on target artifact.", "Sacrifice this creature: Put two charge counters on target artifact."],
            |d, _| {
                activated(d, "", true, vec![ARTIFACT], vec![Effect::LaneLpPb(bolt_core::LpPbEffect::G9(bolt_core::G9Effect::KindCountersOn(0, 1)))]);
                let n = activated(d, "", false, vec![ARTIFACT], vec![Effect::LaneLpPb(bolt_core::LpPbEffect::G9(bolt_core::G9Effect::KindCountersOn(0, 2)))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Dungeon Map" => s(&["{T}: Add {C}.", "{3}, {T}: Venture into the dungeon. Activate only as a sorcery."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let n = activated(d, "{3}", true, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::Venture)]);
            d.activated[n].sorcery = true;
        }),
        // Cycling discards the card, so `YouDiscard` covers both (another card: this one is on
        // the battlefield).
        "Curator of Mysteries" => s(&["Whenever you cycle or discard another card, scry 1.", "Cycling {U}"], |d, _| {
            on(d, When::YouDiscard, vec![], vec![Effect::Scry { n: 1 }]);
            cycling(d, "{U}");
        }),
        "Thorough Investigation" => s(
            &["Whenever you attack, investigate.", "Whenever you sacrifice a Clue, venture into the dungeon."],
            |d, t| {
                on(d, When::YouAttack, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                on(d, When::YouSacrificeSubtype("Clue"), vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::Venture)]);
            },
        ),
        _ => None,
    }
}

pub const PRE_QB_SCRIPTED: &[&str] = &[
    "Cinder Barrens",
    "Urborg Volcano",
    "Forsaken Sanctuary",
    "Stone Quarry",
    "Shivan Oasis",
    "Timber Gorge",
    "Kabira Crossroads",
    "Ambition's Cost",
    "Furnace Whelp",
    "Lingering Souls",
    "Sweltering Suns",
    "Return to Nature",
    "Malakir Bloodwitch",
    "Skeletal Vampire",
    "Rakish Heir",
    "Runehorn Hellkite",
    "Unleash Fury",
    "Sage's Nouliths",
    "Thancred Waters",
    "Wall of Blossoms",
    "Rustvale Bridge",
    "Silverbluff Bridge",
    "Doomed Necromancer",
    "Dauntless Escort",
    "Bloodbraid Elf",
    "Cackling Counterpart",
    "Enthusiastic Mechanaut",
    "Worm Harvest",
    "Debtors' Knell",
    "Ronom Unicorn",
    "Obsessive Stitcher",
    "Ravos, Soultender",
    "Spellheart Chimera",
    "Esper Panorama",
    "Eternal Dragon",
    "Greater Tanuki",
    "Glint-Eye Nephilim",
    "Evacuation",
    "Lux Cannon",
    "Selesnya Guildmage",
    "Necrogenesis",
    "Murder of Crows",
    "Ankle Shanker",
    "Kilo, Apogee Mind",
    "Surge Conductor",
    "Aether Gale",
    "Soul-Guide Lantern",
    "Abzan Charm",
    "Shriekmaw",
    "Etherium-Horn Sorcerer",
    "Hunted Lammasu",
    "Golem Foundry",
    "Titan Forge",
    "Coretapper",
    "Dungeon Map",
    "Curator of Mysteries",
    "Thorough Investigation",
];
