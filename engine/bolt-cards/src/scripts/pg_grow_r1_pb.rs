//! pool-grow round 1, pb's half (the second half alphabetically of grow_rounds.json[0]): cards grown
//! into the CMD pool past its tokens (assets/CMD_oracle_ext.json, appended by pa). Engine pieces in
//! game/lp_pb.rs (`Grow*`); tests in tests/pg_grow_r1_pb.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Pawpatch Formation" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target creature with flying.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Draw a card. Create a Food token.",
            ],
            |d, t| {
                let flier = Filter {
                    creature_needs_flying: true,
                    ..CREATURE
                };
                let food = Effect::CreateToken {
                    who: Who::You,
                    def: t.food,
                    n: 1,
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![flier], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![draw(1), food]),
                    ],
                )
            },
        ),
        "Pongify" => s(
            &["Destroy target creature. It can't be regenerated. Its controller creates a 3/3 green Ape creature token."],
            |d, t| {
                let ape = Effect::CreateToken {
                    who: Who::ControllerOf(0),
                    def: t.grown("ape_3_3_green"),
                    n: 1,
                };
                spell(d, vec![CREATURE], vec![Effect::DestroyNoRegen(0), ape]);
            },
        ),
        "Quietus Spike" => s(
            &[
                "Equipped creature has deathtouch.",
                "Whenever equipped creature deals combat damage to a player, that player loses half their life, rounded up.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::DEATHTOUCH);
                let half = lane(LpPbEffect::GrowLoseHalfLife(Who::OpponentThatPlayer));
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![half]);
                equip(d, "{3}");
            },
        ),
        "Razorkin Needlehead" => s(
            &[
                "This creature has first strike during your turn.",
                "Whenever an opponent draws a card, this creature deals 1 damage to them.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                on(d, When::OpponentDraws, vec![], vec![damage(1, Recipient::OpponentThatPlayer)]);
            },
        ),
        "Retreat to Kazandu" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, choose one \u{2014}",
                "\u{2022} Put a +1/+1 counter on target creature.",
                "\u{2022} You gain 2 life.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::LandYouControlEnters,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]),
                    ],
                )
            },
        ),
        "Rograkh, Son of Rohgahh" => s(&["Partner"], |_, _| {
            // "Partner" is deck building only (CR 702.124).
        }),
        "Sarevok, Deathbringer" => s(
            &[
                "At the beginning of each player's end step, if no permanents left the battlefield this turn, that player loses X life, where X is Sarevok's power.",
                "Choose a Background",
            ],
            |d, _| {
                // CR 603.4: an intervening "if", checked as it triggers and as it resolves. "That
                // player" is the player whose end step it is. "Choose a Background" is deck
                // building (a second commander).
                let each = When::EndStep { your_turn_only: false };
                let lose = vec![Effect::LoseLifeSourcePower(Who::ActivePlayer)];
                conditional(d, each, Condition::GrowNoPermanentLeftThisTurn, vec![], lose);
            },
        ),
        "Sazh's Chocobo" => s(
            &["Landfall \u{2014} Whenever a land you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Squirrel Sanctuary" => s(
            &[
                "When this enchantment enters, create a 1/1 green Squirrel creature token.",
                "Whenever a nontoken creature you control dies, you may pay {1}. If you do, return this enchantment to its owner's hand.",
            ],
            |d, t| {
                let squirrel = Effect::CreateToken {
                    who: Who::You,
                    def: t.squirrel,
                    n: 1,
                };
                on(d, When::Enters, vec![], vec![squirrel]);
                let one = ManaCost::parse("{1}").expect("a mana cost");
                // An enchantment: "another" in the When is vacuous.
                let back = vec![Effect::MayPay(one), Effect::BounceSelf];
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], back);
            },
        ),
        "Stormfist Crusader" => s(
            &["At the beginning of your upkeep, each player draws a card and loses 1 life."],
            |d, _| {
                let effects = vec![
                    draw(1),
                    Effect::Draw {
                        who: Who::EachOpponent,
                        n: 1,
                    },
                    Effect::LoseLife { who: Who::You, n: 1 },
                    Effect::LoseLife {
                        who: Who::EachOpponent,
                        n: 1,
                    },
                ];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Sunblast Angel" => s(&["When this creature enters, destroy all tapped creatures."], |d, _| {
            on(d, When::Enters, vec![], vec![lane(LpPbEffect::GrowDestroyAllTappedCreatures)]);
        }),
        "Sword of Fire and Ice" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from red and from blue.",
                "Whenever equipped creature deals combat damage to a player, this Equipment deals 2 damage to any target and you draw a card.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                // WUBRG: blue and red (CR 702.16).
                d.statics.last_mut().expect("just added").protection = [false, true, false, true, false];
                let effects = vec![damage(2, Recipient::Target(0)), draw(1)];
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![Filter::ANY], effects);
                equip(d, "{2}");
            },
        ),
        "Thalia's Lancers" => s(
            &["When this creature enters, you may search your library for a legendary card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::GrowLegendary, SearchTo::Hand)]),
        ),
        "Thrasios, Triton Hero" => s(
            &[
                "{4}: Scry 1, then reveal the top card of your library. If it's a land card, put it onto the battlefield tapped. Otherwise, draw a card.",
                "Partner",
            ],
            |d, _| {
                let reveal = lane(LpPbEffect::GrowRevealTopLandTappedElseDraw);
                activated(d, "{4}", false, vec![], vec![Effect::Scry { n: 1 }, reveal]);
                // "Partner" is deck building only (CR 702.124).
            },
        ),
        "Valley Mightcaller" => s(
            &["Whenever another Frog, Rabbit, Raccoon, or Squirrel you control enters, put a +1/+1 counter on this creature."],
            |d, _| {
                const KIN: &[&str] = &["Frog", "Rabbit", "Raccoon", "Squirrel"];
                on(d, When::AnotherYouControlEntersWithAnySubtype(KIN), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Winter, Misanthropic Guide" => s(
            &[
                "Ward {2}",
                "At the beginning of your upkeep, each player draws two cards.",
                "Delirium \u{2014} As long as there are four or more card types among cards in your graveyard, each opponent's maximum hand size is equal to seven minus the number of those card types.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let draws = vec![
                    draw(2),
                    Effect::Draw {
                        who: Who::EachOpponent,
                        n: 2,
                    },
                ];
                on(d, When::Upkeep { your_turn_only: true }, vec![], draws);
                // Read at cleanup (`Game::max_hand`, CR 514.1).
                d.lp_pb.opponents_hand_seven_minus_types = true;
            },
        ),
        "Ziatora, the Incinerator" => s(
            &["At the beginning of your end step, you may sacrifice another creature. When you do, Ziatora deals damage equal to that creature's power to any target and you create three Treasure tokens."],
            |d, t| {
                // CR 603.12: "when you do" is a reflexive trigger (trigger 1), its amount the
                // sacrificed creature's last-known power.
                let end = When::EndStep { your_turn_only: true };
                let sac = vec![Effect::MaySacrificeAnother, lane(LpPbEffect::GrowReflexiveSacrificedPower(1))];
                on(d, end, vec![], sac);
                let treasures = Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 3,
                };
                let hit = lane(LpPbEffect::SourceDamageSlotAmount(0));
                on(d, When::Never, vec![Filter::ANY], vec![hit, treasures]);
            },
        ),
        _ => None,
    }
}

/// The cards scripted here.
pub const PG_GROW_R1_PB_SCRIPTED: &[&str] = &[
    "Pawpatch Formation",
    "Pongify",
    "Quietus Spike",
    "Razorkin Needlehead",
    "Retreat to Kazandu",
    "Rograkh, Son of Rohgahh",
    "Sarevok, Deathbringer",
    "Sazh's Chocobo",
    "Squirrel Sanctuary",
    "Stormfist Crusader",
    "Sunblast Angel",
    "Sword of Fire and Ice",
    "Thalia's Lancers",
    "Thrasios, Triton Hero",
    "Valley Mightcaller",
    "Winter, Misanthropic Guide",
    "Ziatora, the Incinerator",
];
