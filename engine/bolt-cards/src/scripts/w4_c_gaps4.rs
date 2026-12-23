//! Cards push 4, core lane gaps4: cards from the list of gaps in the precons
//! (bolt-core/src/game/w4c_gaps4.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_gaps4.rs.

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::{W4cGaps4Effect as G, W4cGaps4Slot as Slot};

fn g4(e: G) -> Effect {
    Effect::LaneW4cGaps4(e)
}

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Eye of Doom" => s(
            &[
                "When this artifact enters, each player chooses a nonland permanent and puts a doom counter on it.",
                "{2}, {T}, Sacrifice this artifact: Destroy each permanent with a doom counter on it.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![g4(G::EachDoomCounter)]);
                let n = activated(d, "{2}", true, vec![], vec![g4(G::DestroyDoomed)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Magus of the Abyss" => s(
            &["At the beginning of each player's upkeep, destroy target nonartifact creature that player controls of their choice. It can't be regenerated."],
            |d, _| {
                let theirs = Filter {
                    nonartifact: true,
                    w4c_gaps4: Slot::ActivePlayer,
                    ..Filter::CREATURE
                };
                let each = When::Upkeep { your_turn_only: false };
                on(d, each, vec![theirs], vec![Effect::DestroyNoRegen(0)]);
            },
        ),
        "Whims of the Fates" => s(
            &["Starting with you, each player separates all permanents they control into three piles. Then each player chooses one of their piles at random and sacrifices those permanents."],
            |d, _| spell(d, vec![], vec![g4(G::PilesSacrificeOne)]),
        ),
        "Magus of the Arena" => s(
            &["{3}, {T}: Tap target creature you control and target creature of an opponent's choice they control. Those creatures fight each other."],
            |d, _| {
                let theirs = Filter {
                    w4c_gaps4: Slot::AnOpponent,
                    ..OPP_CREATURE
                };
                let fight = Effect::FightBetween { a: 0, b: 1 };
                let acts = vec![Effect::Tap(0), Effect::Tap(1), fight];
                activated(d, "{3}", true, vec![YOUR_CREATURE, theirs], acts);
            },
        ),
        "Naya Soulbeast" => s(
            &["When you cast this spell, each player reveals the top card of their library. This creature enters with X +1/+1 counters on it, where X is the total mana value of all cards revealed this way."],
            |d, _| on(d, When::CastThisSpell, vec![], vec![g4(G::EntersWithRevealedManaValue)]),
        ),
        "From the Ashes" => s(
            &["Destroy all nonbasic lands. For each land destroyed this way, its controller may search their library for a basic land card and put it onto the battlefield. Then each player who searched their library this way shuffles."],
            |d, _| spell(d, vec![], vec![g4(G::NonbasicsIntoBasics)]),
        ),
        "Wing Shards" => s(
            &["Target player sacrifices an attacking creature of their choice.", "Storm"],
            |d, _| {
                spell(d, vec![Filter::PLAYER], vec![g4(G::SacrificeAttacker(0))]);
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        "Exterminator Magmarch" => s(
            &[
                "Whenever you cast an instant or sorcery spell that targets only a single nonland permanent an opponent controls, if another opponent controls one or more nonland permanents that spell could target, choose one of those permanents. Copy that spell. The copy targets the chosen permanent.",
                "{1}{B}: Regenerate this creature.",
            ],
            |d, _| {
                let cast = W3cCast {
                    w4c_gaps4_magmarch: true,
                    ..W3cCast::of(W3cKind::InstantOrSorcery)
                };
                on(d, When::W3cC(W3cWhen::YouCast(cast)), vec![], vec![g4(G::CopyForAnotherOpponent)]);
                activated(d, "{1}{B}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const W4_C_GAPS4_SCRIPTED: &[&str] = &[
    "Eye of Doom",
    "Magus of the Abyss",
    "Whims of the Fates",
    "Magus of the Arena",
    "Naya Soulbeast",
    "From the Ashes",
    "Wing Shards",
    "Exterminator Magmarch",
];
