//! Cards push 4, core lane tokcards: cards that waited only for a token. Their triggers are lanes
//! trigcond's, facedown's and mutate's; three small effects are in bolt-core game/w4c_tokcards.rs.
//! Card text: assets/CMD_oracle.json, CMD_oracle_ext.json. Tests: tests/w4_c_tokcards.rs.
//!
//! Limit: Namor's and The Fantasticar's "whenever you cast a noncreature spell" still triggers if they
//! have lost all abilities. The shared `When::YouCastNoncreature` loop doesn't ask (the bugs lanes have it).

use super::*;
use bolt_core::{
    W3cBAct, W3cBEffect, W3cBWho, W4cFacedownWhen, W4cMutateFilter, W4cMutateWhen, W4cTokcardsEffect,
    W4cTrigcondEffect, W4cTrigcondSpell, W4cTrigcondWhen,
};

/// One token of card number `def` for you.
fn one(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// `effects`, unless the source has become another object.
fn if_same_source(effects: Vec<Effect>) -> Effect {
    Effect::LaneW4cTokcards(W4cTokcardsEffect::IfSameSource(effects.leak()))
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Namor, Atlantean King" => s(
            &[
                "Whenever you cast a noncreature spell, create a 1/1 blue Merfolk creature token.",
                "Whenever Namor attacks a player who has more life than you, other creatures you control attacking that player get +2/+0 until end of turn.",
            ],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![one(t.grown("merfolk_1_1_blue"))]);
                let others = W4cTrigcondEffect::OthersAttackingThatPlayerGet { power: 2, toughness: 0 };
                let attacks = When::W4cTrigcond(W4cTrigcondWhen::ThisAttacksPlayerWithMoreLife);
                on(d, attacks, vec![], vec![Effect::LaneW4cTrigcond(others)]);
            },
        ),
        "The Fantasticar" => s(
            &[
                "Whenever you cast a noncreature spell, you may have The Fantasticar become an artifact creature until end of turn.",
                "Whenever you cast your fourth noncreature spell each turn, you may sacrifice The Fantasticar. If you do, create four 4/4 colorless Construct artifact creature tokens with flying and haste.",
            ],
            |d, t| {
                let becomes = Effect::LaneW4cTokcards(W4cTokcardsEffect::BecomesCreature);
                may(d, When::YouCastNoncreature, vec![], vec![if_same_source(vec![becomes])]);
                let four = Effect::CreateToken { who: Who::You, def: t.grown("construct_4_4_flying_haste"), n: 4 };
                // Not `Effect::SacrificeSource`: that goes on to the tokens with nothing sacrificed.
                let sacrifice = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::SacrificeSource,
                    then: vec![four].leak(),
                    otherwise: &[],
                });
                let fourth = W4cTrigcondWhen::YouCastNth { what: W4cTrigcondSpell::Noncreature, nth: 4 };
                on(d, When::W4cTrigcond(fourth), vec![], vec![if_same_source(vec![sacrifice])]);
            },
        ),
        "Printlifter Ooze" => s(
            &[
                "Whenever this creature or another creature you control is turned face up, create a 0/0 green Ooze creature token with trample. The token enters with X +1/+1 counters on it, where X is the number of other creatures you control.",
                "Disguise {3}{G}",
            ],
            |d, t| {
                // Lane facedown's hooks run, and it's a disguise card.
                d.mana_ext.w4c_facedown.card = true;
                d.morph = ManaCost::parse("{3}{G}");
                d.lp_pc.disguise = true;
                let up = W4cFacedownWhen::YoursTurnedUp { creature: true, another: false, once: false };
                let ooze = W4cTokcardsEffect::TokenWithCounterPerOther { def: t.grown("ooze_x_green_trample") };
                on(d, When::W4cFacedown(up), vec![], vec![Effect::LaneW4cTokcards(ooze)]);
            },
        ),
        "Everquill Phoenix" => s(
            &[
                "Mutate {3}{R}",
                "Whenever this creature mutates, create a red artifact token named Feather with \"{1}, Sacrifice this token: Return target Phoenix card from your graveyard to the battlefield tapped.\"",
            ],
            |d, t| {
                // Mutate, as lane mutate's own cards have it (scripts/w4_c_mutate.rs).
                let host = Filter { w4c_mutate: W4cMutateFilter::Host, ..CREATURE };
                d.alt_cost = Some((ManaCost::parse("{3}{R}").expect("mutate cost"), 0));
                d.overload_spell = Some(Ability::new(vec![host], vec![]));
                d.mana_ext.w4c_mutate.mutate = true;
                on(d, When::W4cMutate(W4cMutateWhen::Mutates), vec![], vec![one(t.grown("feather"))]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_TOKCARDS_SCRIPTED: &[&str] = &[
    "Namor, Atlantean King",
    "The Fantasticar",
    "Printlifter Ooze",
    "Everquill Phoenix",
];
