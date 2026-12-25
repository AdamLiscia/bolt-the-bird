//! Cards push 5, lane HA: park harvest on top of train 5's core, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_ha.rs.
//!
//! Mostly train 5's lane small pieces (count conditions as statics and intervening ifs, kind-limited
//! hand picks, the blocking and attack triggers) on cards parked before they existed.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{
    G13Effect, LpPaEffect, LpPbEffect, W5cSmallCond, W5cSmallDiscard, W5cSmallEffect, W5cSmallKinds,
    W5cSmallWhen,
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// "you gained life this turn" (any amount).
static LIFE_GAINED: W3cACount = W3cACount::LifeGained(W3cAWho::You);
/// "the cards you've drawn this turn"
static DRAWN: W3cACount = W3cACount::Drawn(W3cAWho::You);
/// "the spells you've cast this turn"
static SPELLS_CAST: W3cACount = W3cACount::SpellsCast(W3cAWho::You);
/// "Lesson cards in your graveyard"
static LESSONS: W3cACount = W3cACount::Cards(
    W3cAWho::You,
    W3cAWhat {
        subtypes: &["Lesson"],
        ..W3cAWhat::ANY
    },
);
/// "instant and/or sorcery cards in your graveyard"
static INSTANTS_SORCERIES: W3cACount = W3cACount::Cards(
    W3cAWho::You,
    W3cAWhat {
        instant: true,
        sorcery: true,
        ..W3cAWhat::ANY
    },
);
/// "noncreature, nonland cards in your graveyard"
static NONCREATURE_NONLAND: W3cACount = W3cACount::Cards(
    W3cAWho::You,
    W3cAWhat {
        noncreature: true,
        nonland: true,
        ..W3cAWhat::ANY
    },
);
/// "creatures died this turn" (anyone's, tokens included)
static DIED: W3cACount = W3cACount::CreaturesDied(W3cAWho::Everyone, false);

fn small(e: W5cSmallEffect) -> Effect {
    Effect::LaneW5cSmall(e)
}

/// "if [count] is at least `n`", as a trigger's intervening if (checked again as it resolves).
fn at_least(c: &'static W3cACount, n: i32) -> Condition {
    Condition::W5cSmall(W5cSmallCond::CountAtLeast(c, n))
}

/// A static on `scope` that's on "as long as [count] is at least `n`" (lane small3's count static).
fn while_at_least(
    d: &mut CardDef,
    scope: Scope,
    c: &'static W3cACount,
    n: i32,
    pt: (i32, i32),
    keywords: Keywords,
) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.condition = Some(StaticCondition::W5cSmallCountAtLeast(c, n));
    (st.power, st.toughness) = pt;
}

/// Empower Jace `n`, as Fatehold Charm's (w3_s3).
fn empower_jace(t: &Tokens, n: u8) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace {
        n,
        def: t.grown("jace_empower"),
    }))
}

