//! Cards push 3, Standard lane S12: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s12.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPdEffect, LpBEffect, LpPaEffect, LpPbEffect, LpPbManaUse};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Pyrrhic Strike's optional blight: the last mode is the spell with its additional cost paid.
        "Requiting Hex" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Destroy target creature with mana value 2 or less. If this spell's additional cost was paid, you gain 2 life.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                let small = Filter { max_mana_value: Some(2), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![small], vec![Effect::Destroy(0)]),
                        Ability::new(vec![small], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 2 }]),
                    ],
                );
            },
        ),
        "Sizzling Changeling" => s(
            &[
                "Changeling",
                "When this creature dies, exile the top card of your library. Until the end of your next turn, you may play that card.",
            ],
            |d, _| {
                d.changeling = true;
                on(d, When::Dies, vec![], vec![pb(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None })]);
            },
        ),
        // As Eclipsed Elf.
        "Eclipsed Kithkin" => s(
            &["When this creature enters, look at the top four cards of your library. You may reveal a Kithkin, Forest, or Plains card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Kithkin", "Forest", "Plains"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Silvergill Peddler" => s(&["Whenever this creature becomes tapped, draw a card, then discard a card."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![draw(1), discard(1)]);
        }),
        "Boggart Prankster" => s(
            &["Whenever you attack, target attacking Goblin you control gets +1/+0 until end of turn."],
            |d, _| {
                let goblin = Filter { attacking: true, subtype: Some("Goblin"), ..YOUR_CREATURE };
                on(d, When::YouAttack, vec![goblin], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }]);
            },
        ),
        "Enraged Flamecaster" => s(
            &["Whenever you cast a spell with mana value 4 or greater, this creature deals 2 damage to each opponent."],
            |d, _| on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![damage(2, Recipient::EachOpponent)]),
        ),
        "Crossroads Watcher" => s(
            &["Whenever another creature you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        "Chitinous Graspling" => s(&["Changeling"], |d, _| d.changeling = true),
        "Momo, Playful Pet" => s(
            &[
                "When Momo leaves the battlefield, choose one —",
                "• Create a Food token.",
                "• Put a +1/+1 counter on target creature you control.",
                "• Scry 2.",
            ],
            |d, t| {
                let modes = vec![
                    Ability::new(vec![], vec![make(t.food)]),
                    Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                    Ability::new(vec![], vec![Effect::Scry { n: 2 }]),
                ];
                on_modal(d, When::LeavesBattlefield, None, modes);
            },
        ),
        "Sokka's Haiku" => s(&["Counter target spell.", "Draw a card, then mill three cards.", "Untap target land."], |d, _| {
            let effects = vec![Effect::Counter(0), draw(1), Effect::Mill { who: Who::You, n: 3 }, Effect::UntapTarget(1)];
            spell(d, vec![SPELL, LAND], effects);
        }),
        "Fire Nation Engineer" => s(
            &["Raid — At the beginning of your end step, if you attacked this turn, put a +1/+1 counter on another target creature or Vehicle you control."],
            |d, _| {
                let other = Filter { other: true, controller: Controller::You, ..CREATURE_OR_VEHICLE };
                let counter = vec![Effect::Counters { slot: 0, n: 1 }];
                conditional(d, When::EndStep { your_turn_only: true }, Condition::Attacked, vec![other], counter);
            },
        ),
        "Twin Blades" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains double strike until end of turn.",
                "Equipped creature gets +1/+1.",
                "Equip {2}",
            ],
            |d, _| {
                let strike = Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE };
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }, strike]);
                attached(d, false, 1, 1, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        "Professor Zei, Anthropologist" => s(
            &[
                "{T}, Discard a card: Draw a card.",
                "{1}, {T}, Sacrifice Professor Zei: Return target instant or sorcery card from your graveyard to your hand. Activate only during your turn.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{1}", true, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Fire Nation Warship" => s(&["When this Vehicle dies, create a Clue token.", "Crew 2"], |d, t| {
            on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![make(t.clue)]);
            crew(d, 2);
        }),
        "Glider Kids" => s(&["When this creature enters, scry 1."], |d, _| on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }])),
        "Callous Inspector" => s(&["When this creature dies, it deals 1 damage to you. Create a Clue token."], |d, t| {
            on(d, When::Dies, vec![], vec![damage(1, Recipient::You), make(t.clue)]);
        }),
        // Sacrificed itself, its trigger finds nothing to put the counter on.
        "Pirate Peddlers" => s(&["Whenever you sacrifice another permanent, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouSacrifice, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Fire Nation Raider" => s(
            &["Raid — When this creature enters, if you attacked this turn, create a Clue token."],
            |d, t| on_if(d, Condition::Attacked, vec![], vec![make(t.clue)]),
        ),
        "Earth Rumble" => s(
            &["Earthbend 2. When you do, up to one target creature you control fights target creature an opponent controls."],
            |d, _| {
                earthbend_return(d);
                let fight = d.triggers.len();
                // The "up to one" target is the last slot, so it can be left out.
                let mut ability = Ability::new(vec![OPP_CREATURE, YOUR_CREATURE], vec![Effect::FightBetween { a: 1, b: 0 }]);
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Never, ability });
                let land = Filter { controller: Controller::You, ..LAND };
                spell(d, vec![land], vec![pa(LpPaEffect::Earthbend { slot: 0, n: 2 }), Effect::Reflexive(fight)]);
            },
        ),
        "Earthbending Lesson" => s(&["Earthbend 4."], |d, _| {
            earthbend_return(d);
            let land = Filter { controller: Controller::You, ..LAND };
            spell(d, vec![land], vec![pa(LpPaEffect::Earthbend { slot: 0, n: 4 })]);
        }),
        "Misty Palms Oasis" => s(
            &["This land enters tapped.", "{T}: Add {W} or {B}.", "{4}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Araña, Heart of the Spider" => s(
            &[
                "Whenever you attack, put a +1/+1 counter on target attacking creature.",
                "Whenever a modified creature you control deals combat damage to a player, exile the top card of your library. You may play that card this turn.",
            ],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                on(d, When::YouAttack, vec![attacking], vec![Effect::Counters { slot: 0, n: 1 }]);
                let exile = vec![Effect::ExileTopToPlayThisTurn(1)];
                on(d, When::LpHModifiedYourCreatureDealsCombatDamageToPlayer, vec![], exile);
            },
        ),
        "Flash Thompson, Spider-Fan" => s(
            &[
                "When Flash Thompson enters, choose one or both —",
                "• Heckle — Tap target creature.",
                "• Hero Worship — Untap target creature.",
            ],
            |d, _| {
                // The two modes may have the same target: a filter that isn't identical to the first
                // one is another "target" word to the engine (`Game::same_word_slots`).
                let again = Filter { creature_max_power: Some(i32::MAX), ..CREATURE };
                let modes = vec![
                    Ability::new(vec![CREATURE], vec![Effect::Tap(0)]),
                    Ability::new(vec![CREATURE], vec![Effect::UntapTarget(0)]),
                    Ability::new(vec![CREATURE, again], vec![Effect::Tap(0), Effect::UntapTarget(1)]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        "School Daze" => s(
            &["Choose one —", "• Do Homework — Draw three cards.", "• Fight Crime — Counter target spell. Draw a card."],
            |d, _| {
                let counter = Ability::new(vec![SPELL], vec![Effect::Counter(0), draw(1)]);
                modes(d, vec![Ability::new(vec![], vec![draw(3)]), counter]);
            },
        ),
        "Ezekiel Sims, Spider-Totem" => s(
            &["At the beginning of combat on your turn, target Spider you control gets +2/+2 until end of turn."],
            |d, _| {
                // "Target Spider": any permanent with the type, not only a creature.
                let spider = Filter { creatures: false, any_permanent: true, subtype: Some("Spider"), ..YOUR_CREATURE };
                on(d, When::BeginCombatYourTurn, vec![spider], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
            },
        ),
        "Morbius the Living Vampire" => s(
            &["{U}{B}, Exile this card from your graveyard: Look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                let n = activated(d, "{U}{B}", false, vec![], vec![look]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Daily Bugle Reporters" => s(
            &[
                "When this creature enters, choose one —",
                "• Puff Piece — Put a +1/+1 counter on each of up to two target creatures.",
                "• Investigative Journalism — Return target creature card with mana value 2 or less from your graveyard to your hand.",
            ],
            |d, _| {
                let counters = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                let card = Filter { max_mana_value: Some(2), ..graveyard_cards(true, Controller::You) };
                let modes = vec![up_to(vec![CREATURE; 2], counters), Ability::new(vec![card], vec![Effect::Bounce(0)])];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        "Beetle, Legacy Criminal" => s(
            &["{1}{U}, Exile this card from your graveyard: Put a +1/+1 counter on target creature. It gains flying until end of turn. Activate only as a sorcery."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::FLYING }];
                let n = activated(d, "{1}{U}", false, vec![CREATURE], effects);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Common Crook" => s(&["When this creature dies, create a Treasure token."], |d, t| {
            on(d, When::Dies, vec![], vec![make(t.treasure)]);
        }),
        "Venom's Hunger" => s(
            &["This spell costs {2} less to cast if you control a Villain.", "Destroy target creature. You gain 2 life."],
            |d, _| {
                d.reduction = Some(Reduction::IfYouControl("Villain".into(), 2));
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), gain(2)]);
            },
        ),
        "Taxi Driver" => s(&["{1}, {T}: Target creature gains haste until end of turn."], |d, _| {
            activated(d, "{1}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
        }),
        "Hot Dog Cart" => s(&["When this artifact enters, create a Food token.", "{T}: Add one mana of any color."], |d, t| {
            on(d, When::Enters, vec![], vec![make(t.food)]);
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Savage Mansion" => s(&["This land enters tapped.", "{T}: Add {R} or {G}.", "{4}, {T}: Surveil 1."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
            activated(d, "{4}", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Seam Rip" => s(
            &["When this enchantment enters, exile target nonland permanent an opponent controls with mana value 2 or less until this enchantment leaves the battlefield."],
            |d, _| {
                let small = Filter { max_mana_value: Some(2), ..OPP_NONLAND };
                on(d, When::Enters, vec![small], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Gigastorm Titan" => s(&["This spell costs {3} less to cast if you've cast another spell this turn."], |d, _| {
            d.reduction = Some(Reduction::IfCastAnotherSpell(3));
        }),
        "Mm'menon, Uthros Exile" => s(
            &["Whenever an artifact you control enters, put a +1/+1 counter on target creature."],
            |d, _| on(d, When::ArtifactYouControlEnters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
        ),
        "Cloudsculpt Technician" => s(&["As long as you control an artifact, this creature gets +1/+0."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.condition = Some(StaticCondition::ControlArtifactsAtLeast(1));
        }),
        "Sephiroth, Planet's Heir" => s(
            &[
                "When Sephiroth enters, creatures your opponents control get -2/-2 until end of turn.",
                "Whenever a creature an opponent controls dies, put a +1/+1 counter on Sephiroth.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GrowPd(GrowPdEffect::OpponentsCreaturesGet(-2, -2))]);
                on(d, When::OpponentCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Ultima Weapon" => s(
            &[
                "Whenever equipped creature attacks, destroy target creature an opponent controls.",
                "Equipped creature gets +7/+7.",
                "Equip {7}",
            ],
            |d, _| {
                on(d, When::EquippedAttacks, vec![OPP_CREATURE], vec![Effect::Destroy(0)]);
                attached(d, false, 7, 7, Keywords::NONE);
                equip(d, "{7}");
            },
        ),
        "Cargo Ship" => s(
            &["{T}: Add {C}. Spend this mana only to cast an artifact spell or activate an ability of an artifact source.", "Crew 1"],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.mana_only_for = Some(LpPbManaUse::ArtifactSpellsOrAbilities);
                crew(d, 1);
            },
        ),
        "Dark Knight's Greatsword" => s(
            &[
                "Job select",
                "Equipped creature gets +3/+0 and is a Knight in addition to its other types.",
                "Chaosbringer — Equip—Pay 3 life. Activate only once each turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero))]);
                attached(d, false, 3, 0, Keywords::NONE);
                d.lp_b.equipped_subtype = Some("Knight");
                let n = activated(d, "", false, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                d.activated[n].life = 3;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Sidequest: Raise a Chocobo // Black Chocobo" => s(
            &[
                "When this enchantment enters, create a 2/2 green Bird creature token with \"Whenever a land you control enters, this token gets +1/+0 until end of turn.\"",
                "At the beginning of your first main phase, if you control four or more Birds, transform this enchantment.",
                "Back: When this permanent transforms into Black Chocobo, search your library for a land card, put it onto the battlefield tapped, then shuffle.",
                "Back: Landfall — Whenever a land you control enters, Birds you control get +1/+0 until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.bird_landfall)]);
                let four = Condition::ControlSubtypeAtLeast("Bird", 4);
                conditional(d, When::FirstMainPhaseYourTurn, four, vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Black Chocobo");
                let land = search(SearchFor::Land, SearchTo::Battlefield { tapped: true });
                on(b, When::TransformsIntoThisFace, vec![], vec![land]);
                let pump = Effect::PumpYourSubtypeEot { sub: "Bird", power: 1, toughness: 0 };
                on(b, When::LandYouControlEnters, vec![], vec![pump]);
            },
        ),
        "Ice Flan" => s(
            &[
                "When this creature enters, tap target artifact or creature an opponent controls. Put a stun counter on it.",
                "Islandcycling {2}",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter { artifacts: true, ..OPP_CREATURE }], vec![Effect::TapAndStun(0)]);
                typecycling(d, "{2}", "Island");
            },
        ),
        "Shinra Reinforcements" => s(&["When this creature enters, mill three cards and you gain 3 life."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, gain(3)]);
        }),
        "Airship Crash" => s(&["Destroy target artifact, enchantment, or creature with flying.", "Cycling {2}"], |d, _| {
            let target = Filter { creatures: true, creature_needs_flying: true, ..ARTIFACT_OR_ENCHANTMENT };
            spell(d, vec![target], vec![Effect::Destroy(0)]);
            cycling(d, "{2}");
        }),
        "Gysahl Greens" => s(
            &[
                "Create a 2/2 green Bird creature token with \"Whenever a land you control enters, this token gets +1/+0 until end of turn.\"",
                "Flashback {6}{G}",
            ],
            |d, t| {
                d.flashback = ManaCost::parse("{6}{G}");
                spell(d, vec![], vec![make(t.bird_landfall)]);
            },
        ),
        "Lunatic Pandora" => s(
            &["{2}, {T}: Surveil 1.", "{6}, {T}, Sacrifice Lunatic Pandora: Destroy target nonland permanent."],
            |d, _| {
                activated(d, "{2}", true, vec![], vec![Effect::Surveil { n: 1 }]);
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let n = activated(d, "{6}", true, vec![nonland], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Gongaga, Reactor Town" => s(&["This land enters tapped.", "{T}: Add {R} or {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
        }),
        "Salvation Engine" => s(
            &[
                "Other artifact creatures you control get +2/+2.",
                "Whenever this Vehicle attacks, return up to one target artifact card from your graveyard to the battlefield.",
                "Crew 6",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (2, 2);
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                on_up_to(d, When::Attacks, vec![card], vec![Effect::Reanimate(0)]);
                crew(d, 6);
            },
        ),
        "Voyager Glidecar" => s(
            &[
                "When this Vehicle enters, scry 1.",
                "Tap three other untapped creatures you control: Until end of turn, this Vehicle becomes an artifact creature and gains flying. Put a +1/+1 counter on it.",
                "Crew 1",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
                let effects = vec![
                    Effect::CrewedSelf,
                    Effect::GrantSelf { keywords: Keywords::FLYING },
                    Effect::CountersSelf { n: 1 },
                ];
                let n = activated(d, "", false, vec![], effects);
                // The source is never one of them (`Activated::tap_named_includes_source` is off).
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 3;
                crew(d, 1);
            },
        ),
        "Debris Beetle" => s(
            &["When this Vehicle enters, each opponent loses 3 life and you gain 3 life.", "Crew 2"],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }, gain(3)]);
                crew(d, 2);
            },
        ),
        "Detention Chariot" => s(
            &[
                "When this Vehicle enters, exile target artifact or creature an opponent controls until this Vehicle leaves the battlefield.",
                "Crew 3",
                "Cycling {W}",
            ],
            |d, _| {
                let target = Filter { artifacts: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![target], vec![Effect::ExileUntilSourceLeaves(0)]);
                crew(d, 3);
                cycling(d, "{W}");
            },
        ),
        "Scrounging Skyray" => s(
            &["Whenever you discard one or more cards, put that many +1/+1 counters on this creature.", "Cycling {2}"],
            |d, _| {
                on(d, When::YouDiscardOneOrMore, vec![], vec![Effect::CountersSelfAmount]);
                cycling(d, "{2}");
            },
        ),
        "Wretched Doll" => s(&["{B}, {T}: Surveil 1."], |d, _| {
            activated(d, "{B}", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Cloudspire Skycycle" => s(
            &[
                "When this Vehicle enters, distribute two +1/+1 counters among one or two other target Vehicles and/or creatures you control.",
                "Crew 1",
            ],
            |d, _| {
                let other = Filter { other: true, controller: Controller::You, ..CREATURE_OR_VEHICLE };
                let mut ability = up_to(vec![other; 2], vec![Effect::DividedCounters]);
                ability.min_targets = Some(1);
                ability.divide = 2;
                d.triggers.push(Trigger { when: When::Enters, ability });
                crew(d, 1);
            },
        ),
        "Lotusguard Disciple" => s(
            &["When this creature enters, target creature or Vehicle gains lifelink and indestructible until end of turn."],
            |d, _| {
                let keywords = Keywords::LIFELINK.with(Keywords::INDESTRUCTIBLE);
                on(d, When::Enters, vec![CREATURE_OR_VEHICLE], vec![Effect::Grant { slot: 0, keywords }]);
            },
        ),
        "Spectral Interference" => s(&["Counter target artifact or creature spell unless its controller pays {4}."], |d, _| {
            let target = Filter { spell_artifact_or_creature: true, ..SPELL };
            spell(d, vec![target], vec![Effect::CounterUnlessPays(0, 4, 4)]);
        }),
        "Maximum Overdrive" => s(
            &["Put a +1/+1 counter on target creature. It gains deathtouch and indestructible until end of turn."],
            |d, _| {
                let keywords = Keywords::DEATHTOUCH.with(Keywords::INDESTRUCTIBLE);
                spell(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords }]);
            },
        ),
        "Hazard of the Dunes" => s(&["Exhaust — {6}{G}: Put three +1/+1 counters on this creature."], |d, _| {
            let n = activated(d, "{6}{G}", false, vec![], vec![Effect::CountersSelf { n: 3 }]);
            d.activated[n].exhaust = true;
        }),
        "Veloheart Bike" => s(
            &["When this Vehicle enters, you gain 2 life.", "{T}: Add one mana of any color.", "Crew 2"],
            |d, _| {
                on(d, When::Enters, vec![], vec![gain(2)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                crew(d, 2);
            },
        ),
        "Ticket Tortoise" => s(
            &["When this creature enters, if an opponent controls more lands than you, you create a Treasure token."],
            |d, t| on_if(d, Condition::OpponentControlsMoreLands, vec![], vec![make(t.treasure)]),
        ),
        "Stromkirk Noble" => s(
            &[
                "This creature can't be blocked by Humans.",
                "Whenever this creature deals combat damage to a player, put a +1/+1 counter on it.",
            ],
            |d, _| {
                d.not_blocked_by = Some("Human");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Twinblade Paladin" => s(
            &[
                "Whenever you gain life, put a +1/+1 counter on this creature.",
                "As long as you have 25 or more life, this creature has double strike.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
                static_if(d, StaticCondition::LifeAtLeast(25), Keywords::DOUBLE_STRIKE);
            },
        ),
        "Prayer of Binding" => s(
            &["When this enchantment enters, exile up to one target nonland permanent an opponent controls until this enchantment leaves the battlefield. You gain 2 life."],
            |d, _| on_up_to(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0), gain(2)]),
        ),
        "Deadly Riposte" => s(&["Deadly Riposte deals 3 damage to target tapped creature and you gain 2 life."], |d, _| {
            let tapped = Filter { tapped_only: true, ..CREATURE };
            spell(d, vec![tapped], vec![damage(3, Recipient::Target(0)), gain(2)]);
        }),
        "Moment of Craving" => s(&["Target creature gets -2/-2 until end of turn. You gain 2 life."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }, gain(2)]);
        }),
        "Kindled Fury" => s(&["Target creature gets +1/+0 and gains first strike until end of turn."], |d, _| {
            let strike = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE };
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, strike]);
        }),
        "Driver of the Dead" => s(
            &["When this creature dies, return target creature card with mana value 2 or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { max_mana_value: Some(2), ..graveyard_cards(true, Controller::You) };
                on(d, When::Dies, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Kargan Dragonrider" => s(&["As long as you control a Dragon, this creature has flying."], |d, _| {
            static_if(d, StaticCondition::LpPbControlSubtype("Dragon"), Keywords::FLYING);
        }),
        "Eusocial Engineering" => s(
            &["Landfall — Whenever a land you control enters, create a 2/2 colorless Robot artifact creature token.", "Warp {1}{G}"],
            |d, t| {
                let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_2_2_artifact"), n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![robot]);
                d.warp = ManaCost::parse("{1}{G}");
            },
        ),
        "Knight Luminary" => s(
            &["When this creature enters, create a 1/1 white Human Soldier creature token.", "Warp {1}{W}"],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 1 };
                on(d, When::Enters, vec![], vec![soldier]);
                d.warp = ManaCost::parse("{1}{W}");
            },
        ),
        _ => None,
    }
}

