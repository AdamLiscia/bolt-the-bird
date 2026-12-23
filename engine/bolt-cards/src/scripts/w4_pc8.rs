//! Cards push 4, lane PC8: Commander precon cards, newest sets first (handoff/push4/w4_pc8.json).
//! Tests, and why the other cards are parked: tests/w4_pc8.rs.
#![allow(unused_imports)]
use super::*;
use bolt_core::LpPdEffect;

pub fn script(name: &str) -> Option<Script> {
    match name {
        // Level up as Guul Draz Assassin's.
        "Hada Spy Patrol" => s(
            &[
                "Level up {2}{U}",
                "LEVEL 1-2",
                "2/2",
                "This creature can't be blocked.",
                "LEVEL 3+",
                "3/3",
                "This creature can't be blocked.",
            ],
            |d, _| {
                let n = activated(d, "{2}{U}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true; // "Level up only as a sorcery."
                d.mana_ext.level_pt = [(1, 2, 2), (3, 3, 3)];
                // The loader reads the "Shroud" line as the card's own; it's only the last level's.
                d.keywords = Keywords::NONE;
                for (level, k) in [(1, Keywords::UNBLOCKABLE), (3, Keywords::SHROUD)] {
                    static_on(d, Scope::This, false, k);
                    let st = d.statics.last_mut().expect("just added");
                    st.condition = Some(StaticCondition::KindCountersAtLeast(level));
                }
            },
        ),
        "Hunting Triad" => s(
            &["Create three 1/1 green Elf Warrior creature tokens.", "Reinforce 3\u{2014}{3}{G}"],
            |d, t| {
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 3 }]);
                let n = activated(d, "{3}{G}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 3 }]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Act of Authority" => s(
            &[
                "When this enchantment enters, you may exile target artifact or enchantment.",
                "At the beginning of your upkeep, you may exile target artifact or enchantment. If you do, its controller gains control of this enchantment.",
            ],
            |d, _| {
                may(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
                // Control first: once it's exiled, its last controller can't be read any more.
                let given = Effect::LaneLpPd(LpPdEffect::SourceToControllerOf(0));
                let upkeep = When::Upkeep { your_turn_only: true };
                may(d, upkeep, vec![ARTIFACT_OR_ENCHANTMENT], vec![given, Effect::Exile(0)]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts.
pub const W4_PC8_SCRIPTED: &[&str] = &["Hada Spy Patrol", "Hunting Triad", "Act of Authority"];
