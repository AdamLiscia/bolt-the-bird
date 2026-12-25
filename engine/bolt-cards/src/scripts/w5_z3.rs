//! Cards push 5, lane Z3: cards that need engine lane small3's pieces (snow, count conditions, kind-limited picks,
//! detain, ...) and the "attacks alone" cards. Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_z3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{
    LpPaEffect, W3cBCond, W3cBEffect, W4cP910What as P9What, W4cP910When as P9When, W5cSmallCond,
    W5cSmallDiscard, W5cSmallEffect, W5cSmallKinds, W5cSmallWhen,
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// "it": the creature the trigger is about.
const IT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

const SNOW: W3cAWhat = W3cAWhat {
    snow: true,
    ..W3cAWhat::ANY
};

/// "the number of snow permanents you control"
static SNOW_PERMANENTS: W3cACount = W3cACount::Permanents(W3cAWho::You, SNOW);
/// "other snow permanent(s) you control" (not the source)
static OTHER_SNOW: W3cACount = W3cACount::Permanents(W3cAWho::You, SNOW.other());
/// "the number of snow lands you control"
static SNOW_LANDS: W3cACount = W3cACount::Permanents(
    W3cAWho::You,
    W3cAWhat {
        snow: true,
        land: true,
        ..W3cAWhat::ANY
    },
);

static YOUR_CREATURES: W3cACount = W3cACount::Permanents(W3cAWho::You, W3cAWhat::CREATURE);
static ONE: W3cACount = W3cACount::Fixed(1);
/// "each other creature you control", of Sigil of Valor's equipped creature: yours minus it, never below 0.
static OTHERS_THAN_EQUIPPED: W3cACount =
    W3cACount::Max(&[W3cACount::Minus(&YOUR_CREATURES, &ONE), W3cACount::Fixed(0)]);

fn small(e: W5cSmallEffect) -> Effect {
    Effect::LaneW5cSmall(e)
}

fn choose_discard(what: W5cSmallDiscard) -> Effect {
    small(W5cSmallEffect::ChooseDiscard { slot: 0, what })
}

/// "Whenever a [what] creature you control attacks alone" (CR 506.5).
const fn alone(what: P9What, or_this: bool) -> When {
    When::W4cP910(P9When::AttacksAlone { what, or_this })
}

/// Earthbend's "When it dies or is exiled, return it to the battlefield tapped", as Ba Sing Se.
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(
        d,
        When::Never,
        vec![],
        vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraTapped)],
    );
}

/// "Look at the top `n` cards of your library. You may reveal a [kinds] card from among them and put it into your
/// hand." The reveal isn't modelled.
fn commune(n: u8, kinds: W5cSmallKinds, rest_to: LookRest) -> Effect {
    Effect::LookAtTop {
        n,
        pick: Pick::W5cSmallAnyOf(kinds),
        chosen_to: LookTo::Hand,
        rest_to,
    }
}

