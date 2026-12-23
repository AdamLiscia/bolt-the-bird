//! Cards push 4, core lane ready3: cards of lane PC15 that waited for other core lanes' pieces
//! (casttrig, count2, p11, scope with p5, small, type). No engine piece of its own.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_ready3.rs.

use super::*;
use bolt_core::effect::{W3cCEffect, W3cObjs, W3cRider, W3cTokens, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_c::{w3c_also, w3c_set_pt};
use bolt_core::game::w4c_count2::{W4cCount2Count, W4cCount2Ext};
use bolt_core::{
    P5Is, P5Static, W4cBecome, W4cCasttrigAmount, W4cCasttrigKind, W4cCasttrigSpell, W4cCasttrigWhen,
    W4cCasttrigWho, W4cP11Check, W4cSmallEffect, W4cSmallThan, W4cTypeEffect, W4cTypeWho,
};

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Brenard's token: "a 1/1 Food Golem artifact creature in addition to its other types and it has
/// '{2}, {T}, Sacrifice this token: You gain 3 life.'"
fn food_golem(c: &mut CardDef) {
    w3c_set_pt(c, 1, 1);
    (c.types.artifact, c.types.creature) = (true, true);
    w3c_also(c, &["Food", "Golem"]);
    let eat = vec![Effect::GainLife { who: Who::You, n: 3 }];
    let n = activated(c, "{2}", true, vec![], eat);
    c.activated[n].sacrifice_self = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ancient Cornucopia" => s(
            &[
                "Whenever you cast a spell that's one or more colors, you may gain 1 life for each of that spell's colors. Do this only once each turn.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                let cast = W4cCasttrigWhen::casts(W4cCasttrigSpell {
                    colors: &[0, 1, 2, 3, 4],
                    amount: W4cCasttrigAmount::Colors,
                    ..W4cCasttrigSpell::of(W4cCasttrigWho::You, W4cCasttrigKind::Any)
                });
                // Saying no doesn't use it up: a later spell this turn asks again.
                let gain = vec![
                    Effect::StopIfDoneThisTurn,
                    Effect::MayContinue,
                    Effect::MarkDoneThisTurn,
                    Effect::GainLifeAmount,
                ];
                on(d, cast, vec![], gain);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Greven, Predator Captain" => s(
            &[
                "Greven gets +X/+0, where X is the amount of life you've lost this turn.",
                "Whenever Greven attacks, you may sacrifice another creature. If you do, you draw cards equal to that creature's power and you lose life equal to that creature's toughness.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 0, Some(N::LifeLost(W::You).scale()));
                d.subsystems.w4c_count2 = Some(Box::new(W4cCount2Ext {
                    counts_sacrificed: true,
                    ..W4cCount2Ext::default()
                }));
                let draws = run(W4cCount2Count::SacrificedPower.count(), Do::Draw(W::You));
                let loses = run(W4cCount2Count::SacrificedToughness.count(), Do::LoseLife(W::You));
                on(d, When::Attacks, vec![], vec![Effect::MaySacrificeAnother, draws, loses]);
            },
        ),
        "Runic Repetition" => s(
            &["Return target exiled card with flashback you own to your hand."],
            |d, _| {
                // The filter takes no zone of its own, so only the exiled cards of `OrExiled`.
                let card = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    w4c_p11: &[W4cP11Check::OrExiled(&[W4cP11Check::Flashback, W4cP11Check::OwnedByYou])],
                    ..Filter::ANY
                };
                spell(d, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Sanctum of Eternity" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}: Return target commander you own from the battlefield to your hand. Activate only during your turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                let commander = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    w4c_p11: &[W4cP11Check::Commander, W4cP11Check::OwnedByYou],
                    ..Filter::ANY
                };
                let n = activated(d, "{2}", true, vec![commander], vec![Effect::Bounce(0)]);
                d.activated[n].your_turn_only = true;
            },
        ),
        // Bestow (CR 702.103) as Boon Satyr's.
        "Kestia, the Cultivator" => s(
            &[
                "Bestow {3}{G}{W}{U}",
                "Enchanted creature gets +4/+4.",
                "Whenever an enchanted creature or enchantment creature you control attacks, draw a card.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{3}{G}{W}{U}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                attached(d, false, 4, 4, Keywords::NONE);
                // One group, so a creature that's both draws once.
                let group = &[
                    P5Is::You,
                    P5Is::Creature,
                    P5Is::Any(&[P5Is::Enchanted, P5Is::Enchantment]),
                ];
                on(d, When::W4cScopeGroupAttacks(group), vec![], vec![draw(1)]);
            },
        ),
        "Master of Predicaments" => s(
            &["Whenever this creature deals combat damage to a player, choose a card in your hand. That player guesses whether the card's mana value is greater than 4. If the player guessed wrong, you may cast the card without paying its mana cost."],
            |d, _| {
                d.lp_pb.w4c_small.on = true;
                let guess = W4cSmallEffect::GuessCardValue {
                    than: W4cSmallThan::Fixed(4),
                    clue: None,
                };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneW4cSmall(guess)]);
            },
        ),
        // The token as Nightmare Shepherd's.
        "Brenard, Ginger Sculptor" => s(
            &[
                "Each creature you control that's a Food or a Golem gets +2/+2 and has trample.",
                "Whenever another nontoken creature you control dies, you may exile it. If you do, create a token that's a copy of that creature, except it's a 1/1 Food Golem artifact creature in addition to its other types and it has \"{2}, {T}, Sacrifice this token: You gain 3 life.\"",
            ],
            |d, _| {
                // One static, so a Food Golem gets it once.
                let who = &[
                    P5Is::You,
                    P5Is::Creature,
                    P5Is::Any(&[P5Is::Subtype("Food"), P5Is::Subtype("Golem")]),
                ];
                static_on(d, Scope::W4cP5(P5Static::of(who)), false, Keywords::TRAMPLE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (2, 2);
                let copy = W3cTokens {
                    rider: Some(W3cRider(food_golem)),
                    lki: true,
                    ..W3cTokens::of(W3cObjs::Found)
                };
                let exile = W3cCEffect::Exile {
                    what: W3cObjs::Extra,
                    stop: true,
                };
                let dies = When::W3cC(W3cWhen::Dies(W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE));
                may(d, dies, vec![], vec![Effect::LaneW3cC(exile), copy.effect()]);
            },
        ),
        // Kindred with changeling: every creature type in every zone (CR 702.73).
        "Nameless Inversion" => s(
            &["Changeling", "Target creature gets +3/-3 and loses all creature types until end of turn."],
            |d, _| {
                d.changeling = true;
                let lose = W4cTypeEffect::Become {
                    who: W4cTypeWho::Slot(0),
                    how: W4cBecome {
                        no_creature_types: true,
                        ..W4cBecome::default()
                    },
                    for_good: false,
                };
                let pump = Effect::Pump {
                    slot: 0,
                    power: 3,
                    toughness: -3,
                };
                spell(d, vec![CREATURE], vec![pump, Effect::LaneW4cType(lose)]);
            },
        ),
        // The creatures are the ones there as it resolves (CR 611.2c).
        "Shields of Velis Vel" => s(
            &["Changeling", "Creatures target player controls get +0/+1 and gain all creature types until end of turn."],
            |d, _| {
                d.changeling = true;
                let gain = W4cTypeEffect::Become {
                    who: W4cTypeWho::CreaturesOfPlayer(0),
                    how: W4cBecome {
                        all_creature_types: true,
                        ..W4cBecome::default()
                    },
                    for_good: false,
                };
                let pump = Do::Pump {
                    on: On::Each(W::Slot(0), What::CREATURE),
                    power: 0,
                    toughness: 1,
                };
                let effects = vec![run(N::Fixed(1), pump), Effect::LaneW4cType(gain)];
                spell(d, vec![Filter::PLAYER], effects);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts, for the tests.
pub const W4_C_READY3_SCRIPTED: &[&str] = &[
    "Ancient Cornucopia",
    "Greven, Predator Captain",
    "Runic Repetition",
    "Sanctum of Eternity",
    "Kestia, the Cultivator",
    "Master of Predicaments",
    "Brenard, Ginger Sculptor",
    "Nameless Inversion",
    "Shields of Velis Vel",
];
