//! Cards push 4, lane PC15: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc15.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cCEffect, W3cEnterExtra, W3cRider, W3cSpell, W3cTimes};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    W3cEEffect, W3cEN, W3cEPlay, W3cEUntil, W3cEWhen, W3cEWho, W3cHCount as Count, W3cHEffect as Op,
    W3cHKinds as Kinds,
};

/// An instant or sorcery spell (a target).
const SPELL_CARD: Filter = Filter {
    spell_instant_or_sorcery: true,
    ..SPELL
};

/// Count on resolution, then do it.
fn count(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The trigger is Secrets of the Dead's.
        "Burning Vengeance" => s(
            &["Whenever you cast a spell from your graveyard, this enchantment deals 2 damage to any target."],
            |d, _| {
                let when = When::LaneW3cE(W3cEWhen::YouCastFromYourGraveyard);
                on(d, when, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            },
        ),
        // Madness as Dark Withering's (lane K: its cast costs no life).
        "Fiery Temper" => s(
            &["Fiery Temper deals 3 damage to any target.", "Madness {R}"],
            |d, _| {
                spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
                d.mana_ext.madness = Some(ManaCost::parse("{R}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        "Hadana's Climb" => s(
            &[
                "At the beginning of combat on your turn, put a +1/+1 counter on target creature you control. Then if that creature has three or more +1/+1 counters on it, transform Hadana's Climb.",
                "Back: {T}: Add one mana of any color.",
                "Back: {1}{G}{U}, {T}: Target creature you control gains flying and gets +X/+X until end of turn, where X is its power.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let three = Effect::LaneW3cH(Op::If {
                    count: Count::OnSlot(0, Kinds::PLUS),
                    at_least: 3,
                    then: &[Effect::TransformSelf],
                    otherwise: &[],
                });
                let counter = Effect::Counters { slot: 0, n: 1 };
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![counter, three]);
                let b = d.back.as_mut().expect("Winged Temple of Orazca");
                b.mana = Some(ManaSource::of(&Color::ALL));
                let double = Do::Pump { on: On::Slot(0), power: 1, toughness: 1 };
                let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                let effects = vec![fly, count(N::Slot(0, Stat::Power), double)];
                activated(b, "{1}{G}{U}", true, vec![YOUR_CREATURE], effects);
            },
        ),
        "Moritte of the Frost" => s(
            &[
                "Changeling",
                "You may have Moritte enter as a copy of a permanent you control, except it's legendary and snow in addition to its other types and, if it's a creature, it enters with two additional +1/+1 counters on it and has changeling.",
            ],
            |d, _| {
                d.changeling = true;
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    creature: false,
                    any: true,
                    yours: Some(true),
                    extra: W3cEnterExtra::CountersIfCreature(2),
                    ..W3cEnter::creature(|c| {
                        c.types.legendary = true;
                        c.types.snow = true;
                        if c.types.creature {
                            c.changeling = true;
                        }
                    })
                });
            },
        ),
        "Refuse // Cooperate" => s(
            &[
                "Refuse deals damage to target spell's controller equal to that spell's mana value.",
                "Split: Aftermath",
                "Split: Copy target instant or sorcery spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                let hit = count(N::Slot(0, Stat::ManaValue), Do::Damage(To::Players(W::Slot(0))));
                spell(d, vec![SPELL], vec![hit]);
                let copy = Effect::LaneW3cC(W3cCEffect::CopySpell {
                    of: W3cSpell::Slot(0),
                    n: W3cTimes::N(1),
                    rider: None,
                    gains: None,
                });
                omen(d, Ability::new(vec![SPELL_CARD], vec![copy]));
                d.aftermath = true;
            },
        ),
        "Search for Azcanta" => s(
            &[
                "At the beginning of your upkeep, surveil 1. Then if you have seven or more cards in your graveyard, you may transform Search for Azcanta.",
                "Back: {T}: Add {U}.",
                "Back: {2}{U}, {T}: Look at the top four cards of your library. You may reveal a noncreature, nonland card from among them and put it into your hand. Put the rest on the bottom of your library in any order.",
            ],
            |d, _| {
                // Counted after the surveil. "Seven or more cards" is what threshold asks too.
                static SEVEN: W3cBCond = W3cBCond::Holds(Condition::Threshold);
                let then = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &SEVEN,
                    then: &[Effect::MayContinue, Effect::TransformSelf],
                    otherwise: &[],
                });
                let upkeep = When::Upkeep { your_turn_only: true };
                on(d, upkeep, vec![], vec![Effect::Surveil { n: 1 }, then]);
                let b = d.back.as_mut().expect("Azcanta, the Sunken Ruin");
                b.mana = Some(ManaSource::of(&[Color::Blue]));
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::NoncreatureNonland,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::LpGuBottomAnyOrder,
                };
                activated(b, "{2}{U}", true, vec![], vec![look]);
            },
        ),
        "Showdown of the Skalds" => s(
            &[
                "I \u{2014} Exile the top four cards of your library. Until the end of your next turn, you may play those cards.",
                "II, III \u{2014} Whenever you cast a spell this turn, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(4),
                    play: Some(W3cEPlay::play(W3cEUntil::YourNextTurn)),
                    link: false,
                    face_down: false,
                });
                chapter(d, 1, Ability::new(vec![], vec![exile]));
                // The delayed "a spell" is two: every spell is a creature spell or a noncreature one,
                // never both, so each cast triggers one of them.
                let spells = || -> Vec<Effect> {
                    [When::YouCastCreature, When::YouCastNoncreature]
                        .into_iter()
                        .map(|when| Effect::DelayedThisTurn { when, trigger: 3 })
                        .collect()
                };
                chapter(d, 2, Ability::new(vec![], spells()));
                chapter(d, 3, Ability::new(vec![], spells()));
                on(d, When::Never, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Spreading Insurrection" => s(
            &[
                "Gain control of target creature you don't control until end of turn. Untap that creature. It gains haste until end of turn.",
                "Storm",
            ],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                spell(d, vec![OPP_CREATURE], effects);
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        "Thousand Winds" => s(
            &[
                "Morph {5}{U}{U}",
                "When this creature is turned face up, return all other tapped creatures to their owners' hands.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{5}{U}{U}");
                // All of them: no mana value comes near this.
                let tapped = What { tapped: true, other: true, ..What::CREATURE };
                let all = Do::ReturnToHandAtMost(Stat::ManaValue, W::Everyone, tapped);
                on(d, When::TurnedFaceUp, vec![], vec![count(N::Fixed(1000), all)]);
            },
        ),
        "Wingmate Roc" => s(
            &[
                "Raid \u{2014} When this creature enters, if you attacked this turn, create a 3/4 white Bird creature token with flying.",
                "Whenever this creature attacks, you gain 1 life for each attacking creature.",
            ],
            |d, t| {
                let bird = Effect::CreateToken { who: Who::You, def: t.grown("bird_3_4_white_flying"), n: 1 };
                on_if(d, Condition::Attacked, vec![], vec![bird]);
                let attacking = N::Permanents(W::Everyone, What { attacking: true, ..What::CREATURE });
                on(d, When::Attacks, vec![], vec![count(attacking, Do::GainLife(W::You))]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC15_SCRIPTED: &[&str] = &[
    "Burning Vengeance",
    "Fiery Temper",
    "Hadana's Climb",
    "Moritte of the Frost",
    "Refuse // Cooperate",
    "Search for Azcanta",
    "Showdown of the Skalds",
    "Spreading Insurrection",
    "Thousand Winds",
    "Wingmate Roc",
];
