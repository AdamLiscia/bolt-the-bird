//! Playgroup decks, Mac lane S round 13: Kenrith (NL 426, main deck and sideboard); round 14: lane S's
//! half of The Mimeoplasm (NL 49). Heliod, God of
//! the Sun waits on its token (a new token would change the token vocabulary). Conventions: docs/lane-brief.md. Card text: assets/PG_oracle.json
//! (in the CMD pool). Tests: tests/pg_s13.rs. Engine pieces: bolt-core/src/game/s13.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{OneTypeMana, S13Effect};

/// "Each player draws a card." (the active player first: CR 101.4)
fn each_player_draws() -> Vec<Effect> {
    vec![
        Effect::Draw {
            who: Who::ActivePlayer,
            n: 1,
        },
        Effect::Draw {
            who: Who::NonActivePlayers,
            n: 1,
        },
    ]
}

/// An Aura's "Enchant creature".
fn enchant_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

const CREATURE_DISCOUNT_2: &str = "Activated abilities of creatures you control cost {2} less to activate. This effect can't reduce the mana in that cost to less than one mana.";

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Kenrith (NL 426), main deck ----
        "Agatha of the Vile Cauldron" => s(
            &[
                "Activated abilities of creatures you control cost {X} less to activate, where X is Agatha's power. This effect can't reduce the mana in that cost to less than one mana.",
                "{4}{R}{G}: Other creatures you control get +1/+1 and gain trample and haste until end of turn.",
            ],
            |d, _| {
                d.mana_ext.creature_ability_discount_power = true;
                let pump = Effect::PumpOthersAndGrant {
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::TRAMPLE.with(Keywords::HASTE),
                };
                activated(d, "{4}{R}{G}", false, vec![], vec![pump]);
            },
        ),
        "Biomancer's Familiar" => s(
            &[
                CREATURE_DISCOUNT_2,
                "{T}: The next time target creature adapts this turn, it adapts as though it had no +1/+1 counters on it.",
            ],
            |d, _| {
                d.mana_ext.creature_ability_discount = 2;
                let next = Effect::LaneS13(S13Effect::NextAdaptIgnoresCounters(0));
                activated(d, "", true, vec![CREATURE], vec![next]);
            },
        ),
        "Faerie Mastermind" => s(
            &["Whenever an opponent draws their second card each turn, you draw a card.", "{3}{U}: Each player draws a card."],
            |d, _| {
                on(d, When::OpponentDrawsSecond, vec![], vec![draw(1)]);
                activated(d, "{3}{U}", false, vec![], each_player_draws());
            },
        ),
        "Freed from the Real" => s(
            &["Enchant creature", "{U}: Tap enchanted creature.", "{U}: Untap enchanted creature."],
            |d, _| {
                enchant_creature(d);
                activated(d, "{U}", false, vec![], vec![Effect::TapAttached]);
                activated(d, "{U}", false, vec![], vec![Effect::UntapAttached]);
            },
        ),
        "Incubation Druid" => s(
            &[
                "{T}: Add one mana of any type that a land you control could produce. If this creature has a +1/+1 counter on it, add three mana of that type instead.",
                "{3}{G}{G}: Adapt 3.",
            ],
            |d, _| {
                // The type is the player's pick among what their lands could produce (CR 106.7): one
                // ability per type (WUBRG, then {C}), each offered while a land could make it.
                for t in 0..6 {
                    activated(d, "", true, vec![], vec![Effect::LaneS13(S13Effect::AddLandType(t))]);
                }
                activated(d, "{3}{G}{G}", false, vec![], vec![Effect::AdaptSelf(3)]);
            },
        ),
        "Teferi, Time Raveler" => s(
            &[
                "Each opponent can cast spells only any time they could cast a sorcery.",
                "+1: Until your next turn, you may cast sorcery spells as though they had flash.",
                "\u{2212}3: Return up to one target artifact, creature, or enchantment to its owner's hand. Draw a card.",
            ],
            |d, _| {
                d.mana_ext.opponents_cast_only_as_sorcery = true;
                let flash = Effect::LaneS13(S13Effect::SorceriesFlashUntilYourNextTurn);
                loyalty(d, 1, Ability::new(vec![], vec![flash]));
                loyalty(d, -3, up_to(vec![ART_ENCH], vec![Effect::Bounce(0), draw(1)]));
            },
        ),
        "Vigean Graftmage" => s(
            &["Graft 2", "{1}{U}: Untap target creature with a +1/+1 counter on it."],
            |d, _| {
                // Graft 2 (CR 702.58a): enters with two +1/+1 counters; "Whenever another creature
                // enters, if this permanent has a +1/+1 counter on it, you may move a +1/+1 counter
                // from this permanent onto that creature."
                d.enters_counters = Some((2, Condition::Always));
                let it = Filter {
                    triggering: true,
                    ..CREATURE
                };
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    let mut a = Ability::new(vec![it], vec![Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0))]).optional();
                    a.condition = Some(Condition::SourceHasCounters);
                    d.triggers.push(Trigger { when, ability: a });
                }
                let with_counter = Filter {
                    plus_counter: true,
                    ..CREATURE
                };
                activated(d, "{1}{U}", false, vec![with_counter], vec![Effect::UntapTarget(0)]);
            },
        ),
        "Vivi Ornitier" => s(
            &[
                "{0}: Add X mana in any combination of {U} and/or {R}, where X is Vivi Ornitier's power. Activate only during your turn and only once each turn.",
                "Whenever you cast a noncreature spell, put a +1/+1 counter on Vivi Ornitier and it deals 1 damage to each opponent.",
            ],
            |d, _| {
                let add = Effect::LaneS13(S13Effect::AddEitherPerSourcePower(Color::Blue, Color::Red));
                let n = activated(d, "{0}", false, vec![], vec![add]);
                d.activated[n].your_turn_only = true;
                d.activated[n].once_each_turn = true;
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }, damage(1, Recipient::EachOpponent)]);
            },
        ),
        // ---- Kenrith (NL 426), sideboard ----
        "Accomplished Alchemist" => s(
            &[
                "{T}: Add one mana of any color.",
                "{T}: Add X mana of any one color, where X is the amount of life you gained this turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let add = Effect::LaneS13(S13Effect::AddOneType(OneTypeMana::LifeGainedThisTurn));
                activated(d, "", true, vec![], vec![add]);
            },
        ),
        "Approach of the Second Sun" => s(
            &["If this spell was cast from your hand and you've cast another spell named Approach of the Second Sun this game, you win the game. Otherwise, put Approach of the Second Sun into its owner's library seventh from the top and you gain 7 life."],
            |d, _| spell(d, vec![], vec![Effect::LaneS13(S13Effect::ApproachOfTheSecondSun)]),
        ),
        "Arbor Adherent" => s(
            &[
                "{T}: Add one mana of any color.",
                "{T}: Add X mana of any one color, where X is the greatest toughness among other creatures you control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let add = Effect::LaneS13(S13Effect::AddOneType(OneTypeMana::GreatestOtherToughness));
                activated(d, "", true, vec![], vec![add]);
            },
        ),
        "Chromatic Orrery" => s(
            &[
                "You may spend mana as though it were mana of any color.",
                "{T}: Add {C}{C}{C}{C}{C}.",
                "{5}, {T}: Draw a card for each color among permanents you control.",
            ],
            |d, _| {
                d.mana_ext.spend_mana_as_any_color = true;
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                d.mana_amount = 5;
                let draw = Effect::LaneS13(S13Effect::DrawPerColorAmongYourPermanents);
                activated(d, "{5}", true, vec![], vec![draw]);
            },
        ),
        "Composite Golem" => s(&["Sacrifice this creature: Add {W}{U}{B}{R}{G}."], |d, _| {
            let wubrg = Color::ALL.into_iter().map(|color| Effect::AddMana { color, n: 1 }).collect();
            let n = activated(d, "", false, vec![], wubrg);
            d.activated[n].sacrifice_self = true;
        }),
        "Crab Umbra" => s(&["Enchant creature", "{2}{U}: Untap enchanted creature.", "Umbra armor"], |d, _| {
            enchant_creature(d);
            activated(d, "{2}{U}", false, vec![], vec![Effect::UntapAttached]);
            d.umbra_armor = true;
        }),
        "Pemmin's Aura" => s(
            &[
                "Enchant creature",
                "{U}: Untap enchanted creature.",
                "{U}: Enchanted creature gains flying until end of turn.",
                "{U}: Enchanted creature gains shroud until end of turn.",
                "{1}: Enchanted creature gets +1/-1 or -1/+1 until end of turn.",
            ],
            |d, _| {
                enchant_creature(d);
                activated(d, "{U}", false, vec![], vec![Effect::UntapAttached]);
                activated(d, "{U}", false, vec![], vec![Effect::GrantAttached(Keywords::FLYING)]);
                activated(d, "{U}", false, vec![], vec![Effect::GrantAttached(Keywords::SHROUD)]);
                // "+1/-1 or -1/+1": one ability per choice, picked as it's activated.
                for (power, toughness) in [(1, -1), (-1, 1)] {
                    activated(d, "{1}", false, vec![], vec![Effect::PumpAttached { power, toughness }]);
                }
            },
        ),
        "Redshift, Rocketeer Chief" => s(
            &[
                "{T}: Add X mana of any one color, where X is Redshift's power. Spend this mana only to activate abilities.",
                "Exhaust \u{2014} {10}{R}{G}: Put any number of permanent cards from your hand onto the battlefield.",
            ],
            |d, _| {
                // One ability per color (as Heronblade Elite's); its mana only pays for abilities.
                for c in Color::ALL {
                    activated(d, "", true, vec![], vec![Effect::LaneS13(S13Effect::AddAbilityManaPerPower(c))]);
                }
                // Exhaust (CR 702.177): activate only once.
                let n = activated(d, "{10}{R}{G}", false, vec![], vec![Effect::PermanentsFromHandUpTo(u8::MAX)]);
                d.activated[n].once = true;
            },
        ),
        "Training Grounds" => s(&[CREATURE_DISCOUNT_2], |d, _| d.mana_ext.creature_ability_discount = 2),
        // ---- The Mimeoplasm (NL 49, DonSpider), lane S's half ----
        "The Mimeoplasm" => s(
            &["As The Mimeoplasm enters, you may exile two creature cards from graveyards. If you do, it enters as a copy of one of those cards with a number of additional +1/+1 counters on it equal to the power of the other card."],
            |d, _| d.zones.enters_as_copy_of_exiled_graveyard_creature = true,
        ),
        "Hermit Druid" => s(
            &["{G}, {T}: Reveal cards from the top of your library until you reveal a basic land card. Put that card into your hand and all other cards revealed this way into your graveyard."],
            |d, _| {
                activated(d, "{G}", true, vec![], vec![Effect::LaneS13(S13Effect::RevealUntilBasicLandRestGraveyard)]);
            },
        ),
        "Grisly Salvage" => s(
            &["Reveal the top five cards of your library. You may put a creature or land card from among them into your hand. Put the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::CreatureOrLand, chosen_to: LookTo::Hand, rest_to: LookRest::Graveyard };
                spell(d, vec![], vec![look]);
            },
        ),
        "Forbidden Alchemy" => s(
            &["Look at the top four cards of your library. Put one of them into your hand and the rest into your graveyard.", "Flashback {6}{B}"],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                spell(d, vec![], vec![look]);
                d.flashback = ManaCost::parse("{6}{B}");
            },
        ),
        "Cemetery Tampering" => s(
            &[
                "Hideaway 5",
                "At the beginning of your upkeep, you may mill three cards. Then if there are twenty or more cards in your graveyard, you may play the exiled card without paying its mana cost.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Hideaway(5)]);
                // Two upkeep triggers, the later-listed resolving first: the optional mill, then the
                // graveyard check (whether or not you milled) and the free-play window.
                let upkeep = When::Upkeep { your_turn_only: true };
                on(d, upkeep, vec![], vec![Effect::LaneS13(S13Effect::PlayHideawayIfGraveyardAtLeast(20))]);
                may(d, upkeep, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
            },
        ),
        "Midnight Tilling" => s(
            &["Mill four cards, then you may return a permanent card from among them to your hand."],
            |d, _| spell(d, vec![], vec![Effect::LaneS13(S13Effect::MillMayReturnPermanent(4))]),
        ),
        "Squirming Emergence" => s(
            &["Fathomless descent \u{2014} Return to the battlefield target nonland permanent card in your graveyard with mana value less than or equal to the number of permanent cards in your graveyard."],
            |d, _| {
                let card = Filter {
                    permanent_cards: true,
                    nonland_cards: true,
                    mana_value_at_most_your_graveyard_permanents: true,
                    ..graveyard_cards(false, Controller::You)
                };
                spell(d, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Terror Tide" => s(
            &["Fathomless descent \u{2014} All creatures get -X/-X until end of turn, where X is the number of permanent cards in your graveyard."],
            |d, _| spell(d, vec![], vec![Effect::LaneS13(S13Effect::AllCreaturesMinusYourGraveyardPermanents)]),
        ),
        "Titanoth Rex" => s(
            &["Cycling {1}{G}", "When you cycle this card, put a trample counter on target creature you control."],
            |d, _| {
                let n = activated(d, "{1}{G}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                let trample = Effect::KeywordCounter { slot: 0, keywords: Keywords::TRAMPLE };
                on(d, When::YouCycleThis, vec![YOUR_CREATURE], vec![trample]);
            },
        ),
        "Tyrranax Rex" => s(&["This spell can't be countered.", "Trample, ward {4}, haste", "Toxic 4"], |d, _| {
            d.uncounterable = true;
            d.keywords = d.keywords.with(Keywords::TRAMPLE).with(Keywords::HASTE);
            d.ward = ManaCost::parse("{4}");
            d.toxic = 4;
        }),
        "Thirst for Identity" => s(&["Draw three cards. Then discard two cards unless you discard a creature card."], |d, _| {
            spell(d, vec![], vec![draw(3), Effect::DiscardTwoUnlessCreature])
        }),
        _ => None,
    }
}

pub const PG_S13_SCRIPTED: &[&str] = &[
    // Kenrith (NL 426), main deck
    "Agatha of the Vile Cauldron",
    "Biomancer's Familiar",
    "Faerie Mastermind",
    "Freed from the Real",
    "Incubation Druid",
    "Teferi, Time Raveler",
    "Vigean Graftmage",
    "Vivi Ornitier",
    // Kenrith (NL 426), sideboard
    "Accomplished Alchemist",
    "Approach of the Second Sun",
    "Arbor Adherent",
    "Chromatic Orrery",
    "Composite Golem",
    "Crab Umbra",
    "Pemmin's Aura",
    "Redshift, Rocketeer Chief",
    "Training Grounds",
    // The Mimeoplasm (NL 49), lane S's half
    "The Mimeoplasm",
    "Hermit Druid",
    "Grisly Salvage",
    "Forbidden Alchemy",
    "Cemetery Tampering",
    "Midnight Tilling",
    "Squirming Emergence",
    "Terror Tide",
    "Titanoth Rex",
    "Tyrranax Rex",
    "Thirst for Identity",
];
