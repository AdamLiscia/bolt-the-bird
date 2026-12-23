//! Cards push 4 core, lane want6: fourteen cards (engine half: bolt-core/src/game/w4c_want6.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want6.rs.

use super::pg_p3_reconfig::reconfigure;
use super::*;
use bolt_core::{
    W4cBatchGroup, W4cBatchWhen, W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassTest, W4cMassWho, W4cP1Event,
    W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose, W4cWant6Effect, W4cWant6Sweep, W4cWant6With,
};

const HIT: W4cBatchWhen = W4cBatchWhen::opponents(W4cBatchGroup::ANYONES);
const LEFT_ALIVE: W4cP1When = W4cP1When::new(
    W4cP1Event::LeavesWithoutDying,
    W4cP1Who::Another,
    W4cP1Whose::You,
    &[W4cP1Was::Creature],
)
.one_or_more();

const ANOTHER_OF_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};
const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};
const YOUR_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// Splash Portal's creature types.
const KINDS: &[&str] = &["Bird", "Frog", "Otter", "Rat"];

fn mine(e: W4cWant6Effect) -> Effect {
    Effect::LaneW4cWant6(e)
}

fn sweep(what: W4cWant6Sweep) -> Effect {
    mine(W4cWant6Effect::Sweep(what))
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Boomerang Basics" => s(
            &["Return target nonland permanent to its owner's hand. If you controlled that permanent, draw a card."],
            |d, _| spell(d, vec![NONLAND], vec![mine(W4cWant6Effect::BounceDrawIfYours(0))]),
        ),
        "Dour Port-Mage" => s(
            &[
                "Whenever one or more other creatures you control leave the battlefield without dying, draw a card.",
                "{1}{U}, {T}: Return another target creature you control to its owner's hand.",
            ],
            |d, _| {
                on(d, When::LaneW4cP1(LEFT_ALIVE), vec![], vec![draw(1)]);
                activated(d, "{1}{U}", true, vec![ANOTHER_OF_YOURS], vec![Effect::Bounce(0)]);
            },
        ),
        "Engulf the Shore" => s(
            &["Return to their owners' hands all creatures with toughness less than or equal to the number of Islands you control."],
            |d, _| spell(d, vec![], vec![sweep(W4cWant6Sweep::ReturnToughnessAtMostIslands)]),
        ),
        "Fblthp, Impossibly Lost" => s(
            &["When one or more of your opponents are dealt combat damage during your turn, draw two cards. If your library has no cards in it, you win the game. Fblthp's owner shuffles him into their library."],
            |d, _| {
                let effects = vec![
                    draw(2),
                    mine(W4cWant6Effect::WinIfLibraryEmpty),
                    mine(W4cWant6Effect::OwnerShufflesSource),
                ];
                conditional(d, When::W4cBatch(&HIT), Condition::YourTurn, vec![], effects);
            },
        ),
        "Force of Despair" => s(
            &[
                "If it's not your turn, you may exile a black card from your hand rather than pay this spell's mana cost.",
                "Destroy all creatures that entered this turn.",
            ],
            |d, _| {
                spell(d, vec![], vec![sweep(W4cWant6Sweep::DestroyEnteredThisTurn)]);
                d.pitch_not_your_turn = Some(2); // black
            },
        ),
        "Get Lost" => s(
            &["Destroy target creature, enchantment, or planeswalker. Its controller creates two Map tokens."],
            |d, t| {
                let target = Filter {
                    players: false,
                    enchantments: true,
                    ..Filter::ANY
                };
                let destroy = W4cWant6Effect::DestroyControllerCreates {
                    slot: 0,
                    def: t.grown("map"),
                    n: 2,
                };
                spell(d, vec![target], vec![mine(destroy)]);
            },
        ),
        "Mass Calcify" => s(&["Destroy all nonwhite creatures."], |d, _| {
            let all = W4cMassEffect::All {
                who: W4cMassWho::Everyone,
                tests: &[
                    W4cMassTest::OneOf(&[W4cMassKind::Creature]),
                    W4cMassTest::NoneOf(&[W4cMassKind::Color(0)]),
                ],
                acts: &[W4cMassAct::Destroy],
            };
            spell(d, vec![], vec![Effect::LaneW4cMass(all)]);
        }),
        "Phelia, Exuberant Shepherd" => s(
            &["Whenever Phelia attacks, exile up to one other target nonland permanent. At the beginning of the next end step, return that card to the battlefield under its owner's control. If it entered under your control, put a +1/+1 counter on Phelia."],
            |d, _| {
                let other = Filter {
                    other: true,
                    ..NONLAND
                };
                let exile = W4cWant6Effect::ExileReturnNextEnd {
                    slot: 0,
                    with: W4cWant6With::CounterOnSourceIfYours,
                };
                d.triggers.push(Trigger {
                    when: When::Attacks,
                    ability: up_to(vec![other], vec![mine(exile)]),
                });
            },
        ),
        "Settle the Wreckage" => s(
            &["Exile all attacking creatures target player controls. That player may search their library for that many basic land cards, put those cards onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![mine(W4cWant6Effect::ExileAttackersOf(0))]),
        ),
        "Silent Hallcreeper" => s(
            &[
                "This creature can't be blocked.",
                "Whenever this creature deals combat damage to a player, choose one that hasn't been chosen \u{2014}",
                "\u{2022} Put two +1/+1 counters on this creature.",
                "\u{2022} Draw a card.",
                "\u{2022} This creature becomes a copy of another target creature you control.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let copy = mine(W4cWant6Effect::BecomeCopy(0));
                let modes = vec![
                    Ability::new(vec![], vec![Effect::CountersSelf { n: 2 }]),
                    Ability::new(vec![], vec![draw(1)]),
                    Ability::new(vec![ANOTHER_OF_YOURS], vec![copy]),
                ];
                on_modal(d, When::DealsCombatDamageToPlayer, None, modes);
                d.modes_once_ever = true;
            },
        ),
        "Splash Portal" => s(
            &["Exile target creature you control, then return it to the battlefield under its owner's control. If that creature is a Bird, Frog, Otter, or Rat, draw a card."],
            |d, _| {
                let effects = vec![
                    mine(W4cWant6Effect::Blink {
                        slot: 0,
                        subtypes: KINDS,
                    }),
                    mine(W4cWant6Effect::DrawIfBlinkedIs(KINDS)),
                ];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        "Split Up" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy all tapped creatures.",
                "\u{2022} Destroy all untapped creatures.",
            ],
            |d, _| {
                let mode = |what| Ability::new(vec![], vec![sweep(what)]);
                modes(d, vec![mode(W4cWant6Sweep::DestroyTapped), mode(W4cWant6Sweep::DestroyUntapped)]);
            },
        ),
        "Teferi's Time Twist" => s(
            &["Exile target permanent you control. Return that card to the battlefield under its owner's control at the beginning of the next end step. If it enters as a creature, it enters with an additional +1/+1 counter on it."],
            |d, _| {
                let exile = W4cWant6Effect::ExileReturnNextEnd {
                    slot: 0,
                    with: W4cWant6With::EntersWithCounterIfCreature,
                };
                spell(d, vec![YOUR_PERMANENT], vec![mine(exile)]);
            },
        ),
        "The Reality Chip" => s(
            &[
                "You may look at the top card of your library any time.",
                "As long as The Reality Chip is attached to a creature, you may play lands and cast spells from the top of your library.",
                "Reconfigure {2}{U}",
            ],
            |d, _| {
                // The first line is information only.
                d.zones.w4c_want6_top_while_attached = true;
                reconfigure(d, "{2}{U}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_WANT6_SCRIPTED: &[&str] = &[
    "Boomerang Basics",
    "Dour Port-Mage",
    "Engulf the Shore",
    "Fblthp, Impossibly Lost",
    "Force of Despair",
    "Get Lost",
    "Mass Calcify",
    "Phelia, Exuberant Shepherd",
    "Settle the Wreckage",
    "Silent Hallcreeper",
    "Splash Portal",
    "Split Up",
    "Teferi's Time Twist",
    "The Reality Chip",
];
