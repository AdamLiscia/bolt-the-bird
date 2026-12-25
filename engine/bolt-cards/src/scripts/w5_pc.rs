//! Cards push 5, lane PC: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    W3cBCond, W3cBEffect, W3cEEffect, W3cEFrom, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho, W3cHCount,
    W3cHEffect, W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassNum, W4cMassTest, W4cMassWho,
};

/// "If `cond`, `then`; otherwise `otherwise`", checked as it resolves (w3_c_b's `when`).
fn branch(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// The source deals `n` damage to each creature and each player.
fn each_creature_and_player(n: i32) -> Vec<Effect> {
    vec![
        damage(
            n,
            Recipient::EachCreature {
                without_flying: false,
            },
        ),
        damage(n, Recipient::EachPlayer),
    ]
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The flashback as Devil's Play's (a way to cast this card from the graveyard), with the life
        // as Demonic Embrace's.
        "Deep Analysis" => s(&["Target player draws two cards.", "Flashback\u{2014}{1}{U}, Pay 3 life."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]);
            let flashback = W3cEWay::flashback(ManaCost::parse("{1}{U}"));
            d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, life: 3, ..flashback }];
        }),
        // "That player" as Scion of Calamity's (`mp_that_player`).
        "Trygon Predator" => s(
            &["Whenever this creature deals combat damage to a player, you may destroy target artifact or enchantment that player controls."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT_OR_ENCHANTMENT };
                may(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        // "That many": the damage dealt (the trigger's amount, as X for the exile).
        "Dream Pillager" => s(
            &["Whenever this creature deals combat damage to a player, exile that many cards from the top of your library. Until end of turn, you may cast spells from among those exiled cards."],
            |d, _| {
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::X,
                    play: Some(W3cEPlay::cast(W3cEUntil::EndOfTurn)),
                    link: false,
                    face_down: false,
                });
                let that_many = W3cHEffect::With { count: W3cHCount::EventAmount, e: Box::leak(Box::new(exile)) };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneW3cH(that_many)]);
            },
        ),
        // Every player's Saprolings, as the Sliver lords' (printed types only).
        "Thelonite Hermit" => s(
            &[
                "All Saprolings get +1/+1.",
                "Morph {3}{G}{G}",
                "When this creature is turned face up, create four 1/1 green Saproling creature tokens.",
            ],
            |d, t| {
                static_on(d, Scope::LpJSubtypeCreatures("Saproling"), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                d.morph = ManaCost::parse("{3}{G}{G}");
                let saprolings = Effect::CreateToken { who: Who::You, def: t.saproling, n: 4 };
                on(d, When::TurnedFaceUp, vec![], vec![saprolings]);
            },
        ),
        // Every nonempty set of the five modes is one mode (bit i: mode i), as Casualties of War,
        // done in printed order. The two permanent words have different filters, so one creature
        // may be both bounced and copied (the copy reads the card, CR 707.2).
        "Sublime Epiphany" => s(
            &[
                "Choose one or more \u{2014}",
                "\u{2022} Counter target spell.",
                "\u{2022} Counter target activated or triggered ability.",
                "\u{2022} Return target nonland permanent to its owner's hand.",
                "\u{2022} Create a token that's a copy of target creature you control.",
                "\u{2022} Target player draws a card.",
            ],
            |d, _| {
                let ability = Filter { abilities: true, spells: false, ..SPELL };
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let kinds = [SPELL, ability, nonland, YOUR_CREATURE, Filter::PLAYER];
                let effect = |mode: usize, k: u8| match mode {
                    0 => Effect::Counter(k),
                    1 => Effect::CounterSpellOrAbility(k),
                    2 => Effect::Bounce(k),
                    3 => Effect::CopyToken { slot: Some(k), haste_and_sacrifice: false, extra_subtype: None },
                    _ => Effect::Draw { who: Who::TargetPlayer(k), n: 1 },
                };
                let sets = (1u32..32).map(|m| {
                    let chosen: Vec<usize> = (0..5).filter(|i| m & (1 << i) != 0).collect();
                    let effects = chosen.iter().enumerate().map(|(k, &i)| effect(i, k as u8)).collect();
                    Ability::new(chosen.iter().map(|&i| kinds[i]).collect(), effects)
                });
                modes(d, sets.collect());
            },
        ),
        // Not an intervening "if": the greatest power is read as it resolves. The creature for the
        // counter is chosen then by its controller (not targeted), as lane T's "put a +1/+1 counter
        // on a creature you control" (`PlusCounterOnACreatureYouControl`).
        "Primal Empathy" => s(
            &["At the beginning of your upkeep, draw a card if you control a creature with the greatest power among creatures on the battlefield. Otherwise, put a +1/+1 counter on a creature you control."],
            |d, _| {
                let greatest = W3cBCond::Holds(Condition::ControlGreatestPower);
                let e = branch(greatest, vec![draw(1)], vec![Effect::PlusCounterOnACreatureYouControl]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![e]);
            },
        ),
        // An instant cast in your main phase resolves in it, so the phase is checked as it resolves
        // (as Unbreakable Formation's addendum).
        "Sulfurous Blast" => s(
            &["Sulfurous Blast deals 2 damage to each creature and each player. If you cast this spell during your main phase, Sulfurous Blast deals 3 damage to each creature and each player instead."],
            |d, _| {
                let main = W3cBCond::Holds(Condition::YourMainPhase);
                spell(d, vec![], vec![branch(main, each_creature_and_player(3), each_creature_and_player(2))]);
            },
        ),
        // The payment as Mind's Eye's; "each nonwhite creature" as lane mass's tests.
        "Oros, the Avenger" => s(
            &["Whenever Oros deals combat damage to a player, you may pay {2}{W}. If you do, Oros deals 3 damage to each nonwhite creature."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}{W}").expect("cost"));
                let hit = Effect::LaneW4cMass(W4cMassEffect::All {
                    who: W4cMassWho::Everyone,
                    tests: &[W4cMassTest::OneOf(&[W4cMassKind::Creature]), W4cMassTest::NoneOf(&[W4cMassKind::Color(0)])],
                    acts: &[W4cMassAct::Damage(W4cMassNum::N(3))],
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![pay, hit]);
            },
        ),
        _ => None,
    }
}

pub const W5_PC_SCRIPTED: &[&str] = &[
    "Deep Analysis",
    "Trygon Predator",
    "Dream Pillager",
    "Thelonite Hermit",
    "Sublime Epiphany",
    "Primal Empathy",
    "Sulfurous Blast",
    "Oros, the Avenger",
];
