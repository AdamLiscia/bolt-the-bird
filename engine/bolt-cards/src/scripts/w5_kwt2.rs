//! Cards push 5, lane kwt2: the cards core lane kwt2's pieces unlock (bolt-core
//! game/w5c_kwt2.rs): void, "whenever this creature attacks while saddled", becoming saddled or an
//! artifact creature, "whenever you activate an exhaust ability", "whenever this creature saddles a
//! Mount or crews a Vehicle during your main phase" and firebending. Two speed cards borrow core
//! lane post1's pieces and two -1/-1 counter precon cards core lane H's. Card text:
//! assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_kwt2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::W3cACount;
use bolt_core::{
    G9Effect, G9Hook, LpPbEffect, W5cKwt2Cond, W5cKwt2Effect, W5cKwt2When, W5cPost1Cond, W5cPost1Count,
};
use bolt_core::{W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHWhen};

/// Void, as an intervening "if".
const VOID: Condition = Condition::W5cKwt2(W5cKwt2Cond::Void);

/// "Whenever this creature attacks while saddled" (checked as it triggers).
const SADDLED: Condition = Condition::W5cKwt2(W5cKwt2Cond::SourceSaddled);

/// "Your speed" (core lane post1).
static SPEED: W3cACount = W3cACount::W5cPost1(W5cPost1Count::Speed);

/// "Max speed" for an activated ability (core lane post1).
const MAX: Condition = Condition::W5cPost1(W5cPost1Cond::MaxSpeed);

/// "Max speed" for a static ability (core lane post1).
const MAX_STATIC: StaticCondition = StaticCondition::W5cSmallCountAtLeast(&SPEED, 4);

/// A Mount or Vehicle (anyone's).
const MOUNT_OR_VEHICLE: Filter = Filter {
    any_permanent: true,
    subtypes_any: &["Mount", "Vehicle"],
    ..CREATURE
};

/// The permanent that caused the trigger (not a target).
const IT: Filter = Filter {
    triggering: true,
    any_permanent: true,
    ..CREATURE
};

const END_STEP: When = When::EndStep { your_turn_only: true };

fn lane(e: W5cKwt2Effect) -> Effect {
    Effect::LaneW5cKwt2(e)
}

/// The card reads void.
fn void(d: &mut CardDef) {
    d.lp_pb.w5c_kwt2.void = true;
}

/// "Void — `then` instead if ...": `then` with void, else `otherwise`.
fn if_void(then: &'static [Effect], otherwise: &'static [Effect]) -> Effect {
    lane(W5cKwt2Effect::IfVoid { then, otherwise })
}

/// "Void — At the beginning of your end step, if ..., [effects]."
fn void_end_step(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    void(d);
    conditional(d, END_STEP, VOID, targets, effects);
}

/// "Whenever this creature attacks while saddled, [effects]."
fn attacks_saddled(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    conditional(d, When::Attacks, SADDLED, targets, effects);
}

/// Saddle N (CR 702.171), as The Gitrog's.
fn saddle(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::BecomeSaddled]);
    d.activated[k].saddle = n;
    d.activated[k].sorcery = true;
    d.activated[k].victim_in_extra = true;
}

/// Crew N (CR 702.122).
fn crew(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[k].crew = n;
}

/// "Start your engines!" (core lane post1).
fn engines(d: &mut CardDef) {
    d.lp_pb.w5c_post1.start_engines = true;
}

