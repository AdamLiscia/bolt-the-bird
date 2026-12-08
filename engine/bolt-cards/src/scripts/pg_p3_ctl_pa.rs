//! Lane PA on lane PC's turn control (CR 722): Mindslaver and Emrakul, the Promised End. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_ctl_pa.rs. Engine pieces: bolt-core/src/game/pa_ctl.rs
//! (and game/lp_pc_l.rs for the controlled turn).
#![allow(unused_imports)]

use super::*;
use bolt_core::{ChaosHook, LpPcEffect};

fn lane(e: LpPcEffect) -> Effect {
    Effect::LaneLpPc(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Mindslaver" => s(
            &["{4}, {T}, Sacrifice Mindslaver: You control target player during that player's next turn."],
            |d, _| {
                // CR 722: who answers is `Game::chooser`; Bolt as controller plays lane PC's minimal line.
                d.lp_pc.chaos = ChaosHook::TurnControl;
                let e = lane(LpPcEffect::PaControlTargetNextTurn { extra_turn: false });
                let n = activated(d, "{4}", true, vec![Filter::PLAYER], vec![e]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Emrakul, the Promised End" => s(
            &[
                "This spell costs {1} less to cast for each card type among cards in your graveyard.",
                "When you cast this spell, you gain control of target opponent during that player's next turn. After that turn, that player takes an extra turn.",
                "Flying, trample, protection from instants",
            ],
            |d, _| {
                d.lp_pc.chaos = ChaosHook::TurnControl;
                d.reduction = Some(Reduction::PaPerCardTypeInYourGraveyard);
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let e = lane(LpPcEffect::PaControlTargetNextTurn { extra_turn: true });
                on(d, When::YouCastThis, vec![opp], vec![e]);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::TRAMPLE);
                d.mana_ext.pa_protection_from_instants = true;
            },
        ),
        _ => None,
    }
}

pub const PG_P3_CTL_PA_SCRIPTED: &[&str] = &["Mindslaver", "Emrakul, the Promised End"];
