//! Cards week 12-20, lane WA: the generated Oloro, Ageless Ascetic deck's (NL 3643) cards that
//! the CMD pool can script with existing engine pieces (card-only, no engine-core changes). Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/week_wa.rs. Keywords (flying, lifelink,
//! deathtouch) come from the oracle.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

/// Extort (CR 702.101), as lane V's: "Whenever you cast a spell, you may pay {W/B}. If you do,
/// each opponent loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        // More than two players: each opponent loses 1 and you gain the total (replaces the next
        // two effects, the two-player drain; game/mp_pb.rs).
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

/// Prepare (game/prepare.rs): the spell half, cast as a copy while prepared.
fn prepare(d: &mut CardDef, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

fn drain(n: i32) -> [Effect; 2] {
    [
        Effect::LoseLife {
            who: Who::EachOpponent,
            n,
        },
        Effect::GainLife { who: Who::You, n },
    ]
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Griffin Aerie's "if you gained 3 or more life this turn".
        "Indulging Patrician" => s(
            &["At the beginning of your end step, if you gained 3 or more life this turn, each opponent loses 3 life."],
            |d, _| {
                let lose = Effect::LoseLife {
                    who: Who::EachOpponent,
                    n: 3,
                };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                conditional(d, When::EndStep { your_turn_only: true }, gained, vec![], vec![lose]);
            },
        ),
        "Shroudstomper" => s(
            &["Whenever this creature enters or attacks, each opponent loses 2 life. You gain 2 life and draw a card."],
            |d, _| {
                let [lose, gain] = drain(2);
                let effects = vec![lose, gain, draw(1)];
                on(d, When::Enters, vec![], effects.clone());
                on(d, When::Attacks, vec![], effects);
            },
        ),
        // As Mentor of the Meek's "you may pay {2}. If you do, draw a card."
        "Markov Purifier" => s(
            &["At the beginning of your end step, if you gained life this turn, you may pay {2}. If you do, draw a card."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                let when = When::EndStep { your_turn_only: true };
                conditional(d, when, Condition::YouGainedLifeThisTurn, vec![], vec![pay, draw(1)]);
            },
        ),
        // The crime trigger as lane PA's "you may return this creature to its owner's hand".
        "Intimidation Campaign" => s(
            &[
                "When this enchantment enters, each opponent loses 1 life, you gain 1 life, and you draw a card.",
                "Whenever you commit a crime, you may return this enchantment to its owner's hand.",
            ],
            |d, _| {
                let [lose, gain] = drain(1);
                on(d, When::Enters, vec![], vec![lose, gain, draw(1)]);
                may(d, When::YouCommitCrime, vec![], vec![Effect::BounceSelf]);
            },
        ),
        // Extort as Tithe Drinker's; the investigate as Griffin Aerie's condition on each end step.
        "Syndicate Heavy" => s(
            &[
                "Extort",
                "At the beginning of each end step, if you gained 4 or more life this turn, investigate.",
            ],
            |d, t| {
                extort(d);
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(4);
                conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![clue]);
            },
        ),
        "Leech Collector // Bloodletting" => s(
            &["Whenever you gain life for the first time each turn, this creature becomes prepared."],
            |d, _| {
                let lose = Effect::LoseLife {
                    who: Who::EachOpponent,
                    n: 2,
                };
                prepare(d, "Bloodletting", "{B}", Ability::new(vec![], vec![lose]));
                let first = When::YouGainLifeFirstTime { your_turn_only: false };
                on(d, first, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
            },
        ),
        // "Your second main phase" as Ninja Pizza's; Sign in Blood as lane d1's.
        "Scheming Silvertongue // Sign in Blood" => s(
            &["At the beginning of your second main phase, if you gained 2 or more life this turn, this creature becomes prepared."],
            |d, _| {
                let sign = vec![
                    Effect::Draw {
                        who: Who::TargetPlayer(0),
                        n: 2,
                    },
                    Effect::LoseLife {
                        who: Who::TargetPlayer(0),
                        n: 2,
                    },
                ];
                prepare(d, "Sign in Blood", "{B}{B}", Ability::new(vec![Filter::PLAYER], sign));
                let gained = Condition::LpALifeGainedThisTurnAtLeast(2);
                let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                conditional(d, When::PostcombatMainYourTurn, gained, vec![], prepared);
            },
        ),
        // "Pay that much life" as G'raha Tia's (the trigger's amount), then draw that many.
        "Niv-Mizzet, Ghost Counsel" => s(
            &[
                "Whenever you gain life, you may pay that much life. If you do, draw that many cards.",
                "{T}: Each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::MayPayLifeAmount, Effect::DrawAmount]);
                activated(d, "", true, vec![], drain(1).to_vec());
            },
        ),
        _ => None,
    }
}

/// Parked (need engine pieces): Commissar Severina Raine, Defiling Daemogoth, Essence Pulse,
/// Glass-Cast Heart, Grave Venerations, Kaito, Dancing Shadow, Ob Nixilis of the Black Oath, Relic
/// Vial, Restless Bloodseeker, Sigarda's Splendor, Sorin, Grim Nemesis, South Wind Avatar, Unholy
/// Annex // Ritual Chamber (see tests/week_wa.rs).
pub const WEEK_WA_SCRIPTED: &[&str] = &[
    "Indulging Patrician",
    "Shroudstomper",
    "Markov Purifier",
    "Intimidation Campaign",
    "Syndicate Heavy",
    "Leech Collector // Bloodletting",
    "Scheming Silvertongue // Sign in Blood",
    "Niv-Mizzet, Ghost Counsel",
];