const fn dmg(amount: i32, slot: u8) -> Effect {
    Effect::Damage {
        amount,
        kicked: None,
        to: Recipient::Target(slot),
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- void ----
        "Plasma Bolt" => s(
            &[
                "Plasma Bolt deals 2 damage to any target.",
                "Void — Plasma Bolt deals 3 damage instead if a nonland permanent left the battlefield this turn or a spell was warped this turn.",
            ],
            |d, _| {
                void(d);
                const THREE: &[Effect] = &[dmg(3, 0)];
                const TWO: &[Effect] = &[dmg(2, 0)];
                spell(d, vec![Filter::ANY], vec![if_void(THREE, TWO)]);
            },
        ),
        "Tragic Trajectory" => s(
            &[
                "Target creature gets -2/-2 until end of turn.",
                "Void — That creature gets -10/-10 until end of turn instead if a nonland permanent left the battlefield this turn or a spell was warped this turn.",
            ],
            |d, _| {
                void(d);
                const BIG: &[Effect] = &[Effect::Pump { slot: 0, power: -10, toughness: -10 }];
                const SMALL: &[Effect] = &[Effect::Pump { slot: 0, power: -2, toughness: -2 }];
                spell(d, vec![CREATURE], vec![if_void(BIG, SMALL)]);
            },
        ),
        "Hymn of the Faller" => s(
            &[
                "Surveil 1, then you draw a card and lose 1 life.",
                "Void — If a nonland permanent left the battlefield this turn or a spell was warped this turn, draw another card.",
            ],
            |d, _| {
                void(d);
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                const ANOTHER: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                let another = if_void(ANOTHER, &[]);
                spell(d, vec![], vec![Effect::Surveil { n: 1 }, draw(1), lose, another]);
            },
        ),
        "Decode Transmissions" => s(
            &[
                "You draw two cards and lose 2 life.",
                "Void — If a nonland permanent left the battlefield this turn or a spell was warped this turn, instead you draw two cards and each opponent loses 2 life.",
            ],
            |d, _| {
                void(d);
                const THEN: &[Effect] = &[
                    Effect::Draw { who: Who::You, n: 2 },
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                ];
                const OTHERWISE: &[Effect] =
                    &[Effect::Draw { who: Who::You, n: 2 }, Effect::LoseLife { who: Who::You, n: 2 }];
                spell(d, vec![], vec![if_void(THEN, OTHERWISE)]);
            },
        ),
        "Voidforged Titan" => s(
            &["Void — At the beginning of your end step, if a nonland permanent left the battlefield this turn or a spell was warped this turn, you draw a card and lose 1 life."],
            |d, _| void_end_step(d, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]),
        ),
        "Insatiable Skittermaw" | "Kavaron Skywarden" => s(
            &["Void — At the beginning of your end step, if a nonland permanent left the battlefield this turn or a spell was warped this turn, put a +1/+1 counter on this creature."],
            |d, _| void_end_step(d, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Interceptor Mechan" => s(
            &[
                "When this creature enters, return target artifact or creature card from your graveyard to your hand.",
                "Void — At the beginning of your end step, if a nonland permanent left the battlefield this turn or a spell was warped this turn, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                let card = Filter { artifact_or_creature_card: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                void_end_step(d, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Elegy Acolyte" => s(
            &[
                "Whenever one or more creatures you control deal combat damage to a player, you draw a card and lose 1 life.",
                "Void — At the beginning of your end step, if a nonland permanent left the battlefield this turn or a spell was warped this turn, create a 2/2 colorless Robot artifact creature token.",
            ],
            |d, t| {
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![draw(1), lose]);
                let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_2_2_artifact"), n: 1 };
                void_end_step(d, vec![], vec![robot]);
            },
        ),
        "Hylderblade" => s(
            &[
                "Equipped creature gets +3/+1.",
                "Void — At the beginning of your end step, if a nonland permanent left the battlefield this turn or a spell was warped this turn, attach this Equipment to target creature you control.",
                "Equip {4}",
            ],
            |d, _| {
                attached(d, false, 3, 1, Keywords::NONE);
                void_end_step(d, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                equip(d, "{4}");
            },
        ),
        "Roving Actuator" => s(
            &["Void — When this creature enters, if a nonland permanent left the battlefield this turn or a spell was warped this turn, exile up to one target instant or sorcery card with mana value 2 or less from your graveyard. Copy it. You may cast the copy without paying its mana cost."],
            |d, _| {
                void(d);
                let card = Filter {
                    instant_or_sorcery: true,
                    max_mana_value: Some(2),
                    ..graveyard_cards(false, Controller::You)
                };
                let mut ability = up_to(vec![card], vec![Effect::ExileCastCopyFree(0)]);
                ability.condition = Some(VOID);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        // ---- attacks while saddled ----
        "Guardian Sunmare" => s(
            &[
                "Ward {2}",
                "Whenever this creature attacks while saddled, search your library for a nonland permanent card with mana value 3 or less, put it onto the battlefield, then shuffle.",
                "Saddle 4",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let what = SearchFor::W5cKwt2NonlandPermanentMvAtMost(3);
                attacks_saddled(d, vec![], vec![search(what, SearchTo::Battlefield { tapped: false })]);
                saddle(d, 4);
            },
        ),
        "Autarch Mammoth" => s(
            &[
                "When this creature enters and whenever it attacks while saddled, create a 3/3 green Elephant creature token.",
                "Saddle 5",
            ],
            |d, t| {
                let elephant = Effect::CreateToken { who: Who::You, def: t.elephant_3, n: 1 };
                on(d, When::Enters, vec![], vec![elephant]);
                attacks_saddled(d, vec![], vec![elephant]);
                saddle(d, 5);
            },
        ),
        "Dracosaur Auxiliary" => s(
            &["Whenever this creature attacks while saddled, it deals 2 damage to any target.", "Saddle 3"],
            |d, _| {
                attacks_saddled(d, vec![Filter::ANY], vec![dmg(2, 0)]);
                saddle(d, 3);
            },
        ),
        "Gloryheath Lynx" => s(
            &[
                "Whenever this creature attacks while saddled, search your library for a basic Plains card, reveal it, put it into your hand, then shuffle.",
                "Saddle 2",
            ],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                attacks_saddled(d, vec![], vec![search(plains, SearchTo::Hand)]);
                saddle(d, 2);
            },
        ),
        "Lagorin, Soul of Alacria" => s(
            &[
                "Whenever Lagorin attacks while saddled, put a +1/+1 counter on each of up to two target Mounts and/or Vehicles.",
                "Saddle 1",
            ],
            |d, _| {
                let counters = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                let mut ability = up_to(vec![MOUNT_OR_VEHICLE; 2], counters);
                ability.condition = Some(SADDLED);
                d.triggers.push(Trigger { when: When::Attacks, ability });
                saddle(d, 1);
            },
        ),
        "Unswerving Sloth" => s(
            &[
                "Whenever this creature attacks while saddled, it gains indestructible until end of turn. Untap all creatures you control.",
                "Saddle 4",
            ],
            |d, _| {
                let effects = vec![
                    Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE },
                    Effect::UntapCreaturesYouControl,
                ];
                attacks_saddled(d, vec![], effects);
                saddle(d, 4);
            },
        ),
        "Alacrian Jaguar" => s(
            &["Whenever this creature attacks while saddled, it gets +2/+2 until end of turn.", "Saddle 1"],
            |d, _| {
                attacks_saddled(d, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                saddle(d, 1);
            },
        ),
        "Brightfield Glider" => s(
            &[
                "Whenever this creature attacks while saddled, it gets +1/+2 and gains flying until end of turn.",
                "Saddle 3",
            ],
            |d, _| {
                let effects = vec![
                    Effect::PumpSelf { power: 1, toughness: 2 },
                    Effect::GrantSelf { keywords: Keywords::FLYING },
                ];
                attacks_saddled(d, vec![], effects);
                saddle(d, 3);
            },
        ),
        "Brightfield Mustang" => s(
            &[
                "Whenever this creature attacks while saddled, untap it and put a +1/+1 counter on it.",
                "Saddle 1",
            ],
            |d, _| {
                attacks_saddled(d, vec![], vec![Effect::UntapSelf, Effect::CountersSelf { n: 1 }]);
                saddle(d, 1);
            },
        ),
        "Gilded Ghoda" => s(
            &["Whenever this creature attacks while saddled, create a Treasure token.", "Saddle 1"],
            |d, t| {
                attacks_saddled(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                saddle(d, 1);
            },
        ),
        "Venomsac Lagac" => s(
            &["Whenever this creature attacks while saddled, it gets +0/+3 until end of turn.", "Saddle 2"],
            |d, _| {
                attacks_saddled(d, vec![], vec![Effect::PumpSelf { power: 0, toughness: 3 }]);
                saddle(d, 2);
            },
        ),
        // ---- becomes saddled / an artifact creature ----
        "Kolodin, Triumph Caster" => s(
            &[
                "Mounts and Vehicles you control have haste.",
                "Whenever a Mount you control enters, it becomes saddled until end of turn.",
                "Whenever a Vehicle you control enters, it becomes an artifact creature until end of turn.",
            ],
            |d, _| {
                // Haste matters only to a creature: a Vehicle has it whenever it's one. "Another" in the
                // enters triggers is any permanent (Kolodin is neither a Mount nor a Vehicle).
                static_on(d, Scope::W5cSmallYourAnyOf(&["Mount", "Vehicle"]), false, Keywords::HASTE);
                let saddled = lane(W5cKwt2Effect::Saddle { slot: 0, if_mount: false });
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Mount"]), vec![IT], vec![saddled]);
                let creature = lane(W5cKwt2Effect::ArtifactCreature { slot: 0, if_vehicle: false });
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Vehicle"]), vec![IT], vec![creature]);
            },
        ),
        "Alacrian Armory" => s(
            &[
                "Creatures you control get +0/+1 and have vigilance.",
                "At the beginning of combat on your turn, choose up to one target Mount or Vehicle you control. Until end of turn, that permanent becomes saddled if it's a Mount and becomes an artifact creature if it's a Vehicle.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::VIGILANCE);
                d.statics.last_mut().expect("just added").toughness = 1;
                let yours = Filter { controller: Controller::You, ..MOUNT_OR_VEHICLE };
                let effects = vec![
                    lane(W5cKwt2Effect::Saddle { slot: 0, if_mount: true }),
                    lane(W5cKwt2Effect::ArtifactCreature { slot: 0, if_vehicle: true }),
                ];
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: up_to(vec![yours], effects) });
            },
        ),
        // ---- saddles or crews ----
        "Canyon Vaulter" => s(
            &["Whenever this creature saddles a Mount or crews a Vehicle during your main phase, that Mount or Vehicle gains flying until end of turn."],
            |d, _| {
                let when = When::LaneW5cKwt2(W5cKwt2When::SaddlesOrCrewsInYourMain);
                on(d, when, vec![IT], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
            },
        ),
        "Reckless Velocitaur" => s(
            &["Whenever this creature saddles a Mount or crews a Vehicle during your main phase, that Mount or Vehicle gets +2/+0 and gains trample until end of turn."],
            |d, _| {
                let when = When::LaneW5cKwt2(W5cKwt2When::SaddlesOrCrewsInYourMain);
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                ];
                on(d, when, vec![IT], effects);
            },
        ),
        // ---- exhaust ----
        "Adrenaline Jockey" => s(
            &[
                "Whenever a player casts a spell, if it's not their turn, this creature deals 4 damage to them.",
                "Whenever you activate an exhaust ability, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                // As Scytheclaw Raptor's (pg_grow_r9_pb).
                let n = d.triggers.len();
                let dmg = Effect::LaneLpPb(LpPbEffect::G9(G9Effect::DamageCaster { n: 4, per_noncreature: false }));
                on(d, When::Never, vec![], vec![dmg]);
                d.lp_pb.g9_hook = Some((G9Hook::PlayerCastsOffTurn, n));
                let when = When::LaneW5cKwt2(W5cKwt2When::YouActivateExhaust);
                on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Rangers' Aetherhive" => s(
            &[
                "Whenever you activate an exhaust ability, create a 1/1 colorless Thopter artifact creature token with flying.",
                "Crew 1",
            ],
            |d, t| {
                let when = When::LaneW5cKwt2(W5cKwt2When::YouActivateExhaust);
                on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
                crew(d, 1);
            },
        ),
        // ---- firebending ----
        "Sun Warriors" => s(
            &[
                "Firebending X, where X is the number of creatures you control.",
                "{5}: Create a 1/1 white Ally creature token.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![lane(W5cKwt2Effect::Firebend { n: 0, per_creature: true })]);
                let ally = Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 };
                activated(d, "{5}", false, vec![], vec![ally]);
            },
        ),
        "Zuko, Exiled Prince" => s(
            &[
                "Firebending 3",
                "{3}: Exile the top card of your library. You may play that card this turn.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![lane(W5cKwt2Effect::Firebend { n: 3, per_creature: false })]);
                activated(d, "{3}", false, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
            },
        ),
        // ---- -1/-1 counters (core lane H's pieces, as Hapatra's and the Wither cards') ----
        "The Scorpion God" => s(
            &[
                "Whenever a creature with a -1/-1 counter on it dies, draw a card.",
                "{1}{B}{R}: Put a -1/-1 counter on another target creature.",
                "When The Scorpion God dies, return it to its owner's hand at the beginning of the next end step.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let any = W3cHWhen::CreatureDiesWith { whose: Controller::Any, nontoken: false, kinds: Kinds::MINUS };
                on(d, When::W3cH(any), vec![], vec![draw(1)]);
                let other = Filter { other: true, ..CREATURE };
                let minus = Effect::LaneW3cH(Op::Put { on: At::Slot(0), kind: Kinds::MINUS, n: 1 });
                activated(d, "{1}{B}{R}", false, vec![other], vec![minus]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfFromGraveyardToHandAtNextEnd]);
            },
        ),
        "The Reaper, King No More" => s(
            &[
                "When The Reaper enters, put a -1/-1 counter on each of up to two target creatures.",
                "Whenever a creature an opponent controls with a -1/-1 counter on it dies, you may put that card onto the battlefield under your control. Do this only once each turn.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let minus = |slot| Effect::LaneW3cH(Op::Put { on: At::Slot(slot), kind: Kinds::MINUS, n: 1 });
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE; 2], vec![minus(0), minus(1)]) });
                // "You may ... Do this only once each turn.": offered until it's done once this turn.
                let theirs =
                    W3cHWhen::CreatureDiesWith { whose: Controller::Opponent, nontoken: false, kinds: Kinds::MINUS };
                let that_card = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                const THEN: &[Effect] = &[Effect::MarkDoneThisTurn, Effect::Reanimate(0)];
                let ask = Effect::LaneW3cH(Op::May { count: Count::EventAmount, at_least: 1, then: THEN });
                on(d, When::W3cH(theirs), vec![that_card], vec![Effect::StopIfDoneThisTurn, ask]);
            },
        ),
        // ---- speed (core lane post1's pieces) ----
        "Burnout Bashtronaut" => s(
            &[
                "Start your engines!",
                "{2}: This creature gets +1/+0 until end of turn.",
                "Max speed — This creature has double strike.",
            ],
            |d, _| {
                engines(d);
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                static_on(d, Scope::This, false, Keywords::DOUBLE_STRIKE);
                d.statics.last_mut().expect("just added").condition = Some(MAX_STATIC);
            },
        ),
        "Perilous Snare" => s(
            &[
                "Start your engines!",
                "When this artifact enters, exile target nonland permanent an opponent controls until this artifact leaves the battlefield.",
                "Max speed — {T}: Put a +1/+1 counter on target creature or Vehicle you control. Activate only as a sorcery.",
            ],
            |d, _| {
                engines(d);
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                let yours = Filter {
                    artifacts: true,
                    grpc_creature_or_vehicle: true,
                    controller: Controller::You,
                    ..CREATURE
                };
                let n = activated(d, "", true, vec![yours], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].lpa_only_if = Some(MAX);
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W5_KWT2_SCRIPTED: &[&str] = &[
    "Plasma Bolt",
    "Tragic Trajectory",
    "Hymn of the Faller",
    "Decode Transmissions",
    "Voidforged Titan",
    "Insatiable Skittermaw",
    "Kavaron Skywarden",
    "Interceptor Mechan",
    "Elegy Acolyte",
    "Hylderblade",
    "Roving Actuator",
    "Guardian Sunmare",
    "Autarch Mammoth",
    "Dracosaur Auxiliary",
    "Gloryheath Lynx",
    "Lagorin, Soul of Alacria",
    "Unswerving Sloth",
    "Alacrian Jaguar",
    "Brightfield Glider",
    "Brightfield Mustang",
    "Gilded Ghoda",
    "Venomsac Lagac",
    "Kolodin, Triumph Caster",
    "Alacrian Armory",
    "Canyon Vaulter",
    "Reckless Velocitaur",
    "Adrenaline Jockey",
    "Rangers' Aetherhive",
    "Sun Warriors",
    "Zuko, Exiled Prince",
    "The Scorpion God",
    "The Reaper, King No More",
    "Burnout Bashtronaut",
    "Perilous Snare",
];
