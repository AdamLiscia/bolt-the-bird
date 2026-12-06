//! Playgroup decks, Mac lane NS: parked cards that each needed an engine-wide mechanism (Nelly
//! Borca NL 1602, Angels NL 101). Conventions: docs/lane-brief.md. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_lp_ns.rs. Engine pieces: bolt-core/src/game/lp_ns.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpNsEffect;

fn lane(e: LpNsEffect) -> Effect {
    Effect::LaneLpNs(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Entreat the Angels" => s(
            &["Create X 4/4 white Angel creature tokens with flying.", "Miracle {X}{W}{W}"],
            |d, t| {
                spell(d, vec![], vec![Effect::CreateTokensX { def: t.angel_4 }]);
                // CR 702.94: the reveal and the cast are the owner's choices (game/lp_ns.rs).
                d.lp_ns.miracle = ManaCost::parse("{X}{W}{W}");
                on(d, When::LpNsMiracle, vec![], vec![lane(LpNsEffect::MiracleCastWindow)]);
            },
        ),
        "Feather, Radiant Arbiter" => s(
            &["Whenever you cast a noncreature spell that targets only Feather, you may choose any number of other creatures that spell could target and pay {2} for each of those creatures. If you do, for each of those creatures, copy that spell. The copy targets that creature."],
            |d, _| {
                // The choices and payment are `Decision::LpNsFeatherCopies` (game/lp_ns.rs).
                on(d, When::LpNsCastNoncreatureTargetingOnlyThis, vec![], vec![lane(LpNsEffect::FeatherCopies)]);
            },
        ),
        "Selfless Squire" => s(
            &[
                "When this creature enters, prevent all damage that would be dealt to you this turn.",
                "Whenever damage that would be dealt to you is prevented, put that many +1/+1 counters on this creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::PreventAllDamageToYouThisTurn]);
                // CR 615: every prevention of damage to you (`When::DamageToYouPrevented`).
                on(d, When::DamageToYouPrevented, vec![], vec![Effect::CountersSelfAmount]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_NS_SCRIPTED: &[&str] = &[
    "Entreat the Angels",
    "Feather, Radiant Arbiter",
    "Selfless Squire",
];
