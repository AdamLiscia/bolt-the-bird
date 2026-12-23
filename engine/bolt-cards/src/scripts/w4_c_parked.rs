//! Cards push 4, lane parked: cards of the lanes pc2, pc11 and pc12 that waited for an engine piece. It
//! uses the lanes p4, restrict, mass and cond, and adds nothing to the engine.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_parked.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWho as W};
use bolt_core::{
    LpQEffect, W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds, W4cCond, W4cCondEffect, W4cMassAct, W4cMassEffect,
    W4cMassKind, W4cMassTest, W4cMassWho, W4cP4Count, W4cP4Effect, W4cP4From as From, W4cP4How as How,
    W4cP4HowMany as Many, W4cP4If, W4cP4Look, W4cP4Match as M, W4cP4Rest as Rest, W4cP4Take as Take,
    W4cP4To as To, W4cP4Who, W4cRestrictHolds, W4cRestrictRule as Rule, W4cRestrictWhen as RuleWhen,
    W4cRestrictWho as These, W4cRestrictWhom,
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

/// The top `n` cards of your library, as lane p4's `look!`.
macro_rules! top {
    ($how:expr, $n:expr, $take:expr, $rest:expr) => {{
        const LOOK: &W4cP4Look = &W4cP4Look {
            who: W4cP4Who::You,
            from: From::Top(W4cP4Count::Fixed($n)),
            how: $how,
            takes: &[$take],
            rest: $rest,
        };
        Effect::LaneW4cP4(W4cP4Effect::Look(LOOK))
    }};
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- the top cards of the library (lane p4) ----
        "Chrome Courier" => s(
            &["When this creature enters, reveal the top two cards of your library. Put one of them into your hand and the other into your graveyard. If you put an artifact card into your hand this way, you gain 3 life."],
            |d, _| {
                let two = top!(How::Reveal, 2, Take::new(Many::Exactly(1), M::Any, To::Hand), Rest::Graveyard);
                let took = Effect::LaneW4cP4(W4cP4Effect::OnlyIf(W4cP4If::Took(M::Artifact)));
                on(d, When::Enters, vec![], vec![two, took, gain(3)]);
            },
        ),
        "Acclaimed Contender" => s(
            &["When this creature enters, if you control another Knight, look at the top five cards of your library. You may reveal a Knight, Aura, Equipment, or legendary artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                const FOUND: M = M::AnyOf(&[
                    M::Subtype("Knight"),
                    M::Subtype("Aura"),
                    M::Subtype("Equipment"),
                    M::All(&[M::Legendary, M::Artifact]),
                ]);
                let five = top!(How::Look, 5, Take::new(Many::UpTo(1), FOUND, To::Hand), Rest::BottomRandom);
                let knight = Condition::ControlAnother("Knight".to_string());
                conditional(d, When::Enters, knight, vec![], vec![five]);
            },
        ),
        "Ajani Unyielding" => s(
            &[
                "+2: Reveal the top three cards of your library. Put all nonland permanent cards revealed this way into your hand and the rest on the bottom of your library in any order.",
                "\u{2212}2: Exile target creature. Its controller gains life equal to its power.",
                "\u{2212}9: Put five +1/+1 counters on each creature you control and five loyalty counters on each other planeswalker you control.",
            ],
            |d, _| {
                const FOUND: M = M::All(&[M::Permanent, M::Not(&M::Land)]);
                let three = top!(How::Reveal, 3, Take::new(Many::All, FOUND, To::Hand), Rest::BottomAnyOrder);
                loyalty(d, 2, Ability::new(vec![], vec![three]));
                loyalty(d, -2, Ability::new(vec![CREATURE], vec![Effect::ExileControllerGainsPower(0)]));
                let mut nine = vec![Effect::CountersAll { who: Who::You, n: 5 }];
                nine.extend(vec![Effect::LaneLpQ(LpQEffect::LoyaltyEachOtherPlaneswalker); 5]);
                loyalty(d, -9, Ability::new(vec![], nine));
            },
        ),
        // ---- rules on attacking and blocking (lane restrict) ----
        "Lovestruck Beast // Heart's Desire" => s(
            &[
                "This creature can't attack unless you control a 1/1 creature.",
                "Omen: Create a 1/1 white Human creature token.",
            ],
            |d, t| {
                let alone = Rule::CantAttack(These::THIS, W4cRestrictWhom::Anyone);
                let unless = RuleWhen::Unless(W4cRestrictHolds::ControlOneOne);
                d.mana_ext.w4c_restrict.rules.push((unless, alone));
                let human = Effect::CreateToken { who: Who::You, def: t.human, n: 1 };
                omen(d, Ability::new(vec![], vec![human]));
                d.adventure = true;
            },
        ),
        "Ingenious Prodigy" => s(
            &[
                "Skulk",
                "This creature enters with X +1/+1 counters on it.",
                "At the beginning of your upkeep, if this creature has one or more +1/+1 counters on it, you may remove a +1/+1 counter from it. If you do, draw a card.",
            ],
            |d, _| {
                d.mana_ext.w4c_restrict.rules.push((RuleWhen::Always, Rule::Skulk(These::THIS)));
                d.lp_pb.w3c_h.on = true;
                d.enters_with_x_counters = true;
                const THEN: &[Effect] = &[
                    Effect::LaneW3cH(W3cHEffect::Remove {
                        from: W3cHFrom::Source,
                        kinds: W3cHKinds::PLUS,
                        n: 1,
                        up_to: false,
                    }),
                    Effect::Draw { who: Who::You, n: 1 },
                ];
                let ask = Effect::LaneW3cH(W3cHEffect::May {
                    count: W3cHCount::OnSource(W3cHKinds::PLUS),
                    at_least: 1,
                    then: THEN,
                });
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::SourceHasCounters, vec![], vec![ask]);
            },
        ),
        // ---- everything that passes some tests (lane mass) ----
        "Echoing Truth" => s(
            &["Return target nonland permanent and all other permanents with the same name as that permanent to their owners' hands."],
            |d, _| {
                let named = Effect::LaneW4cMass(W4cMassEffect::All {
                    who: W4cMassWho::Everyone,
                    tests: &[W4cMassTest::NamedLikeSlot(0)],
                    acts: &[W4cMassAct::ReturnToHand],
                });
                spell(d, vec![NONLAND], vec![named]);
            },
        ),
        "Lychguard" => s(
            &["Guardian Protocols — {3}{B}, Sacrifice this creature: Return all legendary creature cards from your graveyard to your hand."],
            |d, _| {
                const LEGENDS: &[W4cMassTest] = &[
                    W4cMassTest::OneOf(&[W4cMassKind::Creature]),
                    W4cMassTest::OneOf(&[W4cMassKind::Legendary]),
                ];
                let back = Effect::LaneW4cMass(W4cMassEffect::GraveyardToHand { tests: LEGENDS });
                let n = activated(d, "{3}{B}", false, vec![], vec![back]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- conditions (lane cond) ----
        "Primary Research" => s(
            &[
                "When this enchantment enters, return target nonland permanent card with mana value 3 or less from your graveyard to the battlefield.",
                "At the beginning of your end step, if a card left your graveyard this turn, draw a card.",
            ],
            |d, _| {
                let card = Filter {
                    permanent_cards: true,
                    nonland_cards: true,
                    max_mana_value: Some(3),
                    ..graveyard_cards(false, Controller::You)
                };
                let back = Effect::LaneW4cCond(W4cCondEffect::ReturnPermanentCard { slot: 0 });
                on(d, When::Enters, vec![card], vec![back]);
                let left = Condition::W4cCond(&W4cCond::CardLeftYourGraveyard);
                conditional(d, When::EndStep { your_turn_only: true }, left, vec![], vec![draw(1)]);
            },
        ),
        // ---- the engine as it was ----
        "Shard of the Nightbringer" => s(
            &["Drain Life — When this creature enters, if you cast it, target opponent loses half their life, rounded up. You gain life equal to the life lost this way."],
            |d, _| {
                // Kept first: the half is counted once, before the life is lost.
                let half = W3cAEffect::Keep(N::HalfUp(&N::LifeTotal(W::Slot(0)))).effect();
                let effects = vec![half, run(N::Kept, Do::LoseLife(W::Slot(0))), run(N::Kept, Do::GainLife(W::You))];
                conditional(d, When::Enters, Condition::CastIt, vec![OPPONENT], effects);
            },
        ),
        _ => None,
    }
}

pub const W4_C_PARKED_SCRIPTED: &[&str] = &[
    "Chrome Courier",
    "Acclaimed Contender",
    "Ajani Unyielding",
    "Lovestruck Beast // Heart's Desire",
    "Ingenious Prodigy",
    "Echoing Truth",
    "Lychguard",
    "Primary Research",
    "Shard of the Nightbringer",
];

// ---- Ready once merged: the claims are kept; tests in comments in tests/w4_c_parked.rs ----
//
// Battle Mammoth: ready once merged: lane p910 (`W4cP910When`, `W4cP910What`)
//     "Battle Mammoth" => s(
//         &[
//             "Whenever a permanent you control becomes the target of a spell or ability an opponent controls, you may draw a card.",
//             "Foretell {2}{G}{G}",
//         ],
//         |d, _| {
//             let aimed_at = When::W4cP910(W4cP910When::YoursTargetedByOpponent(W4cP910What::Any));
//             may(d, aimed_at, vec![], vec![draw(1)]);
//             d.mana_ext.foretell = ManaCost::parse("{2}{G}{G}");
//             let n = activated(d, "{2}", false, vec![], vec![]);
//             d.activated[n].foretell = true;
//             d.activated[n].your_turn_only = true;
//         },
//     ),
//
// Pain Distributor: ready once merged: lane p910 (`W4cP910When::OpponentArtifactDies`)
//     "Pain Distributor" => s(
//         &[
//             "Whenever a player casts their first spell each turn, they create a Treasure token.",
//             "Whenever an artifact an opponent controls is put into a graveyard from the battlefield, this creature deals 1 damage to that player.",
//         ],
//         |d, t| {
//             d.lp_pa.first_spell_each_turn_trigger = Some(d.triggers.len()); // as The Lord of Pain's
//             let treasure = run(N::Fixed(1), Do::Tokens { who: W::About, def: t.treasure });
//             on(d, When::Never, vec![], vec![treasure]);
//             let hit = run(N::Fixed(1), Do::Damage(W3cATo::Players(W::About)));
//             on(d, When::W4cP910(W4cP910When::OpponentArtifactDies { level: 0 }), vec![], vec![hit]);
//         },
//     ),
//
// Jenson Carthalion, Druid Exile: ready once merged: lane casttrig
//     "Jenson Carthalion, Druid Exile" => s(
//         &[
//             "Whenever you cast a multicolored spell, scry 1. If that spell was all colors, create a 4/4 white Angel creature token with flying and vigilance.",
//             "{5}, {T}: Add {W}{U}{B}{R}{G}.",
//         ],
//         |d, t| {
//             let cast = W4cCasttrigWhen::casts(W4cCasttrigSpell {
//                 multicolored: true,
//                 amount: W4cCasttrigAmount::Colors,
//                 ..W4cCasttrigSpell::of(W4cCasttrigWho::You, W4cCasttrigKind::Any)
//             });
//             let angel = vec![Effect::CreateToken { who: Who::You, def: t.angel_4_vigilance, n: 1 }];
//             let all_five = W4cCasttrigEffect::IfAtLeast { n: 5, then: angel.leak(), otherwise: &[] };
//             on(d, cast, vec![], vec![Effect::Scry { n: 1 }, Effect::LaneW4cCasttrig(all_five)]);
//             let wubrg = Color::ALL.iter().map(|&color| Effect::AddMana { color, n: 1 }).collect();
//             activated(d, "{5}", true, vec![], wubrg); // as Crystal Quarry
//         },
//     ),
//
// Elenda and Azor: ready once merged: lane actcost (`W4cActcostEffect::MayPayX`)
//     "Elenda and Azor" => s(
//         &[
//             "Flying, ward {2}",
//             "Whenever Elenda and Azor attacks, you may pay {X}{W}{U}{B}. If you do, draw X cards.",
//             "At the beginning of each end step, you may pay 4 life. If you do, create a number of 1/1 black Vampire Knight creature tokens with lifelink equal to the number of cards you've drawn this turn.",
//         ],
//         |d, t| {
//             d.keywords = d.keywords.with(Keywords::FLYING);
//             d.ward = ManaCost::parse("{2}");
//             let pay = W4cActcostEffect::MayPayX(W4cActcostPrice::mana(0, [1, 1, 1, 0, 0]));
//             let effects = vec![Effect::LaneW4cActcost(pay), run(N::X, Do::Draw(W::You))];
//             on(d, When::Attacks, vec![], effects);
//             let def = t.grown("vampire_knight_1_1_black_lifelink");
//             let knights = vec![run(N::Drawn(W::You), Do::Tokens { who: W::You, def })];
//             let pay = Effect::LaneW3cB(W3cBEffect::May {
//                 who: W3cBWho::You,
//                 act: W3cBAct::PayLife(4),
//                 then: knights.leak(),
//                 otherwise: &[],
//             });
//             on(d, When::EndStep { your_turn_only: false }, vec![], vec![pay]);
//         },
//     ),
//
// Exocrine: ready once merged: lane castx (X in "when this enters"). With lane count2 instead: its
// `enters_x` (`W4cCount2EntersX::Cast`) and `Condition::W4cCount2XAtLeast(5)` as Zoanthrope has. Not both.
//     "Exocrine" => s(
//         &[
//             "Ravenous",
//             "Bio-plasmic Barrage — When this creature enters, it deals X damage to each player and each other creature.",
//         ],
//         |d, _| {
//             d.enters_with_x_counters = true;
//             conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
//             let all = W3cATo::EachPlayerAndTheir(W::Everyone, W3cAWhat::CREATURE.other());
//             on(d, When::Enters, vec![], vec![run(N::X, Do::Damage(all))]);
//         },
//     ),
//
// Sporocyst: [needs:search] "search your library for up to X basic land cards, put them onto the
// battlefield TAPPED": lane count2's `W4cCount2Effect::SearchBasics` puts them in untapped, and its
// `EachSearchesBasicsTapped` has every player search. A tapped variant of the first (its state already has
// `searches_tapped`) called SearchBasicsTapped here, and then, with lane count2:
//     "Sporocyst" => s(
//         &[
//             "Ravenous",
//             "Spore Chimney — When this creature enters, search your library for up to X basic land cards, put them onto the battlefield tapped, then shuffle.",
//         ],
//         |d, _| {
//             d.subsystems.w4c_count2 = Some(Box::new(W4cCount2Ext {
//                 enters_x: Some(W4cCount2EntersX::Cast),
//                 ..W4cCount2Ext::default()
//             }));
//             d.enters_with_x_counters = true;
//             conditional(d, When::Enters, Condition::W4cCount2XAtLeast(5), vec![], vec![draw(1)]);
//             on(d, When::Enters, vec![], vec![W4cCount2Effect::SearchBasicsTapped(N::X).effect()]);
//         },
//     ),
