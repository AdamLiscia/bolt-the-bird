//! Cards push 5, lane SE: post-rotation Standard cards (newest sets first), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_se.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    W3cFEffect, W3cHCount, W3cHEffect, W3cHKinds, W3cHSet, W4cP910What as P9What, W4cP910When as P9When,
};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// A branch's effects, kept for the life of the card pool (`W3cBEffect` is `Copy`).
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

/// "If `c`, `then`. Otherwise, `otherwise`.", checked as it resolves.
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// "There's a Lesson card in your graveyard".
const LESSON: W3cBCond = W3cBCond::GraveyardSubtypeAtLeast { sub: "Lesson", n: 1 };

/// Tapped creatures you control.
const YOUR_TAPPED_CREATURE: Filter = Filter {
    tapped_only: true,
    ..YOUR_CREATURE
};

/// The creatures you control, counted as it resolves.
const YOUR_CREATURES: N = N::Permanents(W::You, What::CREATURE);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The Lesson check is made as the trigger resolves (no intervening-if Condition reads a
        // graveyard subtype): a Lesson that arrives or leaves in between decides it.
        "Dragonfly Swarm" => s(
            &[
                "Flying, ward {1}",
                "This creature's power is equal to the number of noncreature, nonland cards in your graveyard.",
                "When this creature dies, if there's a Lesson card in your graveyard, draw a card.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{1}");
                let spells = What { noncreature: true, nonland: true, ..What::ANY };
                d.subsystems.w3c_a.cda = Some((Some(N::Cards(W::You, spells)), None));
                on(d, When::Dies, vec![], vec![when(LESSON, vec![draw(1)], vec![])]);
            },
        ),
        "Master Pakku" => s(
            &[
                "Prowess",
                "Whenever Master Pakku becomes tapped, target player mills X cards, where X is the number of Lesson cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let lessons = N::Cards(W::You, What::sub(&["Lesson"]));
                on(d, When::BecomesTapped, vec![Filter::PLAYER], vec![run(lessons, Do::Mill(W::Slot(0)))]);
            },
        ),
        "Lost Days" => s(
            &["The owner of target creature or enchantment puts it into their library second from the top or on the bottom. You create a Clue token."],
            |d, t| {
                let f = Filter { enchantments: true, ..CREATURE };
                let fx = vec![Effect::LaneW3cF(W3cFEffect::OwnerPutsSecondOrBottom { slot: 0 }), token(t.clue, 1)];
                spell(d, vec![f], fx);
            },
        ),
        "Yip Yip!" => s(
            &["Target creature you control gets +2/+2 until end of turn. If that creature is an Ally, it also gains flying until end of turn."],
            |d, _| {
                let fly = vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }];
                let ally = W3cBCond::SlotHasSubtype { slot: 0, sub: "Ally" };
                spell(d, vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }, when(ally, fly, vec![])]);
            },
        ),
        // The Lesson check is made as the trigger resolves, as Dragonfly Swarm's.
        "Walltop Sentries" => s(
            &["When this creature dies, if there's a Lesson card in your graveyard, you gain 2 life."],
            |d, _| {
                on(d, When::Dies, vec![], vec![when(LESSON, vec![Effect::GainLife { who: Who::You, n: 2 }], vec![])]);
            },
        ),
        "Web-Warriors" => s(
            &["When this creature enters, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                let others = On::Each(W::You, What::CREATURE.other());
                on(d, When::Enters, vec![], vec![run(N::Fixed(1), Do::Counters(others))]);
            },
        ),
        // Cap: `ExiledCards` counts face-up cards only, so a face-down card you own in exile
        // (foretold, hideaway) isn't counted.
        "Cosmogoyf" => s(
            &["Cosmogoyf's power is equal to the number of cards you own in exile and its toughness is equal to that number plus 1."],
            |d, _| {
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                let exiled = N::ExiledCards(W::You, What::ANY);
                d.subsystems.w3c_a.cda = Some((Some(exiled), Some(exiled)));
            },
        ),
        "Thwip!" => s(
            &["Target creature gets +2/+2 and gains flying until end of turn. If it's a Spider, you gain 2 life."],
            |d, _| {
                let spider = W3cBCond::SlotHasSubtype { slot: 0, sub: "Spider" };
                let fx = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                    when(spider, vec![Effect::GainLife { who: Who::You, n: 2 }], vec![]),
                ];
                spell(d, vec![CREATURE], fx);
            },
        ),
        "Team Avatar" => s(
            &[
                "Whenever a creature you control attacks alone, it gets +X/+X until end of turn, where X is the number of creatures you control.",
                "{2}{W}, Discard this card: It deals damage equal to the number of creatures you control to target creature.",
            ],
            |d, _| {
                let alone = When::W4cP910(P9When::AttacksAlone { what: P9What::Any, or_this: false });
                on(d, alone, vec![], vec![run(YOUR_CREATURES, Do::Pump { on: On::Extra, power: 1, toughness: 1 })]);
                let n = activated(d, "{2}{W}", false, vec![CREATURE], vec![run(YOUR_CREATURES, Do::Damage(To::Slot(0)))]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Aunt May" => s(
            &["Whenever another creature you control enters, you gain 1 life. If it's a Spider, put a +1/+1 counter on it."],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                let spider = W3cBCond::SlotHasSubtype { slot: 0, sub: "Spider" };
                let fx = vec![
                    Effect::GainLife { who: Who::You, n: 1 },
                    when(spider, vec![Effect::Counters { slot: 0, n: 1 }], vec![]),
                ];
                on(d, When::AnotherCreatureYouControlEnters, vec![it], fx);
            },
        ),
        "Shocker, Unshakable" => s(
            &[
                "During your turn, Shocker has first strike.",
                "Vibro-Shock Gauntlets — When Shocker enters, he deals 2 damage to target creature and 2 damage to that creature's controller.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                let fx = vec![damage(2, Recipient::Target(0)), run(N::Fixed(2), Do::Damage(To::Players(W::Slot(0))))];
                on(d, When::Enters, vec![CREATURE], fx);
            },
        ),
        // Lane H's gate is on so its +1/+1 counters are read as it last existed (W3cHCount::OnSource).
        "Selfless Police Captain" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "When this creature leaves the battlefield, put its +1/+1 counters on target creature you control.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.enters_counters = Some((1, Condition::Always));
                const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
                let fx = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::OnSource(W3cHKinds::PLUS), e: &SHARE });
                on(d, When::LeavesBattlefield, vec![YOUR_CREATURE], vec![fx]);
            },
        ),
        "Sunstar Chaplain" => s(
            &[
                "At the beginning of your end step, if you control two or more tapped creatures, put a +1/+1 counter on target creature you control.",
                "{2}, Remove a +1/+1 counter from a creature you control: Tap target artifact or creature.",
            ],
            |d, _| {
                let two = Condition::W3cHAtLeast(W3cHCount::Size(W3cHSet::Filter(&YOUR_TAPPED_CREATURE)), 2);
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, two, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let f = Filter { artifacts: true, ..CREATURE };
                let n = activated(d, "{2}", false, vec![f], vec![Effect::Tap(0)]);
                d.activated[n].lpq_remove_plus_counter_from_yours = true;
            },
        ),
        // Trigger 3: chapter I's "when you do", targeting after the mill (CR 603.12).
        "Kraven's Last Hunt" => s(
            &[
                "I — Mill five cards. When you do, this Saga deals damage equal to the greatest power among creature cards in your graveyard to target creature.",
                "II — Target creature you control gets +2/+2 until end of turn.",
                "III — Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 5 }, Effect::Reflexive(3)]));
                chapter(d, 2, Ability::new(vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]));
                chapter(d, 3, Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]));
                let greatest = N::GreatestCard(bolt_core::game::w3c_a::W3cAStat::Power, W::You, What::CREATURE);
                on(d, When::Never, vec![CREATURE], vec![run(greatest, Do::Damage(To::Slot(0)))]);
            },
        ),
        // At three or more seats it triggers once for each player the Allies hit (game/w3c_k.rs).
        "Invasion Tactics" => s(
            &[
                "When this enchantment enters, creatures you control get +2/+2 until end of turn.",
                "Whenever one or more Allies you control deal combat damage to a player, draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 2 }]);
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Ally"), vec![], vec![draw(1)]);
            },
        ),
        _ => None,
    }
}

pub const W5_SE_SCRIPTED: &[&str] = &[
    "Dragonfly Swarm",
    "Master Pakku",
    "Lost Days",
    "Yip Yip!",
    "Walltop Sentries",
    "Web-Warriors",
    "Cosmogoyf",
    "Thwip!",
    "Team Avatar",
    "Aunt May",
    "Shocker, Unshakable",
    "Selfless Police Captain",
    "Sunstar Chaplain",
    "Kraven's Last Hunt",
    "Invasion Tactics",
];
