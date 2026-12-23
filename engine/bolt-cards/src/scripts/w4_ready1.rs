//! Cards push 4, lane ready1: cards of lane pc14 that waited for core lanes dietrig, count2, p4, actcost,
//! phases and p5. Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_ready1.rs.

use super::*;

use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWho as W,
};
use bolt_core::game::w3c_e::{W3cECards, W3cEEffect, W3cEPlay, W3cEUntil};
use bolt_core::game::w4c_count2::{W4cCount2EntersX, W4cCount2Ext};
use bolt_core::{
    P5Is, P5Static, W3cHCount, W3cHEffect, W4cActcostEffect, W4cActcostPrice, W4cP1Event, W4cP1Was,
    W4cP1When, W4cP1Who, W4cP1Whose, W4cP4Count, W4cP4Effect, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4Look,
    W4cP4Match, W4cP4Rest, W4cP4Take, W4cP4To, W4cP4Who, W4cPhasesEffect,
};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Whenever an Elf you control dies".
const ELF_DIES: When = When::LaneW4cP1(W4cP1When::new(
    W4cP1Event::Dies,
    W4cP1Who::Any,
    W4cP1Whose::You,
    &[W4cP1Was::Subtype("Elf")],
));

/// 1 with 5 or less life, else 0: -max(-1, min(0, life - 6)), the min written as a max.
const FATEFUL_HOUR: N = N::Max(&[
    N::Fixed(0),
    N::Times(
        -1,
        &N::Max(&[N::Fixed(-1), N::Sum(&[N::LifeTotal(W::You), N::Fixed(-6)])]),
    ),
]);

/// 1 if X is 0, else 0.
const NO_X: N = N::Max(&[N::Fixed(0), N::Sum(&[N::Fixed(1), N::Times(-1, &N::X)])]);

/// Bounty of Skemfar: up to one land onto the battlefield tapped, up to one Elf into your hand.
const BOUNTY: &W4cP4Look = &W4cP4Look {
    who: W4cP4Who::You,
    from: W4cP4From::Top(W4cP4Count::Fixed(6)),
    how: W4cP4How::Reveal,
    takes: &[
        W4cP4Take::new(
            W4cP4HowMany::UpTo(1),
            W4cP4Match::Land,
            W4cP4To::BattlefieldTapped,
        ),
        W4cP4Take::new(W4cP4HowMany::UpTo(1), W4cP4Match::Subtype("Elf"), W4cP4To::Hand),
    ],
    rest: W4cP4Rest::BottomRandom,
};

/// The card that died, for a trigger about it.
const THAT_CARD: Filter = Filter {
    triggering: true,
    ..graveyard_cards(false, Controller::Any)
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Thraben Doomsayer" => s(
            &[
                "{T}: Create a 1/1 white Human creature token.",
                "Fateful hour — As long as you have 5 or less life, other creatures you control get +2/+2.",
            ],
            |d, t| {
                activated(d, "", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.human, n: 1 }]);
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (2, 2);
                st.scale = Some(Scale::W3cA(&FATEFUL_HOUR));
            },
        ),
        "Decree of Justice" => s(
            &[
                "Create X 4/4 white Angel creature tokens with flying.",
                "Cycling {2}{W}",
                "When you cycle this card, you may pay {X}. If you do, create X 1/1 white Soldier creature tokens.",
            ],
            |d, t| {
                spell(d, vec![], vec![Effect::CreateTokensX { def: t.angel_4 }]);
                let n = activated(d, "{2}{W}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                let pay = W4cActcostEffect::MayPayX(W4cActcostPrice::mana(0, [0; 5]));
                let soldiers = Effect::CreateTokensX { def: t.soldier };
                on(d, When::YouCycleThis, vec![], vec![Effect::LaneW4cActcost(pay), soldiers]);
            },
        ),
        "Fractal Harness" => s(
            &[
                "When this Equipment enters, create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it and attach this Equipment to it.",
                "Whenever equipped creature attacks, double the number of +1/+1 counters on it.",
                "Equip {2}",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                d.subsystems.w4c_count2 = Some(Box::new(W4cCount2Ext {
                    enters_x: Some(W4cCount2EntersX::Cast), // [enters-x] needs X
                    ..W4cCount2Ext::default()
                }));
                let def = t.grown("fractal");
                // `With` does nothing at X = 0, so that token is made on its own.
                let plain = run(NO_X, Do::Tokens { who: W::You, def });
                let e: &'static Effect = Box::leak(Box::new(Effect::CreateTokenWithCountersAmount { def }));
                let with_x = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::X, e });
                on(d, When::Enters, vec![], vec![plain, with_x, Effect::AttachToCreated]);
                let it = Filter { triggering: true, ..CREATURE };
                let double = run(N::It(Stat::PlusCounters), Do::Counters(On::Slot(0)));
                on(d, When::EquippedAttacks, vec![it], vec![double]);
                equip(d, "{2}");
            },
        ),
        "Bounty of Skemfar" => s(
            &["Reveal the top six cards of your library. You may put up to one land card from among them onto the battlefield tapped and up to one Elf card from among them into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| spell(d, vec![], vec![Effect::LaneW4cP4(W4cP4Effect::Look(BOUNTY))]),
        ),
        "Elderfang Venom" => s(
            &[
                "Attacking Elves you control have deathtouch.",
                "Whenever an Elf you control dies, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                const ELVES: &[P5Is] = &[P5Is::You, P5Is::Attacking, P5Is::Subtype("Elf")];
                static_on(d, Scope::W4cP5(P5Static::of(ELVES)), false, Keywords::DEATHTOUCH);
                let lose = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
                on(d, ELF_DIES, vec![], vec![lose, Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Robe of Stars" => s(
            &[
                "Equipped creature gets +0/+3.",
                "Astral Projection — {1}{W}: Equipped creature phases out.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 0, 3, Keywords::NONE);
                d.mana_ext.w4c_phases.card = true;
                d.mana_ext.w4c_phases.remembers_attached = true;
                let out = Effect::LaneW4cPhases(W4cPhasesEffect::PhaseOutAttached);
                activated(d, "{1}{W}", false, vec![], vec![out]);
                equip(d, "{1}");
            },
        ),
        "Serpent's Soul-Jar" => s(
            &[
                "Whenever an Elf you control dies, exile it.",
                "{T}, Pay 2 life: Until end of turn, you may cast a creature spell from among cards exiled with this artifact.",
            ],
            |d, _| {
                on(d, ELF_DIES, vec![THAT_CARD], vec![Effect::ExileCardWithSource(0)]);
                let play = W3cEPlay::cast(W3cEUntil::EndOfTurn).only(W3cECards::Creature).one();
                let cast = Effect::LaneW3cE(W3cEEffect::PlayExiledWithSource { play, yours: false });
                let n = activated(d, "", true, vec![], vec![cast]);
                d.activated[n].life = 2;
            },
        ),
        _ => None,
    }
}

pub const W4_READY1_SCRIPTED: &[&str] = &[
    "Thraben Doomsayer",
    "Decree of Justice",
    "Fractal Harness",
    "Bounty of Skemfar",
    "Elderfang Venom",
    "Robe of Stars",
    "Serpent's Soul-Jar",
];