/// A prepare card's spell half, as w3_s4's `prepared` (game/prepare.rs); `enters` for "This creature
/// enters prepared."
fn prepare(d: &mut CardDef, enters: bool, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = enters;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Mowu is the grown token; the untap is lane small's.
        "Jiang Yanggu, Never Alone" => s(
            &[
                "When Jiang Yanggu enters, create Mowu, a legendary 3/3 green Dog creature token.",
                "At the beginning of your end step, untap all tokens you control.",
            ],
            |d, t| {
                let mowu = Effect::CreateToken { who: Who::You, def: t.grown("mowu"), n: 1 };
                on(d, When::Enters, vec![], vec![mowu]);
                let untap = small(W5cSmallEffect::UntapAllYourTokens);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![untap]);
            },
        ),
        // The pick as Auntie's Sentence's (lane Z3); Empower Jace as Fatehold Charm's.
        "Solve for Disappointment" => s(
            &[
                "Target opponent reveals their hand. You choose a nonland permanent card from it. That player discards that card.",
                "Empower Jace 1.",
            ],
            |d, t| {
                let pick = small(W5cSmallEffect::ChooseDiscard { slot: 0, what: W5cSmallDiscard::NonlandPermanent });
                spell(d, vec![OPPONENT], vec![pick, empower_jace(t, 1)]);
            },
        ),
        // The trigger as Sigil of Valor's (lane Z3): the equipped creature is the trigger's `extra`.
        "S.H.I.E.L.D. Spy Kit" => s(
            &[
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature attacks alone, untap it and scry 1.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                let fx = vec![Effect::UntapExtra, Effect::Scry { n: 1 }];
                on(d, When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone), vec![], fx);
                equip(d, "{1}");
            },
        ),
        // The evasion as Beloved Princess's (lane Z).
        "April O'Neil, Kunoichi Trainee" => s(
            &[
                "When April O'Neil enters, scry 2.",
                "April O'Neil can't be blocked by creatures with power 3 or greater.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                d.lp_pb.w5c_small.unblockable_by_power_at_least = Some(3);
            },
        ),
        // As Netcaster Spider's (lane Z3), +5/+0; reach is its keyword line.
        "Skystinger" => s(
            &["Whenever this creature blocks a creature with flying, this creature gets +5/+0 until end of turn."],
            |d, _| {
                let pump = Effect::PumpSelf { power: 5, toughness: 0 };
                on(d, When::LaneW5cSmall(W5cSmallWhen::BlocksCreatureWithFlying), vec![], vec![pump]);
            },
        ),
        // Mode 1 as Golgari Charm's; mode 2's pick as Divest's (lane Z3).
        "Poison the Waters" => s(
            &[
                "Choose one —",
                "• All creatures get -1/-1 until end of turn.",
                "• Target player reveals their hand. You choose an artifact or creature card from it. That player discards that card.",
            ],
            |d, _| {
                let shrink = Ability::new(
                    vec![],
                    vec![
                        Effect::PumpAll { who: Who::You, power: -1, toughness: -1 },
                        Effect::PumpAll { who: Who::EachOpponent, power: -1, toughness: -1 },
                    ],
                );
                let kinds = W5cSmallKinds { artifact: true, creature: true, ..W5cSmallKinds::default() };
                let pick = small(W5cSmallEffect::ChooseDiscard { slot: 0, what: W5cSmallDiscard::Kinds(kinds) });
                modes(d, vec![shrink, Ability::new(vec![Filter::PLAYER], vec![pick])]);
            },
        ),
        // Infusion: lane small3's count static on the life you gained this turn.
        "Thornfist Striker" => s(
            &[
                "Ward {1}",
                "Infusion — Creatures you control get +1/+0 and have trample as long as you gained life this turn.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{1}");
                while_at_least(d, Scope::YourCreatures, &LIFE_GAINED, 1, (1, 0), Keywords::TRAMPLE);
            },
        ),
        // The may-draw as lane W's "becomes the target of a spell or ability an opponent controls".
        "Tenured Concocter" => s(
            &[
                "Whenever this creature becomes the target of a spell or ability an opponent controls, you may draw a card.",
                "Infusion — This creature gets +2/+0 as long as you gained life this turn.",
            ],
            |d, _| {
                may(d, When::LpWBecomesTargetOfOpponent, vec![], vec![draw(1)]);
                while_at_least(d, Scope::This, &LIFE_GAINED, 1, (2, 0), Keywords::NONE);
            },
        ),
        "Ulna Alley Shopkeep" => s(
            &["Infusion — This creature gets +2/+0 as long as you gained life this turn."],
            |d, _| while_at_least(d, Scope::This, &LIFE_GAINED, 1, (2, 0), Keywords::NONE),
        ),
        "Messenger Hawk" => s(
            &[
                "When this creature enters, create a Clue token.",
                "This creature gets +2/+0 as long as you've drawn two or more cards this turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.clue, n: 1 }]);
                while_at_least(d, Scope::This, &DRAWN, 2, (2, 0), Keywords::NONE);
            },
        ),
        "Foggy Swamp Hunters" => s(
            &["As long as you've drawn two or more cards this turn, this creature has lifelink and menace."],
            |d, _| {
                let k = Keywords::LIFELINK.with(Keywords::MENACE);
                while_at_least(d, Scope::This, &DRAWN, 2, (0, 0), k);
            },
        ),
        "June, Bounty Hunter" => s(
            &[
                "June can't be blocked as long as you've drawn two or more cards this turn.",
                "{1}, Sacrifice another creature: Create a Clue token. Activate only during your turn.",
            ],
            |d, t| {
                while_at_least(d, Scope::This, &DRAWN, 2, (0, 0), Keywords::UNBLOCKABLE);
                let n = activated(d, "{1}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.clue, n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Lake-town Toymaker" => s(
            &["At the beginning of combat on your turn, if you've drawn two or more cards this turn, another target creature you control gets +3/+0 and gains first strike until end of turn."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                let fx = vec![
                    Effect::Pump { slot: 0, power: 3, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE },
                ];
                conditional(d, When::BeginCombatYourTurn, at_least(&DRAWN, 2), vec![other], fx);
            },
        ),
        "First-Time Flyer" => s(
            &["This creature gets +1/+1 as long as there's a Lesson card in your graveyard."],
            |d, _| while_at_least(d, Scope::This, &LESSONS, 1, (1, 1), Keywords::NONE),
        ),
        // Reach and deathtouch: its keyword line.
        "Walltop Sentries" => s(
            &["When this creature dies, if there's a Lesson card in your graveyard, you gain 2 life."],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                conditional(d, When::Dies, at_least(&LESSONS, 1), vec![], vec![gain]);
            },
        ),
        // The power as Enigma Drake's (on the battlefield), with lane A's graveyard-card count.
        "Dragonfly Swarm" => s(
            &[
                "Flying, ward {1}",
                "This creature's power is equal to the number of noncreature, nonland cards in your graveyard.",
                "When this creature dies, if there's a Lesson card in your graveyard, draw a card.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{1}");
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(NONCREATURE_NONLAND.scale()));
                conditional(d, When::Dies, at_least(&LESSONS, 1), vec![], vec![draw(1)]);
            },
        ),
        "Illvoi Infiltrator" => s(
            &[
                "This creature can't be blocked if you've cast two or more spells this turn.",
                "Whenever this creature deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                while_at_least(d, Scope::This, &SPELLS_CAST, 2, (0, 0), Keywords::UNBLOCKABLE);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // Vigilance: its keyword line.
        "Brightspear Zealot" => s(
            &["This creature gets +2/+0 as long as you've cast two or more spells this turn."],
            |d, _| while_at_least(d, Scope::This, &SPELLS_CAST, 2, (2, 0), Keywords::NONE),
        ),
        "Ghitu Lavarunner" => s(
            &["As long as there are two or more instant and/or sorcery cards in your graveyard, this creature gets +1/+0 and has haste."],
            |d, _| while_at_least(d, Scope::This, &INSTANTS_SORCERIES, 2, (1, 0), Keywords::HASTE),
        ),
        // Prepare as Emeritus of Ideation's; the deaths count as lane A's (anyone's creatures).
        "Emeritus of Woe // Demonic Tutor" => s(
            &[
                "This creature enters prepared.",
                "At the beginning of your end step, if two or more creatures died this turn, this creature becomes prepared.",
            ],
            |d, _| {
                let tutor = Ability::new(vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                prepare(d, true, "Demonic Tutor", "{1}{B}", false, tutor);
                d.subsystems.w3c_a.counts_deaths = true;
                let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                conditional(d, When::EndStep { your_turn_only: true }, at_least(&DIED, 2), vec![], prepared);
            },
        ),
        "Bloodline Recollector // Ancestral Craving" => s(
            &["At the beginning of each end step, if three or more creatures died this turn, this creature becomes prepared."],
            |d, _| {
                let craving = Ability::new(
                    vec![Filter::PLAYER],
                    vec![
                        Effect::Draw { who: Who::TargetPlayer(0), n: 3 },
                        Effect::LoseLife { who: Who::TargetPlayer(0), n: 3 },
                    ],
                );
                prepare(d, false, "Ancestral Craving", "{B}", true, craving);
                d.subsystems.w3c_a.counts_deaths = true;
                let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                conditional(d, When::EndStep { your_turn_only: false }, at_least(&DIED, 3), vec![], prepared);
            },
        ),
        _ => None,
    }
}

pub const W5_HA_SCRIPTED: &[&str] = &[
    "Jiang Yanggu, Never Alone",
    "Solve for Disappointment",
    "S.H.I.E.L.D. Spy Kit",
    "April O'Neil, Kunoichi Trainee",
    "Skystinger",
    "Poison the Waters",
    "Thornfist Striker",
    "Tenured Concocter",
    "Ulna Alley Shopkeep",
    "Messenger Hawk",
    "Foggy Swamp Hunters",
    "June, Bounty Hunter",
    "Lake-town Toymaker",
    "First-Time Flyer",
    "Walltop Sentries",
    "Dragonfly Swarm",
    "Illvoi Infiltrator",
    "Brightspear Zealot",
    "Ghitu Lavarunner",
    "Emeritus of Woe // Demonic Tutor",
    "Bloodline Recollector // Ancestral Craving",
];
