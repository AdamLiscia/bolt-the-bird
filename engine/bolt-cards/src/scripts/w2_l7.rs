//! Cards push 2, lane L7: missing cards of NL precons and league decks, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l7.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPcEffect;

fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Beetleback Chief's Goblin.
        "Goblin Instigator" => s(&["When this creature enters, create a 1/1 red Goblin creature token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 1 }]);
        }),
        // As Fanatical Firebrand, without the tap.
        "Mogg Fanatic" => s(&["Sacrifice this creature: It deals 1 damage to any target."], |d, _| {
            let n = activated(d, "", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Windswept Heath without the life, entering tapped.
        "Grasslands" => s(
            &[
                "This land enters tapped.",
                "{T}, Sacrifice this land: Search your library for a Forest or Plains card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let what = SearchFor::LandTypes { types: land_types(&["Forest", "Plains"]), basic: false };
                let n = activated(d, "", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: false })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The cycle trigger as Decree of Pain's; searching may find nothing, which covers "you may".
        "Krosan Tusker" => s(
            &[
                "Cycling {2}{G}",
                "When you cycle this card, you may search your library for a basic land card, reveal that card, put it into your hand, then shuffle.",
            ],
            |d, _| {
                cycling(d, "{2}{G}");
                on(d, When::YouCycleThis, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            },
        ),
        // The lord as Cemetery Reaper's; the trigger as Plague Belcher's, at a target opponent.
        "Diregraf Captain" => s(
            &[
                "Other Zombie creatures you control get +1/+1.",
                "Whenever another Zombie you control dies, target opponent loses 1 life.",
            ],
            |d, _| {
                lord(d, "Zombie");
                d.lp_pb.another_dies_subtypes = Some(&["Zombie"]);
                on(d, When::LpPbAnotherSubtypeDies, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }]);
            },
        ),
        // As The Mycosynth Gardens' two mana abilities.
        "Prismatic Lens" => s(&["{T}: Add {C}.", "{1}, {T}: Add one mana of any color."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let any = ManaSource::of(&Color::ALL);
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
        }),
        // As Evincar's Justice.
        "Magma Giant" => s(&["When this creature enters, it deals 2 damage to each creature and each player."], |d, _| {
            d.mana_ext.w4c_bugs4.damage_at_once = true;
            on(
                d,
                When::Enters,
                vec![],
                vec![damage(2, Recipient::EachCreature { without_flying: false }), damage(2, Recipient::EachPlayer)],
            );
        }),
        "Hammerfist Giant" => s(
            &["{T}: This creature deals 4 damage to each creature without flying and each player."],
            |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
                activated(
                    d,
                    "",
                    true,
                    vec![],
                    vec![damage(4, Recipient::EachCreature { without_flying: true }), damage(4, Recipient::EachPlayer)],
                );
            },
        ),
        // As Snuff Out's kill, then a draw.
        "Annihilate" => s(&["Destroy target nonblack creature. It can't be regenerated.", "Draw a card."], |d, _| {
            spell(d, vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::DestroyNoRegen(0), draw(1)]);
        }),
        // As Iroas's menace.
        "Goblin War Drums" => s(&["Creatures you control have menace."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::MENACE);
        }),
        "Changeling Outcast" => s(&["Changeling", "This creature can't block and can't be blocked."], |d, _| {
            d.changeling = true;
            static_on(d, Scope::This, false, Keywords::CANT_BLOCK.with(Keywords::UNBLOCKABLE));
        }),
        "Torch Courier" => s(&["Sacrifice this creature: Another target creature gains haste until end of turn."], |d, _| {
            let another = Filter { other: true, ..CREATURE };
            let n = activated(d, "", false, vec![another], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            d.activated[n].sacrifice_self = true;
        }),
        // Affinity as Emry's, counting Islands.
        "Spire Golem" => s(&["Affinity for Islands"], |d, _| {
            d.reduction = Some(Reduction::PerYouControl("Island"));
        }),
        "Baloth Woodcrasher" => s(
            &["Landfall — Whenever a land you control enters, this creature gets +4/+4 and gains trample until end of turn."],
            |d, _| {
                on(
                    d,
                    When::LandYouControlEnters,
                    vec![],
                    vec![Effect::PumpSelf { power: 4, toughness: 4 }, Effect::GrantSelf { keywords: Keywords::TRAMPLE }],
                );
            },
        ),
        // Buyback as Evincar's Justice; storm as Chatterstorm's.
        "Haze of Rage" => s(&["Buyback {2}", "Creatures you control get +1/+0 until end of turn.", "Storm"], |d, _| {
            d.kicker = ManaCost::parse("{2}");
            d.zones.buyback_mana = true;
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        // Rebound as World at War's.
        "Distortion Strike" => s(
            &["Target creature gets +1/+0 until end of turn and can't be blocked this turn.", "Rebound"],
            |d, _| {
                spell(
                    d,
                    vec![CREATURE],
                    vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }, Effect::Rebound],
                );
            },
        ),
        // As Ashaya's power and toughness.
        "Mirkwood Pathmaker" => s(
            &["Mirkwood Pathmaker's power and toughness are each equal to the number of lands you control."],
            |d, _| d.pt_lands = true,
        ),
        "Guardian of the Halls" => s(&["{5}{G}{G}: Put three +1/+1 counters on this creature."], |d, _| {
            activated(d, "{5}{G}{G}", false, vec![], vec![Effect::CountersSelf { n: 3 }]);
        }),
        // The modal trigger as Primaris Eliminator's (nl_na).
        "Shambling Ghast" => s(
            &[
                "When this creature dies, choose one \u{2014}",
                "\u{2022} Target creature an opponent controls gets -1/-1 until end of turn.",
                "\u{2022} Create a Treasure token.",
            ],
            |d, t| {
                on_modal(
                    d,
                    When::Dies,
                    None,
                    vec![
                        Ability::new(vec![OPP_CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]),
                    ],
                );
            },
        ),
        // As Composite Golem's sacrifice for mana, with {1}{R} in the cost.
        "Vessel of Volatility" => s(&["{1}{R}, Sacrifice this enchantment: Add {R}{R}{R}{R}."], |d, _| {
            let n = activated(d, "{1}{R}", false, vec![], vec![Effect::AddMana { color: Color::Red, n: 4 }]);
            d.activated[n].sacrifice_self = true;
        }),
        // The tap-all as pg_p3_misc's third mode (LpPc).
        "Dawnglare Invoker" => s(&["{8}: Tap all creatures target player controls."], |d, _| {
            let tap = Effect::LaneLpPc(LpPcEffect::TapAllCreaturesTargetPlayerControls(0));
            activated(d, "{8}", false, vec![Filter::PLAYER], vec![tap]);
        }),
        // The loot as pg_grow_r9_pb's (`may` draw, then discard).
        "Daring Saboteur" => s(
            &[
                "{2}{U}: This creature can't be blocked this turn.",
                "Whenever this creature deals combat damage to a player, you may draw a card. If you do, discard a card.",
            ],
            |d, _| {
                activated(d, "{2}{U}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), Effect::Discard { who: Who::You, n: 1 }]);
            },
        ),
        // The protection as Mother of Runes' self-version (pg_d3, `None` = this creature).
        "Jareth, Leonine Titan" => s(
            &["Whenever Jareth blocks, it gets +7/+7 until end of turn.", "{W}: Jareth gains protection from the color of your choice until end of turn."],
            |d, _| {
                on(d, When::Blocks, vec![], vec![Effect::PumpSelf { power: 7, toughness: 7 }]);
                activated(d, "{W}", false, vec![], vec![Effect::ProtectionChosenColorEot(None)]);
            },
        ),
        // Devotion as Iroas's (W, U, B, R, G).
        "Thassa, God of the Sea" => s(
            &[
                "As long as your devotion to blue is less than five, Thassa isn't a creature.",
                "At the beginning of your upkeep, scry 1.",
                "{1}{U}: Target creature you control can't be blocked this turn.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([false, true, false, false, false], 5));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Scry { n: 1 }]);
                activated(d, "{1}{U}", false, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // As Master of Etherium's power and toughness, with Emry's affinity.
        "Broodstar" => s(
            &["Affinity for artifacts", "Broodstar's power and toughness are each equal to the number of artifacts you control."],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                static_on(d, Scope::This, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness, s.scale) = (1, 1, Some(Scale::PerArtifactYouControl));
            },
        ),
        // Flying on your turn as Cid's.
        "Sun-Spider, Nimble Webber" => s(
            &[
                "During your turn, Sun-Spider has flying.",
                "When Sun-Spider enters, search your library for an Aura or Equipment card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FLYING);
                on(d, When::Enters, vec![], vec![search(SearchFor::AuraOrEquipment, SearchTo::Hand)]);
            },
        ),
        // Second shift. As Ifnir Deadlands, with Spire of Industry's life-cost colour.
        "Hashep Oasis" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add {G}.",
                "{1}{G}{G}, {T}, Sacrifice a Desert: Target creature gets +3/+3 until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::Green]) });
                d.mana_ext.colored_life_cost = true;
                let n = activated(d, "{1}{G}{G}", true, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }]);
                d.activated[n].sacrifice_subtype = Some("Desert");
                d.activated[n].sorcery = true;
            },
        ),
        // Mirkwood Pathmaker's power and toughness; the Adventure as Foulmire Knight's (week_wa).
        "Beanstalk Giant // Fertile Footsteps" => s(
            &[
                "Beanstalk Giant's power and toughness are each equal to the number of lands you control.",
                "Omen: Search your library for a basic land card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.pt_lands = true;
                omen(d, Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: false })]));
                d.adventure = true;
            },
        ),
        // Myriad as Goldlust Triad's; the draw as Daring Saboteur's `may`.
        "Broodbirth Viper" => s(
            &["Myriad", "Whenever this creature deals combat damage to a player, you may draw a card."],
            |d, _| {
                d.mana_ext.myriad = 1;
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // Cascade as Maelstrom Colossus's; "any number of targets" as Morningtide's Light (cap 12).
        "Sweet-Gum Recluse" => s(
            &["Cascade", "When this creature enters, put three +1/+1 counters on each of any number of target creatures that entered this turn."],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
                const UP_TO: u8 = 12;
                let new = Filter { entered_this_turn: true, ..CREATURE };
                let effects = (0..UP_TO).map(|k| Effect::Counters { slot: k, n: 3 }).collect();
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![new; UP_TO as usize], effects) });
            },
        ),
        // Partner with as Ukkima's; the counter as Sphere Grid's.
        "Cazur, Ruthless Stalker" => s(
            &[
                "Partner with Ukkima, Stalking Shadow",
                "Whenever a creature you control deals combat damage to a player, put a +1/+1 counter on that creature.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Ukkima, Stalking Shadow"]), SearchTo::Hand)]);
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                on(d, When::YourCreatureDealsCombatDamageToPlayerIt, vec![it], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // The Aura as Angelic Gift; "can't block this turn" as Sower of Chaos's.
        "War Squeak" => s(
            &[
                "Enchant creature",
                "When this Aura enters, target creature an opponent controls can't block this turn.",
                "Enchanted creature gets +1/+1 and has haste.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
                attached(d, false, 1, 1, Keywords::HASTE);
            },
        ),
        // The pump as Lathliss's; the mana as Chandra, Flameshaper's.
        "Chandra, Novice Pyromancer" => s(
            &[
                "+1: Elementals you control get +2/+0 until end of turn.",
                "\u{2212}1: Add {R}{R}.",
                "\u{2212}2: Chandra deals 2 damage to any target.",
            ],
            |d, _| {
                loyalty(d, 1, Ability::new(vec![], vec![Effect::PumpYourSubtypeEot { sub: "Elemental", power: 2, toughness: 0 }]));
                loyalty(d, -1, Ability::new(vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]));
                loyalty(d, -2, Ability::new(vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]));
            },
        ),
        // Damia's "draw cards equal to the difference" (draws nothing at ten or more).
        "The Ten Rings" => s(
            &[
                "Your maximum hand size is ten.",
                "At the beginning of your end step, if you have fewer than ten cards in hand, draw cards equal to the difference.",
            ],
            |d, _| {
                d.max_hand_size = 10;
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::DrawUpToHandSize(10)]);
            },
        ),
        "Growing Ranks" => s(&["At the beginning of your upkeep, populate."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Populate]);
        }),
        // Expend as Teapot Slinger's.
        "Roughshod Duo" => s(
            &["Whenever you expend 4, target creature you control gets +1/+1 and gains trample until end of turn."],
            |d, _| {
                let grow = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
                on(d, When::Expend(4), vec![YOUR_CREATURE], grow);
            },
        ),
        // The Saga as Roar of Endless Song's; the Halflings as Honden-style tokens per Food.
        "Of Herbs and Stewed Rabbit" => s(
            &[
                "I \u{2014} Put a +1/+1 counter on up to one target creature. Create a Food token.",
                "II \u{2014} Draw a card. Create a Food token.",
                "III \u{2014} Create a 1/1 white Halfling creature token for each Food you control.",
            ],
            |d, t| {
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                chapter(d, 1, up_to(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, food]));
                chapter(d, 2, Ability::new(vec![], vec![draw(1), food]));
                chapter(d, 3, Ability::new(vec![], vec![Effect::CreateTokensPerYouControl { def: t.halfling, sub: "Food" }]));
            },
        ),
        // "That creature" as the Dragon trigger of pg_d3 (`AnotherYouControlEntersWithAnySubtype`).
        "Wartime Protestors" => s(
            &["Whenever another Ally you control enters, put a +1/+1 counter on that creature and it gains haste until end of turn."],
            |d, _| {
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::HASTE }];
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Ally"]), vec![it], grow);
            },
        ),
        _ => None,
    }
}

