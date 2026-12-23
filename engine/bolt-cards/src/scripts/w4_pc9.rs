//! Cards push 4, lane PC9: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Portal Mage, for up to two attackers.
        "Tuvok, Chief Tactical Officer" => s(
            &["When Tuvok enters during the declare attackers step, choose up to two target attacking creatures. For each of them, you may reselect which player or permanent that creature is attacking."],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                let reselect = vec![
                    Effect::LaneLpPa(LpPaEffect::ReselectAttack(0)),
                    Effect::LaneLpPa(LpPaEffect::ReselectAttack(1)),
                ];
                let mut ability = up_to(vec![attacking; 2], reselect);
                ability.condition = Some(Condition::LpPaDuringDeclareAttackers);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        // Prepared as Leech Collector; the Pest is Beledros Witherbloom's.
        "Eccentric Pestfinder" => s(
            &["At the beginning of each end step, if you gained life this turn, this creature becomes prepared."],
            |d, t| {
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Turn Stones".into(),
                    cost: ManaCost::parse("{B}{G}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(t.pest))]),
                });
                conditional(
                    d,
                    When::EndStep { your_turn_only: false },
                    Condition::YouGainedLifeThisTurn,
                    vec![],
                    vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)],
                );
            },
        ),
        // The trigger as Zhao, Ruthless Admiral's: once this enchantment is sacrificed it's gone, so
        // only another permanent counts.
        "Furnace Celebration" => s(
            &["Whenever you sacrifice another permanent, you may pay {2}. If you do, this enchantment deals 2 damage to any target."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::YouSacrifice, vec![Filter::ANY], vec![pay, damage(2, Recipient::Target(0))]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC9_SCRIPTED: &[&str] = &[
    "Tuvok, Chief Tactical Officer",
    "Eccentric Pestfinder",
    "Furnace Celebration",
];
