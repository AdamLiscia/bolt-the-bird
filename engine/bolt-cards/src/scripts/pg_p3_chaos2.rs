//! Lane PC: Adam's Chaos deck (NL 44, Yidris), the cards lane PB parked (59c62387). Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_chaos2.rs. Engine
//! pieces: bolt-core/src/game/lp_pc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPcEffect;

fn lane(e: LpPcEffect) -> Effect {
    Effect::LaneLpPc(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- random (CR 705, 706; the game's seeded RNG) ----
        "Grip of Chaos" => s(
            &["Whenever a spell or ability is put onto the stack, if it has a single target, reselect its target at random."],
            |d, _| {
                // Triggered from `Game::push_item` (game/lp_pc.rs); trigger 0.
                d.lp_pc.grip_of_chaos = true;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::GripReselect)]);
            },
        ),
        "Risky Move" => s(
            &[
                "At the beginning of each player's upkeep, that player gains control of this enchantment.",
                "When you gain control of this enchantment from another player, choose a creature you control and an opponent. Flip a coin. If you lose the flip, that opponent gains control of that creature.",
            ],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: false };
                on(d, upkeep, vec![], vec![lane(LpPcEffect::RiskyMoveUpkeep)]);
                // Trigger 1, pushed by RiskyMoveUpkeep for the player who gained control.
                on(d, When::Never, vec![], vec![lane(LpPcEffect::RiskyMoveFlip)]);
            },
        ),
        "Wild Evocation" => s(
            &["At the beginning of each player's upkeep, that player reveals a card at random from their hand. If it's a land card, the player puts it onto the battlefield. Otherwise, the player casts it without paying its mana cost if able."],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: false };
                on(d, upkeep, vec![], vec![lane(LpPcEffect::WildEvocationReveal)]);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_CHAOS2_SCRIPTED: &[&str] = &["Grip of Chaos", "Risky Move", "Wild Evocation"];
