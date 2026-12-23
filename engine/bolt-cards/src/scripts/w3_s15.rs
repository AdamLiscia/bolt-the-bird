//! Cards push 3, Standard lane S15: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s15.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        "Birnin Zana Plaza" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {W}."], |d, _| {
            gain_land(d, Color::Green, Color::White)
        }),
        // The emblem as Ancient Silver Dragon's "for the rest of the game".
        "Wisdom of Ages" => s(
            &[
                "Return all instant and sorcery cards from your graveyard to your hand. You have no maximum hand size for the rest of the game.",
                "Exile Wisdom of Ages.",
            ],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::ReturnAllInstantsAndSorceriesToHand,
                        Effect::Emblem(EmblemKind::NoMaxHandSize),
                        Effect::ExileSourceSpell,
                    ],
                );
            },
        ),
        // "Up to X" as Kozilek's Command's cards: 12 slots, so X past 12 (27 mana) returns 12.
        "Divergent Equation" => s(
            &[
                "Return up to X target instant and/or sorcery cards from your graveyard to your hand.",
                "Exile Divergent Equation.",
            ],
            |d, _| {
                const UP_TO: u8 = 12;
                let card = Filter { up_to_x: true, instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let mut effects: Vec<Effect> = (0..UP_TO).map(Effect::Bounce).collect();
                effects.push(Effect::ExileSourceSpell);
                d.spell = Some(up_to(vec![card; UP_TO as usize], effects));
            },
        ),
        "Charging Strifeknight" => s(&["{T}, Discard a card: Draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![draw(1)]);
            d.activated[n].discard_any_card = true;
        }),
        "Essenceknit Scholar" => s(
            &[
                "When this creature enters, create a 1/1 black and green Pest creature token with \"Whenever this token attacks, you gain 1 life.\"",
                "At the beginning of your end step, if a creature died under your control this turn, draw a card.",
            ],
            |d, t| {
                let pest = t.grown("pest_bg_attack_life");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: pest, n: 1 }]);
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::CreatureDiedUnderYourControlThisTurn,
                    vec![],
                    vec![draw(1)],
                );
            },
        ),
        "Silverquill Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Put two +1/+1 counters on target creature.",
                "\u{2022} Exile target creature with power 2 or less.",
                "\u{2022} Each opponent loses 3 life and you gain 3 life.",
            ],
            |d, _| {
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
                        Ability::new(vec![small], vec![Effect::Exile(0)]),
                        Ability::new(
                            vec![],
                            vec![
                                Effect::LoseLife { who: Who::EachOpponent, n: 3 },
                                Effect::GainLife { who: Who::You, n: 3 },
                            ],
                        ),
                    ],
                );
            },
        ),
        // ---- batch 2 ----
        // Two "target" words, so one creature may be both.
        "Vibrant Outburst" => s(
            &["Vibrant Outburst deals 3 damage to any target. Tap up to one target creature."],
            |d, _| {
                let effects = vec![damage(3, Recipient::Target(0)), Effect::Tap(1)];
                let mut a = Ability::new(vec![Filter::ANY, CREATURE], effects);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Stone Docent" => s(
            &["{W}, Exile this card from your graveyard: You gain 2 life. Surveil 1. Activate only as a sorcery."],
            |d, _| {
                let effects = vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::Surveil { n: 1 }];
                renew(d, "{W}", vec![], effects);
            },
        ),
        "Armaggon, Future Shark" => s(&["When Armaggon enters, destroy up to three target creatures."], |d, _| {
            d.mana_ext.w4c_bugs18.leaves_at_once = true;
            let ability = up_to(vec![CREATURE; 3], (0..3).map(Effect::Destroy).collect());
            d.triggers.push(Trigger { when: When::Enters, ability });
        }),
        "Improvised Arsenal" => s(
            &[
                "Equipped creature gets +1/+0 for each artifact you control.",
                "{4}{R}: Create a token that's a copy of this Equipment.",
                "Equip {R}",
            ],
            |d, _| {
                attached(d, false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerArtifactYouControl);
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                activated(d, "{4}{R}", false, vec![], vec![copy]);
                equip(d, "{R}");
            },
        ),
        "Featherbrained Filcher" => s(&["When this creature leaves the battlefield, create a Food token."], |d, t| {
            on(d, When::LeavesBattlefield, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
        }),
        "Donatello, Way with Machines" => s(
            &["Whenever an artifact you control enters, put a +1/+1 counter on Donatello."],
            |d, _| on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        // ---- batch 3 ----
        "Hard-Won Jitte" => s(&["Equipped creature has double strike.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
            equip(d, "{2}");
        }),
        "Action News Crew" => s(
            &["Channel \u{2014} {6}, Discard this card: Put a +1/+1 counter on each creature you control. Draw a card."],
            |d, _| {
                let n = activated(d, "{6}", false, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }, draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Utrom Scientists" => s(
            &["When this creature enters, tap up to one target creature and put a stun counter on it."],
            |d, _| {
                let ability = up_to(vec![CREATURE], vec![Effect::TapAndStun(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Null Group Biological Assets" => s(
            &[
                "During your turn, this creature has first strike.",
                "Whenever this creature attacks, you may discard a card. If you do, draw a card.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                on(d, When::Attacks, vec![], vec![Effect::MayDiscardToDraw]);
            },
        ),
        // The mana ability as Chromatic Star's.
        "Omni-Cheese Pizza" => s(
            &[
                "When this artifact enters, draw a card.",
                "{1}, {T}, Sacrifice this artifact: Add one mana of any color.",
                "{2}, {T}, Sacrifice this artifact: You gain 3 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let n = activated(d, "{1}", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- batch 7 ----
        "Forecasting Fortune Teller" => s(&["When this creature enters, create a Clue token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.clue, n: 1 }]);
        }),
        "Rowdy Snowballers" => s(
            &["When this creature enters, tap target creature an opponent controls and put a stun counter on it."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]),
        ),
        "Boar-q-pine" => s(&["Whenever you cast a noncreature spell, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // Landcycling as Angel of the Ruins'.
        "Mongoose Lizard" => s(
            &["When this creature enters, it deals 1 damage to any target.", "Mountaincycling {2}"],
            |d, _| {
                on(d, When::Enters, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(mountain, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Pillar Launch" => s(&["Target creature gets +2/+2 and gains reach until end of turn. Untap it."], |d, _| {
            let effects = vec![
                Effect::Pump { slot: 0, power: 2, toughness: 2 },
                Effect::Grant { slot: 0, keywords: Keywords::REACH },
                Effect::UntapTarget(0),
            ];
            spell(d, vec![CREATURE], effects);
        }),
        "Kyoshi Battle Fan" => s(
            &[
                "When this Equipment enters, create a 1/1 white Ally creature token, then attach this Equipment to it.",
                "Equipped creature gets +1/+0.",
                "Equip {2}",
            ],
            |d, t| {
                let ally = Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 };
                on(d, When::Enters, vec![], vec![ally, Effect::AttachToCreated]);
                attached(d, false, 1, 0, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        // ---- batch 4 ----
        // The target as Strionic Resonator's.
        "Kirol, Attentive First-Year" => s(
            &["Tap two untapped creatures you control: Copy target triggered ability you control. You may choose new targets for the copy. Activate only once each turn."],
            |d, _| {
                let ability = Filter {
                    spells: false,
                    abilities: true,
                    lppc_ability_you_control: true,
                    lppc_triggered_only: true,
                    ..SPELL
                };
                let n = activated(d, "", false, vec![ability], vec![Effect::CopyTargetAbilityYouControl(0)]);
                let a = &mut d.activated[n];
                a.tap_named_permanent = Some(YOUR_CREATURE);
                a.tap_named_count = 2;
                a.tap_named_includes_source = true;
                a.once_each_turn = true;
            },
        ),
        "Evershrike's Gift" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+0 and has flying.",
                "{1}{W}, Blight 2: Return this card from your graveyard to your hand. Activate only as a sorcery.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                attached(d, false, 1, 0, Keywords::FLYING);
                let n = activated(d, "{1}{W}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].blight = 2;
                d.activated[n].sorcery = true;
            },
        ),
        "Wanderbrine Trapper" => s(
            &["{1}, {T}, Tap another untapped creature you control: Tap target creature an opponent controls."],
            |d, _| {
                let n = activated(d, "{1}", true, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            },
        ),
        // Power 0 printed, +1 per color (as Filigree Attendant's).
        "Squawkroaster" => s(
            &["Vivid \u{2014} Squawkroaster's power is equal to the number of colors among permanents you control."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.scale = Some(Scale::PerColorAmongYourPermanents);
            },
        ),
        "Gallant Fowlknight" => s(
            &["When this creature enters, creatures you control get +1/+0 until end of turn. Kithkin creatures you control also gain first strike until end of turn."],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![],
                    vec![
                        Effect::PumpAll { who: Who::You, power: 1, toughness: 0 },
                        Effect::GrantSubtypeYouControlEot { sub: "Kithkin", keywords: Keywords::FIRST_STRIKE },
                    ],
                );
            },
        ),
        // ---- batch 5 ----
        "Tributary Vaulter" => s(
            &["Whenever this creature becomes tapped, another target Merfolk you control gets +2/+0 until end of turn."],
            |d, _| {
                let merfolk = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    other: true,
                    subtype: Some("Merfolk"),
                    controller: Controller::You,
                    ..Filter::ANY
                };
                on(d, When::BecomesTapped, vec![merfolk], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]);
            },
        ),
        "Wanderwine Distracter" => s(
            &["Whenever this creature becomes tapped, target creature an opponent controls gets -3/-0 until end of turn."],
            |d, _| {
                on(d, When::BecomesTapped, vec![OPP_CREATURE], vec![Effect::Pump { slot: 0, power: -3, toughness: 0 }]);
            },
        ),
        // The delayed trigger as End-Blaze Epiphany's.
        "Scarblade's Malice" => s(
            &["Target creature you control gains deathtouch and lifelink until end of turn. When that creature dies this turn, create a 2/2 black and green Elf creature token."],
            |d, t| {
                let n = d.triggers.len();
                spell(
                    d,
                    vec![YOUR_CREATURE],
                    vec![
                        Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH.with(Keywords::LIFELINK) },
                        Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: n },
                    ],
                );
                on(d, When::Never, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_black_green, n: 1 }]);
            },
        ),
        "Flamekin Gildweaver" => s(&["When this creature enters, create a Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        "Mistmeadow Council" => s(
            &["This spell costs {1} less to cast if you control a Kithkin.", "When this creature enters, draw a card."],
            |d, _| {
                d.reduction = Some(Reduction::IfYouControl("Kithkin".into(), 1));
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "Gangly Stompling" => s(&["Changeling"], |d, _| d.changeling = true),
        "United Front" => s(
            &["Create X 1/1 white Ally creature tokens, then put a +1/+1 counter on each creature you control."],
            |d, t| {
                let ally = Effect::CreateTokensX { def: t.grown("ally_1_1_white") };
                spell(d, vec![], vec![ally, Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        // ---- batch 6 ----
        "Fancy Footwork" => s(
            &["Untap one or two target creatures. They each get +2/+2 until end of turn."],
            |d, _| {
                let mut effects = vec![Effect::UntapTarget(0), Effect::UntapTarget(1)];
                effects.extend((0..2).map(|slot| Effect::Pump { slot, power: 2, toughness: 2 }));
                let mut a = Ability::new(vec![CREATURE; 2], effects);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        // Already tapped by then, so TapAndStun only adds the counter.
        "Vengeful Villagers" => s(
            &["Whenever this creature attacks, choose target creature an opponent controls. Tap it, then you may sacrifice an artifact or creature. If you do, put a stun counter on the chosen creature."],
            |d, _| {
                on(
                    d,
                    When::Attacks,
                    vec![OPP_CREATURE],
                    vec![Effect::Tap(0), Effect::MaySacrificeArtifactOrCreature, Effect::TapAndStun(0)],
                );
            },
        ),
        "Waterbending Scroll" => s(
            &["{6}, {T}: Draw a card. This ability costs {1} less to activate for each Island you control."],
            |d, _| {
                let n = activated(d, "{6}", true, vec![], vec![draw(1)]);
                d.activated[n].lppb_less_per_subtype = Some("Island");
            },
        ),
        "Zuko's Conviction" => s(
            &[
                "Kicker {4}",
                "Return target creature card from your graveyard to your hand. If this spell was kicked, instead put that card onto the battlefield tapped.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{4}");
                let card = graveyard_cards(true, Controller::You);
                spell(d, vec![card], vec![Effect::Bounce(0)]);
                d.kicked_spell = Some(Ability::new(vec![card], vec![Effect::ReanimateTapped(0)]));
            },
        ),
        "Zuko's Exile" => s(
            &["Exile target artifact, creature, or enchantment. Its controller creates a Clue token."],
            |d, t| {
                let clue = Effect::CreateToken { who: Who::ControllerOf(0), def: t.clue, n: 1 };
                spell(d, vec![ART_ENCH], vec![Effect::Exile(0), clue]);
            },
        ),
        // ---- batch 8 ----
        // The paid mana as Hidden Grotto's.
        "Rumble Arena" => s(
            &["When this land enters, scry 1.", "{T}: Add {C}.", "{1}, {T}: Add one mana of any color."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
            },
        ),
        // The new form as Oko's Elk.
        "Lizard, Connors's Curse" => s(
            &["Lizard Formula \u{2014} When Lizard, Connors's Curse enters, up to one other target creature loses all abilities and becomes a green Lizard creature with base power and toughness 4/4."],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let green = [false, false, false, false, true];
                let form = Effect::LaneLpPa(LpPaEffect::BecomeCreatureForm { slot: 0, subtype: "Lizard", pt: (4, 4), colors: green });
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![form]) });
            },
        ),
        "Sudden Strike" => s(&["Destroy target attacking or blocking creature."], |d, _| {
            spell(d, vec![Filter { lpo_attacking_or_blocking: true, ..CREATURE }], vec![Effect::Destroy(0)]);
        }),
        // Mayhem as Chameleon, Master of Disguise's.
        "Raging Goblinoids" => s(&["Mayhem {2}{R}"], |d, _| {
            d.lp_pb.mayhem = ManaCost::parse("{2}{R}");
        }),
        // As The Cabbage Merchant's; it may tap itself.
        "Supportive Parents" => s(&["Tap two untapped creatures you control: Add one mana of any color."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
            let a = &mut d.activated[n];
            a.tap_named_permanent = Some(YOUR_CREATURE);
            a.tap_named_count = 2;
            a.tap_named_includes_source = true;
        }),
        // ---- batch 9: typed lords ----
        // Behold and exile as Champions of the Perfect's.
        "Champion of the Clachan" => s(
            &[
                "As an additional cost to cast this spell, behold a Kithkin and exile it.",
                "Other Kithkin you control get +1/+1.",
                "When this creature leaves the battlefield, return the exiled card to its owner's hand.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaBeholdAndExile("Kithkin"));
                lord(d, "Kithkin");
                on(d, When::LeavesBattlefield, vec![], vec![Effect::LaneLpPa(LpPaEffect::ReturnBeheldCardToHand)]);
            },
        ),
        "Boldwyr Aggressor" => s(&["Other Giants you control have double strike."], |d, _| {
            static_on(d, Scope::OtherYourSubtype("Giant"), false, Keywords::DOUBLE_STRIKE);
        }),
        _ => None,
    }
}

pub const W3_S15_SCRIPTED: &[&str] = &[
    "Birnin Zana Plaza",
    "Wisdom of Ages",
    "Divergent Equation",
    "Charging Strifeknight",
    "Essenceknit Scholar",
    "Silverquill Charm",
    "Vibrant Outburst",
    "Stone Docent",
    "Armaggon, Future Shark",
    "Improvised Arsenal",
    "Featherbrained Filcher",
    "Donatello, Way with Machines",
    "Hard-Won Jitte",
    "Action News Crew",
    "Utrom Scientists",
    "Null Group Biological Assets",
    "Omni-Cheese Pizza",
    "Forecasting Fortune Teller",
    "Rowdy Snowballers",
    "Boar-q-pine",
    "Mongoose Lizard",
    "Pillar Launch",
    "Kyoshi Battle Fan",
    "Kirol, Attentive First-Year",
    "Evershrike's Gift",
    "Wanderbrine Trapper",
    "Squawkroaster",
    "Gallant Fowlknight",
    "Tributary Vaulter",
    "Wanderwine Distracter",
    "Scarblade's Malice",
    "Flamekin Gildweaver",
    "Mistmeadow Council",
    "Gangly Stompling",
    "United Front",
    "Fancy Footwork",
    "Vengeful Villagers",
    "Waterbending Scroll",
    "Zuko's Conviction",
    "Zuko's Exile",
    "Rumble Arena",
    "Lizard, Connors's Curse",
    "Sudden Strike",
    "Raging Goblinoids",
    "Supportive Parents",
    "Champion of the Clachan",
    "Boldwyr Aggressor",
];
