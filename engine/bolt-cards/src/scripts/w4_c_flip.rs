//! Push 4 core, lane FLIP: flip cards (bolt-core src/game/w4c_flip.rs). Card text: assets/CMD_oracle_ext.json
//! (the flipped half is the row's "flip"; its lines are written "Flip: ..."). Tests: tests/w4_c_flip.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWhat as What, W3cAWho as W};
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
        // The token: a plain green Elemental, X/X as it's created.
        "Budoka Gardener // Dokai, Weaver of Life" => s(
            &[
                "{T}: You may put a land card from your hand onto the battlefield. If you control ten or more lands, flip this creature.",
                "Flip: {4}{G}{G}, {T}: Create an X/X green Elemental creature token, where X is the number of lands you control.",
            ],
            |d, t| {
                let flip = Effect::LaneW4cFlip(W4cFlipEffect::FlipIfLandsAtLeast(10));
                activated(d, "", true, vec![], vec![Effect::MayPutLandFromHand, flip]);
                let half = d.lp_pb.w4c_flip.as_mut().expect("Dokai, Weaver of Life");
                let made = Do::TokenXx { def: t.grown("elemental_2_2_green") };
                let token = W3cAEffect::Run(N::Permanents(W::You, What::LAND), made).effect();
                activated(half, "{4}{G}{G}", true, vec![], vec![token]);
            },
        ),
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_FLIP_SCRIPTED: &[&str] = &[
    "Nezumi Graverobber // Nighteyes the Desecrator",
    "Budoka Gardener // Dokai, Weaver of Life",
];
