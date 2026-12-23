//! Push 4 core piece dmgtrig: cards with triggers on damage (bolt-core/src/game/w4c_dmgtrig.rs). Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_dmgtrig.rs.

use super::*;
use bolt_core::game::w4c_dmgtrig::{DamageThen, DmgTrig, DmgWho, W4cDmgtrigEffect as Dmg};

const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

const fn lane(e: Dmg) -> Effect {
    Effect::LaneW4cDmgtrig(e)
}

const fn is_dealt(who: DmgWho, first_each_turn: bool) -> When {
    When::LaneW4cDmgtrig(DmgTrig::IsDealt { who, first_each_turn })
}

static RAPTOR: DamageThen = DamageThen {
    slot: 0,
    n: 2,
    subtype: Some("Dinosaur"),
    then: Effect::PumpSelf {
        power: 2,
        toughness: 0,
    },
};
static PROVOKE: DamageThen = DamageThen {
    slot: 0,
    n: 3,
    subtype: None,
    then: Effect::Pump {
        slot: 0,
        power: 5,
        toughness: 0,
    },
};
static BOUNCE: Effect = Effect::Bounce(0);

/// Spirit Link, Vampiric Link.
fn link(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    let deals = When::LaneW4cDmgtrig(DmgTrig::Deals(DmgWho::Attached));
    on(d, deals, vec![], vec![Effect::GainLifeAmount]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Stuffy Doll" => s(
            &[
                "As this creature enters, choose a player.",
                "Whenever this creature is dealt damage, it deals that much damage to the chosen player.",
                "{T}: This creature deals 1 damage to itself.",
            ],
            |d, _| {
                d.zones.w4c_dmgtrig_choose_player = true;
                on(d, is_dealt(DmgWho::This, false), vec![], vec![lane(Dmg::AmountToChosenPlayer)]);
                activated(d, "", true, vec![], vec![lane(Dmg::ToItself(1))]);
            },
        ),
        "Spirit Link" | "Vampiric Link" => s(
            &[
                "Enchant creature",
                "Whenever enchanted creature deals damage, you gain that much life.",
            ],
            |d, _| link(d),
        ),
        "Fiendlash" => s(
            &[
                "Equipped creature gets +2/+0 and has reach.",
                "Whenever equipped creature is dealt damage, it deals damage equal to its power to target player or planeswalker.",
                "Equip {2}{R}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::REACH);
                let power = lane(Dmg::ThatCreaturesPowerTo(0));
                on(d, is_dealt(DmgWho::Attached, false), vec![PLAYER_OR_PLANESWALKER], vec![power]);
                equip(d, "{2}{R}");
            },
        ),
        "Marauding Raptor" => s(
            &[
                "Creature spells you cast cost {1} less to cast.",
                "Whenever another creature you control enters, this creature deals 2 damage to it. If a Dinosaur is dealt damage this way, this creature gets +2/+0 until end of turn.",
            ],
            |d, _| {
                d.creature_spell_discount = 1;
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![lane(Dmg::DamageThen(&RAPTOR))]);
            },
        ),
        "Hercules, Olympian Hero" => s(
            &[
                "Whenever Hercules attacks, put a +1/+1 counter on him. He gains indestructible until end of turn.",
                "Whenever Hercules is dealt damage for the first time each turn, put that many +1/+1 counters on him.",
            ],
            |d, _| {
                let indestructible = Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::Attacks, vec![], vec![Effect::CountersSelf { n: 1 }, indestructible]);
                // Only if he's still the same object: that creature is Hercules.
                let counters = lane(Dmg::WithThatPermanent(&THAT_MANY));
                on(d, is_dealt(DmgWho::This, true), vec![], vec![counters]);
            },
        ),
        "Provoke the Trolls" => s(
            &["Provoke the Trolls deals 3 damage to any target. If a creature is dealt damage this way, it gets +5/+0 until end of turn."],
            |d, _| spell(d, vec![Filter::ANY], vec![lane(Dmg::DamageThen(&PROVOKE))]),
        ),
        "Cut Propulsion" => s(
            &["Target creature deals damage to itself equal to its power. If that creature has flying, it deals twice that much damage to itself instead."],
            |d, _| spell(d, vec![CREATURE], vec![lane(Dmg::OwnPowerToItselfTwiceIfFlying(0))]),
        ),
        "Dissipation Field" => s(
            &["Whenever a permanent deals damage to you, return it to its owner's hand."],
            |d, _| {
                let damages = When::LaneW4cDmgtrig(DmgTrig::PermanentDamagesYou);
                on(d, damages, vec![], vec![lane(Dmg::WithThatPermanent(&BOUNCE))]);
            },
        ),
        _ => None,
    }
}

static THAT_MANY: Effect = Effect::CountersAmount(0);

pub const W4_C_DMGTRIG_SCRIPTED: &[&str] = &[
    "Stuffy Doll",
    "Spirit Link",
    "Vampiric Link",
    "Fiendlash",
    "Marauding Raptor",
    "Hercules, Olympian Hero",
    "Provoke the Trolls",
    "Cut Propulsion",
    "Dissipation Field",
];
