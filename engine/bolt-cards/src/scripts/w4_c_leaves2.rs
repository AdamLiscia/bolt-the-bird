//! Cards push 4 core, lane leaves2: exile and graveyard triggers, entering triggers with a test on where
//! from, abilities counted this turn, and "becomes an X/X creature" (engine:
//! bolt-core/src/game/w4c_leaves2.rs, on top of lanes p1 and dietrig).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_leaves2.rs.

use super::*;
use bolt_core::effect::{LpPdCheck, LpQEffect};
use bolt_core::game::w3c_a::{W3cACount, W3cAWho};
use bolt_core::game::w3c_g::{W3cGEffect, W3cGWhen};
use bolt_core::W4cP1Was::*;
use bolt_core::{
    W3cECards, W3cEEffect, W4cLvEffect, W4cLvSize, W4cLvWhen, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who,
    W4cP1Whose,
};
use W4cP1Who::{Any, ThisOrAnother};
use W4cP1Whose::{Anyone, You};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const fn lv(e: W4cLvEffect) -> Effect {
    Effect::LaneW4cLv(e)
}

/// "Dies or is put into exile from the battlefield."
const fn gone(who: W4cP1Who, whose: W4cP1Whose, was: &'static [W4cP1Was]) -> When {
    When::LaneW4cP1(W4cP1When::new(W4cP1Event::DiesOrExiled, who, whose, was))
}