/// "Whenever this creature blocks a creature with flying, this creature gets +2/+0 until end of turn."
fn blocks_flier_pump(d: &mut CardDef) {
    let when = When::LaneW5cSmall(W5cSmallWhen::BlocksCreatureWithFlying);
    on(
        d,
        when,
        vec![],
        vec![Effect::PumpSelf {
            power: 2,
            toughness: 0,
        }],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // X is fixed as it resolves; the creatures are the nonsnow ones then (CR 611.2c).
        "Dead of Winter" => s(
            &["All nonsnow creatures get -X/-X until end of turn, where X is the number of snow permanents you control."],
            |d, _| {
                let nonsnow = W3cAWhat { creature: true, nonsnow: true, ..W3cAWhat::ANY };
                let on = W3cAOn::Each(W3cAWho::Everyone, nonsnow);
                let shrink = W3cAEffect::Run(SNOW_PERMANENTS, W3cADo::Pump { on, power: -1, toughness: -1 });
                spell(d, vec![], vec![shrink.effect()]);
            },
        ),
        // X is counted as it resolves, after the Priest was sacrificed (a snow creature, not a land).
        "Priest of the Haunted Edge" => s(
            &["{T}, Sacrifice this creature: Target creature gets -X/-X until end of turn, where X is the number of snow lands you control. Activate only as a sorcery."],
            |d, _| {
                let shrink = W3cAEffect::Run(SNOW_LANDS, W3cADo::Pump { on: W3cAOn::Slot(0), power: -1, toughness: -1 });
                let n = activated(d, "", true, vec![CREATURE], vec![shrink.effect()]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The reveal isn't modelled.
        "Spirit of the Aldergard" => s(
            &[
                "When this creature enters, search your library for a snow land card, reveal it, put it into your hand, then shuffle.",
                "This creature gets +1/+0 for each other snow permanent you control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::LpPaSnowLand, SearchTo::Hand)]);
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(OTHER_SNOW.scale()));
            },
        ),
        "Ice-Fang Coatl" => s(
            &[
                "When this creature enters, draw a card.",
                "This creature has deathtouch as long as you control at least three other snow permanents.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                static_on(d, Scope::This, false, Keywords::DEATHTOUCH);
                let st = d.statics.last_mut().expect("just added");
                st.condition = Some(StaticCondition::W5cSmallCountAtLeast(&OTHER_SNOW, 3));
            },
        ),
        // The two slots can't overlap (yours / not yours). Only the pump and indestructible are
        // conditional (checked as it resolves); the fight always happens.
        "Blizzard Brawl" => s(
            &["Choose target creature you control and target creature you don't control. If you control three or more snow permanents, the creature you control gets +1/+0 and gains indestructible until end of turn. Then those creatures fight each other."],
            |d, _| {
                let cond = W3cBCond::Holds(Condition::W5cSmall(W5cSmallCond::CountAtLeast(&SNOW_PERMANENTS, 3)));
                let then = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE },
                ];
                let snowy = Effect::LaneW3cB(W3cBEffect::If {
                    cond: Box::leak(Box::new(cond)),
                    then: then.leak(),
                    otherwise: &[],
                });
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![snowy, Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        // The reveal isn't modelled.
        "Inquisition of Kozilek" => s(
            &["Target player reveals their hand. You choose a nonland card from it with mana value 3 or less. That player discards that card."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![choose_discard(W5cSmallDiscard::NonlandManaValueAtMost(3))]),
        ),
        // The reveal isn't modelled.
        "Divest" => s(
            &["Target player reveals their hand. You choose an artifact or creature card from it. That player discards that card."],
            |d, _| {
                let kinds = W5cSmallKinds { artifact: true, creature: true, ..W5cSmallKinds::default() };
                spell(d, vec![Filter::PLAYER], vec![choose_discard(W5cSmallDiscard::Kinds(kinds))]);
            },
        ),
        // The creature sacrificed is the player's choice as the cost is paid. The reveal isn't modelled.
        "Mind Slash" => s(
            &["{B}, Sacrifice a creature: Target opponent reveals their hand. You choose a card from it. That player discards that card. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{B}", false, vec![OPPONENT], vec![choose_discard(W5cSmallDiscard::Any)]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The reveal isn't modelled.
        "Auntie's Sentence" => s(
            &[
                "Choose one —",
                "• Target opponent reveals their hand. You choose a nonland permanent card from it. That player discards that card.",
                "• Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                let shrink = Effect::Pump { slot: 0, power: -2, toughness: -2 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![OPPONENT], vec![choose_discard(W5cSmallDiscard::NonlandPermanent)]),
                        Ability::new(vec![CREATURE], vec![shrink]),
                    ],
                );
            },
        ),
        // Earthbend as Sandbenders' Storm's. The reveal isn't modelled.
        "Dai Li Indoctrination" => s(
            &[
                "Choose one —",
                "• Target opponent reveals their hand. You choose a nonland permanent card from it. That player discards that card.",
                "• Earthbend 2.",
            ],
            |d, _| {
                let bend = Effect::LaneLpPa(LpPaEffect::Earthbend { slot: 0, n: 2 });
                modes(
                    d,
                    vec![
                        Ability::new(vec![OPPONENT], vec![choose_discard(W5cSmallDiscard::NonlandPermanent)]),
                        Ability::new(vec![YOUR_LAND], vec![bend]),
                    ],
                );
                earthbend_return(d);
            },
        ),
        "Commune with Spirits" => s(
            &["Look at the top four cards of your library. You may reveal an enchantment or land card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let kinds = W5cSmallKinds { enchantment: true, land: true, ..W5cSmallKinds::default() };
                spell(d, vec![], vec![commune(4, kinds, LookRest::BottomRandom)]);
            },
        ),
        // "In any order": you choose the order (lane GU's bottom order, taking one optional).
        "Commune with Beavers" => s(
            &["Look at the top three cards of your library. You may reveal an artifact, creature, or land card from among them and put it into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let kinds = W5cSmallKinds { artifact: true, creature: true, land: true, ..W5cSmallKinds::default() };
                spell(d, vec![], vec![commune(3, kinds, LookRest::LpGuBottomAnyOrder)]);
            },
        ),
        "Cowabunga!" => s(
            &["Look at the top four cards of your library. You may reveal a Mutant, Ninja, Turtle, or land card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let kinds = W5cSmallKinds { land: true, subtypes: &["Mutant", "Ninja", "Turtle"], ..W5cSmallKinds::default() };
                spell(d, vec![], vec![commune(4, kinds, LookRest::BottomRandom)]);
            },
        ),
        // The reveal isn't modelled.
        "Ignite the Beacon" => s(
            &["Search your library for up to two planeswalker cards, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let kinds = W5cSmallKinds { planeswalker: true, ..W5cSmallKinds::default() };
                let find = Effect::Search { what: SearchFor::W5cSmallAnyOf(kinds), to: SearchTo::Hand, n: 2, kicked_n: None };
                spell(d, vec![], vec![find]);
            },
        ),
        "Netcaster Spider" => s(
            &["Whenever this creature blocks a creature with flying, this creature gets +2/+0 until end of turn."],
            |d, _| blocks_flier_pump(d),
        ),
        "Snarespinner" => s(
            &["Whenever this creature blocks a creature with flying, this creature gets +2/+0 until end of turn."],
            |d, _| blocks_flier_pump(d),
        ),
        // Cap: "each other creature you control" is your creatures minus the equipped one (never below
        // 0); off by one whenever the equipped creature's controller isn't the Sigil's controller
        // (including a stolen Sigil).
        "Sigil of Valor" => s(
            &["Whenever equipped creature attacks alone, it gets +1/+1 until end of turn for each other creature you control.", "Equip {1}"],
            |d, _| {
                let pump = W3cAEffect::Run(OTHERS_THAN_EQUIPPED, W3cADo::Pump { on: W3cAOn::Extra, power: 1, toughness: 1 });
                on(d, When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone), vec![], vec![pump.effect()]);
                equip(d, "{1}");
            },
        ),
        "Azorius Arrester" => s(
            &["When this creature enters, detain target creature an opponent controls."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![small(W5cSmallEffect::Detain(0))]),
        ),
        // Cap (core small3): mana value is the printed cost's (a face-down permanent or a transformed
        // DFC isn't special-cased), as lane small's other mana value checks.
        "Lavinia of the Tenth" => s(
            &[
                "Protection from red",
                "When Lavinia enters, detain each nonland permanent your opponents control with mana value 4 or less.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, false, false, true, false];
                on(d, When::Enters, vec![], vec![small(W5cSmallEffect::DetainOpponentsNonlandMvAtMost(4))]);
            },
        ),
        "Death-Priest of Myrkul" => s(
            &[
                "Skeletons, Vampires, and Zombies you control get +1/+1.",
                "At the beginning of your end step, if a creature died this turn, you may pay {1}. If you do, create a 1/1 black Skeleton creature token.",
            ],
            |d, t| {
                static_on(d, Scope::W5cSmallYourAnyOf(&["Skeleton", "Vampire", "Zombie"]), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                let one = ManaCost::parse("{1}").expect("a mana cost");
                let skeleton = Effect::CreateToken { who: Who::You, def: t.skeleton, n: 1 };
                let when = When::EndStep { your_turn_only: true };
                conditional(d, when, Condition::CreatureDiedThisTurn, vec![], vec![Effect::MayPay(one), skeleton]);
            },
        ),
        // ---- "attacks alone" (core p910) ----
        "Akki Ronin" => s(
            &["Whenever a Samurai or Warrior you control attacks alone, you may discard a card. If you do, draw a card."],
            |d, _| on(d, alone(P9What::CreatureOf(&["Samurai", "Warrior"]), false), vec![], vec![Effect::MayDiscardToDraw]),
        ),
        "Imperial Subduer" => s(
            &["Whenever a Samurai or Warrior you control attacks alone, tap target creature you don't control."],
            |d, _| on(d, alone(P9What::CreatureOf(&["Samurai", "Warrior"]), false), vec![OPP_CREATURE], vec![Effect::Tap(0)]),
        ),
        "Tempered in Solitude" => s(
            &["Whenever a creature you control attacks alone, exile the top card of your library. You may play that card this turn."],
            |d, _| on(d, alone(P9What::Any, false), vec![], vec![Effect::ExileTopToPlayThisTurn(1)]),
        ),
        "Grunn, the Lonely King" => s(
            &[
                "Kicker {3}",
                "If Grunn was kicked, it enters with five +1/+1 counters on it.",
                "Whenever Grunn attacks alone, double its power and toughness until end of turn.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{3}");
                d.enters_counters = Some((5, Condition::Kicked));
                on(d, alone(P9What::CreatureOf(&[]), true), vec![IT], vec![Effect::DoublePowerToughness(0)]);
            },
        ),
        _ => None,
    }
}

pub const W5_Z3_SCRIPTED: &[&str] = &[
    "Dead of Winter",
    "Priest of the Haunted Edge",
    "Spirit of the Aldergard",
    "Ice-Fang Coatl",
    "Blizzard Brawl",
    "Inquisition of Kozilek",
    "Divest",
    "Mind Slash",
    "Auntie's Sentence",
    "Dai Li Indoctrination",
    "Commune with Spirits",
    "Commune with Beavers",
    "Cowabunga!",
    "Ignite the Beacon",
    "Netcaster Spider",
    "Snarespinner",
    "Sigil of Valor",
    "Azorius Arrester",
    "Lavinia of the Tenth",
    "Death-Priest of Myrkul",
    "Akki Ronin",
    "Imperial Subduer",
    "Tempered in Solitude",
    "Grunn, the Lonely King",
];
