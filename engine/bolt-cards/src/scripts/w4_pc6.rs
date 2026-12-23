//! Cards push 4, lane PC6: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc6.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGEffect as G, W3cGNum};
use bolt_core::{
    LpHEffect, W3cECards, W3cEEffect, W3cEN, W3cEOnce, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho, W3cFEffect,
    W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet,
};

const OTHER_CREATURE: Filter = Filter {
    other: true,
    ..CREATURE
};
const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};
const ANY_PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    ..Filter::ANY
};
const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };
const LOSE: Effect = Effect::LoseLife { who: Who::You, n: 1 };

/// Count on resolution, then do it (core lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// `e` with its amount the count; nothing if that's zero (core lane H).
const fn with(count: Count, e: &'static Effect) -> Effect {
    Effect::LaneW3cH(Op::With { count, e })
}

/// Turns core lane H's hooks on: a card that uses its counters needs it.
fn lane_h(d: &mut CardDef) {
    d.lp_pb.w3c_h.on = true;
}

/// "If [cond], `then`. Otherwise, `otherwise`.", checked as it resolves (core lane B).
fn if_else(cond: Condition, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::Holds(cond))),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Life from the Loam: three slots with one filter can't take the same card.
        "Soul of Innistrad" => s(
            &[
                "{3}{B}{B}: Return up to three target creature cards from your graveyard to your hand.",
                "{3}{B}{B}, Exile this card from your graveyard: Return up to three target creature cards from your graveyard to your hand.",
            ],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                for from_graveyard in [false, true] {
                    let back = vec![Effect::Bounce(0), Effect::Bounce(1), Effect::Bounce(2)];
                    let n = activated(d, "{3}{B}{B}", false, vec![card; 3], back);
                    let a = &mut d.activated[n];
                    a.ability.min_targets = Some(0);
                    a.from_graveyard = from_graveyard;
                    a.exile_self = from_graveyard;
                }
            },
        ),
        // Per opponent, up to one target; each one's controller is asked in turn.
        "Decoy Gambit" => s(
            &["For each opponent, choose up to one target creature that player controls, then return that creature to its owner's hand unless its controller has you draw a card."],
            |d, _| {
                let decoy = |slot| {
                    Effect::LaneW3cB(W3cBEffect::May {
                        who: W3cBWho::ControllerOfSlot(slot),
                        act: W3cBAct::Choose,
                        then: &[DRAW],
                        otherwise: vec![Effect::Bounce(slot)].leak(),
                    })
                };
                let theirs = per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo);
                d.spell = Some(up_to(theirs, per_slot(OPP_CREATURE, decoy)));
            },
        ),
        "Treacherous Terrain" => s(
            &[
                "Treacherous Terrain deals damage to each opponent equal to the number of lands that player controls.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                let lands = N::Permanents(W::Each, What::LAND);
                spell(d, vec![], vec![run(lands, Do::Damage(To::Players(W::Opponents)))]);
                let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // The count of different names among permanents with one name: 1, or 0 with none.
        "Bonder's Ornament" => s(
            &[
                "{T}: Add one mana of any color.",
                "{4}, {T}: Each player who controls a permanent named Bonder's Ornament draws a card.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let ornament = What { named: Some("Bonder's Ornament"), ..What::ANY };
                let has_one = N::DistinctNames(W::Each, ornament);
                activated(d, "{4}", true, vec![], vec![run(has_one, Do::Draw(W::Everyone))]);
            },
        ),
        "Cultivator of Blades" => s(
            &[
                "Fabricate 2",
                "Whenever this creature attacks, you may have other attacking creatures get +X/+X until end of turn, where X is this creature's power.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Fabricate { n: 2, servo: t.servo }]);
                let others = What { attacking: true, ..What::CREATURE.other() };
                let pump = Do::Pump { on: On::Each(W::Everyone, others), power: 1, toughness: 1 };
                may(d, When::Attacks, vec![], vec![run(N::Source(Stat::Power), pump)]);
            },
        ),
        "Boneyard Mycodrax" => s(
            &[
                "Boneyard Mycodrax's power and toughness are each equal to the number of other creature cards in your graveyard.",
                "Scavenge {4}{B}",
            ],
            |d, _| {
                let others = N::Cards(W::You, What::CREATURE.other());
                d.subsystems.w3c_a.cda = Some((Some(others), Some(others)));
                let n = activated(d, "{4}{B}", false, vec![CREATURE], vec![Effect::LaneW3cE(W3cEEffect::Scavenge)]);
                let a = &mut d.activated[n];
                (a.from_graveyard, a.exile_self, a.sorcery) = (true, true, true);
            },
        ),
        "Sequence Engine" => s(
            &["{X}, {T}: Exile target creature card with mana value X from a graveyard. Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it. Activate only as a sorcery."],
            |d, t| {
                lane_h(d);
                let def = t.grown("fractal");
                let grown: &'static Effect = Box::leak(Box::new(Effect::CreateTokenWithCountersAmount { def }));
                let plain = Effect::CreateToken { who: Who::You, def, n: 1 };
                // With X 0 the token is still created, a 0/0.
                let fractal = Effect::LaneW3cH(Op::If {
                    count: Count::X,
                    at_least: 1,
                    then: vec![with(Count::X, grown)].leak(),
                    otherwise: vec![plain].leak(),
                });
                let card = Filter { mana_value_is_x: true, ..graveyard_cards(true, Controller::Any) };
                let n = activated(d, "{X}", true, vec![card], vec![Effect::Exile(0), fractal]);
                d.activated[n].sorcery = true;
            },
        ),
        "Kalemne's Captain" => s(
            &["{5}{W}{W}: Monstrosity 3.", "When this creature becomes monstrous, exile all artifacts and enchantments."],
            |d, _| {
                let three = Effect::LaneW3cG(G::SetX(W3cGNum::N(3)));
                activated(d, "{5}{W}{W}", false, vec![], vec![three, Effect::LaneLpH(LpHEffect::MonstrosityX)]);
                let all = What { artifact: true, enchantment: true, ..What::ANY };
                let exile = W3cAEffect::Exile(On::Each(W::Everyone, all)).effect();
                on(d, When::LpHBecomesMonstrous, vec![], vec![exile]);
            },
        ),
        "Bebop, Skull & Crossbones" => s(
            &[
                "Partner with Rocksteady, Mutant Marauder",
                "Whenever Bebop deals combat damage to a player, you may draw X cards, where X is the number of counters on Bebop. If you do, you lose X life.",
            ],
            |d, _| {
                let partner = W3cFEffect::PartnerWith { slot: 0, name: &["Rocksteady, Mutant Marauder"] };
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::LaneW3cF(partner)]);
                let x = W3cAEffect::Keep(N::Source(Stat::AnyCounters)).effect(); // one X for both
                let effects = vec![x, run(N::Kept, Do::Draw(W::You)), run(N::Kept, Do::LoseLife(W::You))];
                may(d, When::DealsCombatDamageToPlayer, vec![], effects);
            },
        ),
        "High Score" => s(
            &[
                "If one or more +1/+1 counters would be put on a creature you control, that many plus one +1/+1 counters are put on it instead.",
                "At the beginning of your end step, draw a card if you control a creature with the greatest power among creatures on the battlefield.",
            ],
            |d, _| {
                d.counters_plus_one = true;
                // Not an intervening "if": it triggers either way and checks as it resolves.
                let draw = if_else(Condition::ControlGreatestPower, vec![DRAW], vec![]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![draw]);
            },
        ),
        // Two modes, as Cinder Strike: the last one only by blighting as it's cast.
        "Burning Curiosity" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Exile the top two cards of your library. If this spell's additional cost was paid, exile the top three cards instead. Until the end of your next turn, you may play those cards.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                let exile = |n| {
                    let top = W3cEEffect::ExileTop {
                        who: W3cEWho::Who(Who::You),
                        n: W3cEN::Fixed(n),
                        play: Some(W3cEPlay::play(W3cEUntil::YourNextTurn)),
                        link: false,
                        face_down: false,
                    };
                    Ability::new(vec![], vec![Effect::LaneW3cE(top)])
                };
                modes(d, vec![exile(2), exile(3)]);
            },
        ),
        "Carnifex Demon" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "{B}, Remove a -1/-1 counter from this creature: Put a -1/-1 counter on each other creature.",
            ],
            |d, _| {
                lane_h(d);
                d.mana_ext.enters_with_minus_counters = 2;
                let others = At::Among(W3cHSet::Filter(&OTHER_CREATURE));
                let wither = Effect::LaneW3cH(Op::Put { on: others, kind: Kinds::MINUS, n: 1 });
                let n = activated(d, "{B}", false, vec![], vec![wither]);
                d.activated[n].w3c_h.remove = Some((Kinds::MINUS, 1));
            },
        ),
        // At most 255 counters (the engine's cap for one removal).
        "Eventide's Shadow" => s(
            &["Remove any number of counters from among permanents on the battlefield. You draw cards and lose life equal to the number of counters removed this way."],
            |d, _| {
                lane_h(d);
                let take = Effect::LaneW3cH(Op::Remove {
                    from: At::Among(W3cHSet::Filter(&ANY_PERMANENT)),
                    kinds: Kinds::Any,
                    n: u8::MAX,
                    up_to: true,
                });
                spell(d, vec![], vec![take, with(Count::Removed, &DRAW), with(Count::Removed, &LOSE)]);
            },
        ),
        "Ferrafor, Young Yew" => s(
            &[
                "When Ferrafor enters, create a number of 1/1 green Saproling creature tokens equal to the number of counters among creatures target player controls.",
                "{T}: Double the number of each kind of counter on target creature.",
            ],
            |d, t| {
                lane_h(d);
                let counters = N::Total(Stat::AnyCounters, W::Slot(0), What::CREATURE);
                let saprolings = run(counters, Do::Tokens { who: W::You, def: t.saproling });
                on(d, When::Enters, vec![Filter::PLAYER], vec![saprolings]);
                let double = Effect::LaneW3cH(Op::DoubleEachKind { on: At::Slot(0) });
                activated(d, "", true, vec![CREATURE], vec![double]);
            },
        ),
        "Shatter the Sky" => s(
            &["Each player who controls a creature with power 4 or greater draws a card. Then destroy all creatures."],
            |d, _| {
                const BIG: N = N::Permanents(W::Each, What { min_power: Some(4), ..What::CREATURE });
                const MINUS_BIG: N = N::Times(-1, &BIG);
                const MINUS_ONE_AT_MOST: N = N::Max(&[N::Fixed(-1), MINUS_BIG]);
                // The smaller of 1 and the number of those creatures.
                let one = N::Times(-1, &MINUS_ONE_AT_MOST);
                spell(d, vec![], vec![run(one, Do::Draw(W::Everyone)), Effect::DestroyAllCreatures]);
            },
        ),
        "Wickerbough Elder" => s(
            &[
                "This creature enters with a -1/-1 counter on it.",
                "{G}, Remove a -1/-1 counter from this creature: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                lane_h(d);
                d.mana_ext.enters_with_minus_counters = 1;
                let n = activated(d, "{G}", false, vec![ART_ENCH], vec![Effect::Destroy(0)]);
                d.activated[n].w3c_h.remove = Some((Kinds::MINUS, 1));
            },
        ),
        "Edgar, Master Machinist" => s(
            &[
                "Once during each of your turns, you may cast an artifact spell from your graveyard. If you cast a spell this way, that artifact enters tapped.",
                "Tools — Whenever Edgar attacks, it gets +X/+0 until end of turn, where X is the greatest mana value among artifacts you control.",
            ],
            |d, _| {
                d.zones.w3c_e.ways = vec![W3cEWay {
                    cards: W3cECards::Artifact,
                    once: W3cEOnce::EachYourTurn,
                    enters_tapped: true,
                    ..W3cEWay::NONE
                }];
                on(d, When::Attacks, vec![], vec![Effect::PumpSelfGreatestArtifactManaValue]);
            },
        ),
        "Maester Seymour" => s(
            &[
                "At the beginning of combat on your turn, put a number of +1/+1 counters equal to Maester Seymour's power on another target creature you control.",
                "{3}{G}{G}: Monstrosity X, where X is the number of counters among creatures you control.",
            ],
            |d, _| {
                lane_h(d);
                let grow = run(N::Source(Stat::Power), Do::Counters(On::Slot(0)));
                on(d, When::BeginCombatYourTurn, vec![OTHER_YOURS], vec![grow]);
                const AMONG: Count = Count::CountersAmong(W3cHSet::Filter(&YOUR_CREATURE), Kinds::Any);
                const THAT_X: Effect = Effect::LaneW3cG(G::SetX(W3cGNum::Amount));
                // With no counters X stays 0, and it still becomes monstrous.
                let monstrosity = Effect::LaneLpH(LpHEffect::MonstrosityX);
                activated(d, "{3}{G}{G}", false, vec![], vec![with(AMONG, &THAT_X), monstrosity]);
            },
        ),
        "Stitch Together" => s(
            &[
                "Return target creature card from your graveyard to your hand.",
                "Threshold — Return that card from your graveyard to the battlefield instead if there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                let back = if_else(Condition::Threshold, vec![Effect::Reanimate(0)], vec![Effect::Bounce(0)]);
                spell(d, vec![graveyard_cards(true, Controller::You)], vec![back]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC6_SCRIPTED: &[&str] = &[
    "Soul of Innistrad",
    "Decoy Gambit",
    "Treacherous Terrain",
    "Bonder's Ornament",
    "Cultivator of Blades",
    "Boneyard Mycodrax",
    "Sequence Engine",
    "Kalemne's Captain",
    "Bebop, Skull & Crossbones",
    "High Score",
    "Burning Curiosity",
    "Carnifex Demon",
    "Eventide's Shadow",
    "Ferrafor, Young Yew",
    "Shatter the Sky",
    "Wickerbough Elder",
    "Edgar, Master Machinist",
    "Maester Seymour",
    "Stitch Together",
];
