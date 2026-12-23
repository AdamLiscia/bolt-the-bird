//! Cards push 4, core lane fill10: The Girl in the Fireplace (bolt-core/src/game/w4c_fill10.rs). Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_fill10.rs.

use super::*;

/// Script for `name`, or None if it isn't one of this lane's.
#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines: &'static [&'static str], fill: fn(&mut CardDef, &Tokens)| Some(Script { lines, build: fill });
    match name {
        "The Girl in the Fireplace" => s(
            &[
                "I — Create a 1/1 white Human Noble creature token with vanishing 3 and \"Prevent all damage that would be dealt to this token.\"",
                "II — Create a 2/2 white Horse creature token with \"Doctors you control have horsemanship.\"",
                "III — Whenever a creature you control deals combat damage to a player this turn, time travel.",
            ],
            |d, t| {
                d.mana_ext.w4c_suspend.card = true; // time travel (game/w4c_suspend.rs)
                let one = |key| Effect::CreateToken { who: Who::You, def: t.grown(key), n: 1 };
                chapter(d, 1, Ability::new(vec![], vec![one("human_noble_1_1_white_vanishing_3")]));
                chapter(d, 2, Ability::new(vec![], vec![one("horse_2_2_white_horsemanship")]));
                // The trigger is the engine's own (`W4cSuspendTrigger::Travel`); `trigger` isn't read.
                let when = When::W4cFill10YoursHitsAPlayerThisTurn;
                chapter(d, 3, Ability::new(vec![], vec![Effect::DelayedThisTurn { when, trigger: 0 }]));
            },
        ),
        _ => None,
    }
}

/// The card names above.
pub const W4_C_FILL10_SCRIPTED: &[&str] = &["The Girl in the Fireplace"];
