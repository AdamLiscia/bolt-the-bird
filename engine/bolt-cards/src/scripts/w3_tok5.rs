//! Cards push 3, token lane T5: cards whose only missing piece was a token.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_tok5.rs.

use super::*;

fn make(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rinoa Heartilly" => s(
            &[
                "When Rinoa Heartilly enters, create Angelo, a legendary 1/1 green and white Dog creature token.",
                "Angelo Cannon — Whenever Rinoa Heartilly attacks, another target creature you control gets +1/+1 until end of turn for each creature you control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("angelo"))]);
                let other = Filter { other: true, ..YOUR_CREATURE };
                let pump = Effect::PumpPerCreatures { slot: 0, attacking: false };
                on(d, When::Attacks, vec![other], vec![pump]);
            },
        ),
        "Eager Glyphmage" => s(
            &["When this creature enters, create a 1/1 white and black Inkling creature token with flying."],
            |d, t| on(d, When::Enters, vec![], vec![make(t.grown("inkling_1_1_white_black_flying"))]),
        ),
        // With no target chosen the token still comes; with an illegal one nothing happens (CR 608.2b).
        "Mutant Chain Reaction" => s(
            &["Destroy up to one target artifact, enchantment, or creature with flying. Create a Mutagen token."],
            |d, t| {
                let f = Filter { creature_needs_flying: true, ..ART_ENCH };
                d.spell = Some(up_to(vec![f], vec![Effect::Destroy(0), make(t.grown("mutagen"))]));
            },
        ),
        _ => None,
    }
}

pub const W3_TOK5_SCRIPTED: &[&str] = &["Rinoa Heartilly", "Eager Glyphmage", "Mutant Chain Reaction"];
