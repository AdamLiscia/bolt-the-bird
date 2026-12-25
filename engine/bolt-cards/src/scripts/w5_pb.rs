//! Cards push 5, lane PB: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{LpPaEffect, S13Effect, W3cECards, W3cEOnce, W3cEWay, W4cP910When};

/// Count on resolution, then do it.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Whenever a creature you control dies" (another, with `other`), the creature in `extra`
/// (game/w3c_c.rs); the plain `When` dies triggers don't say which one died.
const fn yours_dies(other: bool) -> When {
    When::W3cC(W3cWhen::Dies(W3cWhich {
        other,
        yours: Some(true),
        ..W3cWhich::CREATURE
    }))
}

/// A player or a planeswalker.
const PLAYER_OR_WALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Two steps, as The Great Work's chapter I: the player or planeswalker, then each creature
        // that player (or that planeswalker's controller, as it last existed) controls.
        "Lavalanche" => s(
            &["Lavalanche deals X damage to target player or planeswalker and each creature that player or that planeswalker's controller controls."],
            |d, _| {
                let creatures = On::Each(W::Slot(0), What::CREATURE);
                let effects = vec![run(N::X, Do::Damage(To::Slot(0))), run(N::X, Do::Damage(To::Objects(creatures)))];
                spell(d, vec![PLAYER_OR_WALKER], effects);
            },
        ),
        // The creature that died is the source, by its last-known power (ExtraDealsDamageEqualPower).
        "Stalking Vengeance" => s(
            &["Whenever another creature you control dies, it deals damage equal to its power to target player or planeswalker."],
            |d, _| {
                let hit = Effect::ExtraDealsDamageEqualPower(0);
                on(d, yours_dies(true), vec![PLAYER_OR_WALKER], vec![hit]);
            },
        ),
        // X is the dead creature's last-known power (W3cACount::Extra).
        "Death's Presence" => s(
            &["Whenever a creature you control dies, put X +1/+1 counters on target creature you control, where X is the power of the creature that died."],
            |d, _| {
                let grow = run(N::Extra(Stat::Power), Do::Counters(On::Slot(0)));
                on(d, yours_dies(false), vec![YOUR_CREATURE], vec![grow]);
            },
        ),
        "Lord of the Accursed" => s(
            &["Other Zombies you control get +1/+1.", "{1}{B}, {T}: All Zombies gain menace until end of turn."],
            |d, _| {
                lord(d, "Zombie");
                let zombies = On::Each(W::Everyone, What { creature: true, ..What::sub(&["Zombie"]) });
                activated(d, "{1}{B}", true, vec![], vec![W3cAEffect::Grant(zombies, Keywords::MENACE).effect()]);
            },
        ),
        // Both sacrifices are the player's picks (Decision::SacrificeCreaturesForCost, as Tevesh
        // Szat's and Elesh Norn's costs).
        "Eater of Hope" => s(
            &[
                "{B}, Sacrifice another creature: Regenerate this creature.",
                "{2}{B}, Sacrifice two other creatures: Destroy target creature.",
            ],
            |d, _| {
                let n = activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].sacrifice_other_creature = true;
                let n = activated(d, "{2}{B}", false, vec![CREATURE], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_n_creatures = 2;
                d.activated[n].lppa_sacrifice_others = true;
            },
        ),
        // Kicks are the permanent's X (Game::times_kicked); the lord's count is continuous.
        "Joraga Warcaller" => s(
            &[
                "Multikicker {1}{G}",
                "This creature enters with a +1/+1 counter on it for each time it was kicked.",
                "Other Elf creatures you control get +1/+1 for each +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{1}{G}");
                d.enters_with_x_counters = true;
                static_on(d, Scope::OtherYourSubtype("Elf"), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(N::Source(Stat::PlusCounters).scale()));
            },
        ),
        // ThisWay counts the creature cards this resolution milled, every player's.
        "Dread Summons" => s(
            &["Each player mills X cards. For each creature card put into a graveyard this way, you create a tapped 2/2 black Zombie creature token."],
            |d, t| {
                let mill = run(N::X, Do::Mill(W::Everyone));
                let zombies = run(N::ThisWay(W::Everyone, What::CREATURE), Do::TokensTapped { def: t.zombie });
                spell(d, vec![], vec![mill, zombies]);
            },
        ),
        // Graft 1 on a land, as Vigean Graftmage's Graft 2: "whenever another creature enters, if
        // this permanent has a +1/+1 counter on it, you may move one onto that creature".
        "Llanowar Reborn" => s(
            &["This land enters tapped.", "{T}: Add {G}.", "Graft 1"],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.enters_counters = Some((1, Condition::Always));
                let it = Filter { triggering: true, ..CREATURE };
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    let move_one = Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0));
                    let mut a = Ability::new(vec![it], vec![move_one]).optional();
                    a.condition = Some(Condition::SourceHasCounters);
                    d.triggers.push(Trigger { when, ability: a });
                }
            },
        ),
        // The two targets have different controllers, so they can't be one creature.
        "Chromeshell Crab" => s(
            &[
                "Morph {4}{U}",
                "When this creature is turned face up, you may exchange control of target creature you control and target creature an opponent controls.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{4}{U}");
                let swap = Effect::LaneLpPa(LpPaEffect::ExchangeControl(0, 1));
                may(d, When::TurnedFaceUp, vec![YOUR_CREATURE, OPP_CREATURE], vec![swap]);
            },
        ),
        // ---- Round 2 ----
        // X counts this spell's 2 life too (W3cA counts on resolution).
        "Essence Pulse" => s(
            &["You gain 2 life. Each creature gets -X/-X until end of turn, where X is the amount of life you gained this turn."],
            |d, _| {
                let all = On::Each(W::Everyone, What::CREATURE);
                let shrink = run(N::LifeGained(W::You), Do::Pump { on: all, power: -1, toughness: -1 });
                spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, shrink]);
            },
        ),
        "Heron's Grace Champion" => s(
            &["When this creature enters, other Humans you control get +1/+1 and gain lifelink until end of turn."],
            |d, _| {
                let humans = On::Each(W::You, What { creature: true, ..What::sub(&["Human"]).other() });
                let pump = run(N::Fixed(1), Do::Pump { on: humans, power: 1, toughness: 1 });
                on(d, When::Enters, vec![], vec![pump, W3cAEffect::Grant(humans, Keywords::LIFELINK).effect()]);
            },
        ),
        // Channel as Boseiju's (discard from hand as the cost); "it" is Arashi, the source.
        "Arashi, the Sky Asunder" => s(
            &[
                "{X}{G}, {T}: Arashi deals X damage to target creature with flying.",
                "Channel — {X}{G}{G}, Discard this card: It deals X damage to each creature with flying.",
            ],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                activated(d, "{X}{G}", true, vec![flier], vec![Effect::DamageX { to: Recipient::Target(0) }]);
                let fliers = On::Each(W::Everyone, What { keywords: Some(Keywords::FLYING), ..What::CREATURE });
                let n = activated(d, "{X}{G}{G}", false, vec![], vec![run(N::X, Do::Damage(To::Objects(fliers)))]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // The graveyard permission is a lane E way (game/w3c_e.rs).
        "Gisa and Geralf" => s(
            &[
                "When Gisa and Geralf enters, mill four cards.",
                "Once during each of your turns, you may cast a Zombie creature spell from your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 4 }]);
                let cards = W3cECards::CreatureOfSubtypes(&["Zombie"]);
                d.zones.w3c_e.ways = vec![W3cEWay { cards, once: W3cEOnce::EachYourTurn, ..W3cEWay::NONE }];
            },
        ),
        "Imperial Recovery Unit" => s(
            &[
                "Whenever this Vehicle attacks, return target creature or Vehicle card with mana value 2 or less from your graveyard to your hand.",
                "Crew 2",
            ],
            |d, _| {
                let card = Filter {
                    grpc_creature_or_vehicle: true,
                    max_mana_value: Some(2),
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::Attacks, vec![card], vec![Effect::Bounce(0)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // ---- Park harvest ----
        // The land trigger is lane p910's (game/w4c_p910.rs), as its park note says.
        "Crawling Sensation" => s(
            &[
                "At the beginning of your upkeep, you may mill two cards.",
                "Whenever one or more land cards are put into your graveyard from anywhere for the first time each turn, create a 1/1 green Insect creature token.",
            ],
            |d, t| {
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                let insect = Effect::CreateToken { who: Who::You, def: t.insect_green, n: 1 };
                on(d, When::W4cP910(W4cP910When::FirstLandsToYourGraveyardEachTurn), vec![], vec![insect]);
            },
        ),
        _ => None,
    }
}

pub const W5_PB_SCRIPTED: &[&str] = &[
    "Lavalanche",
    "Stalking Vengeance",
    "Death's Presence",
    "Lord of the Accursed",
    "Eater of Hope",
    "Joraga Warcaller",
    "Dread Summons",
    "Llanowar Reborn",
    "Chromeshell Crab",
    "Essence Pulse",
    "Heron's Grace Champion",
    "Arashi, the Sky Asunder",
    "Gisa and Geralf",
    "Imperial Recovery Unit",
    "Crawling Sensation",
];
