//! Cards push 2, lane L3: missing cards wanted by NL precons and league decks, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

/// A modal DFC's land back (as pg_lp_w's `mdfc_land`): tapped, or "you may pay 3 life".
fn mdfc_land(d: &mut CardDef, colors: &[Color], tapped: bool) {
    d.modal_back = true;
    let b = d.back.as_mut().expect("the land face");
    if tapped {
        b.enters_tapped = true;
    } else {
        b.shock_land = true;
        b.zones.shock_life = 3;
    }
    b.mana = Some(ManaSource::of(colors));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Goblin Chieftain" => s(&["Other Goblin creatures you control get +1/+1 and have haste."], |d, _| {
            lord(d, "Goblin");
            d.statics.last_mut().expect("the lord").keywords = Keywords::HASTE;
        }),
        // The shared 1/1 Goblin token, as Goblin Surprise.
        "Krenko's Command" => s(&["Create two 1/1 red Goblin creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 2 }]);
        }),
        // Storm as Grapeshot.
        "Empty the Warrens" => s(&["Create two 1/1 red Goblin creature tokens.", "Storm"], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 2 }]);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        "Slice in Twain" => s(&["Destroy target artifact or enchantment.", "Draw a card."], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), draw(1)]);
        }),
        "Cartouche of Knowledge" => s(
            &["Enchant creature you control", "When this Aura enters, draw a card.", "Enchanted creature gets +1/+1 and has flying."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![draw(1)]);
                attached(d, false, 1, 1, Keywords::FLYING);
            },
        ),
        "Mystic Retrieval" => s(
            &["Return target instant or sorcery card from your graveyard to your hand.", "Flashback {2}{R}"],
            |d, _| {
                d.flashback = ManaCost::parse("{2}{R}");
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Otherworldly Gaze" => s(&["Surveil 3.", "Flashback {1}{U}"], |d, _| {
            d.flashback = ManaCost::parse("{1}{U}");
            spell(d, vec![], vec![Effect::Surveil { n: 3 }]);
        }),
        // The 3/3 Beast is the shared Beast Within token.
        "Thragtusk" => s(
            &["When this creature enters, you gain 5 life.", "When this creature leaves the battlefield, create a 3/3 green Beast creature token."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("beast_3_3_green"), n: 1 }]);
            },
        ),
        "Meditation Pools" => s(
            &["This land enters tapped.", "{T}: Add {G} or {U}.", "{4}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Dictate of Karametra.
        "Mana Flare" => s(
            &["Whenever a player taps a land for mana, that player adds one mana of any type that land produced."],
            |d, _| d.mana_ext.all_lands_add_same = true,
        ),
        // Keywords only.
        "Simic Sky Swallower" | "Segovian Angel" => s(&[], |_, _| {}),
        "Kor Sanctifiers" => s(
            &["Kicker {W}", "When this creature enters, if it was kicked, destroy target artifact or enchantment."],
            |d, _| {
                d.kicker = ManaCost::parse("{W}");
                on_if(d, Condition::Kicked, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            },
        ),
        "Origin of Metalbending" => s(
            &[
                "Choose one —",
                "• Destroy target artifact or enchantment.",
                "• Put a +1/+1 counter on target creature you control. It gains indestructible until end of turn.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(
                            vec![YOUR_CREATURE],
                            vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }],
                        ),
                    ],
                )
            },
        ),
        "Flood Plain" => s(
            &["This land enters tapped.", "{T}, Sacrifice this land: Search your library for a Plains or Island card, put it onto the battlefield, then shuffle."],
            |d, _| {
                d.enters_tapped = true;
                let what = SearchFor::LandTypes { types: land_types(&["Plains", "Island"]), basic: false };
                let n = activated(d, "", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: false })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Witch Enchanter // Witch-Blessed Meadow" => s(
            &[
                "When this creature enters, destroy target artifact or enchantment an opponent controls.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {W}.",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..ARTIFACT_OR_ENCHANTMENT };
                on(d, When::Enters, vec![theirs], vec![Effect::Destroy(0)]);
                mdfc_land(d, &[Color::White], false);
            },
        ),
        "Tangled Florahedron // Tangled Vale" => s(
            &["{T}: Add {G}.", "Back: This land enters tapped.", "Back: {T}: Add {G}."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                mdfc_land(d, &[Color::Green], true);
            },
        ),
        "Kor Cartographer" => s(
            &["When this creature enters, you may search your library for a Plains card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let what = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false };
                may(d, When::Enters, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        // The second line as Blood Seeker.
        "Suture Priest" => s(
            &[
                "Whenever another creature you control enters, you may gain 1 life.",
                "Whenever a creature an opponent controls enters, you may have that player lose 1 life.",
            ],
            |d, _| {
                may(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                may(d, When::CreatureOpponentControlsEnters, vec![], vec![Effect::LoseLife { who: Who::OpponentThatPlayer, n: 1 }]);
            },
        ),
        // Every multiset of three modes is one mode (10), as Wretched Confluence.
        "Mystic Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Counter target spell unless its controller pays {3}.",
                "\u{2022} Return target creature to its owner's hand.",
                "\u{2022} Draw a card.",
            ],
            |d, _| {
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let mut targets: Vec<Filter> = Vec::new();
                            let mut effects = Vec::new();
                            for i in [a, b, c] {
                                let slot = targets.len() as u8;
                                let other = slot % 2 == 1;
                                match i {
                                    0 => {
                                        targets.push(Filter { other, ..SPELL });
                                        effects.push(Effect::CounterUnlessPays(slot, 3, 3));
                                    }
                                    1 => {
                                        targets.push(Filter { other, ..CREATURE });
                                        effects.push(Effect::Bounce(slot));
                                    }
                                    _ => effects.push(draw(1)),
                                }
                            }
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Elvenking's Harper" => s(&["{4}{U}: Target creature can't be blocked this turn."], |d, _| {
            activated(d, "{4}{U}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
        }),
        // Partner with as Sylvia Brightspear (you, in a two-player game); the rest as The Meathook
        // Massacre, with the shared Blood token.
        "Kamber, the Plunderer" => s(
            &[
                "Partner with Laurine, the Diversion",
                "Whenever a creature an opponent controls dies, you gain 1 life and create a Blood token.",
            ],
            |d, t| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Laurine, the Diversion"]), SearchTo::Hand)]);
                let effects = vec![Effect::GainLife { who: Who::You, n: 1 }, Effect::CreateToken { who: Who::You, def: t.blood, n: 1 }];
                on(d, When::OpponentCreatureDies, vec![], effects);
            },
        ),
        // The graveyard ability as Renew (without the ability word).
        "Daring Fiendbonder" => s(
            &[
                "This creature attacks each combat if able.",
                "{1}{B}, Exile this card from your graveyard: Put an indestructible counter on target creature. Activate only as a sorcery.",
            ],
            |d, _| {
                d.must_attack = true;
                renew(d, "{1}{B}", vec![CREATURE], vec![Effect::KeywordCounter { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        // As Nihil Spellbomb.
        "Panic Spellbomb" => s(
            &[
                "{T}, Sacrifice this artifact: Target creature can't block this turn.",
                "When this artifact is put into a graveyard from the battlefield, you may pay {R}. If you do, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
                d.activated[n].sacrifice_self = true;
                let pay = Effect::MayPay(ManaCost::parse("{R}").expect("a mana cost"));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![pay, draw(1)]);
            },
        ),
        // The Angel is d2's white 4/4 flier.
        "Moonsilver Spear" => s(
            &["Equipped creature has first strike.", "Whenever equipped creature attacks, create a 4/4 white Angel creature token with flying.", "Equip {4}"],
            |d, t| {
                attached(d, false, 0, 0, Keywords::FIRST_STRIKE);
                on(d, When::EquippedAttacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 }]);
                equip(d, "{4}");
            },
        ),
        "Outnumber" => s(&["Outnumber deals damage to target creature equal to the number of creatures you control."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::DamageEqualCreaturesYouControl(0)]);
        }),
        // As Firefist Adept.
        "Volley Veteran" => s(
            &["When this creature enters, it deals damage to target creature an opponent controls equal to the number of Goblins you control."],
            |d, _| {
                let e = Effect::LaneLpPa(LpPaEffect::DamageSlotPerSubtypeYouControl { slot: 0, sub: "Goblin" });
                on(d, When::Enters, vec![OPP_CREATURE], vec![e]);
            },
        ),
        // As the Devotees, with all five colors.
        "Three Tree Mascot" => s(&["Changeling", "{1}: Add one mana of any color. Activate only once each turn."], |d, _| {
            d.changeling = true;
            devotee(d, &Color::ALL);
        }),
        "Aqueous Form" => s(
            &["Enchant creature", "Enchanted creature can't be blocked.", "Whenever enchanted creature attacks, scry 1."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::UNBLOCKABLE);
                on(d, When::EnchantedAttacks, vec![], vec![Effect::Scry { n: 1 }]);
            },
        ),
        // As Eclipsed Elf.
        "Eclipsed Flamekin" => s(
            &["When this creature enters, look at the top four cards of your library. You may reveal an Elemental, Island, or Mountain card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Elemental", "Island", "Mountain"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Ingenious Smith" => s(
            &[
                "When this creature enters, look at the top four cards of your library. You may reveal an artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Whenever one or more artifacts you control enter, put a +1/+1 counter on this creature. This ability triggers only once each turn.",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::LpGuArtifact, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::Enters, vec![], vec![look]);
                on(d, When::OneOrMoreArtifactsYouControlEnter, vec![], vec![Effect::OnlyOnceEachTurn, Effect::CountersSelf { n: 1 }]);
            },
        ),
        // The scaled bonus as Staff of Titania.
        "Adaptive Omnitool" => s(
            &[
                "Equipped creature gets +1/+1 for each artifact you control.",
                "Whenever equipped creature attacks, look at the top six cards of your library. You may reveal an artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Equip {3}",
            ],
            |d, _| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: Some(Scale::PerArtifactYouControl),
                    scope: Scope::Attached,
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                let look = Effect::LookAtTop { n: 6, pick: Pick::LpGuArtifact, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::EquippedAttacks, vec![], vec![look]);
                equip(d, "{3}");
            },
        ),
        // The granted ability as Underworld Connections; cycling as Titanoth Rex.
        "Footfall Crater" => s(
            &["Enchant land", "Enchanted land has \"{T}: Target creature gains trample and haste until end of turn.\"", "Cycling {1}"],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                let grant = Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE.with(Keywords::HASTE) };
                let n = activated(d, "", false, vec![CREATURE], vec![grant]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            },
        ),
        // As Involuntary Employment, for any permanent; split second as Wipe Away.
        "Word of Seizing" => s(
            &["Split second", "Untap target permanent and gain control of it until end of turn. It gains haste until end of turn."],
            |d, _| {
                d.split_second = true;
                let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let effects = vec![Effect::UntapTarget(0), Effect::GainControlUntilEot(0), Effect::Grant { slot: 0, keywords: Keywords::HASTE }];
                spell(d, vec![any], effects);
            },
        ),
        // Energy as Chthonian Nightmare and Demon of Dark Schemes.
        "Solar Transformer" => s(
            &["This artifact enters tapped.", "When this artifact enters, you get {E}{E}{E} .", "{T}: Add {C}.", "{T}, Pay {E}: Add one mana of any color."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::Energy(3)]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].lppa_energy = 1;
            },
        ),
        // Charge counters are its own kind (as Chitterspitter's acorns).
        "Mace of the Valiant" => s(
            &[
                "Equipped creature gets +1/+1 for each charge counter on this Equipment and has vigilance.",
                "Whenever a creature you control enters, put a charge counter on this Equipment.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::VIGILANCE);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerKindCounter);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::KindCounterSelf(1)]);
                equip(d, "{3}");
            },
        ),
        // As Flare of Malice, with blue.
        "Flare of Denial" => s(
            &["You may sacrifice a nontoken blue creature rather than pay this spell's mana cost.", "Counter target spell."],
            |d, _| {
                d.mana_ext.alt_sacrifice_nontoken_color = Some(1);
                spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            },
        ),
        // "When you do" as Faebloom Trick's reflexive trigger.
        "Shire Shirriff" => s(
            &["When this creature enters, you may sacrifice a token. When you do, exile target creature an opponent controls until this creature leaves the battlefield."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeToken, Effect::Reflexive(1)]);
                on(d, When::Never, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Qasali Slingers" => s(
            &["Whenever this creature or another Cat you control enters, you may destroy target artifact or enchantment."],
            |d, _| {
                may(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                may(d, When::AnotherYouControlEntersWithSubtype("Cat"), vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            },
        ),
        // The bite as Quarrel, after the pump.
        "Rabid Gnaw" => s(
            &["Target creature you control gets +1/+0 until end of turn. Then it deals damage equal to its power to target creature you don't control."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        // Morph as Grim Haruspex; the retarget as Misdirection's `ChangeTargets` (which also finds an
        // ability on the stack, `Game::targeted_item`).
        "Willbender" => s(
            &["Morph {1}{U}", "When this creature is turned face up, change the target of target spell or ability with a single target."],
            |d, _| {
                d.morph = ManaCost::parse("{1}{U}");
                let item = Filter { abilities: true, single_target: true, ..SPELL };
                on(d, When::TurnedFaceUp, vec![item], vec![Effect::ChangeTargets(0)]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts (one name per line).
pub const W2_L3_SCRIPTED: &[&str] = &[
    "Goblin Chieftain",
    "Krenko's Command",
    "Empty the Warrens",
    "Slice in Twain",
    "Cartouche of Knowledge",
    "Mystic Retrieval",
    "Otherworldly Gaze",
    "Thragtusk",
    "Meditation Pools",
    "Mana Flare",
    "Simic Sky Swallower",
    "Segovian Angel",
    "Kor Sanctifiers",
    "Origin of Metalbending",
    "Flood Plain",
    "Witch Enchanter // Witch-Blessed Meadow",
    "Tangled Florahedron // Tangled Vale",
    "Kor Cartographer",
    "Suture Priest",
    "Mystic Confluence",
    "Elvenking's Harper",
    "Kamber, the Plunderer",
    "Daring Fiendbonder",
    "Panic Spellbomb",
    "Moonsilver Spear",
    "Outnumber",
    "Volley Veteran",
    "Three Tree Mascot",
    "Aqueous Form",
    "Eclipsed Flamekin",
    "Ingenious Smith",
    "Adaptive Omnitool",
    "Footfall Crater",
    "Word of Seizing",
    "Solar Transformer",
    "Mace of the Valiant",
    "Flare of Denial",
    "Shire Shirriff",
    "Qasali Slingers",
    "Rabid Gnaw",
    "Willbender",
];
