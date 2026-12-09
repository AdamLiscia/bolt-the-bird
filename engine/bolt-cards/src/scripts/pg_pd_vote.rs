//! Lane PD: voting cards (CR 701.38) for Adam's Chaos, asked as lane PB's `Decision::LpPbAsk`
//! (bolt-core/src/game/pd_vote.rs). Tests: tests/pg_pd_vote.rs.

use super::*;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Travel Through Caradhras" => s(&[
                "Council's dilemma — Starting with you, each player votes for Redhorn Pass or Mines of Moria. For each Redhorn Pass vote, search your library for a basic land card and put it onto the battlefield tapped. If you search your library this way, shuffle. For each Mines of Moria vote, return a card from your graveyard to your hand.",
                "Exile Travel Through Caradhras.",
            ], |d, _| {
            let effects = vec![
                lane(LpPbEffect::PdVoteRedhornOrMoria),
                lane(LpPbEffect::PdRedhornSearch),
                lane(LpPbEffect::PdMoriaReturn),
                Effect::ExileSourceSpell,
            ];
            spell(d, vec![], effects);
        }),
        "Círdan the Shipwright" => s(&[
                "Secret council — Whenever Círdan enters or attacks, each player secretly votes for a player, then those votes are revealed. Each player draws a card for each vote they received. Each player who received no votes may put a permanent card from their hand onto the battlefield.",
            ], |d, _| {
            let mut effects = vec![lane(LpPbEffect::PdSecretCouncilVote), lane(LpPbEffect::PdSecretCouncilDraw)];
            effects.extend((0..bolt_core::game::MAX_SEATS as u8).map(|n| lane(LpPbEffect::PdSecretCouncilPut(n))));
            on(d, When::Enters, vec![], effects.clone());
            on(d, When::Attacks, vec![], effects);
        }),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_PD_VOTE_SCRIPTED: &[&str] = &["Travel Through Caradhras", "Círdan the Shipwright"];
