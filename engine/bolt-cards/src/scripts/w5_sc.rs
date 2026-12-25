//! Cards push 5, lane SC: post-rotation Standard cards (newest sets first), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_sc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{
    LpPaEffect, W3cBCond, W3cBEffect, W3cHCount, W3cHEffect, W3cHSet, W4cP910What as P9What,
    W4cP910When as P9When,
};

/// "Whenever you cast an instant or sorcery spell" (w3_c_c's): the trigger's amount is the mana
/// spent to cast that spell.
const OPUS: When = When::W3cC(W3cWhen::YouCast(W3cCast::of(W3cKind::InstantOrSorcery)));

/// Repartee (w4_c_p910's): "Whenever you cast an instant or sorcery spell that targets a creature".
const REPARTEE: When = When::W4cP910(P9When::YouCastSpellTargetingCreature);

/// "Whenever [this creature] attacks alone": no other creature counts (`CreatureOf(&[])` matches none).
const ATTACKS_ALONE: When = When::W4cP910(P9When::AttacksAlone {
    what: P9What::CreatureOf(&[]),
    or_this: true,
});

/// Opus: `first`, then "if five or more mana was spent to cast that spell, `five`", else `less`
/// (core lane H's If on the trigger's amount, the mana spent).
fn opus(d: &mut CardDef, first: Vec<Effect>, five: Vec<Effect>, less: Vec<Effect>) {
    d.lp_pb.w3c_h.on = true;
    let check = Effect::LaneW3cH(W3cHEffect::If {
        count: W3cHCount::EventAmount,
        at_least: 5,
        then: five.leak(),
        otherwise: less.leak(),
    });
    let mut effects = first;
    effects.push(check);
    on(d, OPUS, vec![], effects);
}

