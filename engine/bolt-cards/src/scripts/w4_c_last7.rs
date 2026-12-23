//! Push 4 core, lane LAST7: Wharf Infiltrator. Its partner Skeleton Crew is in w4_c_dmgdies.rs, whose
//! tests want every card with that lane's triggers on that lane's list. Card text:
//! assets/CMD_oracle_ext.json. Tests of both: tests/w4_c_last7.rs.

use super::*;
use bolt_core::effect::{W3cWhen, W3cWhich};
use bolt_core::{W4cRestrictRule, W4cRestrictWhen, W4cRestrictWho};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Wharf Infiltrator" => s(
            &[
                "Skulk",
                "Whenever this creature deals combat damage to a player, you may draw a card. If you do, discard a card.",
                "Whenever you discard a creature card, you may pay {2}. If you do, create a 3/2 colorless Eldrazi Horror creature token.",
            ],
            |d, t| {
                let skulk = W4cRestrictRule::Skulk(W4cRestrictWho::THIS);
                d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, skulk));
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), discard(1)]);
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                let horror = Effect::CreateToken { who: Who::You, def: t.grown("eldrazi_horror_3_2"), n: 1 };
                on(d, When::W3cC(W3cWhen::YouDiscard(W3cWhich::CREATURE)), vec![], vec![pay, horror]);
            },
        ),
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_LAST7_SCRIPTED: &[&str] = &["Wharf Infiltrator"];
