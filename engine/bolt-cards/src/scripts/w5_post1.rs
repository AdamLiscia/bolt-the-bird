//! Cards push 5, lane post1: the post-rotation Standard cards core lane post1's pieces unlock
//! (bolt-core game/w5c_post1.rs): speed ("Start your engines!" and max speed), "can't attack or
//! block unless", attacking despite defender, a base P/T static with a condition, and cost
//! reductions from any count. Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json.
//! Tests: tests/w5_post1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCond, W3cDCount, W3cDSpellCost, W3cDSpells};
use bolt_core::{
    W5cPost1Cond, W5cPost1Count, W5cPost1Effect, W5cSmallCond, W5cSmallDiscard, W5cSmallEffect, W5cSmallKinds,
};

/// "Your speed."
static SPEED: W3cACount = W3cACount::W5cPost1(W5cPost1Count::Speed);

/// "Max speed" for an activated or triggered ability.
const MAX: Condition = Condition::W5cPost1(W5cPost1Cond::MaxSpeed);

/// "Max speed" for a static ability: your speed is 4.
const MAX_STATIC: StaticCondition = StaticCondition::W5cSmallCountAtLeast(&SPEED, 4);

const CREATURE_OR_VEHICLE: Filter = Filter {
    artifacts: true,
    grpc_creature_or_vehicle: true,
    ..CREATURE
};

fn lane(e: W5cPost1Effect) -> Effect {
    Effect::LaneW5cPost1(e)
}

/// Count `count`, then do `what` with it (lane A).
fn run(count: W3cACount, what: W3cADo) -> Effect {
    W3cAEffect::Run(count, what).effect()
}

/// "Start your engines!"
fn engines(d: &mut CardDef) {
    d.lp_pb.w5c_post1.start_engines = true;
}

/// "Max speed — [trigger]."
fn max_on(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    conditional(d, when, MAX, targets, effects);
}

/// "Max speed — [cost]: [effect]." (activated); returns its number.
fn max_activated(
    d: &mut CardDef,
    cost: &str,
    tap: bool,
    targets: Vec<Filter>,
    effects: Vec<Effect>,
) -> usize {
    let n = activated(d, cost, tap, targets, effects);
    d.activated[n].lpa_only_if = Some(MAX);
    n
}

/// "Max speed — This creature gets +P/+T and has [keywords]."
fn max_static(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::This, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    (s.condition, s.power, s.toughness) = (Some(MAX_STATIC), power, toughness);
}

/// "Max speed — {3}, Exile this card from your graveyard: Draw a card." (the Surveyors)
fn surveyor(d: &mut CardDef) {
    let n = max_activated(d, "{3}", false, vec![], vec![draw(1)]);
    d.activated[n].from_graveyard = true;
    d.activated[n].exile_self = true;
}

/// "Can't attack or block unless" a lane A count is at least `n`.
fn count_at_least(c: &'static W3cACount, n: i32) -> Condition {
    Condition::W5cSmall(W5cSmallCond::CountAtLeast(c, n))
}

