//! Push 4, core lane fill5: the last cards some decks still miss, built from other lanes' pieces.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_fill5.rs.

use super::*;
use bolt_core::{
    W4cCastingEffect, W4cP11Check, W4cRestrictEffect, W4cRestrictOn, W4cRestrictRule, W4cRestrictUntil,
    W4cRestrictWho, W4cRestrictWhom,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Valorous Stance" => s(
            &[
                "Choose one —",
                "• Target creature gains indestructible until end of turn.",
                "• Destroy target creature with toughness 4 or greater.",
            ],
            |d, _| {
                let tough = Filter { w4c_p11: &[W4cP11Check::ToughnessAtLeast(4)], ..CREATURE };
                let save = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![save]),
                        Ability::new(vec![tough], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Chronomantic Escape" => s(
            &[
                "Until your next turn, creatures can't attack you. Exile Chronomantic Escape with three time counters on it.",
                "Suspend 3—{2}{W}",
            ],
            |d, _| {
                let keep_off = Effect::LaneW4cRestrict(W4cRestrictEffect::Rule {
                    rule: W4cRestrictRule::CantAttack(W4cRestrictWho::ANYONES, W4cRestrictWhom::W4cFill5YouOnly),
                    on: W4cRestrictOn::Nothing,
                    until: W4cRestrictUntil::YourNextTurn,
                });
                let exile = Effect::LaneW4cCasting(W4cCastingEffect::ExileThisSpellWithTimeCounters(3));
                spell(d, vec![], vec![keep_off, exile]);
                d.mana_ext.w4c_restrict.effects = true;
                // As w4_c_suspend's `suspend`.
                let i = activated(d, "{2}{W}", false, vec![], vec![Effect::SuspendSource(3)]);
                d.activated[i].plot = true;
                d.activated[i].sorcery = true;
                d.mana_ext.w4c_suspend.card = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL5_SCRIPTED: &[&str] = &["Valorous Stance", "Chronomantic Escape"];
