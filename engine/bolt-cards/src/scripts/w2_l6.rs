//! Cards push 2, lane L6: missing cards of NL precons and league decks, card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l6.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpAEffect, LpNEffect, LpPaEffect, LpPbEffect, SubsystemEffect};

const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Joust Through, with Sea Gate Restoration's pay-3-life land back.
        "Razorgrass Ambush // Razorgrass Field" => s(
            &[
                "Razorgrass Ambush deals 3 damage to target attacking or blocking creature.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {W}.",
            ],
            |d, _| {
                let f = Filter { in_combat: true, ..CREATURE };
                spell(d, vec![f], vec![damage(3, Recipient::Target(0))]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Razorgrass Field");
                b.shock_land = true;
                b.zones.shock_life = 3;
                b.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        // Questing Beast's evasion; the Adventure as Foulmire Knight's.
        "Stormkeld Vanguard // Bear Down" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "Omen: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                omen(d, Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]));
                d.adventure = true;
            },
        ),
        // As Ro Laren's rummage, with no mana.
        "Rummaging Goblin" => s(&["{T}, Discard a card: Draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![draw(1)]);
            d.activated[n].discard_any_card = true;
        }),
        // As Lofty Dreams.
        "One With the Wind" => s(&["Enchant creature", "Enchanted creature gets +2/+2 and has flying."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 2, Keywords::FLYING);
        }),
        // As Wild Cantor, with {T} in the cost.
        "Goldhound" => s(&["{T}, Sacrifice this creature: Add one mana of any color."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
            d.activated[n].sacrifice_self = true;
        }),
        // Mantle of the Ancients' enchant line; Fervor's haste.
        "Emblem of the Warmind" => s(&["Enchant creature you control", "Creatures you control have haste."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
        }),
        // Growing Rites' look; Ravenform's exile-and-token for the split half.
        "Incubation // Incongruity" => s(
            &[
                "Look at the top five cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Split: Exile target creature. That creature's controller creates a 3/3 green Frog Lizard creature token.",
            ],
            |d, t| {
                let creature = Pick::CreatureManaValueAtMost(u32::MAX);
                let look = Effect::LookAtTop { n: 5, pick: creature, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                spell(d, vec![], vec![look]);
                let frog = Effect::CreateToken { who: Who::ControllerOf(0), def: t.frog_lizard, n: 1 };
                omen(d, Ability::new(vec![CREATURE], vec![Effect::Exile(0), frog]));
            },
        ),
        // Teshar's trigger; Watcher of the Wayside's mill.
        "Diligent Excavator" => s(&["Whenever you cast a historic spell, target player mills two cards."], |d, _| {
            on(d, When::LpPcYouCastHistoric, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
        }),
        // As Read the Bones, with Nissa, Worldsoul Speaker's energy.
        "Glimmer of Genius" => s(&["Scry 2, then draw two cards. You get {E}{E} ."], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(2), Effect::Energy(2)]);
        }),
        // Deserted Temple's untap (twice), Vivien's Beast, Overrun.
        "Garruk Wildspeaker" => s(
            &[
                "+1: Untap two target lands.",
                "−1: Create a 3/3 green Beast creature token.",
                "−4: Creatures you control get +3/+3 and gain trample until end of turn.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![LAND, LAND], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]));
                loyalty(d, -1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("beast_3_3_green"), n: 1 }]));
                let overrun = vec![
                    Effect::PumpAll { who: Who::You, power: 3, toughness: 3 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE },
                ];
                loyalty(d, -4, Ability::new(vec![], overrun));
            },
        ),
        "Canyon Jerboa" => s(
            &["Landfall — Whenever a land you control enters, creatures you control get +1/+1 until end of turn."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]),
        ),
        // A lord (Merfolk Mistbinder) and two keyword statics on other permanents of a subtype.
        "Timber Protector" => s(
            &["Other Treefolk creatures you control get +1/+1.", "Other Treefolk and Forests you control have indestructible."],
            |d, _| {
                lord(d, "Treefolk");
                static_on(d, Scope::OtherYourSubtypePermanents("Treefolk"), false, Keywords::INDESTRUCTIBLE);
                static_on(d, Scope::OtherYourSubtypePermanents("Forest"), false, Keywords::INDESTRUCTIBLE);
            },
        ),
        // Its mana from its land types (the reminder text); snow from the type line.
        "Alpine Meadow" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
        }),
        // Saruli Caretaker's tap cost; Sarkhan, Dragonsoul's player-or-planeswalker target.
        "Kyren Negotiations" => s(
            &["Tap an untapped creature you control: This enchantment deals 1 damage to target player or planeswalker."],
            |d, _| {
                let n = activated(d, "", false, vec![PLAYER_OR_PLANESWALKER], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            },
        ),
        // "One or both" as Crush Contraband; Essence Scatter's target.
        "Soul Manipulation" => s(
            &[
                "Choose one or both —",
                "• Counter target creature spell.",
                "• Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                let creature_spell = Filter { spell_creature: Some(true), ..SPELL };
                let card = graveyard_cards(true, Controller::You);
                modes(
                    d,
                    vec![
                        Ability::new(vec![creature_spell], vec![Effect::Counter(0)]),
                        Ability::new(vec![card], vec![Effect::Bounce(0)]),
                        Ability::new(vec![creature_spell, card], vec![Effect::Counter(0), Effect::Bounce(1)]),
                    ],
                );
            },
        ),
        // Sundering Growth's populate on every spell you cast.
        "Song of the Worldsoul" => s(&["Whenever you cast a spell, populate."], |d, _| {
            on(d, When::YouCast, vec![], vec![Effect::Populate]);
        }),
        "Cathodion" => s(&["When this creature dies, add {C}{C}{C}."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::AddColorless(3)]);
        }),
        // A Zombie lord for power only; Needletooth Pack's morbid end step; Trudge Garden's pay.
        "Liliana's Devotee" => s(
            &[
                "Zombies you control get +1/+0.",
                "At the beginning of your end step, if a creature died this turn, you may pay {1}{B}. If you do, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                lord(d, "Zombie");
                d.statics.last_mut().expect("just added").toughness = 0;
                let pay = Effect::MayPay(ManaCost::parse("{1}{B}").expect("cost"));
                let mut ability = Ability::new(vec![], vec![pay, Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]);
                ability.condition = Some(Condition::CreatureDiedThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        // As Trophy Mage, for mana value 2.
        "Tribute Mage" => s(
            &["When this creature enters, you may search your library for an artifact card with mana value 2, reveal that card, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::ArtifactManaValue(2), SearchTo::Hand)]),
        ),
        // Lumra's P/T; a may land search onto the battlefield tapped.
        "Ulvenwald Hydra" => s(
            &[
                "Ulvenwald Hydra's power and toughness are each equal to the number of lands you control.",
                "When this creature enters, you may search your library for a land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.pt_lands = true;
                may(d, When::Enters, vec![], vec![search(SearchFor::Land, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        // Spitting Image's copy; Whispering Madness's cipher.
        "Stolen Identity" => s(&["Create a token that's a copy of target artifact or creature.", "Cipher"], |d, _| {
            let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
            spell(d, vec![ARTIFACT_OR_CREATURE], vec![copy, Effect::LaneLpPb(LpPbEffect::Cipher)]);
            on(d, When::LpPbEncodedCreatureHit, vec![], vec![Effect::LaneLpPb(LpPbEffect::CastCipherCopy)]);
        }),
        // As Coral Atoll (pre_qa's karoo).
        "Dormant Volcano" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you return an untapped Mountain you control to its owner's hand.",
                "{T}: Add {C}{R}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::LaneLpA(LpAEffect::ReturnUntappedSubtypeOrSacrifice("Mountain"))]);
                let colorless = ManaSource { colorless: true, ..ManaSource::default() };
                d.paid_mana = Some((ManaCost::default(), [colorless, ManaSource::of(&[Color::Red])]));
            },
        ),
        // The Goblin death trigger as pg_p3_wide's; Skirk Prospector's Goblin sacrifice.
        "Pashalik Mons" => s(
            &[
                "Whenever Pashalik Mons or another Goblin you control dies, Pashalik Mons deals 1 damage to any target.",
                "{3}{R}, Sacrifice a Goblin: Create two 1/1 red Goblin creature tokens.",
            ],
            |d, t| {
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Goblin"), vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                let n = activated(d, "{3}{R}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 2 }]);
                d.activated[n].sacrifice_subtype = Some("Goblin");
            },
        ),
        // Threaten as an activated ability (Rite of Ruin's control-untap-haste recipe).
        "Captivating Crew" => s(
            &["{3}{R}: Gain control of target creature an opponent controls until end of turn. Untap that creature. It gains haste until end of turn. Activate only as a sorcery."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                let steal = vec![Effect::GainControlUntilEot(0), Effect::UntapTarget(0), Effect::Grant { slot: 0, keywords: Keywords::HASTE }];
                let n = activated(d, "{3}{R}", false, vec![theirs], steal);
                d.activated[n].sorcery = true;
            },
        ),
        "Prognostic Sphinx" => s(
            &["Discard a card: This creature gains hexproof until end of turn. Tap it.", "Whenever this creature attacks, scry 3."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::HEXPROOF }, Effect::TapSelf]);
                d.activated[n].discard_any_card = true;
                on(d, When::Attacks, vec![], vec![Effect::Scry { n: 3 }]);
            },
        ),
        // Amass as Dreadhorde Invasion's; the hexproof as Dewdrop Cure's twin (pg_b).
        "Lazotep Plating" => s(
            &["Amass Zombies 1.", "You and permanents you control gain hexproof until end of turn."],
            |d, t| {
                let amass = Effect::Amass { subtype: "Zombie", n: 1, def: t.grown("zombie_army") };
                spell(d, vec![], vec![amass, Effect::YouGainHexproofEot, Effect::GrantAllPermanentsYouControl(Keywords::HEXPROOF)]);
            },
        ),
        // Battle cry as Hero of Bladehold's.
        "Goblin Wardriver" => s(&["Battle cry"], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BattleCry)]);
        }),
        "Gaea's Gift" => s(
            &["Put a +1/+1 counter on target creature you control. It gains reach, trample, hexproof, and indestructible until end of turn."],
            |d, _| {
                let k = Keywords::REACH.with(Keywords::TRAMPLE).with(Keywords::HEXPROOF).with(Keywords::INDESTRUCTIBLE);
                spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: k }]);
            },
        ),
        // Arden Angel's upkeep-in-graveyard trigger; the card back to hand.
        "Squee, Goblin Nabob" => s(
            &["At the beginning of your upkeep, you may return this card from your graveyard to your hand."],
            |d, _| may(d, When::LpAYourUpkeepInGraveyard, vec![], vec![Effect::ReturnSelfToHand]),
        ),
        // Lhurgoyf's power; Seizan's each-upkeep "that player"; pg_d1's madness.
        "Necrogoyf" => s(
            &[
                "Necrogoyf's power is equal to the number of creature cards in all graveyards.",
                "At the beginning of each player's upkeep, that player discards a card.",
                "Madness {1}{B}{B}",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 0, Some(Scale::LpNCreatureCardsInAllGraveyards));
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![Effect::Discard { who: Who::ActivePlayer, n: 1 }]);
                d.mana_ext.madness = Some(ManaCost::parse("{1}{B}{B}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        // Hermes's "attack with one or more [subtype]"; Skyknight Vanguard's attacking token.
        "General Kreat, the Boltbringer" => s(
            &[
                "Whenever one or more Goblins you control attack, create a 1/1 red Goblin creature token that's tapped and attacking.",
                "Whenever another creature you control enters, General Kreat deals 1 damage to each opponent.",
            ],
            |d, t| {
                on(d, When::YouAttackWithSubtype("Goblin"), vec![], vec![Effect::CreateTokensTappedAndAttacking { def: t.grown("goblin_1_1_red"), n: 1 }]);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        // Manifold Key's two abilities, plus mana and a scry.
        "Sonic Screwdriver" => s(
            &[
                "{T}: Add one mana of any color.",
                "{1}, {T}: Untap another target artifact.",
                "{2}, {T}: Scry 1.",
                "{3}, {T}: Target creature can't be blocked this turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let artifact = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, other: true, ..Filter::ANY };
                activated(d, "{1}", true, vec![artifact], vec![Effect::UntapTarget(0)]);
                activated(d, "{2}", true, vec![], vec![Effect::Scry { n: 1 }]);
                activated(d, "{3}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // Tannuk's second-resolution draw (counted per source, so both triggers share it).
        "South Pole Voyager" => s(
            &["Whenever this creature or another Ally you control enters, you gain 1 life. If this is the second time this ability has resolved this turn, draw a card."],
            |d, _| {
                for when in [When::Enters, When::AnotherYouControlEntersWithSubtype("Ally")] {
                    on(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, Effect::DrawIfSecondResolutionThisTurn(1)]);
                }
            },
        ),
        // Radiant Solar's venture; first strike on your turn only.
        "Triumphant Adventurer" => s(
            &["During your turn, this creature has first strike.", "Whenever this creature attacks, venture into the dungeon."],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                on(d, When::Attacks, vec![], vec![Effect::Subsystem(SubsystemEffect::Venture)]);
            },
        ),
        // Make Disappear's casualty; Traumatize's mill.
        "Cut Your Losses" => s(&["Casualty 2", "Target player mills half their library, rounded down."], |d, _| {
            d.extra_cost = Some(ExtraCost::Casualty(2));
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
            let mill = Effect::LaneLpN(LpNEffect::MillHalfLibrary { who: Who::TargetPlayer(0), round_up: false });
            spell(d, vec![Filter::PLAYER], vec![mill]);
        }),
        // Station as Class-4 Tactical Cube (trc_tb); Ilharg-style put from hand, untapped.
        "Sledge-Class Seedship" => s(
            &["Station", "7+ | Flying", "Whenever this Spacecraft attacks, you may put a creature card from your hand onto the battlefield."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                d.station_creature_at = 7;
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::Attacks, vec![], vec![Effect::MayPutCreatureFromHand]);
            },
        ),
        // Second shift (grown tokens). Resculpt's token maker; Waves of Aggression's retrace.
        "Call the Skybreaker" => s(&["Create a 5/5 blue and red Elemental creature token with flying.", "Retrace"], |d, t| {
            let elemental = Effect::CreateToken { who: Who::You, def: t.grown("elemental_5_5_blue_red_flying"), n: 1 };
            spell(d, vec![], vec![elemental]);
            d.mana_ext.retrace = true;
        }),
        // Hunted Lammasu's gift, three Knights.
        "Hunted Dragon" => s(
            &["When this creature enters, target opponent creates three 2/2 white Knight creature tokens with first strike."],
            |d, t| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let knights = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.grown("knight_2_2_white_first_strike"), n: 3 };
                on(d, When::Enters, vec![opp], vec![knights]);
            },
        ),
        // Basalt Monolith's untap; Pashalik Mons's subtype sacrifice, with {T}.
        "Retrofitter Foundry" => s(
            &[
                "{3}: Untap this artifact.",
                "{2}, {T}: Create a 1/1 colorless Servo artifact creature token.",
                "{1}, {T}, Sacrifice a Servo: Create a 1/1 colorless Thopter artifact creature token with flying.",
                "{T}, Sacrifice a Thopter: Create a 4/4 colorless Construct artifact creature token.",
            ],
            |d, t| {
                activated(d, "{3}", false, vec![], vec![Effect::UntapSelf]);
                activated(d, "{2}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.servo, n: 1 }]);
                let n = activated(d, "{1}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
                d.activated[n].sacrifice_subtype = Some("Servo");
                let construct = Effect::CreateToken { who: Who::You, def: t.grown("construct_4_4_artifact"), n: 1 };
                let n = activated(d, "", true, vec![], vec![construct]);
                d.activated[n].sacrifice_subtype = Some("Thopter");
            },
        ),
        // Archangel of Thune's counters and Jeskai Ascendancy's untap at your end step; the
        // Adventure as Foulmire Knight's, with Selesnya Charm's Knight.
        "Virtue of Loyalty // Ardenvale Fealty" => s(
            &[
                "At the beginning of your end step, put a +1/+1 counter on each creature you control. Untap those creatures.",
                "Omen: Create a 2/2 white Knight creature token with vigilance.",
            ],
            |d, t| {
                let counters = Effect::CountersAll { who: Who::You, n: 1 };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![counters, Effect::UntapCreaturesYouControl]);
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white_vigilance"), n: 1 };
                omen(d, Ability::new(vec![], vec![knight]));
                d.adventure = true;
            },
        ),
        // A Saga as Roar of Endless Song; Caretaker's Talent's token copy; Ajani Goldmane's team
        // vigilance with Jeskai Ascendancy's pump.
        "Three Blind Mice" => s(
            &[
                "I \u{2014} Create a 1/1 white Mouse creature token.",
                "II, III \u{2014} Create a token that's a copy of target token you control.",
                "IV \u{2014} Creatures you control get +1/+1 and gain vigilance until end of turn.",
            ],
            |d, t| {
                let mouse = Effect::CreateToken { who: Who::You, def: t.grown("mouse_1_1_white"), n: 1 };
                chapter(d, 1, Ability::new(vec![], vec![mouse]));
                let token = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    tokens_only: true,
                    ..Filter::ANY
                }
                .controlled_by(Controller::You);
                for n in [2, 3] {
                    let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                    chapter(d, n, Ability::new(vec![token], vec![copy]));
                }
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 1 };
                let vigilance = Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE };
                chapter(d, 4, Ability::new(vec![], vec![pump, vigilance]));
            },
        ),
        // The Dragon carries its own trigger (grown token); flashback as Faithless Looting's.
        "Wake the Dragon" => s(
            &[
                "Create a 6/6 black and red Dragon creature token with flying, menace, and \"Whenever this token deals combat damage to a player, gain control of target artifact that player controls.\"",
                "Flashback {6}{B}{R}",
            ],
            |d, t| {
                let dragon = Effect::CreateToken { who: Who::You, def: t.grown("dragon_6_6_black_red_wake"), n: 1 };
                spell(d, vec![], vec![dragon]);
                d.flashback = ManaCost::parse("{6}{B}{R}");
            },
        ),
        _ => None,
    }
}