/// Lesson cards in your graveyard.
static LESSON_CARDS: W3cACount = W3cACount::Cards(
    W3cAWho::You,
    W3cAWhat {
        subtypes: &["Lesson"],
        ..W3cAWhat::ANY
    },
);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- speed ----
        "Hazoret, Godseeker" => s(
            &[
                "Start your engines!",
                "{1}, {T}: Target creature with power 2 or less can't be blocked this turn.",
                "Hazoret can't attack or block unless you have max speed.",
            ],
            |d, _| {
                engines(d);
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                activated(d, "{1}", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                d.lp_pb.w5c_post1.fights_only_if = Some(MAX);
            },
        ),
        "The Speed Demon" => s(
            &[
                "Start your engines!",
                "At the beginning of your end step, you draw X cards and lose X life, where X is your speed.",
            ],
            |d, _| {
                engines(d);
                let draw_x = run(SPEED, W3cADo::Draw(W3cAWho::You));
                let lose_x = run(SPEED, W3cADo::LoseLife(W3cAWho::You));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![draw_x, lose_x]);
            },
        ),
        "Far Fortune, End Boss" => s(
            &[
                "Start your engines!",
                "Whenever you attack, Far Fortune deals 1 damage to each opponent.",
                "Max speed — If a source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
            ],
            |d, _| {
                engines(d);
                on(d, When::YouAttack, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.lp_pb.w5c_post1.damage_plus_one_at_max_speed = true;
            },
        ),
        // The copy as Mirari's, after the optional {1}; "it" is the spell (`extra`).
        "Mendicant Core, Guidelight" => s(
            &[
                "Mendicant Core's power is equal to the number of artifacts you control.",
                "Start your engines!",
                "Max speed — Whenever you cast an artifact spell, you may pay {1}. If you do, copy it.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::PerArtifactYouControl));
                engines(d);
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                max_on(d, When::YouCastArtifact, vec![], vec![pay, Effect::CopySpellNewTargets]);
            },
        ),
        "Muraganda Raceway" => s(
            &["Start your engines!", "{T}: Add {C}.", "Max speed — {T}: Add {C}{C}."],
            |d, _| {
                engines(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.w5c_post1.mana_two_at_max_speed = true;
            },
        ),
        "Samut, the Driving Force" => s(
            &[
                "Start your engines!",
                "Other creatures you control get +X/+0, where X is your speed.",
                "Noncreature spells you cast cost {X} less to cast, where X is your speed.",
            ],
            |d, _| {
                engines(d);
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(SPEED.scale()));
                let less = W3cDSpellCost::less(W3cDSpells::Noncreature, W3cDAmount::Per(W3cDCount::W5cPost1(&SPEED), 1));
                d.mana_ext.w3c_d.spell_costs.push(less);
            },
        ),
        "Vnwxt, Verbose Host" => s(
            &[
                "Start your engines!",
                "You have no maximum hand size.",
                "Max speed — If you would draw a card, draw two cards instead.",
            ],
            |d, _| {
                engines(d);
                d.no_max_hand_size = true;
                d.lp_pb.w5c_post1.draws_two_at_max_speed = true;
            },
        ),
        // "A nontoken creature you control" includes Zahur itself (a leaves-the-battlefield
        // trigger looks back, CR 603.10a): its own death as a Dies trigger, if it isn't a token.
        "Zahur, Glory's Past" => s(
            &[
                "Start your engines!",
                "Sacrifice another creature: Surveil 1. Activate only once each turn.",
                "Max speed — Whenever a nontoken creature you control dies, create a tapped 2/2 black Zombie creature token.",
            ],
            |d, t| {
                engines(d);
                let n = activated(d, "", false, vec![], vec![Effect::Surveil { n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].once_each_turn = true;
                let zombie = Effect::CreateTokensTapped { def: t.zombie, n: 1 };
                max_on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![zombie]);
                let itself = Condition::Both(Box::new(MAX), Box::new(Condition::W4cP2SourceIsntToken));
                conditional(d, When::Dies, itself, vec![], vec![zombie]);
            },
        ),
        "Aether Syphon" => s(
            &[
                "Start your engines!",
                "{2}, {T}: Draw a card.",
                "Max speed — Whenever you draw a card, each opponent mills two cards.",
            ],
            |d, _| {
                engines(d);
                activated(d, "{2}", true, vec![], vec![draw(1)]);
                max_on(d, When::YouDraw, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 2 }]);
            },
        ),
        "Amonkhet Raceway" => s(
            &["Start your engines!", "{T}: Add {C}.", "Max speed — {T}: Target creature gains haste until end of turn."],
            |d, _| {
                engines(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                max_activated(d, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            },
        ),
        "Embalmed Ascendant" => s(
            &[
                "Start your engines!",
                "When this creature enters, create a 2/2 black Zombie creature token.",
                "Max speed — Whenever a creature you control dies, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, t| {
                engines(d);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                max_on(d, When::CreatureYouControlDies, vec![], drain);
            },
        ),
        "Endrider Spikespitter" => s(
            &[
                "Start your engines!",
                "Max speed — At the beginning of your upkeep, exile the top card of your library. You may play that card this turn.",
            ],
            |d, _| {
                engines(d);
                max_on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
            },
        ),
        "Gastal Raider" => s(
            &[
                "Start your engines!",
                "When this creature enters, target opponent reveals their hand. You choose an instant or sorcery card from it. That player discards that card.",
                "Max speed — This creature gets +1/+1 and has menace.",
            ],
            |d, _| {
                engines(d);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let what = W5cSmallDiscard::Kinds(W5cSmallKinds { instant: true, sorcery: true, ..W5cSmallKinds::default() });
                on(d, When::Enters, vec![opponent], vec![Effect::LaneW5cSmall(W5cSmallEffect::ChooseDiscard { slot: 0, what })]);
                max_static(d, 1, 1, Keywords::MENACE);
            },
        ),
        "Gastal Thrillseeker" => s(
            &[
                "Start your engines!",
                "When this creature enters, it deals 1 damage to target opponent and you gain 1 life.",
                "Max speed — This creature has deathtouch and haste.",
            ],
            |d, _| {
                engines(d);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opponent], vec![damage(1, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 1 }]);
                max_static(d, 0, 0, Keywords::DEATHTOUCH.with(Keywords::HASTE));
            },
        ),
        "Hour of Victory" => s(
            &[
                "Start your engines!",
                "When this enchantment enters, create a 2/2 black Zombie creature token.",
                "Max speed — {1}{B}, Sacrifice this enchantment: Search your library for a card, put it into your hand, then shuffle. Activate only as a sorcery.",
            ],
            |d, t| {
                engines(d);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]);
                let n = max_activated(d, "{1}{B}", false, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Nesting Bot" => s(
            &[
                "Start your engines!",
                "When this creature dies, create a 1/1 colorless Servo artifact creature token.",
                "Max speed — This creature gets +1/+0.",
            ],
            |d, t| {
                engines(d);
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.servo, n: 1 }]);
                max_static(d, 1, 0, Keywords::NONE);
            },
        ),
        "Outpace Oblivion" => s(
            &[
                "Start your engines!",
                "When this enchantment enters, it deals 5 damage to up to one target creature or planeswalker.",
                "{2}, Sacrifice this enchantment: It deals 2 damage to each player who doesn't have max speed.",
            ],
            |d, _| {
                engines(d);
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![CREATURE_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0))]),
                });
                let n = activated(d, "{2}", false, vec![], vec![lane(W5cPost1Effect::DamageEachPlayerWithoutMaxSpeed(2))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Point the Way" => s(
            &[
                "Start your engines!",
                "{3}{G}, Sacrifice this enchantment: Search your library for up to X basic land cards, where X is your speed. Put those cards onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                engines(d);
                let n = activated(d, "{3}{G}", false, vec![], vec![lane(W5cPost1Effect::BasicsTappedPerSpeed)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Pride of the Road" => s(
            &[
                "Start your engines!",
                "Max speed — At the beginning of combat on your turn, target creature or Vehicle you control gains double strike until end of turn.",
            ],
            |d, _| {
                engines(d);
                let yours = Filter { controller: Controller::You, ..CREATURE_OR_VEHICLE };
                max_on(d, When::BeginCombatYourTurn, vec![yours], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
            },
        ),
        "Racers' Scoreboard" => s(
            &[
                "Start your engines!",
                "When this artifact enters, draw two cards, then discard a card.",
                "Max speed — Spells you cast cost {1} less to cast.",
            ],
            |d, _| {
                engines(d);
                on(d, When::Enters, vec![], vec![draw(2), discard(1)]);
                let at_max = W3cDCond::W5cPost1(W5cSmallCond::CountAtLeast(&SPEED, 4));
                let less = W3cDSpellCost::less(W3cDSpells::Any, W3cDAmount::If(at_max, 1));
                d.mana_ext.w3c_d.spell_costs.push(less);
            },
        ),
        "Risen Necroregent" => s(
            &[
                "Start your engines!",
                "Max speed — At the beginning of your end step, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                engines(d);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                max_on(d, When::EndStep { your_turn_only: true }, vec![], vec![zombie]);
            },
        ),
        // The copy as Lithoform Engine's: any spell you control (a permanent spell's copy becomes a
        // token as it resolves, CR 707.10f).
        "Slick Imitator" => s(
            &[
                "Start your engines!",
                "Max speed — {1}, Sacrifice this creature: Copy target spell you control. You may choose new targets for the copy.",
            ],
            |d, _| {
                engines(d);
                let spell = Filter { controller: Controller::You, ..SPELL };
                let copy = Effect::CopyTargetSpellYouControl { slot: 0, permanent: false };
                let n = max_activated(d, "{1}", false, vec![spell], vec![copy]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Spikeshell Harrier" => s(
            &["When this creature enters, return target creature or Vehicle an opponent controls to its owner's hand. If that opponent's speed is greater than each other player's speed, reduce that opponent's speed by 1. This effect can't reduce their speed below 1."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE_OR_VEHICLE };
                let effects = vec![
                    lane(W5cPost1Effect::NoteSlotController(0)),
                    Effect::Bounce(0),
                    lane(W5cPost1Effect::ReduceSpeedIfGreatest(0)),
                ];
                on(d, When::Enters, vec![theirs], effects);
            },
        ),
        "Avishkar Raceway" => s(
            &["Start your engines!", "{T}: Add {C}.", "Max speed — {3}, {T}, Discard a card: Draw a card."],
            |d, _| {
                engines(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = max_activated(d, "{3}", true, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Endrider Catalyzer" => s(
            &["Start your engines!", "Max speed — {T}: Add {R}{R}."],
            |d, _| {
                engines(d);
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.mana_amount = 2;
                d.lp_pb.w5c_post1.mana_only_at_max_speed = true;
            },
        ),
        "Glitch Ghost Surveyor" | "Goblin Surveyor" | "Loxodon Surveyor" => s(
            &["Start your engines!", "Max speed — {3}, Exile this card from your graveyard: Draw a card."],
            |d, _| {
                engines(d);
                surveyor(d);
            },
        ),
        "Leonin Surveyor" => s(
            &[
                "Start your engines!",
                "During your turn, this creature has first strike.",
                "Max speed — {3}, Exile this card from your graveyard: Draw a card.",
            ],
            |d, _| {
                engines(d);
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                surveyor(d);
            },
        ),
        "Mutant Surveyor" => s(
            &[
                "Start your engines!",
                "{2}: This creature gets +1/+1 until end of turn.",
                "Max speed — {3}, Exile this card from your graveyard: Draw a card.",
            ],
            |d, _| {
                engines(d);
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                surveyor(d);
            },
        ),
        "Kickoff Celebrations" => s(
            &[
                "Start your engines!",
                "When this enchantment enters, you may discard a card. If you do, draw two cards.",
                "Max speed — Sacrifice this enchantment: Creatures and Vehicles you control gain haste until end of turn.",
            ],
            |d, _| {
                engines(d);
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDrawN(2)]);
                let haste = lane(W5cPost1Effect::CreaturesAndVehiclesGainUntilEot(Keywords::HASTE));
                let n = max_activated(d, "", false, vec![], vec![haste]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Lightwheel Enhancements" => s(
            &[
                "Enchant creature or Vehicle",
                "Start your engines!",
                "Enchanted permanent gets +1/+1 and has vigilance.",
                "Max speed — You may cast this card from your graveyard.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE_OR_VEHICLE], vec![]));
                engines(d);
                attached(d, false, 1, 1, Keywords::VIGILANCE);
                d.lp_pb.w5c_post1.graveyard_cast_at_max_speed = true;
            },
        ),
        "Starting Column" => s(
            &[
                "Start your engines!",
                "{T}: Add one mana of any color.",
                "Max speed — {T}, Sacrifice this artifact: Draw two cards, then discard a card.",
            ],
            |d, _| {
                engines(d);
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = max_activated(d, "", true, vec![], vec![draw(2), discard(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Streaking Oilgorger" => s(&["Start your engines!", "Max speed — This creature has lifelink."], |d, _| {
            engines(d);
            max_static(d, 0, 0, Keywords::LIFELINK);
        }),
        "Swiftwing Assailant" => s(&["Start your engines!", "Max speed — This creature gets +0/+1 and has vigilance."], |d, _| {
            engines(d);
            max_static(d, 0, 1, Keywords::VIGILANCE);
        }),
        "Walking Sarcophagus" => s(&["Start your engines!", "Max speed — This creature gets +1/+2."], |d, _| {
            engines(d);
            max_static(d, 1, 2, Keywords::NONE);
        }),

        // ---- can't attack or block unless; defender ----
        "Chief Warg's Company" => s(
            &[
                "This creature can't attack unless you control two or more other Wolves.",
                "At the beginning of your upkeep, create a 2/2 green Wolf creature token.",
            ],
            |d, t| {
                static OTHER_WOLVES: W3cACount = W3cACount::Permanents(
                    W3cAWho::You,
                    W3cAWhat { subtypes: &["Wolf"], other: true, ..W3cAWhat::ANY },
                );
                d.lp_pb.w5c_post1.attacks_only_if = Some(count_at_least(&OTHER_WOLVES, 2));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 }]);
            },
        ),
        "Technodrome" => s(
            &[
                "This creature can't attack or block unless its power is 6 or greater.",
                "{T}, Sacrifice another artifact: Draw a card. Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                static POWER: W3cACount = W3cACount::Source(W3cAStat::Power);
                d.lp_pb.w5c_post1.fights_only_if = Some(count_at_least(&POWER, 6));
                let n = activated(d, "", true, vec![], vec![draw(1), Effect::CountersSelf { n: 1 }]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "The Lion-Turtle" => s(
            &[
                "When The Lion-Turtle enters, you gain 3 life.",
                "The Lion-Turtle can't attack or block unless there are three or more Lesson cards in your graveyard.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.lp_pb.w5c_post1.fights_only_if = Some(count_at_least(&LESSON_CARDS, 3));
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Platypus-Bear" => s(
            &[
                "When this creature enters, mill two cards.",
                "As long as there is a Lesson card in your graveyard, this creature can attack as though it didn't have defender.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                d.lp_pb.w5c_post1.attacks_despite_defender_if = Some(count_at_least(&LESSON_CARDS, 1));
            },
        ),

        // ---- a base P/T static with a condition ----
        "Doc Ock, Sinister Scientist" => s(
            &[
                "As long as there are eight or more cards in your graveyard, Doc Ock has base power and toughness 8/8.",
                "As long as you control another Villain, Doc Ock has hexproof.",
            ],
            |d, _| {
                static GRAVEYARD: W3cACount = W3cACount::Cards(W3cAWho::You, W3cAWhat::ANY);
                static OTHER_VILLAINS: W3cACount = W3cACount::Permanents(
                    W3cAWho::You,
                    W3cAWhat { subtypes: &["Villain"], other: true, ..W3cAWhat::ANY },
                );
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.base_pt, st.condition) = (Some((8, 8)), Some(StaticCondition::W5cSmallCountAtLeast(&GRAVEYARD, 8)));
                d.lp_pb.w5c_post1.base_pt_while_condition = true;
                static_on(d, Scope::This, false, Keywords::HEXPROOF);
                let st = d.statics.last_mut().expect("just added");
                st.condition = Some(StaticCondition::W5cSmallCountAtLeast(&OTHER_VILLAINS, 1));
            },
        ),

        // ---- cost reductions from a count ----
        "Lashwhip Predator" => s(
            &["This spell costs {2} less to cast if your opponents control three or more creatures."],
            |d, _| {
                static THEIR_CREATURES: W3cACount = W3cACount::Permanents(W3cAWho::Opponents, W3cAWhat { creature: true, ..W3cAWhat::ANY });
                let cond = W3cDCond::W5cPost1(W5cSmallCond::CountAtLeast(&THEIR_CREATURES, 3));
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(cond, 2));
            },
        ),
        "Chitin Gravestalker" => s(
            &[
                "This spell costs {1} less to cast for each artifact and/or creature card in your graveyard.",
                "Cycling {2}",
            ],
            |d, _| {
                static CARDS: W3cACount =
                    W3cACount::Cards(W3cAWho::You, W3cAWhat { artifact: true, creature: true, ..W3cAWhat::ANY });
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&CARDS), 1));
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

pub const W5_POST1_SCRIPTED: &[&str] = &[
    "Hazoret, Godseeker",
    "The Speed Demon",
    "Far Fortune, End Boss",
    "Mendicant Core, Guidelight",
    "Muraganda Raceway",
    "Samut, the Driving Force",
    "Vnwxt, Verbose Host",
    "Zahur, Glory's Past",
    "Aether Syphon",
    "Amonkhet Raceway",
    "Embalmed Ascendant",
    "Endrider Spikespitter",
    "Gastal Raider",
    "Gastal Thrillseeker",
    "Hour of Victory",
    "Nesting Bot",
    "Outpace Oblivion",
    "Point the Way",
    "Pride of the Road",
    "Racers' Scoreboard",
    "Risen Necroregent",
    "Slick Imitator",
    "Spikeshell Harrier",
    "Avishkar Raceway",
    "Endrider Catalyzer",
    "Glitch Ghost Surveyor",
    "Goblin Surveyor",
    "Loxodon Surveyor",
    "Leonin Surveyor",
    "Mutant Surveyor",
    "Kickoff Celebrations",
    "Lightwheel Enhancements",
    "Starting Column",
    "Streaking Oilgorger",
    "Swiftwing Assailant",
    "Walking Sarcophagus",
    "Chief Warg's Company",
    "Technodrome",
    "The Lion-Turtle",
    "Platypus-Bear",
    "Doc Ock, Sinister Scientist",
    "Lashwhip Predator",
    "Chitin Gravestalker",
];
