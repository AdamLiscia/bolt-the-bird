//! Cards push 5, core lane kwt1 (round 2): the cards its pieces unlock (bolt-core
//! game/w5c_kwt1.rs): dilemmas, an enduring story (storied), and new trigger shapes (casts,
//! entering permanents of a kind, combat damage by a group, unblocked attackers, loyalty
//! activations). Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests:
//! tests/w5_kwt1.rs (cards) and tests/w5_core_kwt1.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{G13Effect, LpPbEffect, W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    W4cP3Effect, W5cKwt1Cond, W5cKwt1Effect, W5cKwt1Enters, W5cKwt1Ext, W5cKwt1When, W5cSmallCond,
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const ENTERS: W5cKwt1Enters = W5cKwt1Enters {
    creature: false,
    planeswalker: false,
    artifact: false,
    land: false,
    subtype: None,
    keywords: None,
    nontoken: false,
    other: false,
    opponents: false,
    pt: None,
};

fn kw(w: W5cKwt1When) -> When {
    When::LaneW5cKwt1(w)
}

fn enters(f: W5cKwt1Enters) -> When {
    kw(W5cKwt1When::Enters(f))
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn drain(n: i32) -> Vec<Effect> {
    vec![
        Effect::LoseLife {
            who: Who::EachOpponent,
            n,
        },
        gain(n),
    ]
}

fn lane(e: W5cKwt1Effect) -> Effect {
    Effect::LaneW5cKwt1(e)
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// A W3cB branch on a condition: `then` if it holds as this resolves, else `otherwise`.
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "As long as you have an enduring story, [scope] get(s) +`power`/+`toughness` (and have
/// `keywords`)."
fn with_story(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: Some(StaticCondition::W5cKwt1EnduringStory),
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

/// Storied (the line is "Storied").
fn storied(d: &mut CardDef) {
    d.lp_pb.w5c_kwt1.storied = true;
}

const DILEMMA: When = When::LaneW5cKwt1(W5cKwt1When::FaceDilemma);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- attacks and isn't blocked (any defender) ----
        "Guiltfeeder" => s(
            &["Whenever this creature attacks and isn't blocked, defending player loses 1 life for each card in their graveyard."],
            |d, _| {
                let lose = run(N::Cards(W::About, What::ANY), Do::LoseLife(W::About));
                on(d, kw(W5cKwt1When::AttacksAndIsntBlockedAny), vec![], vec![lose]);
            },
        ),

        // ---- dilemmas ----
        "Elim Garak, Simple Tailor" => s(
            &["Whenever you face a dilemma, each opponent loses 2 life and you gain 2 life."],
            |d, _| on(d, DILEMMA, vec![], drain(2)),
        ),
        "Obsidian Order Operative" => s(
            &["Whenever you face a dilemma, each opponent loses 1 life and you gain 1 life."],
            |d, _| on(d, DILEMMA, vec![], drain(1)),
        ),
        "Seven of Nine" => s(&["Whenever you face a dilemma, draw a card."], |d, _| {
            on(d, DILEMMA, vec![], vec![draw(1)])
        }),
        "Melkotian Adjudicator" => s(
            &["Whenever you face a dilemma, put a +1/+1 counter on this creature."],
            |d, _| on(d, DILEMMA, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Jett Reno, Problem Solver" => s(
            &[
                "Whenever Jett Reno becomes tapped, surveil 1. If her power is 4 or greater, instead draw a card.",
                "Whenever you face a dilemma, put a +1/+1 counter on Jett Reno.",
            ],
            |d, _| {
                // Her power as the trigger resolves (last-known if she's gone).
                static POWER: N = N::Source(Stat::Power);
                let big = W3cBCond::Holds(Condition::W5cSmall(W5cSmallCond::CountAtLeast(&POWER, 4)));
                let e = when(big, vec![draw(1)], vec![Effect::Surveil { n: 1 }]);
                on(d, When::BecomesTapped, vec![], vec![e]);
                on(d, DILEMMA, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Gabriel Lorca, Mirror Menace" => s(
            &["Whenever you face a dilemma, you may pay {B}. If you do, return this card from your graveyard to your hand."],
            |d, _| {
                let pay = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::PayMana(ManaCost::parse("{B}").expect("cost")),
                    then: vec![Effect::ReturnSelfToHand].leak(),
                    otherwise: &[],
                });
                on(d, kw(W5cKwt1When::FaceDilemmaInGraveyard), vec![], vec![pay]);
            },
        ),
        "Tell Me What You See" => s(
            &[
                "When this enchantment enters, target opponent may have you draw a card. If they don't, they lose 4 life and you surveil 1.",
                "Whenever you face a dilemma, you may return this enchantment to its owner's hand.",
            ],
            |d, _| {
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                const NO: &[Effect] = &[Effect::LoseLife { who: Who::TargetPlayer(0), n: 4 }, Effect::Surveil { n: 1 }];
                let offer = Effect::LaneW4cP3(W4cP3Effect::Offer { slot: 0, yes: DRAW, no: NO });
                on(d, When::Enters, vec![OPPONENT], vec![offer]);
                may(d, DILEMMA, vec![], vec![Effect::BounceSelf]);
            },
        ),
        "The Caretaker" => s(
            &[
                "Vigilance, ward {2}",
                "At the beginning of each end step, if you faced a dilemma this turn, target opponent exiles cards from the top of their library until they exile a nonland card. You may cast that card without paying its mana cost.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::VIGILANCE);
                d.ward = ManaCost::parse("{2}");
                conditional(
                    d,
                    When::EndStep { your_turn_only: false },
                    Condition::W5cKwt1(W5cKwt1Cond::FacedDilemmaThisTurn),
                    vec![OPPONENT],
                    vec![lane(W5cKwt1Effect::ExileUntilNonlandYouMayCastFree(0))],
                );
            },
        ),

        // ---- casts ----
        "Bygone Bishop" => s(
            &["Whenever you cast a creature spell with mana value 3 or less, investigate."],
            |d, t| {
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                on(d, kw(W5cKwt1When::YouCastCreatureMvAtMost(3)), vec![], vec![clue]);
            },
        ),
        "Solarium Sentry" => s(
            &["Whenever an opponent casts a spell with mana value 2 or less, you gain 2 life."],
            |d, _| on(d, kw(W5cKwt1When::OpponentCastsMvAtMost(2)), vec![], vec![gain(2)]),
        ),
        "Tokka & Rahzar, Terrible Twos" => s(
            &[
                "This spell can't be countered.",
                "Whenever a player casts a spell, if the amount of mana spent to cast it was less than its mana value, Tokka & Rahzar deal 3 damage to that player.",
            ],
            |d, _| {
                d.uncounterable = true;
                let hit = run(N::Fixed(3), Do::Damage(To::Players(W::About)));
                on(d, kw(W5cKwt1When::PlayerCastsSpentLessThanMv), vec![], vec![hit]);
            },
        ),
        "Colleen Wing, Street Samurai" => s(
            &["Whenever you cast a spell that targets a creature you control, put a +1/+1 counter on Colleen Wing. Scry 1."],
            |d, _| {
                let e = vec![Effect::CountersSelf { n: 1 }, Effect::Scry { n: 1 }];
                on(d, kw(W5cKwt1When::YouCastTargetingYourCreature), vec![], e);
            },
        ),

        // ---- entering permanents of a kind ----
        "Conquest Mission" => s(
            &["Whenever a nontoken artifact you control enters, put a quest counter on this enchantment. Create a 1/1 colorless Borg artifact creature token. If this enchantment has six or more quest counters on it, create two of those tokens instead."],
            |d, t| {
                let borg = t.grown("borg_1_1_artifact");
                let six = W3cBCond::Holds(Condition::SourceQuestCountersAtLeast(6));
                let make = when(six, vec![token(borg, 2)], vec![token(borg, 1)]);
                let f = W5cKwt1Enters { artifact: true, nontoken: true, ..ENTERS };
                on(d, enters(f), vec![], vec![Effect::QuestCounterSelf, make]);
            },
        ),
        "Arni, Renowned Champion" => s(
            &["Whenever another creature you control enters, Arni gets +X/+0 until end of turn, where X is that creature's power."],
            |d, _| {
                let pump = run(N::Extra(Stat::Power), Do::Pump { on: On::Source, power: 1, toughness: 0 });
                on(d, enters(W5cKwt1Enters { creature: true, other: true, ..ENTERS }), vec![], vec![pump]);
            },
        ),
        "Pyrogoyf" => s(
            &[
                "Pyrogoyf's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1.",
                "Whenever this creature or another Lhurgoyf creature you control enters, that creature deals damage equal to its power to any target.",
            ],
            |d, _| {
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                d.gr_pd.pt_card_types_in_graveyards = true; // Tarmogoyf's
                let f = W5cKwt1Enters { creature: true, subtype: Some("Lhurgoyf"), ..ENTERS };
                on(d, enters(f), vec![Filter::ANY], vec![lane(W5cKwt1Effect::EnteredDealsPowerDamage(0))]);
            },
        ),
        "Koth of the Homestead" => s(
            &[
                "Landfall — Whenever a land you control enters, you gain 1 life.",
                "Whenever a Plains you control enters, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![gain(1)]);
                let f = W5cKwt1Enters { land: true, subtype: Some("Plains"), ..ENTERS };
                on(d, enters(f), vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Wingmantle Chaplain" => s(
            &[
                "When this creature enters, create a 1/1 white Bird creature token with flying for each creature with defender you control.",
                "Whenever another creature you control with defender enters, create a 1/1 white Bird creature token with flying.",
            ],
            |d, t| {
                let bird = t.grown("bird_1_1_white_flying");
                let defenders = What { creature: true, keywords: Some(Keywords::DEFENDER), ..What::ANY };
                let each = run(N::Permanents(W::You, defenders), Do::Tokens { who: W::You, def: bird });
                on(d, When::Enters, vec![], vec![each]);
                let f = W5cKwt1Enters { creature: true, keywords: Some(Keywords::DEFENDER), other: true, ..ENTERS };
                on(d, enters(f), vec![], vec![token(bird, 1)]);
            },
        ),
        "Sigil Captain" => s(
            &["Whenever a creature you control enters, if that creature is 1/1, put two +1/+1 counters on it."],
            |d, _| {
                let f = W5cKwt1Enters { creature: true, pt: Some((1, 1)), ..ENTERS };
                let e = lane(W5cKwt1Effect::CountersOnEnteredIfPt { n: 2, power: 1, toughness: 1 });
                on(d, enters(f), vec![], vec![e]);
            },
        ),
        "Gideon the Oathless" => s(
            &[
                "Ward—Discard a card.",
                "Whenever a creature an opponent controls enters, Gideon deals 1 damage to that player.",
                "Whenever an opponent activates a loyalty ability, Gideon deals 1 damage to that player.",
            ],
            |d, _| {
                d.ward_discard = true;
                let ping = run(N::Fixed(1), Do::Damage(To::Players(W::About)));
                let f = W5cKwt1Enters { creature: true, opponents: true, ..ENTERS };
                on(d, enters(f), vec![], vec![ping]);
                on(d, kw(W5cKwt1When::OpponentActivatesLoyalty), vec![], vec![ping]);
            },
        ),

        // ---- combat damage by a group ----
        "Keeper of Fables" => s(
            &["Whenever one or more non-Human creatures you control deal combat damage to a player, draw a card."],
            |d, _| on(d, kw(W5cKwt1When::YoursWithoutSubtypeHitPlayer("Human")), vec![], vec![draw(1)]),
        ),

        // ---- loyalty activations ----
        "Way of the Mind Sculptor" => s(
            &[
                "When Way of the Mind Sculptor enters, empower Jace 5.",
                "Whenever you activate a loyalty ability, if you removed two or more loyalty counters to activate it, draw a card.",
            ],
            |d, t| {
                let jace = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n: 5, def: t.grown("jace_empower") }));
                on(d, When::Enters, vec![], vec![jace]);
                on(d, kw(W5cKwt1When::YouActivateLoyaltyRemovingAtLeast(2)), vec![], vec![draw(1)]);
            },
        ),

        // ---- storied ----
        "Fíli the Pathfinder" => s(
            &[
                "Storied",
                "As long as you have an enduring story, creatures you control get +1/+1.",
                "Whenever Fíli or another nontoken Dwarf you control enters, create a 2/2 red Dwarf creature token.",
            ],
            |d, t| {
                storied(d);
                with_story(d, Scope::YourCreatures, 1, 1, Keywords::NONE);
                on(d, When::Enters, vec![], vec![token(t.dwarf_red, 1)]);
                let f = W5cKwt1Enters { subtype: Some("Dwarf"), nontoken: true, other: true, ..ENTERS };
                on(d, enters(f), vec![], vec![token(t.dwarf_red, 1)]);
            },
        ),
        "Ori, Keeper of Songs" => s(
            &["Storied", "As long as you have an enduring story, Ori gets +1/+0 and has vigilance."],
            |d, _| {
                storied(d);
                with_story(d, Scope::This, 1, 0, Keywords::VIGILANCE);
            },
        ),
        "Óin the Brave" => s(
            &[
                "Storied",
                "As long as you have an enduring story, Óin gets +1/+0 and has haste.",
                "{1}, {T}, Discard a card: Draw a card.",
            ],
            |d, _| {
                storied(d);
                with_story(d, Scope::This, 1, 0, Keywords::HASTE);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].discard_cost = true;
            },
        ),
        "Bombur, Gentle Dreamer" => s(
            &["Storied", "Bombur doesn't untap during your untap step unless you have an enduring story."],
            |d, _| {
                storied(d);
                d.lp_pb.w5c_kwt1.untaps_only_with_story = true;
            },
        ),
        "Dáin, Lord of the Iron Hills" => s(
            &[
                "Storied",
                "As long as you have an enduring story, creatures can't attack you unless their controller pays {1} for each of those creatures.",
            ],
            |d, _| {
                storied(d);
                d.lp_pb.w5c_kwt1.attack_tax_with_story = 1;
            },
        ),
        "Thorin Oakenshield" => s(
            &["Storied", "As long as you have an enduring story, artifacts and creatures you control have ward {1}."],
            |d, _| {
                storied(d);
                d.lp_pb.w5c_kwt1.ward_with_story = 1;
            },
        ),
        _ => None,
    }
}

pub const W5_KWT1_SCRIPTED: &[&str] = &[
    "Guiltfeeder",
    "Elim Garak, Simple Tailor",
    "Obsidian Order Operative",
    "Seven of Nine",
    "Melkotian Adjudicator",
    "Jett Reno, Problem Solver",
    "Gabriel Lorca, Mirror Menace",
    "Tell Me What You See",
    "The Caretaker",
    "Bygone Bishop",
    "Solarium Sentry",
    "Tokka & Rahzar, Terrible Twos",
    "Colleen Wing, Street Samurai",
    "Conquest Mission",
    "Arni, Renowned Champion",
    "Pyrogoyf",
    "Koth of the Homestead",
    "Wingmantle Chaplain",
    "Sigil Captain",
    "Gideon the Oathless",
    "Keeper of Fables",
    "Way of the Mind Sculptor",
    "Fíli the Pathfinder",
    "Ori, Keeper of Songs",
    "Óin the Brave",
    "Bombur, Gentle Dreamer",
    "Dáin, Lord of the Iron Hills",
    "Thorin Oakenshield",
];
