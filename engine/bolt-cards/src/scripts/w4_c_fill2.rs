//! Push 4 core, lane fill2: cards that hold up whole decks, on pieces other lanes wrote (named at each
//! card). Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_fill2.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWho as W,
};
use bolt_core::{
    LpFEffect, LpPdEffect, SubsystemEffect, W4cActcostCost, W4cActcostPart, W4cActcostVerb, W4cActcostWhat,
    W4cFight2Effect, W4cP2Gives, W4cP2Who, W4cP3Effect, W4cP3From, W4cP3Pick, W4cP3Then, W4cP3What, W4cP3Who,
    W4cRestrictEffect, W4cRestrictGoal, W4cRestrictOn, W4cRestrictRule, W4cRestrictUntil, W4cRestrictWhen,
    W4cRestrictWho, W4cRestrictWhom,
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const ANOTHER_PLANESWALKER: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: true,
    other: true,
    ..Filter::ANY
};
/// "That creature", the one the trigger is about.
const IT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

/// "Enchant creature"
fn enchant_creature(d: &mut CardDef) {
    d.aura = true;
    spell(d, vec![CREATURE], vec![]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Lane tokens' Beast; the emblem's trigger is lane restrict2's `When` (game/w4c_fill2.rs).
        "Garruk, Apex Predator" => s(
            &[
                "+1: Destroy another target planeswalker.",
                "+1: Create a 3/3 black Beast creature token with deathtouch.",
                "\u{2212}3: Destroy target creature. You gain life equal to its toughness.",
                "\u{2212}8: Target opponent gets an emblem with \"Whenever a creature attacks you, it gets +5/+5 and gains trample until end of turn.\"",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![ANOTHER_PLANESWALKER], vec![Effect::Destroy(0)]));
                let def = t.grown("beast_3_3_black_deathtouch");
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]));
                // Its toughness as it last was, or as it is if it wasn't destroyed (CR 608.2h).
                let destroy = W3cAEffect::Destroy(On::Slot(0)).effect();
                let gain = W3cAEffect::Run(N::Slot(0, Stat::Toughness), Do::GainLife(W::You)).effect();
                loyalty(d, -3, Ability::new(vec![CREATURE], vec![destroy, gain]));
                let trigger = d.triggers.len();
                let grow = Effect::Pump { slot: 0, power: 5, toughness: 5 };
                on(d, When::Never, vec![IT], vec![grow, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
                let kind = EmblemKind::Triggered { when: When::W4cRestrictCreatureAttacksYou(i32::MIN), trigger };
                let emblem = Effect::Subsystem(SubsystemEffect::EmblemForTarget { slot: 0, kind });
                loyalty(d, -8, Ability::new(vec![OPPONENT], vec![emblem]));
            },
        ),
        // Lane restrict's rule for the turn, lane fight2's for the next combat phase.
        "Sizzling Soloist" => s(
            &["Alliance \u{2014} Whenever another creature you control enters, target creature an opponent controls can't block this turn. If this is the second time this ability has resolved this turn, that creature attacks during its controller's next combat phase if able."],
            |d, _| {
                d.mana_ext.w4c_restrict.effects = true;
                let still = Effect::LaneW4cRestrict(W4cRestrictEffect::Rule {
                    rule: W4cRestrictRule::CantBlock(W4cRestrictWho::THIS, W4cRestrictWhom::Anyone),
                    on: W4cRestrictOn::Slot(0),
                    until: W4cRestrictUntil::EndOfTurn,
                });
                let lure = Effect::LaneW4cRestrict(W4cRestrictEffect::Fight2(W4cFight2Effect::AttacksNextCombat(0)));
                let effects = vec![still, Effect::StopUnlessNthResolutionThisTurn(2), lure];
                on(d, When::AnotherCreatureYouControlEnters, vec![OPP_CREATURE], effects);
            },
        ),
        "Prison Term" => s(
            &[
                "Enchant creature",
                "Enchanted creature can't attack or block, and its activated abilities can't be activated.",
                "Whenever a creature an opponent controls enters, you may attach this Aura to that creature.",
            ],
            |d, _| {
                enchant_creature(d);
                d.zones.enchanted_cant_attack_or_block = true;
                d.enchanted_stops_activations = true;
                attached(d, false, 0, 0, Keywords::NONE); // an empty static: the flags are read from static sources
                let shift = Effect::LaneLpF(LpFEffect::AttachSourceToSlot(0));
                may(d, When::CreatureOpponentControlsEnters, vec![IT], vec![shift]);
            },
        ),
        // Lane actcost's cost. "Partner" is deck building only (CR 702.124).
        "Keskit, the Flesh Sculptor" => s(
            &[
                "{T}, Sacrifice three other artifacts and/or creatures: Look at the top three cards of your library. Put two of them into your hand and the other into your graveyard.",
                "Partner",
            ],
            |d, _| {
                const OTHER: W4cActcostWhat = W4cActcostWhat { creature: true, other: true, ..W4cActcostWhat::ARTIFACT };
                const PARTS: &[W4cActcostPart] =
                    &[W4cActcostPart { n: 3, more: 0, ways: &[(W4cActcostVerb::Sacrifice, OTHER)] }];
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeTwo,
                };
                let n = activated(d, "", true, vec![], vec![look]);
                d.activated[n].w4c_actcost = W4cActcostCost { parts: PARTS, ..W4cActcostCost::default() };
            },
        ),
        // Lane p2's given ability: the creature's controller draws (CR 109.5).
        "Staggering Insight" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 and has lifelink and \"Whenever this creature deals combat damage to a player, draw a card.\"",
            ],
            |d, _| {
                enchant_creature(d);
                attached(d, false, 1, 1, Keywords::LIFELINK);
                let insight = W4cP2Gives::trigger(When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                d.mana_ext.w4c_p2.grant(W4cP2Who::ATTACHED, insight);
            },
        ),
        // Lane p3's choice, as Tribute to Hunger.
        "Consuming Vapors" => s(
            &[
                "Target player sacrifices a creature of their choice. You gain life equal to that creature's toughness.",
                "Rebound",
            ],
            |d, _| {
                let take = W4cP3Pick {
                    who: W4cP3Who::Slot(0),
                    by_you: false,
                    from: W4cP3From::Controls(W4cP3What::Creature),
                    may: false,
                    distinct: false,
                    then: W4cP3Then::SacrificeForToughness,
                };
                spell(d, vec![Filter::PLAYER], vec![Effect::LaneW4cP3(W4cP3Effect::Pick(take)), Effect::Rebound]);
            },
        ),
        // Lane restrict's requirement, as Avatar of Slaughter.
        "Warmonger Hellkite" => s(
            &[
                "All creatures attack each combat if able.",
                "{1}{R}: Attacking creatures get +1/+0 until end of turn.",
            ],
            |d, _| {
                let must = W4cRestrictRule::MustAttack(W4cRestrictWho::ANYONES, W4cRestrictGoal::Any);
                d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, must));
                activated(d, "{1}{R}", false, vec![], vec![Effect::LaneLpPd(LpPdEffect::PumpAllAttackers(1))]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL2_SCRIPTED: &[&str] = &[
    "Garruk, Apex Predator",
    "Sizzling Soloist",
    "Prison Term",
    "Keskit, the Flesh Sculptor",
    "Staggering Insight",
    "Consuming Vapors",
    "Warmonger Hellkite",
];
