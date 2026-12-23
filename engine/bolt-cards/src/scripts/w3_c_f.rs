//! Cards push 3, lane C_F: cards unlocked by this lane's keyword-trigger piece (bolt-core
//! game/w3c_f.rs: squad, encore, connive, valiant, ...).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_f.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpNsEffect, LpPaEffect, W3cFEffect};

/// One of this lane's effects.
fn w(e: W3cFEffect) -> Effect {
    Effect::LaneW3cF(e)
}

/// "Squad {cost}" (CR 702.157).
fn squad(d: &mut CardDef, cost: &str) {
    d.mana_ext.multikicker = ManaCost::parse(cost);
    d.mana_ext.w3c_f.squad = true;
    on(d, When::W3cFSquadEnters, vec![], vec![w(W3cFEffect::SquadCopies)]);
}

/// "When this creature enters, destroy up to one target ..."
fn enters_destroy_up_to_one(d: &mut CardDef, f: Filter) {
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: up_to(vec![f], vec![Effect::Destroy(0)]),
    });
}

/// A static +P/+T for `scope`, with no condition.
fn buff(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    (st.power, st.toughness) = (power, toughness);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Squad ----
        "Arco-Flagellant" => s(
            &["Squad {2}", "This creature can't block.", "Endurant — Pay 3 life: This creature gains indestructible until end of turn."],
            |d, _| {
                squad(d, "{2}");
                d.cant_block = true;
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].life = 3;
            },
        ),
        "Gary Clone" => s(
            &["Squad {2}", "Whenever this creature attacks, each creature you control named Gary Clone gets +1/+0 until end of turn."],
            |d, _| {
                squad(d, "{2}");
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::PumpYoursNamed { name: "Gary Clone", power: 1, toughness: 0 })]);
            },
        ),
        // Battle cry as Hero of Bladehold's.
        "Imperial Hullbreachers" => s(&["Squad {2}", "Battle cry"], |d, _| {
            squad(d, "{2}");
            on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BattleCry)]);
        }),
        "Powder Ganger" => s(&["Squad {2}", "When this creature enters, destroy up to one target artifact."], |d, _| {
            squad(d, "{2}");
            enters_destroy_up_to_one(d, ARTIFACT);
        }),
        "Securitron Squadron" => s(
            &["Squad {3}", "Whenever a creature token you control enters, put a +1/+1 counter on it."],
            |d, _| {
                squad(d, "{3}");
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::W3cFCreatureTokenYouControlEnters, vec![that], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Sicarian Infiltrator" => s(
            &["Squad {2}", "Benediction of the Omnissiah — When this creature enters, draw a card."],
            |d, _| {
                squad(d, "{2}");
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "Space Marine Devastator" => s(
            &["Squad {2}", "Grav-cannon — When this creature enters, destroy up to one target artifact or enchantment."],
            |d, _| {
                squad(d, "{2}");
                enters_destroy_up_to_one(d, ARTIFACT_OR_ENCHANTMENT);
            },
        ),
        "Ultramarines Honour Guard" => s(&["Squad {2}", "Other creatures you control get +1/+1."], |d, _| {
            squad(d, "{2}");
            buff(d, Scope::OtherYourCreatures, 1, 1);
        }),
        "Vanguard Suppressor" => s(
            &["Squad {2}", "Suppressing Fire — Whenever this creature deals combat damage to a player, draw a card."],
            |d, _| {
                squad(d, "{2}");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // As Fleshbag Marauder (APNAP).
        "Wasteland Raider" => s(
            &["Squad {2}", "When this creature enters, each player sacrifices a creature of their choice."],
            |d, _| {
                squad(d, "{2}");
                let effects = vec![
                    Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 1 },
                    Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 1 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        // The miracle as Reforge the Soul's; the squad cost can be paid with it (CR 118.9d).
        "Zephyrim" => s(&["Squad {2}", "Miracle {1}{W}"], |d, _| {
            squad(d, "{2}");
            d.lp_ns.miracle = ManaCost::parse("{1}{W}");
            on(d, When::LpNsMiracle, vec![], vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)]);
        }),
        _ => None,
    }
}

pub const W3_C_F_SCRIPTED: &[&str] = &[
    // Squad
    "Arco-Flagellant",
    "Gary Clone",
    "Imperial Hullbreachers",
    "Powder Ganger",
    "Securitron Squadron",
    "Sicarian Infiltrator",
    "Space Marine Devastator",
    "Ultramarines Honour Guard",
    "Vanguard Suppressor",
    "Wasteland Raider",
    "Zephyrim",
];
