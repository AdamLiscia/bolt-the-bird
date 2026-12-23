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
