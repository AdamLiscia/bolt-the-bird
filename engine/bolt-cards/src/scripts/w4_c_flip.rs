//! Push 4 core, lane FLIP: flip cards (bolt-core src/game/w4c_flip.rs). Card text: assets/CMD_oracle_ext.json
//! (the flipped half is the row's "flip"; its lines are written "Flip: ..."). Tests: tests/w4_c_flip.rs.

use super::*;
use bolt_core::W4cFlipEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Nezumi Graverobber // Nighteyes the Desecrator" => s(
            &[
                "{1}{B}: Exile target card from an opponent's graveyard. If no cards are in that graveyard, flip this creature.",
                "Flip: {4}{B}: Put target creature card from a graveyard onto the battlefield under your control.",
            ],
            |d, _| {
                let flip = Effect::LaneW4cFlip(W4cFlipEffect::FlipIfGraveyardEmpty(0));
                let theirs = graveyard_cards(false, Controller::Opponent);
                activated(d, "{1}{B}", false, vec![theirs], vec![Effect::Exile(0), flip]);
                let half = d.lp_pb.w4c_flip.as_mut().expect("Nighteyes the Desecrator");
                let any = graveyard_cards(true, Controller::Any);
                activated(half, "{4}{B}", false, vec![any], vec![Effect::Reanimate(0)]);
            },
        ),
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_FLIP_SCRIPTED: &[&str] = &["Nezumi Graverobber // Nighteyes the Desecrator"];
