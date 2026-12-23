//! NL Commander precons, lane RB: the unsupported cards of Eternal Bargain (c13), Evasive Maneuvers
//! (c13), Plunder the Graves (c15), Limit Break (fic), Revival Trance (fic) and Everyone's Invited!
//! (sld), card-only (no engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/pre_rb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, W3cBCond, W3cBEffect};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Changelings ----
        "Impostor of the Sixth Pride" => s(&["Changeling"], |d, _| d.changeling = true),
        "Universal Automaton" => s(&["Changeling"], |d, _| d.changeling = true),
        "Skeletal Changeling" => s(&["Changeling", "{1}{B}: Regenerate this creature."], |d, _| {
            d.changeling = true;
            activated(d, "{1}{B}", false, vec![], vec![Effect::RegenerateSelf]);
        }),
        "Guardian Gladewalker" => s(
            &[
                "Changeling",
                "When this creature enters, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                d.changeling = true;
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // ---- Creatures ----
        "Kongming, \"Sleeping Dragon\"" => s(&["Other creatures you control get +1/+1."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (1, 1);
        }),
        "Pilgrim's Eye" => s(
            &["When this creature enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
        ),
        "Thornwind Faeries" => s(&["{T}: This creature deals 1 damage to any target."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Verdant Force" => s(
            &["At the beginning of each upkeep, create a 1/1 green Saproling creature token."],
            |d, t| {
                let e = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![e]);
            },
        ),
        "Tidal Force" => s(
            &["At the beginning of each upkeep, you may tap or untap target permanent."],
            |d, _| may(d, When::Upkeep { your_turn_only: false }, vec![PERMANENT], vec![Effect::TapOrUntap(0)]),
        ),
        "Indrik Stomphowler" => s(
            &["When this creature enters, destroy target artifact or enchantment."],
            |d, _| on(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
        ),
        "Viridian Zealot" => s(
            &["{1}{G}, Sacrifice this creature: Destroy target artifact or enchantment."],
            |d, _| {
                let n = activated(d, "{1}{G}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Blood Bairn" => s(&["Sacrifice another creature: This creature gets +2/+2 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            d.activated[n].sacrifice_other_creature = true;
        }),
        "Marrow Bats" => s(&["Pay 4 life: Regenerate this creature."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::RegenerateSelf]);
            d.activated[n].life = 4;
        }),
        // ---- Artifacts ----
        "Obelisk of Esper" => s(&["{T}: Add {W}, {U}, or {B}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::White, Color::Blue, Color::Black]));
        }),
        "Behemoth Sledge" => s(
            &["Equipped creature gets +2/+2 and has trample and lifelink.", "Equip {3}"],
            |d, _| {
                attached(d, false, 2, 2, Keywords::TRAMPLE.with(Keywords::LIFELINK));
                equip(d, "{3}");
            },
        ),
        // ---- Spells ----
        "Mulch" => s(
            &["Reveal the top four cards of your library. Put all land cards revealed this way into your hand and the rest into your graveyard."],
            |d, _| spell(d, vec![], vec![Effect::RevealTopLandsToHandRestGraveyard(4)]),
        ),
        "Spider Spawning" => s(
            &[
                "Create a 1/2 green Spider creature token with reach for each creature card in your graveyard.",
                "Flashback {6}{B}",
            ],
            |d, t| {
                d.flashback = ManaCost::parse("{6}{B}");
                spell(d, vec![], vec![Effect::CreateTokensPerGraveyardCreature { def: t.spider, tapped: false }]);
            },
        ),
        "Barter in Blood" => s(&["Each player sacrifices two creatures of their choice."], |d, _| {
            // APNAP (CR 101.4): the active player chooses first.
            let effects = vec![
                Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 2 },
                Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 2 },
            ];
            spell(d, vec![], effects);
        }),
        "Death Grasp" => s(&["Death Grasp deals X damage to any target. You gain X life."], |d, _| {
            let effects = vec![
                Effect::DamageX { to: Recipient::Target(0) },
                Effect::LaneLpPa(LpPaEffect::GainLifeX),
            ];
            spell(d, vec![Filter::ANY], effects);
        }),
        "Golgari Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} All creatures get -1/-1 until end of turn.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Regenerate each creature you control.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(
                            vec![],
                            vec![
                                Effect::PumpAll { who: Who::You, power: -1, toughness: -1 },
                                Effect::PumpAll { who: Who::EachOpponent, power: -1, toughness: -1 },
                            ],
                        ),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![Effect::RegenerateEachCreatureYouControl]),
                    ],
                )
            },
        ),
        // ---- Batch 2 ----
        "Caller of the Pack" => s(&["Myriad"], |d, _| d.mana_ext.myriad = 1),
        "Banshee of the Dread Choir" => s(
            &["Myriad", "Whenever this creature deals combat damage to a player, that player discards a card."],
            |d, _| {
                d.mana_ext.myriad = 1;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
                d.mp_pb.that_player = true; // more than two players: the player it hit
            },
        ),
        "Lotleth Troll" => s(
            &["Discard a creature card: Put a +1/+1 counter on this creature.", "{B}: Regenerate this creature."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].discard_creature_card = true;
                activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        "Stonecloaker" => s(
            &[
                "When this creature enters, return a creature you control to its owner's hand.",
                "When this creature enters, exile target card from a graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnCreatureYouControl]);
                on(d, When::Enters, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
            },
        ),
        "Raven Familiar" => s(
            &[
                "Echo {2}{U}",
                "When this creature enters, look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order.",
            ],
            |d, _| {
                let echo = ManaCost::parse("{2}{U}").expect("cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(echo)]);
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Cloudthresher" => s(
            &[
                "When this creature enters, it deals 2 damage to each creature with flying and each player.",
                "Evoke {2}{G}{G}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![damage(2, Recipient::FliersAndEachPlayer)]);
                d.alt_cost = Some((ManaCost::parse("{2}{G}{G}").expect("cost"), 0));
                d.mana_ext.evoke = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        "Deceiver Exarch" => s(
            &[
                "When this creature enters, choose one \u{2014}",
                "\u{2022} Untap target permanent you control.",
                "\u{2022} Tap target permanent an opponent controls.",
            ],
            |d, _| {
                let yours = Filter { controller: Controller::You, ..PERMANENT };
                let theirs = Filter { controller: Controller::Opponent, ..PERMANENT };
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![yours], vec![Effect::UntapTarget(0)]),
                        Ability::new(vec![theirs], vec![Effect::Tap(0)]),
                    ],
                );
            },
        ),
        "Kirtar's Wrath" => s(
            &[
                "Destroy all creatures. They can't be regenerated.",
                "Threshold \u{2014} If there are seven or more cards in your graveyard, instead destroy all creatures, then create two 1/1 white Spirit creature tokens with flying. Creatures destroyed this way can't be regenerated.",
            ],
            |d, t| {
                let spirits = Effect::CreateToken { who: Who::You, def: t.spirit, n: 2 };
                // Threshold is read before anything is destroyed. CR 614.1a: "Effects that use the word
                // 'instead' are replacement effects." CR 614.15: such an effect of a resolving spell
                // replaces "part or all of that spell or ability's own effect(s)", so it's known which
                // of the two happens before either does.
                let destroy = Effect::DestroyAllCreaturesNoRegen;
                let which = W3cBEffect::If {
                    cond: Box::leak(Box::new(W3cBCond::Holds(Condition::Threshold))),
                    then: vec![destroy.clone(), spirits].leak(),
                    otherwise: vec![destroy].leak(),
                };
                spell(d, vec![], vec![Effect::LaneW3cB(which)]);
            },
        ),
        // ---- Batch 3 ----
        "Sphinx of the Steel Wind" => s(&["Flying, first strike, vigilance, lifelink, protection from red and from green"], |d, _| {
            d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::FIRST_STRIKE).with(Keywords::VIGILANCE).with(Keywords::LIFELINK);
            static_on(d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [false, false, false, true, true];
        }),
        "Control Magic" => s(&["Enchant creature", "You control enchanted creature."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            d.controls_enchanted = true;
        }),
        "Spoils of Adventure" => s(
            &[
                "This spell costs {1} less to cast for each creature in your party.",
                "You gain 3 life and draw three cards.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPdPerPartyMember);
                spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }, draw(3)]);
            },
        ),
        "Phyrexian Plaguelord" => s(
            &[
                "{T}, Sacrifice this creature: Target creature gets -4/-4 until end of turn.",
                "Sacrifice a creature: Target creature gets -1/-1 until end of turn.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -4, toughness: -4 }]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "", false, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        // ---- Batch 4 ----
        "Altar's Reap" => s(
            &["As an additional cost to cast this spell, sacrifice a creature.", "Draw two cards."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Dromar's Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} You gain 5 life.",
                "\u{2022} Counter target spell.",
                "\u{2022} Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]),
                        Ability::new(vec![SPELL], vec![Effect::Counter(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]),
                    ],
                )
            },
        ),
        "Skyward Eye Prophets" => s(
            &["{T}: Reveal the top card of your library. If it's a land card, put it onto the battlefield. Otherwise, put it into your hand."],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::RevealTopLandToBattlefieldElseHand]);
            },
        ),
        "Aerie Mystics" => s(
            &["{1}{G}{U}: Creatures you control gain shroud until end of turn."],
            |d, _| {
                activated(d, "{1}{G}{U}", false, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::SHROUD }]);
            },
        ),
        "Viridian Emissary" => s(
            &["When this creature dies, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| on(d, When::Dies, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]),
        ),
        "Mask of Memory" => s(
            &[
                "Whenever equipped creature deals combat damage to a player, you may draw two cards. If you do, discard a card.",
                "Equip {1}",
            ],
            |d, _| {
                may(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(2), Effect::Discard { who: Who::You, n: 1 }]);
                equip(d, "{1}");
            },
        ),
        "Bant Panorama" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}, Sacrifice this land: Search your library for a basic Forest, Plains, or Island card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: [true, true, false, false, true], basic: true };
                let n = activated(d, "{1}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- Batch 5 ----
        "Wretched Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Target player draws a card and loses 1 life.",
                "\u{2022} Target creature gets -2/-2 until end of turn.",
                "\u{2022} Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                // Every multiset of three modes is one mode (10), as Rootcast Apprenticeship. A mode
                // chosen twice has two separate "target" words, so both may name the same object:
                // neighbouring slots alternate `other` (a no-op for a spell's targets), which keeps
                // `Game::same_word_slots` from joining them into one word.
                let part = |i: usize, slot: u8| -> (Filter, Vec<Effect>) {
                    let other = slot % 2 == 1;
                    match i {
                        0 => (
                            Filter { other, ..Filter::PLAYER },
                            vec![
                                Effect::Draw { who: Who::TargetPlayer(slot), n: 1 },
                                Effect::LoseLife { who: Who::TargetPlayer(slot), n: 1 },
                            ],
                        ),
                        1 => (Filter { other, ..CREATURE }, vec![Effect::Pump { slot, power: -2, toughness: -2 }]),
                        _ => (Filter { other, ..graveyard_cards(true, Controller::You) }, vec![Effect::Bounce(slot)]),
                    }
                };
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let mut targets = Vec::new();
                            let mut effects = Vec::new();
                            for (k, i) in [a, b, c].into_iter().enumerate() {
                                let (f, e) = part(i, k as u8);
                                targets.push(f);
                                effects.extend(e);
                            }
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Saltcrusted Steppe" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{1}, Remove X storage counters from this land: Add X mana in any combination of {G} and/or {W}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                // Storage counters are the land's own kind (`kind_counters`), as Crucible of the
                // Spirit Dragon.
                activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                // X from 1 to 6 (a cap), one ability per X and split, as Orcish Lumberjack.
                for x in 1..=6u8 {
                    for greens in (0..=x).rev() {
                        let mut effects = Vec::new();
                        if greens > 0 {
                            effects.push(Effect::AddMana { color: Color::Green, n: greens });
                        }
                        if greens < x {
                            effects.push(Effect::AddMana { color: Color::White, n: x - greens });
                        }
                        let n = activated(d, "{1}", false, vec![], effects);
                        d.activated[n].remove_kind_counters = x as i32;
                    }
                }
            },
        ),
        // ---- Batch 6 ----
        "Mistmeadow Witch" => s(
            &["{2}{W}{U}: Exile target creature. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                activated(d, "{2}{W}{U}", false, vec![CREATURE], vec![Effect::Flicker(0)]);
            },
        ),
        "Roon of the Hidden Realm" => s(
            &["{2}, {T}: Exile another target creature. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                activated(d, "{2}", true, vec![Filter { other: true, ..CREATURE }], vec![Effect::Flicker(0)]);
            },
        ),
        "Serra Avatar" => s(
            &[
                "Serra Avatar's power and toughness are each equal to your life total.",
                "When Serra Avatar is put into a graveyard from anywhere, shuffle it into its owner's library.",
            ],
            |d, _| {
                d.lp_q.pt_controller_life = true;
                on(d, When::PutIntoGraveyardFromAnywhere, vec![], vec![Effect::ShuffleSourceFromGraveyardIntoLibrary]);
            },
        ),
        // ---- Batch 7 ----
        "Selesnya Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Target creature gets +2/+2 and gains trample until end of turn.",
                "\u{2022} Exile target creature with power 5 or greater.",
                "\u{2022} Create a 2/2 white Knight creature token with vigilance.",
            ],
            |d, t| {
                let big = Filter { creature_min_power: Some(5), ..CREATURE };
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white_vigilance"), n: 1 };
                modes(
                    d,
                    vec![
                        Ability::new(
                            vec![CREATURE],
                            vec![
                                Effect::Pump { slot: 0, power: 2, toughness: 2 },
                                Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                            ],
                        ),
                        Ability::new(vec![big], vec![Effect::Exile(0)]),
                        Ability::new(vec![], vec![knight]),
                    ],
                )
            },
        ),
        "Disciple of Griselbrand" => s(
            &["{1}, Sacrifice a creature: You gain life equal to the sacrificed creature's toughness."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::GainLifeAmount]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].amount_from_victim_toughness = true;
            },
        ),
        "Elena, Turk Recruit" => s(
            &[
                "When Elena enters, return target non-Assassin historic card from your graveyard to your hand.",
                "Whenever you cast a historic spell, put a +1/+1 counter on Elena.",
            ],
            |d, _| {
                let card = Filter { grpd_historic_cards: true, not_subtype: Some("Assassin"), ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                on(d, When::LpPcYouCastHistoric, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Hero's Blade" => s(
            &[
                "Equipped creature gets +3/+2.",
                "Whenever a legendary creature you control enters, you may attach this Equipment to it.",
                "Equip {4}",
            ],
            |d, _| {
                attached(d, false, 3, 2, Keywords::NONE);
                // The entering creature as the trigger's target: only a legendary one is legal.
                let it = Filter { triggering: true, legendary_only: true, ..CREATURE };
                may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::Attach { slot: 0 }]);
                equip(d, "{4}");
            },
        ),
        _ => None,
    }
}