fn pa(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn pb(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

/// "Target creature or Vehicle" (as Agonasaur Rex).
const CREATURE_OR_VEHICLE: Filter = Filter {
    artifacts: true,
    grpc_creature_or_vehicle: true,
    ..CREATURE
};

fn make(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn crew(d: &mut CardDef, n: u8) {
    let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[i].crew = n;
}

/// Earthbend's granted return trigger (as Ba Sing Se).
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(d, When::Never, vec![], vec![pa(LpPaEffect::ReturnExtraTapped)]);
}

/// A trigger with up to all of its targets.
fn on_up_to(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: up_to(targets, effects),
    });
}

fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

fn typecycling(d: &mut CardDef, cost: &str, sub: &'static str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![search(SearchFor::Subtype(sub), SearchTo::Hand)],
    );
    d.activated[n].from_hand_discard = true;
}

fn static_if(d: &mut CardDef, condition: StaticCondition, keywords: Keywords) {
    static_on(d, Scope::This, false, keywords);
    d.statics.last_mut().expect("just added").condition = Some(condition);
}

pub const W3_S12_SCRIPTED: &[&str] = &[
    "Requiting Hex",
    "Sizzling Changeling",
    "Eclipsed Kithkin",
    "Silvergill Peddler",
    "Boggart Prankster",
    "Enraged Flamecaster",
    "Crossroads Watcher",
    "Chitinous Graspling",
    "Momo, Playful Pet",
    "Sokka's Haiku",
    "Fire Nation Engineer",
    "Twin Blades",
    "Professor Zei, Anthropologist",
    "Fire Nation Warship",
    "Glider Kids",
    "Callous Inspector",
    "Pirate Peddlers",
    "Fire Nation Raider",
    "Earth Rumble",
    "Earthbending Lesson",
    "Misty Palms Oasis",
    "Araña, Heart of the Spider",
    "Flash Thompson, Spider-Fan",
    "School Daze",
    "Ezekiel Sims, Spider-Totem",
    "Morbius the Living Vampire",
    "Daily Bugle Reporters",
    "Beetle, Legacy Criminal",
    "Common Crook",
    "Venom's Hunger",
    "Taxi Driver",
    "Hot Dog Cart",
    "Savage Mansion",
    "Seam Rip",
    "Gigastorm Titan",
    "Mm'menon, Uthros Exile",
    "Cloudsculpt Technician",
    "Sephiroth, Planet's Heir",
    "Ultima Weapon",
    "Cargo Ship",
    "Dark Knight's Greatsword",
    "Sidequest: Raise a Chocobo // Black Chocobo",
    "Ice Flan",
    "Shinra Reinforcements",
    "Airship Crash",
    "Gysahl Greens",
    "Lunatic Pandora",
    "Gongaga, Reactor Town",
    "Salvation Engine",
    "Voyager Glidecar",
    "Debris Beetle",
    "Detention Chariot",
    "Scrounging Skyray",
    "Wretched Doll",
    "Cloudspire Skycycle",
    "Lotusguard Disciple",
    "Spectral Interference",
    "Maximum Overdrive",
    "Hazard of the Dunes",
    "Veloheart Bike",
    "Ticket Tortoise",
    "Stromkirk Noble",
    "Twinblade Paladin",
    "Prayer of Binding",
    "Deadly Riposte",
    "Moment of Craving",
    "Kindled Fury",
    "Driver of the Dead",
    "Kargan Dragonrider",
    "Eusocial Engineering",
    "Knight Luminary",
];