pub const W2_L6_SCRIPTED: &[&str] = &[
    "Razorgrass Ambush // Razorgrass Field",
    "Stormkeld Vanguard // Bear Down",
    "Rummaging Goblin",
    "One With the Wind",
    "Goldhound",
    "Emblem of the Warmind",
    "Incubation // Incongruity",
    "Diligent Excavator",
    "Glimmer of Genius",
    "Garruk Wildspeaker",
    "Canyon Jerboa",
    "Timber Protector",
    "Alpine Meadow",
    "Kyren Negotiations",
    "Soul Manipulation",
    "Song of the Worldsoul",
    "Cathodion",
    "Liliana's Devotee",
    "Tribute Mage",
    "Ulvenwald Hydra",
    "Stolen Identity",
    "Dormant Volcano",
    "Pashalik Mons",
    "Captivating Crew",
    "Prognostic Sphinx",
    "Lazotep Plating",
    "Goblin Wardriver",
    "Gaea's Gift",
    "Squee, Goblin Nabob",
    "Necrogoyf",
    "General Kreat, the Boltbringer",
    "Sonic Screwdriver",
    "South Pole Voyager",
    "Triumphant Adventurer",
    "Cut Your Losses",
    "Sledge-Class Seedship",
    "Call the Skybreaker",
    "Hunted Dragon",
    "Retrofitter Foundry",
    "Virtue of Loyalty // Ardenvale Fealty",
    "Three Blind Mice",
    "Wake the Dragon",
];
