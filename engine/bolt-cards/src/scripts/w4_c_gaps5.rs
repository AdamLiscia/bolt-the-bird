//! Push 4 core, lane gaps5: two Planechase sorceries, on bolt-core game/w4c_gaps5.rs and lane C_A's counts.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_gaps5.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAWho as W};
use bolt_core::W4cGaps5Effect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Both votes as on Path of the Animist (pg_lp_pd): outside a Planechase game (CR 901) there's no planar
        // deck to planeswalk with and no plane for chaos, so the vote changes nothing and isn't asked.
        "Path of the Pyromancer" => s(
            &[
                "Discard all the cards in your hand. Add {R} for each card discarded this way, then draw that many cards plus one.",
                "Will of the Planeswalkers — Starting with you, each player votes for planeswalk or chaos. If planeswalk gets more votes, planeswalk. If chaos gets more votes or the vote is tied, chaos ensues.",
            ],
            |d, _| {
                let kept = |what| W3cAEffect::Run(N::Kept, what).effect();
                let effects = vec![
                    W3cAEffect::Keep(N::Hand(W::You)).effect(),
                    Effect::YouDiscardHand,
                    W3cAEffect::Mana(N::Kept, Mana::Color(3)).effect(),
                    kept(Do::Draw(W::You)),
                    draw(1),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Path of the Schemer" => s(
            &[
                "Each player mills two cards. Then you put a creature card from a graveyard onto the battlefield under your control. It's an artifact in addition to its other types.",
                "Will of the Planeswalkers — Starting with you, each player votes for planeswalk or chaos. If planeswalk gets more votes, planeswalk. If chaos gets more votes or the vote is tied, chaos ensues.",
            ],
            |d, _| {
                let e = W4cGaps5Effect::ExtractFromDarknessAsArtifact;
                spell(d, vec![], vec![Effect::LaneW4cGaps5(e)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_GAPS5_SCRIPTED: &[&str] = &["Path of the Pyromancer", "Path of the Schemer"];
