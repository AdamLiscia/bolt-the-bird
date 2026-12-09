//! Part 3 (lane PD): exhaust cards (`Activated::exhaust`, CR 702.177). Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_exhaust.rs.

use super::*;
use bolt_core::{LpPdEffect, LpPdSlot};

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Riverchurn Monument" => s(
            &[
                "{1}, {T}: Any number of target players each mill two cards.",
                "Exhaust \u{2014} {2}{U}{U}, {T}: Any number of target players each mill cards equal to the number of cards in their graveyard.",
            ],
            |d, _| {
                // "Any number of target players": lane PD's per-player slots.
                let mill = per_slot(Filter::PLAYER, |k| Effect::Mill { who: Who::TargetPlayer(k), n: 2 });
                let n = activated(d, "{1}", true, per_player(Filter::PLAYER, LpPdSlot::EachUpTo), mill);
                d.activated[n].ability.min_targets = Some(0);
                let mill = per_slot(Filter::PLAYER, |k| lane(LpPdEffect::MillPerGraveyard(k)));
                let n = activated(d, "{2}{U}{U}", true, per_player(Filter::PLAYER, LpPdSlot::EachUpTo), mill);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].exhaust = true;
            },
        ),
        _ => None,
    }
}

pub const PG_P3_EXHAUST_SCRIPTED: &[&str] = &["Riverchurn Monument"];
