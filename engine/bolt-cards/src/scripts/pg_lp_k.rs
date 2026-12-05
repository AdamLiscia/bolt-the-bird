//! Playgroup decks, Mac lane K: Kynaios and Tiro of Meletis, the two cards that needed engine
//! pieces. Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_k.rs. Engine pieces: bolt-core/src/game/lp_k.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpKEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bribery" => s(
            &["Search target opponent's library for a creature card and put that card onto the battlefield under your control. Then that player shuffles."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let search = LpKEffect::SearchTargetOpponentCreatureOntoBattlefield;
                spell(d, vec![opp], vec![Effect::LaneLpK(search)]);
            },
        ),
        "Selvala's Stampede" => s(
            &["Council's dilemma \u{2014} Starting with you, each player votes for wild or free. Reveal cards from the top of your library until you reveal a creature card for each wild vote. Put those creature cards onto the battlefield, then shuffle the rest into your library. You may put a permanent card from your hand onto the battlefield for each free vote."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpK(LpKEffect::WildOrFreeVote)]),
        ),
        _ => None,
    }
}

pub const PG_LP_K_SCRIPTED: &[&str] = &["Bribery", "Selvala's Stampede"];
