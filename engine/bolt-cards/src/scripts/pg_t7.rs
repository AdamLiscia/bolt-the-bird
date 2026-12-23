//! Lane T (Mac), round 7: Patient Zero (NL 303, Adam's poison Atraxa), the poison/infect/toxic half.
//! Conventions: docs/lane-brief.md. Card text: assets/PG_oracle.json (in the CMD pool). Tests:
//! tests/pg_t7.rs. The core pieces (granted toxic, corrupted, "whenever you proliferate", hybrid
//! Phyrexian mana, ...) are in bolt-core's game/poison.rs; 1v1, "each opponent" is the opponent.
#![allow(unused_imports)]

use super::*;
use bolt_core::T8Effect;

/// "target opponent"
const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "target enchantment"
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// `who` gets `n` poison counters.
fn poison(who: Who, n: i32) -> Effect {
    Effect::PoisonCounters { who, n }
}

/// "Each opponent gets a poison counter."
fn poison_each_opponent() -> Effect {
    poison(Who::EachOpponent, 1)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ajani, Sleeper Agent" => s(
            &[
                "Compleated",
                "+1: Reveal the top card of your library. If it's a creature or planeswalker card, put it into your hand. Otherwise, you may put it on the bottom of your library.",
                "\u{2212}3: Distribute three +1/+1 counters among up to three target creatures. They gain vigilance until end of turn.",
                "\u{2212}6: You get an emblem with \"Whenever you cast a creature or planeswalker spell, target opponent gets two poison counters.\"",
            ],
            |d, _| {
                // {G/W/P}: a hybrid Phyrexian pip (lib.rs parses it; `ManaExt::phyrexian_hybrid`).
                d.mana_ext.compleated = true;
                let reveal = Effect::RevealTopCreatureOrPlaneswalkerToHandElseMayBottom;
                loyalty(d, 1, Ability::new(vec![], vec![reveal]));
                let vigilance = |slot| Effect::Grant { slot, keywords: Keywords::VIGILANCE };
                let effects = vec![Effect::DividedCounters, vigilance(0), vigilance(1), vigilance(2)];
                let mut three = up_to(vec![CREATURE; 3], effects);
                three.divide = 3;
                loyalty(d, -3, three);
                let n = d.triggers.len();
                on(d, When::Never, vec![OPPONENT], vec![poison(Who::TargetPlayer(0), 2)]);
                let when = When::YouCastCreatureOrPlaneswalker;
                let emblem = Effect::Emblem(EmblemKind::Triggered { when, trigger: n });
                loyalty(d, -6, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Blighted Agent" => s(&["Infect", "This creature can't be blocked."], |d, _| {
            d.infect = true;
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Bloated Contaminator" => s(
            &["Toxic 1", "Whenever this creature deals combat damage to a player, proliferate."],
            |d, _| {
                d.toxic = 1;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Proliferate]);
            },
        ),
        "Cankerbloom" => s(
            &[
                "{1}, Sacrifice this creature: Choose one \u{2014}",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Proliferate.",
            ],
            |d, _| {
                // The mode is chosen as it's activated (CR 700.2): one ability per mode, each with
                // the whole cost, so picking an ability is picking its mode.
                for (targets, effect) in [
                    (vec![ARTIFACT], Effect::Destroy(0)),
                    (vec![ENCHANTMENT], Effect::Destroy(0)),
                    (vec![], Effect::Proliferate),
                ] {
                    let n = activated(d, "{1}", false, targets, vec![effect]);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        "Contaminant Grafter" => s(
            &[
                "Trample, toxic 1",
                "Whenever one or more creatures you control deal combat damage to one or more players, proliferate.",
                "Corrupted \u{2014} At the beginning of your end step, if an opponent has three or more poison counters, draw a card, then you may put a land card from your hand onto the battlefield.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.toxic = 1;
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::Proliferate]);
                // "One or more players": once a step, not once for each player hit (game/mp_pa.rs).
                d.mp_pa.once_for_all_players = Some(d.triggers.len() - 1);
                let end = When::EndStep { your_turn_only: true };
                let effects = vec![draw(1), Effect::MayPutLandFromHand];
                conditional(d, end, Condition::OpponentPoisonAtLeast(3), vec![], effects);
            },
        ),
        "Ezuri, Stalker of Spheres" => s(
            &[
                "When Ezuri enters, you may pay {3}. If you do, proliferate twice.",
                "Whenever you proliferate, draw a card.",
            ],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{3}").expect("cost"));
                on(d, When::Enters, vec![], vec![pay, Effect::Proliferate, Effect::Proliferate]);
                on(d, When::YouProliferate, vec![], vec![draw(1)]);
            },
        ),
        "Ichor Rats" => s(
            &["Infect", "When this creature enters, each player gets a poison counter."],
            |d, _| {
                d.infect = true;
                on(d, When::Enters, vec![], vec![poison(Who::ActivePlayer, 1), poison(Who::NonActivePlayers, 1)]);
            },
        ),
        "Infectious Bite" => s(
            &["Target creature you control deals damage equal to its power to target creature you don't control. Each opponent gets a poison counter."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }, poison_each_opponent()]);
            },
        ),
        "Infectious Inquiry" => s(
            &["You draw two cards and you lose 2 life. Each opponent gets a poison counter."],
            |d, _| {
                let effects = vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }, poison_each_opponent()];
                spell(d, vec![], effects);
            },
        ),
        "Metastatic Evangel" => s(
            &["Whenever another nontoken creature you control enters, proliferate."],
            |d, _| on(d, When::AnotherNontokenCreatureYouControlEnters, vec![], vec![Effect::Proliferate]),
        ),
        "Norn's Decree" => s(
            &[
                "Whenever one or more creatures an opponent controls deal combat damage to you, that opponent gets a poison counter.",
                "Whenever a player attacks, if one or more players being attacked are poisoned, the attacking player draws a card.",
            ],
            |d, _| {
                // "That opponent": only the active player's creatures deal combat damage to you.
                on(d, When::OpponentCreaturesDealCombatDamageToYou, vec![], vec![poison(Who::ActivePlayer, 1)]);
                let draw = Effect::Draw { who: Who::ActivePlayer, n: 1 };
                conditional(d, When::PlayerAttacks, Condition::AttackedPlayerPoisoned, vec![], vec![draw]);
            },
        ),
        "Phyresis Outbreak" => s(
            &["Each opponent gets a poison counter. Then each creature your opponents control gets -1/-1 until end of turn for each poison counter its controller has."],
            |d, _| spell(d, vec![], vec![poison_each_opponent(), Effect::OpponentCreaturesMinusPerPoison]),
        ),
        "Phyrexian Swarmlord" => s(
            &[
                "Infect",
                "At the beginning of your upkeep, create a 1/1 green Phyrexian Insect creature token with infect for each poison counter your opponents have.",
            ],
            |d, t| {
                d.infect = true;
                let insects = Effect::CreateTokensPerOpponentPoison { def: t.phyrexian_insect_infect };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![insects]);
            },
        ),
        "Plague Stinger" => s(&["Infect"], |d, _| d.infect = true),
        "Prologue to Phyresis" => s(&["Each opponent gets a poison counter.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![poison_each_opponent(), draw(1)])
        }),
        "Skithiryx, the Blight Dragon" => s(
            &["Infect", "{B}: Skithiryx gains haste until end of turn.", "{B}{B}: Regenerate Skithiryx."],
            |d, _| {
                d.infect = true;
                activated(d, "{B}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::HASTE }]);
                activated(d, "{B}{B}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        "Skrelv's Hive" => s(
            &[
                "At the beginning of your upkeep, you lose 1 life and create a 1/1 colorless Phyrexian Mite artifact creature token with toxic 1 and \"This token can't block.\"",
                "Corrupted \u{2014} As long as an opponent has three or more poison counters, creatures you control with toxic have lifelink.",
            ],
            |d, t| {
                let mite = Effect::CreateToken { who: Who::You, def: t.phyrexian_mite, n: 1 };
                let effects = vec![Effect::LoseLife { who: Who::You, n: 1 }, mite];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
                static_on(d, Scope::YourCreaturesWithToxic, false, Keywords::LIFELINK);
                let st = d.statics.last_mut().expect("just added");
                st.condition = Some(StaticCondition::OpponentPoisonAtLeast(3));
            },
        ),
        "Skrelv, Defector Mite" => s(
            &[
                "Toxic 1",
                "Skrelv can't block.",
                "{W/P}, {T}: Choose a color. Another target creature you control gains toxic 1 and hexproof from that color until end of turn. It can't be blocked by creatures of that color this turn.",
            ],
            |d, _| {
                d.toxic = 1;
                d.cant_block = true;
                let another = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![
                    Effect::GrantToxicEot { slot: 0, n: 1 },
                    Effect::HexproofAndUnblockableByChosenColorEot(0),
                ];
                let n = activated(d, "{W}", true, vec![another], effects);
                d.activated[n].phyrexian = [1, 0, 0, 0, 0];
            },
        ),
        "Venerated Rotpriest" => s(
            &[
                "Toxic 1",
                "Whenever a creature you control becomes the target of a spell, target opponent gets a poison counter.",
            ],
            |d, _| {
                d.toxic = 1;
                on(d, When::YourCreatureBecomesTargetOfSpell, vec![OPPONENT], vec![poison(Who::TargetPlayer(0), 1)]);
            },
        ),
        "Viral Drake" => s(&["Infect", "{3}{U}: Proliferate."], |d, _| {
            d.infect = true;
            activated(d, "{3}{U}", false, vec![], vec![Effect::Proliferate]);
        }),
        "Viridian Corrupter" => s(
            &["Infect", "When this creature enters, destroy target artifact."],
            |d, _| {
                d.infect = true;
                on(d, When::Enters, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            },
        ),
        "Voidwing Hybrid" => s(
            &["Toxic 1", "When you proliferate, return this card from your graveyard to your hand."],
            |d, _| {
                d.toxic = 1;
                on(d, When::YouProliferateFromGraveyard, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Vraska's Fall" => s(
            &["Each opponent sacrifices a creature or planeswalker of their choice and gets a poison counter."],
            |d, _| {
                let effects = vec![poison_each_opponent(), Effect::EachOpponentSacrificesCreatureOrPlaneswalker];
                spell(d, vec![], effects);
            },
        ),
        // ---- Lane S's half of Patient Zero (proliferate), taken over 2026-12-01 ----
        "Astral Cornucopia" => s(
            &[
                "This artifact enters with X charge counters on it.",
                "{T}: Choose a color. Add one mana of that color for each charge counter on this artifact.",
            ],
            |d, _| {
                d.mana_ext.enters_with_x_kind_counters = true;
                // As Gilded Lotus: one mana of any color per counter, offered to the payer one by one.
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.mana_per_kind_counter = true;
            },
        ),
        "Contagion Engine" => s(
            &[
                "When this artifact enters, put a -1/-1 counter on each creature target player controls.",
                "{4}, {T}: Proliferate twice.",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::MinusCounterEach(Who::TargetPlayer(0))]);
                activated(d, "{4}", true, vec![], vec![Effect::Proliferate, Effect::Proliferate]);
            },
        ),
        "Contentious Plan" => s(&["Proliferate.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Proliferate, draw(1)])
        }),
        "Dreamtide Whale" => s(
            &["Vanishing 2", "Whenever a player casts their second spell each turn, proliferate."],
            |d, _| {
                d.vanishing = 2;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::VanishingTick]);
                on(d, When::PlayerCastsSecondSpell, vec![], vec![Effect::Proliferate]);
            },
        ),
        "Evolution Sage" => s(&["Landfall \u{2014} Whenever a land you control enters, proliferate."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![Effect::Proliferate])
        }),
        "Experimental Augury" => s(
            &["Look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order. Proliferate."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                spell(d, vec![], vec![look, Effect::Proliferate]);
            },
        ),
        "Flux Channeler" => s(&["Whenever you cast a noncreature spell, proliferate."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::Proliferate])
        }),
        "Radstorm" => s(&["Storm", "Proliferate."], |d, _| {
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            spell(d, vec![], vec![Effect::Proliferate]);
        }),
        "Sword of Truth and Justice" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from white and from blue.",
                "Whenever equipped creature deals combat damage to a player, put a +1/+1 counter on a creature you control, then proliferate.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, true, false, false, false];
                let effects = vec![Effect::PlusCounterOnACreatureYouControl, Effect::Proliferate];
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], effects);
                equip(d, "{2}");
            },
        ),
        "Tainted Observer" => s(
            &[
                "Toxic 1",
                "Whenever another creature you control enters, you may pay {2}. If you do, proliferate.",
            ],
            |d, _| {
                d.toxic = 1;
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![pay, Effect::Proliferate]);
            },
        ),
        "Tezzeret's Gambit" => s(&["Draw two cards, then proliferate."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::Proliferate])
        }),
        "Thrummingbird" => s(&["Whenever this creature deals combat damage to a player, proliferate."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Proliferate])
        }),
        "Unnatural Restoration" => s(
            &["Return target permanent card from your graveyard to your hand. Proliferate."],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::Bounce(0), Effect::Proliferate]);
            },
        ),
        "Vorinclex, Monstrous Raider" => s(
            &[
                "If you would put one or more counters on a permanent or player, put twice that many of each of those kinds of counters on that permanent or player instead.",
                "If an opponent would put one or more counters on a permanent or player, they put half that many of each of those kinds of counters on that permanent or player instead, rounded down.",
            ],
            |d, _| d.mana_ext.doubles_your_counters_halves_theirs = true,
        ),
        // ---- Round 8: Kenrith (NL 426) sideboard ----
        "Heliod, God of the Sun" => s(
            &[
                "As long as your devotion to white is less than five, Heliod isn't a creature.",
                "Other creatures you control have vigilance.",
                "{2}{W}{W}: Create a 2/1 white Cleric enchantment creature token.",
            ],
            |d, t| {
                d.creature_unless_devotion = Some(([true, false, false, false, false], 5));
                static_on(d, Scope::OtherYourCreatures, false, Keywords::VIGILANCE);
                let cleric = Effect::CreateToken { who: Who::You, def: t.cleric_enchantment, n: 1 };
                activated(d, "{2}{W}{W}", false, vec![], vec![cleric]);
            },
        ),
        // ---- Round 8: The Mimeoplasm (NL 49, DonSpider), lane T's half ----
        "Formidable Speaker" => s(
            &[
                "When this creature enters, you may discard a card. If you do, search your library for a creature card, reveal it, put it into your hand, then shuffle.",
                "{1}, {T}: Untap another target permanent.",
            ],
            |d, _| {
                let tutor = search(SearchFor::CreatureMvAtLeast(0), SearchTo::Hand);
                on(d, When::Enters, vec![], vec![Effect::MayDiscardThen, tutor]);
                let another = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    other: true,
                    ..Filter::ANY
                };
                activated(d, "{1}", true, vec![another], vec![Effect::UntapTarget(0)]);
            },
        ),
        "Six" => s(
            &[
                "Whenever Six attacks, mill three cards. You may put a land card from among them into your hand.",
                "During your turn, nonland permanent cards in your graveyard have retrace.",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Land, chosen_to: LookTo::Hand, rest_to: LookRest::Graveyard };
                on(d, When::Attacks, vec![], vec![look]);
                d.mana_ext.your_turn_graveyard_permanents_retrace = true;
            },
        ),
        "The Ancient One" => s(
            &[
                "Descend 8 — The Ancient One can't attack or block unless there are eight or more permanent cards in your graveyard.",
                "{2}{U}{B}: Draw a card, then discard a card. When you discard a card this way, target player mills cards equal to its mana value.",
            ],
            |d, _| {
                d.mana_ext.fights_only_with_descend = 8;
                let n = d.triggers.len();
                activated(
                    d,
                    "{2}{U}{B}",
                    false,
                    vec![],
                    vec![
                        draw(1),
                        Effect::LaneT8(T8Effect::DiscardOneRemembered),
                        Effect::LaneT8(T8Effect::ReflexiveWithDiscardedManaValue(n)),
                    ],
                );
                on(d, When::Never, vec![Filter::PLAYER], vec![Effect::MillAmount(0)]);
            },
        ),
        "Angel of Suffering" => s(&["If damage would be dealt to you, prevent that damage and mill twice that many cards."], |d, _| {
            d.mana_ext.damage_to_you_becomes_double_mill = true;
        }),
        "Champion of Wits" => s(
            &[
                "When this creature enters, you may draw cards equal to its power. If you do, discard two cards.",
                "Eternalize {5}{U}{U}",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![Effect::DrawSourcePower, discard(2)]);
                renew(d, "{5}{U}{U}", vec![], vec![Effect::EternalizeSelf]);
            },
        ),
        "Colossal Skyturtle" => s(
            &[
                "Flying, ward {2}",
                "Channel — {2}{G}, Discard this card: Return target card from your graveyard to your hand.",
                "Channel — {1}{U}, Discard this card: Return target creature to its owner's hand.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                let n = activated(d, "{2}{G}", false, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].from_hand_discard = true;
                let n = activated(d, "{1}{U}", false, vec![CREATURE], vec![Effect::Bounce(0)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Dreamborn Muse" => s(
            &["At the beginning of each player's upkeep, that player mills X cards, where X is the number of cards in their hand."],
            |d, _| {
                let mill = Effect::LaneT8(T8Effect::ActivePlayerMillsHandSize);
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![mill]);
            },
        ),
        "Likeness Looter" => s(
            &[
                "{T}: Draw a card, then discard a card.",
                "{X}: This creature becomes a copy of target creature card in your graveyard with mana value X, except it has flying and this ability. Activate only as a sorcery.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![draw(1), discard(1)]);
                let card = Filter { mana_value_is_x: true, ..graveyard_cards(true, Controller::You) };
                let become_copy = Effect::LaneT8(T8Effect::BecomeCopyOfSlotWithFlying(0));
                let n = activated(d, "{X}", false, vec![card], vec![become_copy]);
                d.activated[n].sorcery = true;
                // The same ability again, which only a copy has (it keeps it): "and this ability"
                // (as Thespian's Stage).
                let n = activated(d, "{X}", false, vec![card], vec![become_copy]);
                d.activated[n].sorcery = true;
                d.activated[n].copy_only = true;
                d.copy_keeps_abilities = true;
            },
        ),
        "Nuclear Fallout" => s(
            &["Each creature gets twice -X/-X until end of turn. Each player gets X rad counters."],
            |d, _| {
                let n = d.triggers.len();
                let rad = Effect::LaneT8(T8Effect::EachPlayerGetsXRad { trigger: n });
                spell(d, vec![], vec![Effect::AllCreaturesGetMinusX, Effect::AllCreaturesGetMinusX, rad]);
                // The rad trigger each player with rad counters gets (this card is its source).
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Smuggler's Surprise" => s(
            &[
                "Spree",
                "+ {2} — Mill four cards. You may put up to two creature and/or land cards from among the milled cards into your hand.",
                "+ {4}{G} — You may put up to two creature cards from your hand onto the battlefield.",
                "+ {1} — Creatures you control with power 4 or greater gain hexproof and indestructible until end of turn.",
            ],
            |d, _| {
                // Spree: one mode for each combination of the + modes, each with their total cost.
                let mill = Effect::LaneT8(T8Effect::MillThenUpToCreaturesOrLandsToHand { n: 4, up_to: 2 });
                let put = Effect::CreaturesFromHandUpTo(2);
                let keywords = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let big = Effect::PumpYoursPowerAtLeastAndGrant { min: 4, power: 0, toughness: 0, keywords };
                let cost = |c: &str| ManaCost::parse(c).expect("cost");
                d.modes = vec![
                    Ability::new(vec![], vec![mill]),
                    Ability::new(vec![], vec![put]),
                    Ability::new(vec![], vec![big]),
                    Ability::new(vec![], vec![mill, put]),
                    Ability::new(vec![], vec![mill, big]),
                    Ability::new(vec![], vec![put, big]),
                    Ability::new(vec![], vec![mill, put, big]),
                ];
                d.mode_costs = ["{2}", "{4}{G}", "{1}", "{6}{G}", "{3}", "{5}{G}", "{7}{G}"].map(cost).to_vec();
            },
        ),
        "Ukkima, Stalking Shadow" => s(
            &[
                "Partner with Cazur, Ruthless Stalker",
                "Ukkima can't be blocked.",
                "When Ukkima leaves the battlefield, it deals X damage to target player and you gain X life, where X is its power.",
            ],
            |d, _| {
                // Partner with: "When this creature enters, target player may put Cazur into their hand
                // from their library" (you, in a two-player game).
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Cazur, Ruthless Stalker"]), SearchTo::Hand)]);
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let hit = Effect::LaneT8(T8Effect::DamageTargetPlayerAndGainSourcePower(0));
                on(d, When::LeavesBattlefield, vec![Filter::PLAYER], vec![hit]);
            },
        ),
        // ---- Round 9: The Mimeoplasm's Out of the Tombs (deferred draws, game/t9.rs) ----
        "Out of the Tombs" => s(
            &[
                "At the beginning of your upkeep, put two eon counters on this enchantment, then mill cards equal to the number of eon counters on it.",
                "If you would draw a card while your library has no cards in it, instead return a creature card from your graveyard to the battlefield. If you can't, you lose the game.",
            ],
            |d, _| {
                let mill = Effect::LaneT8(T8Effect::MillPerKindCounter);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(2), mill]);
                d.mana_ext.empty_library_draw_returns_creature = true;
            },
        ),
        _ => None,
    }
}