/// The source has these while it has at least `n` counters of any kind.
fn with_counters(d: &mut CardDef, n: i32, subtype: &'static str, keywords: Keywords) {
    static_on(d, Scope::This, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    s.condition = Some(StaticCondition::W4cLvCountersAtLeast(n));
    s.subtype = Some(subtype);
}

/// "Target activated or triggered ability".
const ABILITY: Filter = Filter {
    abilities: true,
    spells: false,
    ..SPELL
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- exiled from the battlefield ----
        "Psychomancer" => s(
            &["Harbinger of Despair — Whenever this creature or another nontoken artifact you control is put into a graveyard from the battlefield or is put into exile from the battlefield, target opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 };
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, gone(ThisOrAnother, You, &[Artifact, Nontoken]), vec![OPPONENT], vec![lose, gain]);
            },
        ),
        "Shard of the Void Dragon" => s(
            &[
                "Spear of the Void Dragon — Whenever this creature attacks, each opponent sacrifices a nonland permanent of their choice.",
                "Matter Absorption — Whenever an artifact is put into a graveyard from the battlefield or is put into exile from the battlefield, put two +1/+1 counters on this creature.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![lv(W4cLvEffect::OpponentsSacrificeNonland)]);
                on(d, gone(Any, Anyone, &[Artifact]), vec![], vec![Effect::CountersSelf { n: 2 }]);
            },
        ),
        "Soulherder" => s(
            &[
                "Whenever a creature is exiled from the battlefield, put a +1/+1 counter on this creature.",
                "At the beginning of your end step, you may exile another target creature you control, then return that card to the battlefield under its owner's control.",
            ],
            |d, _| {
                let exiled = W4cP1When::new(W4cP1Event::Exiled, Any, Anyone, &[Creature]);
                on(d, When::LaneW4cP1(exiled), vec![], vec![Effect::CountersSelf { n: 1 }]);
                let other = Filter { other: true, ..YOUR_CREATURE };
                may(d, When::EndStep { your_turn_only: true }, vec![other], vec![Effect::BlinkSlotToOwner(0)]);
            },
        ),
        "Hero of Bretagard" => s(
            &[
                "Whenever one or more cards are put into exile from your hand or a spell or ability you control exiles one or more permanents from the battlefield, put that many +1/+1 counters on this creature.",
                "As long as this creature has five or more counters on it, it has flying and is an Angel in addition to its other types.",
                "As long as this creature has ten or more counters on it, it has indestructible and is a God in addition to its other types.",
            ],
            |d, _| {
                on(d, When::LaneW4cLv(W4cLvWhen::CardsExiled), vec![], vec![Effect::CountersSelfAmount]);
                with_counters(d, 5, "Angel", Keywords::FLYING);
                with_counters(d, 10, "God", Keywords::INDESTRUCTIBLE);
            },
        ),
        // ---- from the graveyard ----
        "Vanguard of the Restless" => s(
            &[
                "Spirits you control get +1/+1 for each time you've cast your commander from the command zone this game.",
                "Whenever a Spirit you control enters, you may pay {2}{W}. If you do, return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                static_on(d, Scope::W4cLvYourSubtype("Spirit"), false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (1, 1);
                s.scale = Some(W3cACount::CommanderCasts(W3cAWho::You).scale());
                let pay = Effect::MayPay(ManaCost::parse("{2}{W}").expect("cost"));
                let back = lv(W4cLvEffect::ReturnSource { attacking: false });
                on(d, When::LaneW4cLv(W4cLvWhen::InGraveyardSubtypeEnters("Spirit")), vec![], vec![pay, back]);
            },
        ),
        "Interceptor, Shadow's Hound" => s(
            &[
                "Assassins you control have menace.",
                "Whenever you attack with one or more legendary creatures, you may pay {2}{B}. If you do, return this card from your graveyard to the battlefield tapped and attacking.",
            ],
            |d, _| {
                static_on(d, Scope::W4cLvYourSubtype("Assassin"), false, Keywords::MENACE);
                let pay = Effect::MayPay(ManaCost::parse("{2}{B}").expect("cost"));
                let back = lv(W4cLvEffect::ReturnSource { attacking: true });
                on(d, When::LaneW4cLv(W4cLvWhen::InGraveyardYouAttackWithLegendary), vec![], vec![pay, back]);
            },
        ),
        // ---- entering, and where from ----
        // The two halves of the "or" never happen in one event, so they're two triggers.
        "The Lost and the Damned" => s(
            &["Whenever a land you control enters from anywhere other than your hand or you cast a spell from anywhere other than your hand, create a 3/3 red Spawn creature token."],
            |d, t| {
                let spawn = Effect::CreateToken { who: Who::You, def: t.spawn_3, n: 1 };
                on(d, When::LaneW4cLv(W4cLvWhen::LandEntersNotFromHand), vec![], vec![spawn]);
                on(d, When::LpPbYouCastNotFromHand, vec![], vec![spawn]);
            },
        ),
        "Chainer, Nightmare Adept" => s(
            &[
                "Discard a card: You may cast a creature spell from your graveyard this turn. Activate only once each turn.",
                "Whenever a nontoken creature you control enters, if you didn't cast it from your hand, it gains haste until your next turn.",
            ],
            |d, _| {
                let cast = W3cEEffect::PermitThisTurn { cards: W3cECards::Creature, one: true };
                let n = activated(d, "", false, vec![], vec![Effect::LaneW3cE(cast)]);
                d.activated[n].discard_any_card = true;
                d.activated[n].once_each_turn = true;
                let haste = lv(W4cLvEffect::ItGainsUntilYourNextTurn(Keywords::HASTE));
                on(d, When::LaneW4cLv(W4cLvWhen::NontokenCreatureEntersNotCastFromHand), vec![], vec![haste]);
            },
        ),
        // ---- how often this turn ----
        // Trigger 0 is the delayed one.
        "Dragon Whelp" => s(
            &["{R}: This creature gets +1/+0 until end of turn. If this ability has been activated four or more times this turn, sacrifice this creature at the beginning of the next end step."],
            |d, _| {
                on(d, When::Never, vec![], vec![lv(W4cLvEffect::SacrificeSource)]);
                let four = lv(W4cLvEffect::IfActivatedAtNextEnd { times: 4, trigger: 0 });
                activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }, four]);
            },
        ),
        "Rumor Gatherer" => s(
            &["Alliance — Whenever another creature you control enters, scry 1. If this is the second time this ability has resolved this turn, draw a card instead."],
            |d, _| {
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                const SCRY: &[Effect] = &[Effect::Scry { n: 1 }];
                let e = W4cLvEffect::ByResolution { nth: 2, then: DRAW, otherwise: SCRY };
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![lv(e)]);
            },
        ),
        // ---- becomes an X/X creature ----
        "Ebony Fly" => s(
            &[
                "This artifact enters tapped.",
                "{T}: Add {C}.",
                "{4}: Roll a d6. Until end of turn, you may have this artifact become an X/X Insect artifact creature with flying, where X is the result.",
                "Whenever this artifact attacks, another target attacking creature gains flying until end of turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                colorless(d);
                const THEN: &[Effect] = &[
                    Effect::MayContinue,
                    lv(W4cLvEffect::SourceBecomes {
                        size: W4cLvSize::Amount,
                        subtypes: &["Insect"],
                        keywords: Keywords::FLYING,
                        artifact: true,
                    }),
                ];
                let roll = Effect::LaneW3cG(W3cGEffect::Roll { n: 1, sides: 6, then: THEN });
                activated(d, "{4}", false, vec![], vec![roll]);
                let other = Filter { other: true, attacking: true, ..CREATURE };
                on(d, When::Attacks, vec![other], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
            },
        ),
        "Gideon, Champion of Justice" => s(
            &[
                "+1: Put a loyalty counter on Gideon for each creature target opponent controls.",
                "0: Until end of turn, Gideon becomes a Human Soldier creature with power and toughness each equal to the number of loyalty counters on him and gains indestructible. He's still a planeswalker. Prevent all damage that would be dealt to him this turn.",
                "−15: Exile all other permanents.",
            ],
            |d, _| {
                loyalty(d, 1, Ability::new(vec![OPPONENT], vec![lv(W4cLvEffect::LoyaltyPerCreatureOf(0))]));
                let soldier = lv(W4cLvEffect::SourceBecomes {
                    size: W4cLvSize::Loyalty,
                    subtypes: &["Human", "Soldier"],
                    keywords: Keywords::INDESTRUCTIBLE,
                    artifact: false,
                });
                loyalty(d, 0, Ability::new(vec![], vec![soldier, lv(W4cLvEffect::PreventDamageToSource)]));
                loyalty(d, -15, Ability::new(vec![], vec![lv(W4cLvEffect::ExileAllOthers)]));
            },
        ),
        // ---- counter an ability ----
        "Green Slime" => s(
            &[
                "When this creature enters, counter target activated or triggered ability from an artifact or enchantment source. If a permanent's ability is countered this way, destroy that permanent.",
                "Foretell {G}",
            ],
            |d, _| {
                let ability = Filter { lp_pd_check: LpPdCheck::W4cLvAbilityOfArtifactOrEnchantment, ..ABILITY };
                on(d, When::Enters, vec![ability], vec![lv(W4cLvEffect::CounterAbility { slot: 0, destroy: true })]);
                d.mana_ext.foretell = ManaCost::parse("{G}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Nimble Obstructionist" => s(
            &["Cycling {2}{U}", "When you cycle this card, counter target activated or triggered ability you don't control."],
            |d, _| {
                let n = activated(d, "{2}{U}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                let ability = Filter { controller: Controller::Opponent, ..ABILITY };
                on(d, When::YouCycleThis, vec![ability], vec![lv(W4cLvEffect::CounterAbility { slot: 0, destroy: false })]);
            },
        ),
        "Kadena's Silencer" => s(
            &["When this creature is turned face up, counter all abilities your opponents control.", "Megamorph {1}{U}"],
            |d, _| {
                on(d, When::TurnedFaceUp, vec![], vec![lv(W4cLvEffect::CounterOpponentsAbilities)]);
                d.morph = ManaCost::parse("{1}{U}");
                d.lp_pb.w4clv_megamorph = true;
            },
        ),
        "Unsettled Mariner" => s(
            &[
                "Changeling",
                "Whenever you or a permanent you control becomes the target of a spell or ability an opponent controls, counter that spell or ability unless its controller pays {1}.",
            ],
            |d, _| {
                d.changeling = true;
                let when = When::LaneW4cLv(W4cLvWhen::YouOrYoursTargetedByOpponent);
                on(d, when, vec![], vec![lv(W4cLvEffect::CounterItUnlessPays(1))]);
            },
        ),
        // ---- emblems ----
        "Jaya Ballard" => s(
            &[
                "+1: Add {R}{R}{R}. Spend this mana only to cast instant or sorcery spells.",
                "+1: Discard up to three cards, then draw that many cards.",
                "−8: You get an emblem with \"You may cast instant and sorcery spells from your graveyard. If a spell cast this way would be put into your graveyard, exile it instead.\"",
            ],
            |d, _| {
                loyalty(d, 1, Ability::new(vec![], vec![lv(W4cLvEffect::RedForInstantsAndSorceries(3))]));
                loyalty(d, 1, Ability::new(vec![], vec![Effect::DiscardUpToThenDrawThatMany(3)]));
                loyalty(d, -8, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::W4cLvCastFromGraveyard)]));
            },
        ),
        "Ajani Steadfast" => s(
            &[
                "+1: Until end of turn, up to one target creature gets +1/+1 and gains first strike, vigilance, and lifelink.",
                "−2: Put a +1/+1 counter on each creature you control and a loyalty counter on each other planeswalker you control.",
                "−7: You get an emblem with \"If a source would deal damage to you or a planeswalker you control, prevent all but 1 of that damage.\"",
            ],
            |d, _| {
                let keywords = Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE).with(Keywords::LIFELINK);
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                loyalty(d, 1, up_to(vec![CREATURE], vec![pump, Effect::Grant { slot: 0, keywords }]));
                let counters = Effect::CountersAll { who: Who::You, n: 1 };
                let each = Effect::LaneLpQ(LpQEffect::LoyaltyEachOtherPlaneswalker);
                loyalty(d, -2, Ability::new(vec![], vec![counters, each]));
                loyalty(d, -7, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::W4cLvAllButOneDamage)]));
            },
        ),
        // ---- dice and coins ----
        "Mr. House, President and CEO" => s(
            &[
                "Whenever you roll a 4 or higher, create a 3/3 colorless Robot artifact creature token. If you rolled 6 or higher, instead create that token and a Treasure token.",
                "{4}, {T}: Roll a six-sided die plus an additional six-sided die for each mana from Treasures spent to activate this ability.",
            ],
            |d, t| {
                let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_3_3_artifact"), n: 1 };
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                // The card pools are built once per process, so this leaks one small list, once.
                let six = Effect::LaneW3cG(W3cGEffect::IfAmountAtLeast(6, Box::leak(Box::new([treasure]))));
                on(d, When::LaneW4cLv(W4cLvWhen::YouRollAtLeast(4)), vec![], vec![robot, six]);
                activated(d, "{4}", true, vec![], vec![lv(W4cLvEffect::RollD6PerTreasureMana)]);
            },
        ),
        // These games have no planar deck, so a planar die's result does nothing (`W3cGEffect::PlanarDie`):
        // rolling one more and ignoring one leaves the same number of rolls, and nothing else to show.
        "Ichor Elixir" => s(
            &["If you would roll one or more planar dice, instead roll that many planar dice plus one and ignore one.", "{T}: Add {C}{C}."],
            |d, _| {
                colorless(d);
                d.mana_amount = 2;
            },
        ),
        "Karplusan Minotaur" => s(
            &[
                "Cumulative upkeep—Flip a coin.",
                "Whenever you win a coin flip, this creature deals 1 damage to any target.",
                "Whenever you lose a coin flip, this creature deals 1 damage to any target of an opponent's choice.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![lv(W4cLvEffect::CumulativeUpkeepFlip)]);
                let hit = damage(1, Recipient::Target(0));
                on(d, When::W3cG(W3cGWhen::YouWinFlip), vec![Filter::ANY], vec![hit]);
                on(d, When::W3cG(W3cGWhen::YouLoseFlip), vec![Filter::ANY], vec![hit]);
                d.lp_pb.w4clv_opponent_targets = Some(2);
            },
        ),
        "Yusri, Fortune's Flame" => s(
            &["Whenever Yusri attacks, choose a number between 1 and 5. Flip that many coins. For each flip you win, draw a card. For each flip you lose, Yusri deals 2 damage to you. If you won five flips this way, you may cast spells from your hand this turn without paying their mana costs."],
            |d, _| on(d, When::Attacks, vec![], vec![lv(W4cLvEffect::ChooseFlips)]),
        ),
        _ => None,
    }
}

pub const W4_C_LEAVES2_SCRIPTED: &[&str] = &[
    "Psychomancer",
    "Shard of the Void Dragon",
    "Soulherder",
    "Hero of Bretagard",
    "Vanguard of the Restless",
    "Interceptor, Shadow's Hound",
    "The Lost and the Damned",
    "Chainer, Nightmare Adept",
    "Dragon Whelp",
    "Rumor Gatherer",
    "Ebony Fly",
    "Gideon, Champion of Justice",
    "Green Slime",
    "Nimble Obstructionist",
    "Kadena's Silencer",
    "Unsettled Mariner",
    "Jaya Ballard",
    "Ajani Steadfast",
    "Mr. House, President and CEO",
    "Ichor Elixir",
    "Karplusan Minotaur",
    "Yusri, Fortune's Flame",
];
