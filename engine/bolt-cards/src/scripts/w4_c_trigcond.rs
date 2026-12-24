//! Cards push 4, core lane trigcond: cards unlocked by triggers that know what caused them, or how
//! many (bolt-core game/w4c_trigcond.rs).
//! Card text: assets/CMD_oracle.json, CMD_oracle_ext.json. Tests: tests/w4_c_trigcond.rs.

use super::*;
use bolt_core::{
    LpPbEffect, W4cTrigcondCondition, W4cTrigcondEffect as Op, W4cTrigcondSpell, W4cTrigcondWhen as Ev,
};

/// One of this lane's effects.
fn op(e: Op) -> Effect {
    Effect::LaneW4cTrigcond(e)
}

/// "Whenever [ev], [effects]", without targets.
fn upon(d: &mut CardDef, ev: Ev, effects: Vec<Effect>) {
    on(d, When::W4cTrigcond(ev), vec![], effects);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- The precon cards ----
        "Captain America, Living Legend" => s(
            &["Whenever a creature you control becomes tapped during your turn, if it's the first time that creature has become tapped this turn, untap it."],
            |d, _| upon(d, Ev::YourCreatureFirstTappedOnYourTurn, vec![op(Op::UntapIt)]),
        ),
        "Hawkeye, Avenging Archer" => s(
            &[
                "Whenever a creature an opponent controls dies, if Hawkeye dealt damage to it this turn, draw a card.",
                "{T}: Hawkeye deals 1 damage to any target.",
            ],
            |d, _| {
                upon(d, Ev::DamagedByThisDies { opponents: true }, vec![draw(1)]);
                activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "She-Hulk, Wallbreaker" => s(
            &[
                "Other Heroes you control have trample.",
                "Whenever a Hero you control becomes blocked, put a +1/+1 counter on that Hero for each creature blocking it.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourSubtype("Hero"), false, Keywords::TRAMPLE);
                upon(d, Ev::YoursBecomesBlocked("Hero"), vec![op(Op::CounterOnItPerBlocker)]);
            },
        ),
        "Storm, Queen of Wakanda" => s(
            &[
                "Whenever Storm attacks, until end of turn, another target attacking creature gains flying and gets +X/+0, where X is Storm's power.",
                "Whenever a creature with flying attacks you, Storm deals damage equal to her power to that creature.",
            ],
            |d, _| {
                let other = Filter { attacking: true, other: true, ..CREATURE };
                let lift = Op::SlotGainsAndGetsThisPower { slot: 0, keywords: Keywords::FLYING };
                on(d, When::Attacks, vec![other], vec![op(lift)]);
                upon(d, Ev::AttacksYou { flying: true }, vec![op(Op::ThisDamagesItByPower)]);
            },
        ),
        "Love on the Battlefield" => s(
            &["Whenever you attack with exactly two creatures, those creatures gain first strike until end of turn, then draw a card. Whenever either of those creatures deals combat damage to a player this combat, put a +1/+1 counter on it."],
            |d, _| {
                let watch = op(Op::WatchAttackersHits { trigger: 1 });
                let gain = op(Op::AttackersGain(Keywords::FIRST_STRIKE));
                upon(d, Ev::YouAttackWithExactly(2), vec![gain, draw(1), watch]);
                // Trigger 1: set up by the first.
                upon(d, Ev::Delayed, vec![op(Op::CountersOnIt(1))]);
            },
        ),
        "Lady Loki, Agent of Chaos" => s(
            &["Whenever you cast your first instant, sorcery, or Villain spell each turn, exile it, then exile cards from the top of your library until you exile a nonland card. Lady Loki deals damage to each opponent equal to the difference between that spell's mana value and that nonland card's mana value. You may cast that card without paying its mana cost."],
            |d, _| {
                let first = Ev::YouCastNth { what: W4cTrigcondSpell::InstantSorceryOr("Villain"), nth: 1 };
                upon(d, first, vec![op(Op::ExileItForNextNonland)]);
            },
        ),
        "Nakia, Wakandan Operative" => s(
            &[
                "Whenever your commander enters, you become the monarch.",
                "{2}, {T}: Put two +1/+1 counters on target creature or Vehicle. Activate only as a sorcery.",
            ],
            |d, _| {
                upon(d, Ev::YourCommanderEnters, vec![Effect::BecomeMonarch]);
                let target = Filter { artifacts: true, grpc_creature_or_vehicle: true, ..CREATURE };
                let n = activated(d, "{2}", true, vec![target], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "W'Kabi, Shield of the Nation" => s(
            &["Whenever you attack with your commander, if you control an artifact with mana value 4 or greater, create a 4/4 green Rhino creature token with trample."],
            |d, t| {
                let rhino = Effect::CreateToken { who: Who::You, def: t.grown("rhino_4_4_green_trample"), n: 1 };
                let artifact = Condition::W4cTrigcond(W4cTrigcondCondition::ControlArtifactWithManaValue(4));
                let attack = When::W4cTrigcond(Ev::YouAttackWithYourCommander);
                conditional(d, attack, artifact, vec![], vec![rhino]);
            },
        ),
        // ---- Others the same triggers cover ----
        "Hawkeye's Bow" => s(
            &[
                "Equipped creature gets +1/+0 and has reach.",
                "Whenever equipped creature becomes tapped, it deals 1 damage to each opponent.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 0, Keywords::REACH);
                upon(d, Ev::AttachedTapped { or_damaged: false }, vec![op(Op::ItDamagesEachOpponent(1))]);
                equip(d, "{1}");
            },
        ),
        "Cryoshatter" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets -5/-0.",
                "When enchanted creature becomes tapped or is dealt damage, destroy it.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                attached(d, false, -5, 0, Keywords::NONE);
                upon(d, Ev::AttachedTapped { or_damaged: true }, vec![op(Op::DestroyIt)]);
            },
        ),
        "Vein Drinker" => s(
            &[
                "{R}, {T}: This creature deals damage equal to its power to target creature. That creature deals damage equal to its power to this creature.",
                "Whenever a creature dealt damage by this creature this turn dies, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                activated(d, "{R}", true, vec![CREATURE], vec![op(Op::TradePowerWithSlot(0))]);
                upon(d, Ev::DamagedByThisDies { opponents: false }, vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Sabotage Strategist" => s(
            &[
                "Whenever one or more creatures attack you, those creatures get -1/-0 until end of turn.",
                "Exhaust — {5}{U}{U}: Put three +1/+1 counters on this creature.",
            ],
            |d, _| {
                upon(d, Ev::AttackedYou, vec![op(Op::YourAttackersGet { power: -1, toughness: 0 })]);
                let n = activated(d, "{5}{U}{U}", false, vec![], vec![Effect::CountersSelf { n: 3 }]);
                d.activated[n].exhaust = true;
            },
        ),
        "Don't Move" => s(
            &["Destroy all tapped creatures. Until your next turn, whenever a creature becomes tapped, destroy it."],
            |d, _| {
                let all = Effect::LaneLpPb(LpPbEffect::GrowDestroyAllTappedCreatures);
                spell(d, vec![], vec![all, op(Op::WatchTapsUntilYourNextTurn { trigger: 0 })]);
                upon(d, Ev::Delayed, vec![op(Op::DestroyIt)]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const W4_C_TRIGCOND_SCRIPTED: &[&str] = &[
    "Captain America, Living Legend",
    "Hawkeye, Avenging Archer",
    "She-Hulk, Wallbreaker",
    "Storm, Queen of Wakanda",
    "Love on the Battlefield",
    "Lady Loki, Agent of Chaos",
    "Nakia, Wakandan Operative",
    "W'Kabi, Shield of the Nation",
    "Hawkeye's Bow",
    "Cryoshatter",
    "Vein Drinker",
    "Sabotage Strategist",
    "Don't Move",
];