pub const W2_L7_SCRIPTED: &[&str] = &[
    "Goblin Instigator",
    "Mogg Fanatic",
    "Grasslands",
    "Krosan Tusker",
    "Diregraf Captain",
    "Prismatic Lens",
    "Magma Giant",
    "Hammerfist Giant",
    "Annihilate",
    "Goblin War Drums",
    "Changeling Outcast",
    "Torch Courier",
    "Spire Golem",
    "Baloth Woodcrasher",
    "Haze of Rage",
    "Distortion Strike",
    "Mirkwood Pathmaker",
    "Guardian of the Halls",
    "Shambling Ghast",
    "Vessel of Volatility",
    "Dawnglare Invoker",
    "Daring Saboteur",
    "Jareth, Leonine Titan",
    "Thassa, God of the Sea",
    "Broodstar",
    "Sun-Spider, Nimble Webber",
    "Hashep Oasis",
    "Beanstalk Giant // Fertile Footsteps",
    "Broodbirth Viper",
    "Sweet-Gum Recluse",
    "Cazur, Ruthless Stalker",
    "War Squeak",
    "Chandra, Novice Pyromancer",
    "The Ten Rings",
    "Growing Ranks",
    "Roughshod Duo",
    "Of Herbs and Stewed Rabbit",
    "Wartime Protestors",
];
