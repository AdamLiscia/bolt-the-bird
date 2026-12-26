//! Cards push 5, core lane copy: the cards its pieces unlock (bolt-core game/w5c_copy.rs), and copy
//! cards that core lane C (game/w3c_c.rs) already covers: token copies and enters-as-a-copy with an
//! exception, storm on an Aura, gravestorm, copying abilities, populate with a rider. Card text:
//! assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_copy.rs (cards) and
//! tests/w5_core_copy.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{
    W3cAttack, W3cCEffect, W3cCast, W3cCount, W3cHaste, W3cIf, W3cKind, W3cObjs, W3cRider, W3cSpell, W3cThen,
    W3cTimes, W3cTokens, W3cUntil, W3cWhen, W3cWho,
};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_c::{w3c_also, w3c_nonlegendary, w3c_only_color, w3c_set_pt};
use bolt_core::{LpPaEffect, LpPbEffect, W5cCopyEffect, W5cCopyOnly, W5cCopyWhen, W5cSmallCond};

const YOUR_ARTIFACT_OR_ENCHANTMENT: Filter = Filter {
    controller: Controller::You,
    ..ARTIFACT_OR_ENCHANTMENT
};

/// "target activated or triggered ability you control" (as its source, `Filter::abilities`).
const YOUR_ABILITY: Filter = Filter {
    spells: false,
    abilities: true,
    lppc_ability_you_control: true,
    ..SPELL
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn become_copy(who: W3cObjs, of: W3cObjs, rider: Option<W3cRider>, until: W3cUntil) -> Effect {
    Effect::LaneW3cC(W3cCEffect::Become {
        who,
        of,
        rider,
        until,
    })
}

/// Crystalline Resonance's ability: "Whenever you cycle a card, you may have this enchantment become
/// a copy of another target permanent until your next turn, except it has this ability."
fn resonance(d: &mut CardDef) {
    let other = Filter {
        other: true,
        ..PERMANENT
    };
    let copy = become_copy(
        W3cObjs::Source,
        W3cObjs::Slot(0),
        except(resonance),
        W3cUntil::YourNextTurn,
    );
    may(
        d,
        When::LaneW5cCopy(W5cCopyWhen::YouCycle),
        vec![other],
        vec![copy],
    );
}

/// "Except his name is Taskmaster, Mercenary Mimic and he's a legendary Human Mercenary Villain
/// creature." (the whole type line: no other card types or subtypes)
fn taskmaster(c: &mut CardDef) {
    c.name = "Taskmaster, Mercenary Mimic".to_string();
    c.types = Types {
        creature: true,
        legendary: true,
        ..Types::default()
    };
    c.subtypes = ["Human", "Mercenary", "Villain"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    c.changeling = false;
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn lane(e: W5cCopyEffect) -> Effect {
    Effect::LaneW5cCopy(e)
}

const fn except(f: fn(&mut CardDef)) -> Option<W3cRider> {
    Some(W3cRider(f))
}

const fn of_source() -> W3cTokens {
    W3cTokens::of(W3cObjs::Source)
}

/// "Station" (CR 702.184), as w3_s10's: the player names the creature to tap; never a creature.
fn station(d: &mut CardDef) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = 0;
}

/// "Embalm {cost}" (CR 702.128): exile this card from your graveyard, as a sorcery: a token copy of
/// it, except `rider` (white, a Zombie, no mana cost).
fn embalm(d: &mut CardDef, cost: &str, rider: fn(&mut CardDef)) {
    let copy = W3cTokens {
        rider: except(rider),
        ..of_source()
    };
    let n = activated(d, cost, false, vec![], vec![copy.effect()]);
    let a = &mut d.activated[n];
    a.from_graveyard = true;
    a.exile_self = true;
    a.sorcery = true;
}

/// Gravestorm (CR 702.69).
fn gravestorm(d: &mut CardDef) {
    d.lp_pb.w5c_copy.gravestorm = true;
    on(
        d,
        When::YouCastThis,
        vec![],
        vec![lane(W5cCopyEffect::Gravestorm)],
    );
}

/// The artifact types (CR 205.3g).
const ARTIFACT_SUBTYPES: &[&str] = &[
    "Attraction",
    "Blood",
    "Bobblehead",
    "Clue",
    "Communicator",
    "Contraption",
    "Equipment",
    "Food",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Powerstone",
    "Spacecraft",
    "Stone",
    "Treasure",
    "Vehicle",
    "Vibranium",
];

/// "Except it's an artifact and it has '{T}: Add {U}.'" (it's no longer a creature, and loses its
/// creature types, CR 205.1a; supertypes stay).
fn effigy(c: &mut CardDef) {
    c.types = Types {
        artifact: true,
        legendary: c.types.legendary,
        snow: c.types.snow,
        basic: c.types.basic,
        ..Types::default()
    };
    c.subtypes.retain(|s| ARTIFACT_SUBTYPES.contains(&s.as_str()));
    c.changeling = false;
    if c.mana.is_none() {
        c.mana = Some(ManaSource::of(&[Color::Blue]));
    } else {
        activated(
            c,
            "",
            true,
            vec![],
            vec![Effect::AddMana {
                color: Color::Blue,
                n: 1,
            }],
        );
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- enters as a copy, with an exception (lane C's W3cEnter) ----
        "Machine God's Effigy" => s(
            &[
                "You may have this artifact enter as a copy of any creature on the battlefield, except it's an artifact and it has \"{T}: Add {U}.\"",
                "{T}: Add {U}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(effigy));
            },
        ),
        "Colossal Clone Master" => s(
            &["Strange new worlds \u{2014} You may have this creature enter as a copy of any creature on the battlefield, except it isn't legendary and it has \"This creature's power and toughness are each equal to the number of differently named lands you control.\""],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(|c| {
                    w3c_nonlegendary(c);
                    w3c_set_pt(c, 0, 0);
                    let lands = N::DistinctNames(W::You, What::LAND);
                    c.subsystems.w3c_a.cda = Some((Some(lands), Some(lands)));
                }));
            },
        ),
        // ---- token copies with an exception (lane C's W3cTokens) ----
        "Adagia, Windswept Bastion" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "Station",
                "12+ | {3}{W}, {T}: Create a token that's a copy of target artifact or enchantment you control, except it's legendary. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                station(d);
                let copy = W3cTokens {
                    rider: except(|c| c.types.legendary = true),
                    ..W3cTokens::of(W3cObjs::Slot(0))
                };
                let n = activated(d, "{3}{W}", true, vec![YOUR_ARTIFACT_OR_ENCHANTMENT], vec![copy.effect()]);
                d.activated[n].sorcery = true;
                d.activated[n].min_kind_counters = 12;
            },
        ),
        "Gruff Triplets" => s(
            &[
                "When this creature enters, if it isn't a token, create two tokens that are copies of it.",
                "When this creature dies, put a number of +1/+1 counters equal to its power on each creature you control named Gruff Triplets.",
            ],
            |d, _| {
                let two = W3cTokens {
                    n: W3cCount::N(2),
                    ..of_source()
                };
                conditional(d, When::Enters, Condition::W3cC(W3cIf::NotAToken), vec![], vec![two.effect()]);
                let triplets = What {
                    creature: true,
                    named: Some("Gruff Triplets"),
                    ..What::ANY
                };
                let counters = run(N::Source(Stat::Power), Do::Counters(On::Each(W::You, triplets)));
                on(d, When::Dies, vec![], vec![counters]);
            },
        ),
        "Life of the Party" => s(
            &[
                "Whenever this creature attacks, it gets +X/+0 until end of turn, where X is the number of creatures you control.",
                "When this creature enters, if it's not a token, each opponent creates a token that's a copy of it. The tokens are goaded for the rest of the game.",
            ],
            |d, _| {
                let x = run(
                    N::Permanents(W::You, What::CREATURE),
                    Do::Pump { on: On::Source, power: 1, toughness: 0 },
                );
                on(d, When::Attacks, vec![], vec![x]);
                let theirs = W3cTokens {
                    who: W3cWho::These(Who::EachOpponent),
                    ..of_source()
                };
                let goad = lane(W5cCopyEffect::GoadLastCreatedForever);
                conditional(d, When::Enters, Condition::W3cC(W3cIf::NotAToken), vec![], vec![theirs.effect(), goad]);
            },
        ),
        "Ran and Shaw" => s(
            &[
                "Flying, firebending 2",
                "When Ran and Shaw enter, if you cast them and there are three or more Dragon and/or Lesson cards in your graveyard, create a token that's a copy of Ran and Shaw, except it's not legendary.",
                "{3}{R}: Dragons you control get +2/+0 until end of turn.",
            ],
            |d, _| {
                // Firebending 2 as Zhao's: "Whenever this creature attacks, add {R}{R}" (the mana empties
                // with the pool).
                on(d, When::Attacks, vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]);
                let cards = What {
                    subtypes: &["Dragon", "Lesson"],
                    ..What::ANY
                };
                let count: &'static N = Box::leak(Box::new(N::Cards(W::You, cards)));
                let three = Condition::W5cSmall(W5cSmallCond::CountAtLeast(count, 3));
                let both = Condition::Both(Box::new(Condition::CastIt), Box::new(three));
                let copy = W3cTokens {
                    rider: except(w3c_nonlegendary),
                    ..of_source()
                };
                conditional(d, When::Enters, both, vec![], vec![copy.effect()]);
                let pump = Effect::PumpYourSubtypeEot { sub: "Dragon", power: 2, toughness: 0 };
                activated(d, "{3}{R}", false, vec![], vec![pump]);
            },
        ),
        "God-Pharaoh's Gift" => s(
            &["At the beginning of combat on your turn, you may exile a creature card from your graveyard. If you do, create a token that's a copy of that card, except it's a 4/4 black Zombie. It gains haste until end of turn."],
            |d, _| {
                let copy = W3cTokens {
                    rider: except(|c| {
                        w3c_set_pt(c, 4, 4);
                        w3c_only_color(c, Color::Black);
                        bolt_core::game::w3c_c::w3c_only_creature_type(c, "Zombie");
                    }),
                    haste: W3cHaste::UntilEndOfTurn,
                    ..W3cTokens::of(W3cObjs::Found)
                };
                let effects = vec![
                    lane(W5cCopyEffect::SnapshotGraveyard),
                    Effect::MayExileFromGraveyard { n: 1, creature_only: true },
                    lane(W5cCopyEffect::FoundExiledFromGraveyard),
                    copy.effect(),
                ];
                on(d, When::BeginCombatYourTurn, vec![], effects);
            },
        ),
        "Heart-Piercer Manticore" => s(
            &[
                "When this creature enters, you may sacrifice another creature. When you do, this creature deals damage equal to that creature's power to any target.",
                "Embalm {5}{R}",
            ],
            |d, _| {
                // CR 603.12: "when you do" is a reflexive trigger (trigger 1), its amount the sacrificed
                // creature's last-known power (as Ziatora's).
                let sac = vec![
                    Effect::MaySacrificeAnother,
                    Effect::LaneLpPb(LpPbEffect::GrowReflexiveSacrificedPower(1)),
                ];
                on(d, When::Enters, vec![], sac);
                let hit = Effect::LaneLpPb(LpPbEffect::SourceDamageSlotAmount(0));
                on(d, When::Never, vec![Filter::ANY], vec![hit]);
                embalm(d, "{5}{R}", |c| {
                    w3c_only_color(c, Color::White);
                    w3c_also(c, &["Zombie"]);
                    c.cost = ManaCost::default();
                });
            },
        ),
        "Gyrus, Waker of Corpses" => s(
            &[
                "Gyrus enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it.",
                "Whenever Gyrus attacks, you may exile target creature card with lesser power from your graveyard. If you do, create a token that's a copy of that card and that's tapped and attacking. Exile the token at end of combat.",
            ],
            |d, _| {
                d.lp_pb.w5c_copy.enters_with_mana_spent = true;
                let lesser = Filter {
                    power_less_than_source: true,
                    ..graveyard_cards(true, Controller::You)
                };
                let copy = W3cTokens {
                    tapped: true,
                    attacking: W3cAttack::Choose,
                    then: W3cThen::ExileAtEndOfCombat,
                    ..W3cTokens::of(W3cObjs::Found)
                };
                let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: true });
                may(d, When::Attacks, vec![lesser], vec![exile, copy.effect()]);
            },
        ),
        "Mirror Match" => s(
            &[
                "Cast this spell only during the declare blockers step.",
                "For each creature attacking you or a planeswalker you control, create a token that's a copy of that creature and that's blocking that creature. Exile those tokens at end of combat.",
            ],
            |d, _| {
                d.lp_pb.w5c_copy.cast_only_during_declare_blockers = true;
                spell(d, vec![], vec![lane(W5cCopyEffect::TokensBlockingYourAttackers)]);
            },
        ),
        "Watchful Radstag" => s(
            &["Evolve", "Whenever this creature evolves, create a token that's a copy of it."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
                on(d, When::LaneW5cCopy(W5cCopyWhen::Evolves), vec![], vec![of_source().effect()]);
            },
        ),
        // ---- becomes a copy ----
        "Crystalline Resonance" => s(
            &["Whenever you cycle a card, you may have this enchantment become a copy of another target permanent until your next turn, except it has this ability."],
            |d, _| resonance(d),
        ),
        "Taskmaster, Mercenary Mimic" => s(
            &["Photographic Reflexes \u{2014} At the beginning of your first main phase, until your next turn, Taskmaster becomes a copy of up to one target creature on the battlefield or creature card in a graveyard, except his name is Taskmaster, Mercenary Mimic and he's a legendary Human Mercenary Villain creature."],
            |d, _| {
                let target = Filter {
                    graveyard: Some(true),
                    lpa_or_battlefield_creature: true,
                    ..CREATURE
                };
                let copy = become_copy(W3cObjs::Source, W3cObjs::Slot(0), except(taskmaster), W3cUntil::YourNextTurn);
                d.triggers.push(Trigger {
                    when: When::FirstMainPhaseYourTurn,
                    ability: up_to(vec![target], vec![copy]),
                });
            },
        ),
        "Nascent Metamorph" => s(
            &["Whenever this creature attacks or blocks, target opponent reveals cards from the top of their library until they reveal a creature card. This creature becomes a copy of that card until end of turn. Then that player puts all cards revealed this way on the bottom of their library in a random order."],
            |d, _| {
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![OPPONENT], vec![lane(W5cCopyEffect::RevealUntilCreatureBecomeCopyEot(0))]);
                }
            },
        ),
        // ---- copies of spells ----
        "Tempest Technique" => s(
            &[
                "Storm",
                "Enchant creature you control",
                "Enchanted creature gets +1/+1 for each enchantment you control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerEnchantmentYouControl);
                // Storm: each copy is an Aura spell with a new target, which becomes a token Aura.
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        "Crackling Spellslinger" => s(
            &["When this creature enters, if you cast it, the next instant or sorcery spell you cast this turn has storm."],
            |d, _| {
                on_if(d, Condition::CastIt, vec![], vec![lane(W5cCopyEffect::NextInstantSorceryHasStorm(1))]);
                // Trigger 1: that spell's storm, copying it once for each spell cast before it.
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(LpPaEffect::StormCopyExtra)]);
            },
        ),
        "Case of the Shifting Visage" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "To solve \u{2014} There are fifteen or more cards in your graveyard.",
                "Solved \u{2014} Whenever you cast a nonlegendary creature spell, copy that spell.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                let count: &'static N = Box::leak(Box::new(N::Cards(W::You, What::ANY)));
                let fifteen = Condition::W5cSmall(W5cSmallCond::CountAtLeast(count, 15));
                let to_solve = Condition::Both(Box::new(Condition::CaseUnsolved), Box::new(fifteen));
                conditional(d, When::EndStep { your_turn_only: true }, to_solve, vec![], vec![Effect::SolveCase]);
                let cast = W3cCast { nonlegendary: true, ..W3cCast::of(W3cKind::Creature) };
                let copy = Effect::LaneW3cC(W3cCEffect::CopySpell { of: W3cSpell::Extra, n: W3cTimes::N(1), rider: None, gains: None });
                conditional(d, When::W3cC(W3cWhen::YouCast(cast)), Condition::CaseSolved, vec![], vec![copy]);
            },
        ),
        "Follow the Bodies" => s(&["Gravestorm", "Investigate."], |d, t| {
            gravestorm(d);
            spell(d, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Ominous Harvest" => s(&["Gravestorm", "Target player draws a card and loses 1 life."], |d, _| {
            gravestorm(d);
            let effects = vec![
                Effect::Draw { who: Who::TargetPlayer(0), n: 1 },
                Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 },
            ];
            spell(d, vec![Filter::PLAYER], effects);
        }),
        // ---- copies of abilities ----
        "Echo, Perceptive Prodigy" => s(
            &[
                "{1}, {T}: Copy target activated or triggered ability you control from a creature source. You may choose new targets for the copy.",
            ],
            |d, _| {
                let ability = Filter { w5c_copy: W5cCopyOnly::AbilityFromCreatureSource, ..YOUR_ABILITY };
                activated(d, "{1}", true, vec![ability], vec![Effect::CopyTargetAbilityYouControl(0)]);
            },
        ),
        "Abstruse Archaic" => s(
            &[
                "{1}, {T}: Copy target activated or triggered ability you control from a colorless source. You may choose new targets for the copy.",
            ],
            |d, _| {
                let ability = Filter { w5c_copy: W5cCopyOnly::AbilityFromColorlessSource, ..YOUR_ABILITY };
                activated(d, "{1}", true, vec![ability], vec![Effect::CopyTargetAbilityYouControl(0)]);
            },
        ),
        "Mister Fantastic" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, draw a card.",
                "{R}{G}{W}{U}, {T}: Copy target triggered ability you control twice. You may choose new targets for the copies.",
            ],
            |d, _| {
                let cast = Condition::W3cC(W3cIf::CastNoncreatureThisTurn);
                conditional(d, When::BeginCombatYourTurn, cast, vec![], vec![draw(1)]);
                let ability = Filter { lppc_triggered_only: true, ..YOUR_ABILITY };
                let twice = lane(W5cCopyEffect::CopyTargetAbility { slot: 0, times: 2 });
                activated(d, "{R}{G}{W}{U}", true, vec![ability], vec![twice]);
            },
        ),
        // ---- populate with a rider ----
        "Determined Iteration" => s(
            &["At the beginning of combat on your turn, populate. The token created this way gains haste. Sacrifice it at the beginning of the next end step."],
            |d, _| on(d, When::BeginCombatYourTurn, vec![], vec![lane(W5cCopyEffect::PopulateHasteSacrificeAtEnd)]),
        ),
        _ => None,
    }
}

pub const W5_COPY_SCRIPTED: &[&str] = &[
    "Machine God's Effigy",
    "Colossal Clone Master",
    "Adagia, Windswept Bastion",
    "Gruff Triplets",
    "Life of the Party",
    "Ran and Shaw",
    "God-Pharaoh's Gift",
    "Heart-Piercer Manticore",
    "Tempest Technique",
    "Follow the Bodies",
    "Ominous Harvest",
    "Echo, Perceptive Prodigy",
    "Abstruse Archaic",
    "Mister Fantastic",
    "Determined Iteration",
    "Gyrus, Waker of Corpses",
    "Mirror Match",
    "Watchful Radstag",
    "Crystalline Resonance",
    "Taskmaster, Mercenary Mimic",
    "Nascent Metamorph",
    "Crackling Spellslinger",
    "Case of the Shifting Visage",
];