pub const PG_T7_SCRIPTED: &[&str] = &[
    "Ajani, Sleeper Agent",
    "Blighted Agent",
    "Bloated Contaminator",
    "Cankerbloom",
    "Contaminant Grafter",
    "Ezuri, Stalker of Spheres",
    "Ichor Rats",
    "Infectious Bite",
    "Infectious Inquiry",
    "Metastatic Evangel",
    "Norn's Decree",
    "Phyresis Outbreak",
    "Phyrexian Swarmlord",
    "Plague Stinger",
    "Prologue to Phyresis",
    "Skithiryx, the Blight Dragon",
    "Skrelv's Hive",
    "Skrelv, Defector Mite",
    "Venerated Rotpriest",
    "Viral Drake",
    "Viridian Corrupter",
    "Voidwing Hybrid",
    "Vraska's Fall",
    "Astral Cornucopia",
    "Contagion Engine",
    "Contentious Plan",
    "Dreamtide Whale",
    "Evolution Sage",
    "Experimental Augury",
    "Flux Channeler",
    "Radstorm",
    "Sword of Truth and Justice",
    "Tainted Observer",
    "Tezzeret's Gambit",
    "Thrummingbird",
    "Unnatural Restoration",
    "Vorinclex, Monstrous Raider",
    "Heliod, God of the Sun",
    "Formidable Speaker",
    "Six",
    "The Ancient One",
    "Angel of Suffering",
    "Champion of Wits",
    "Colossal Skyturtle",
    "Dreamborn Muse",
    "Likeness Looter",
    "Nuclear Fallout",
    "Smuggler's Surprise",
    "Ukkima, Stalking Shadow",
    "Out of the Tombs",
];