/// Prepare (game/prepare.rs, as w3_s6's): the spell half, cast as a copy while prepared.
fn prepare(d: &mut CardDef, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

/// "If `cond`, `then`", checked as it resolves (w3_c_b's `when`).
fn when(cond: W3cBCond, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: &[],
    })
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Black Widow, Double Agent" => s(
            &[
                "Whenever a creature you control attacks alone, it gains first strike and menace until end of turn.",
            ],
            |d, _| {
                let alone = When::W4cP910(P9When::AttacksAlone { what: P9What::Any, or_this: false });
                let it = Filter { triggering: true, ..CREATURE };
                let gains = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE.with(Keywords::MENACE) };
                on(d, alone, vec![it], vec![gains]);
            },
        ),
        "Luke Cage, Power Man" => s(
            &["Unbreakable Skin — Whenever Luke Cage attacks alone, he gets +2/+0 and gains indestructible until end of turn."],
            |d, _| {
                let skin = vec![
                    Effect::PumpSelf { power: 2, toughness: 0 },
                    Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE },
                ];
                on(d, ATTACKS_ALONE, vec![], skin);
            },
        ),
        "Hero in Training" => s(
            &["When this creature enters, draw a card. If you control another Hero, you gain 2 life."],
            |d, _| {
                let hero = W3cBCond::Holds(Condition::ControlAnother("Hero".into()));
                on(d, When::Enters, vec![], vec![draw(1), when(hero, vec![Effect::GainLife { who: Who::You, n: 2 }])]);
            },
        ),
        "Thunderdrum Soloist" => s(
            &[
                "Opus — Whenever you cast an instant or sorcery spell, this creature deals 1 damage to each opponent. If five or more mana was spent to cast that spell, this creature deals 3 damage to each opponent instead.",
            ],
            |d, _| {
                let three = vec![damage(3, Recipient::EachOpponent)];
                opus(d, vec![], three, vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Tackle Artist" => s(
            &[
                "Opus — Whenever you cast an instant or sorcery spell, put a +1/+1 counter on this creature. If five or more mana was spent to cast that spell, put two +1/+1 counters on this creature instead.",
            ],
            |d, _| {
                opus(d, vec![], vec![Effect::CountersSelf { n: 2 }], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Spectacular Skywhale" => s(
            &[
                "Opus — Whenever you cast an instant or sorcery spell, this creature gets +3/+0 until end of turn. If five or more mana was spent to cast that spell, put three +1/+1 counters on this creature instead.",
            ],
            |d, _| {
                let pump = vec![Effect::PumpSelf { power: 3, toughness: 0 }];
                opus(d, vec![], vec![Effect::CountersSelf { n: 3 }], pump);
            },
        ),
        "Deluge Virtuoso" => s(
            &[
                "When this creature enters, tap target creature an opponent controls and put a stun counter on it.",
                "Opus — Whenever you cast an instant or sorcery spell, this creature gets +1/+1 until end of turn. If five or more mana was spent to cast that spell, this creature gets +2/+2 until end of turn instead.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
                let big = vec![Effect::PumpSelf { power: 2, toughness: 2 }];
                opus(d, vec![], big, vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Expressive Firedancer" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, this creature gets +1/+1 until end of turn. If five or more mana was spent to cast that spell, this creature also gains double strike until end of turn."],
            |d, _| {
                let pump = vec![Effect::PumpSelf { power: 1, toughness: 1 }];
                opus(d, pump, vec![Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE }], vec![]);
            },
        ),
        "Molten-Core Maestro" => s(
            &[
                "Opus — Whenever you cast an instant or sorcery spell, put a +1/+1 counter on this creature. If five or more mana was spent to cast that spell, add an amount of {R} equal to this creature's power.",
            ],
            |d, _| {
                let mana = vec![Effect::AddManaSourcePower(Color::Red)];
                opus(d, vec![Effect::CountersSelf { n: 1 }], mana, vec![]);
            },
        ),
        "Muse Seeker" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, draw a card. Then discard a card unless five or more mana was spent to cast that spell."],
            |d, _| opus(d, vec![draw(1)], vec![], vec![discard(1)]),
        ),
        "Exhibition Tidecaller" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, target player mills three cards. If five or more mana was spent to cast that spell, that player mills ten cards instead."],
            |d, _| {
                let ten = vec![Effect::Mill { who: Who::TargetPlayer(0), n: 10 }];
                opus(d, vec![], ten, vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
                d.triggers.last_mut().expect("opus").ability.targets = vec![Filter::PLAYER];
            },
        ),
        "Informed Inkwright" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, create a 1/1 white and black Inkling creature token with flying.",
            ],
            |d, t| {
                on(d, REPARTEE, vec![], vec![token(t.grown("inkling_1_1_white_black_flying"))]);
            },
        ),
        "Landscape Painter // Vibrant Idea" => s(&["This creature enters prepared."], |d, _| {
            prepare(d, "Vibrant Idea", "{4}{U}", false, Ability::new(vec![], vec![draw(2)]));
            d.prepare.enters_prepared = true;
        }),
        "Campus Composer // Aqueous Aria" => s(&["Ward {2}", "This creature enters prepared."], |d, t| {
            d.ward = ManaCost::parse("{2}");
            let aria = Ability::new(vec![], vec![token(t.grown("elemental_3_3_blue_red_flying"))]);
            prepare(d, "Aqueous Aria", "{4}{U}", false, aria);
            d.prepare.enters_prepared = true;
        }),
        "Aberrant Manawurm" => s(
            &[
                "Whenever you cast an instant or sorcery spell, this creature gets +X/+0 until end of turn, where X is the amount of mana spent to cast that spell.",
            ],
            |d, _| {
                let pump = W3cADo::Pump { on: W3cAOn::Source, power: 1, toughness: 0 };
                on(d, OPUS, vec![], vec![W3cAEffect::Run(W3cACount::Amount, pump).effect()]);
            },
        ),
        "Old-Growth Educator" => s(
            &[
                "Infusion — When this creature enters, put two +1/+1 counters on it if you gained life this turn.",
            ],
            |d, _| {
                let gained = W3cBCond::Holds(Condition::YouGainedLifeThisTurn);
                on(d, When::Enters, vec![], vec![when(gained, vec![Effect::CountersSelf { n: 2 }])]);
            },
        ),
        "Poisoner's Apprentice" => s(
            &["Infusion — When this creature enters, target creature an opponent controls gets -4/-4 until end of turn if you gained life this turn."],
            |d, _| {
                let gained = W3cBCond::Holds(Condition::YouGainedLifeThisTurn);
                let shrink = Effect::Pump { slot: 0, power: -4, toughness: -4 };
                on(d, When::Enters, vec![OPP_CREATURE], vec![when(gained, vec![shrink])]);
            },
        ),
        "Grave Researcher // Reanimate" => s(
            &["At the beginning of your upkeep, surveil 1. Then if there are three or more creature cards in your graveyard, this creature becomes prepared."],
            |d, _| {
                let three = W3cBCond::Holds(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(3));
                let ready = when(three, vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }, ready]);
                // Reanimate: "Put target creature card from a graveyard onto the battlefield under your control.
                // You lose life equal to that card's mana value." (as Reanimate's own script: the loss first).
                let card = graveyard_cards(true, Controller::Any);
                let effects = vec![Effect::LoseLifeSlotManaValue(0), Effect::Reanimate(0)];
                prepare(d, "Reanimate", "{B}", false, Ability::new(vec![card], effects));
            },
        ),
        // Bats, Insects, Snakes and Spiders by `has_subtype` (changelings count).
        "Blech, Loafing Pest" => s(
            &["Whenever you gain life, put a +1/+1 counter on each Pest, Bat, Insect, Snake, and Spider you control."],
            |d, _| {
                let kinds = W3cAWhat::sub(&["Pest", "Bat", "Insect", "Snake", "Spider"]);
                let each = W3cADo::Counters(W3cAOn::Each(W3cAWho::You, kinds));
                on(d, When::YouGainLife, vec![], vec![W3cAEffect::Run(W3cACount::Fixed(1), each).effect()]);
            },
        ),
        "Ant-Man's Army" => s(
            &["When this creature enters, create a Food token or a Treasure token."],
            |d, t| {
                let food = Ability::new(vec![], vec![token(t.food)]);
                let treasure = Ability::new(vec![], vec![token(t.treasure)]);
                on_modal(d, When::Enters, None, vec![food, treasure]);
            },
        ),
        "Matterbending Mage" => s(
            &[
                "When this creature enters, return up to one other target creature to its owner's hand.",
                "Whenever you cast a spell with {X} in its mana cost, this creature can't be blocked this turn.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Bounce(0)]) });
                let x_spell = When::W3cC(W3cWhen::YouCast(W3cCast { has_x: true, ..W3cCast::of(W3cKind::Any) }));
                on(d, x_spell, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // "If he's equipped" is checked only as it resolves: with no Equipment the count is 0 and nothing happens.
        "Whiplash, Vengeful Engineer" => s(
            &[
                "Whiplash enters tapped.",
                "Whenever Whiplash attacks, if he's equipped, each opponent loses X life and you gain X life, where X is the number of Equipment attached to him.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let x = W3cACount::AttachedToSource(W3cAWhat::sub(&["Equipment"]));
                let lose = W3cAEffect::Run(x, W3cADo::LoseLife(W3cAWho::Opponents)).effect();
                let gain = W3cAEffect::Run(x, W3cADo::GainLife(W3cAWho::You)).effect();
                on(d, When::Attacks, vec![], vec![lose, gain]);
            },
        ),
        "Growth Curve" => s(
            &["Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on that creature."],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)]),
        ),
        "Lorehold Charm" => s(
            &[
                "Choose one —",
                "• Each opponent sacrifices a nontoken artifact of their choice.",
                "• Return target artifact or creature card with mana value 2 or less from your graveyard to the battlefield.",
                "• Creatures you control get +1/+1 and gain trample until end of turn.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let card = Filter {
                    artifact_or_creature_card: true,
                    max_mana_value: Some(2),
                    ..graveyard_cards(false, Controller::You)
                };
                const YOURS: W3cHSet = W3cHSet::Filter(&YOUR_CREATURE);
                let pump = Effect::LaneW3cH(W3cHEffect::PumpEach { set: YOURS, power: 1, toughness: 1, keywords: Keywords::TRAMPLE });
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::SacrificeNontokenArtifact(Who::EachOpponent)]),
                        Ability::new(vec![card], vec![Effect::Reanimate(0)]),
                        Ability::new(vec![], vec![pump]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W5_SC_SCRIPTED: &[&str] = &[
    "Black Widow, Double Agent",
    "Luke Cage, Power Man",
    "Hero in Training",
    "Thunderdrum Soloist",
    "Tackle Artist",
    "Spectacular Skywhale",
    "Deluge Virtuoso",
    "Expressive Firedancer",
    "Molten-Core Maestro",
    "Muse Seeker",
    "Exhibition Tidecaller",
    "Informed Inkwright",
    "Landscape Painter // Vibrant Idea",
    "Campus Composer // Aqueous Aria",
    "Aberrant Manawurm",
    "Old-Growth Educator",
    "Poisoner's Apprentice",
    "Grave Researcher // Reanimate",
    "Blech, Loafing Pest",
    "Ant-Man's Army",
    "Matterbending Mage",
    "Whiplash, Vengeful Engineer",
    "Growth Curve",
    "Lorehold Charm",
];
