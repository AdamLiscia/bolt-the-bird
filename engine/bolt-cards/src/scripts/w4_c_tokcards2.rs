//! Cards push 4, lane tokcards2: cards that waited for a token or for one piece of another core lane. No
//! engine code of its own. Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_tokcards2.rs.

use super::*;
use bolt_core::{LpBEffect, W4cAtktrigEffect, W4cAtktrigWhen, W4cAtktrigWho, W4cP910When as P9When};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Wizened Mentor" => s(
            &[
                "Whenever an opponent activates an ability of a permanent that isn't a mana ability, you create a 1/1 white Zombie creature token. This ability triggers only once each turn.",
            ],
            |d, t| {
                let when = P9When::OpponentActivates { any_permanent: true, once_each_turn: true };
                let zombie = Effect::CreateToken { who: Who::You, def: t.grown("zombie_1_1_white"), n: 1 };
                on(d, When::W4cP910(when), vec![], vec![zombie]);
            },
        ),
        "Vrestin, Menoptra Leader" => s(
            &[
                "Vrestin enters with X +1/+1 counters on it.",
                "When Vrestin enters, create X 1/1 green and white Alien Insect creature tokens with flying.",
                "Whenever you attack with one or more Insects, put a +1/+1 counter on each of them.",
            ],
            |d, t| {
                d.enters_with_x_counters = true;
                // X as Champions from Beyond's (pg_lp_b).
                let tokens = LpBEffect::CreateTokensSourceX(t.grown("alien_insect_1_1_green_white_flying"));
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(tokens)]);
                let insects = W4cAtktrigWho { subtype: Some("Insect"), ..W4cAtktrigWho::YOURS };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttack(insects));
                let grow = Effect::LaneW4cAtktrig(W4cAtktrigEffect::TheyGetCounters(1));
                on(d, attack, vec![], vec![grow]);
            },
        ),
        _ => None,
    }
}

/// The CMD-pool cards of this lane.
pub const W4_C_TOKCARDS2_SCRIPTED: &[&str] = &["Wizened Mentor"];