/// The cards this lane scripted.
pub const PRE_RB_SCRIPTED: &[&str] = &[
    "Impostor of the Sixth Pride",
    "Universal Automaton",
    "Skeletal Changeling",
    "Guardian Gladewalker",
    "Kongming, \"Sleeping Dragon\"",
    "Pilgrim's Eye",
    "Thornwind Faeries",
    "Verdant Force",
    "Tidal Force",
    "Indrik Stomphowler",
    "Viridian Zealot",
    "Blood Bairn",
    "Marrow Bats",
    "Obelisk of Esper",
    "Behemoth Sledge",
    "Mulch",
    "Spider Spawning",
    "Barter in Blood",
    "Death Grasp",
    "Golgari Charm",
    "Caller of the Pack",
    "Banshee of the Dread Choir",
    "Lotleth Troll",
    "Stonecloaker",
    "Raven Familiar",
    "Cloudthresher",
    "Deceiver Exarch",
    "Kirtar's Wrath",
    "Sphinx of the Steel Wind",
    "Control Magic",
    "Spoils of Adventure",
    "Phyrexian Plaguelord",
    "Altar's Reap",
    "Dromar's Charm",
    "Skyward Eye Prophets",
    "Aerie Mystics",
    "Viridian Emissary",
    "Mask of Memory",
    "Bant Panorama",
    "Wretched Confluence",
    "Saltcrusted Steppe",
    "Mistmeadow Witch",
    "Roon of the Hidden Realm",
    "Serra Avatar",
    "Selesnya Charm",
    "Disciple of Griselbrand",
    "Elena, Turk Recruit",
    "Hero's Blade",
];
