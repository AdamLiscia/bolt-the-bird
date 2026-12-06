//! Playgroup decks, Mac lane JN: Jinnie Fay, Jetmir's Second (Baylen NL 427, Jetmir NL 225) and
//! New Blood (Vampires NL 96). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json.
//! Tests: tests/pg_lp_jn.rs. Engine pieces: bolt-core/src/game/lp_jn.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Jinnie Fay, Jetmir's Second" => s(
            &["If you would create one or more tokens, you may instead create that many 2/2 green Cat creature tokens with haste or that many 3/1 green Dog creature tokens with vigilance."],
            |d, t| {
                // Asked once per token-creation event, applied after the other replacements
                // (`Decision::LpJnTokensInstead`, game/lp_jn.rs).
                d.lp_jn.tokens_instead_cat_or_dog = Some((t.cat_green_haste, t.dog_green_vigilance));
            },
        ),
        "New Blood" => s(
            &[
                "As an additional cost to cast this spell, tap an untapped Vampire you control.",
                "Gain control of target creature. Change the text of that creature by replacing all instances of one creature type with Vampire.",
            ],
            |d, _| {
                // APPROXIMATION (approved by Adam, 12-06): the creature becomes a Vampire in
                // addition to its other types, as Captivating Vampire's ability does. The text
                // change (replacing all instances of one creature type with Vampire, CR 612) is NOT
                // implemented; revisit if text-changing effects are added.
                spell(d, vec![CREATURE], vec![Effect::GainControlBecomesSubtypes(0, &["Vampire"])]);
                // The player names the Vampire to tap (`Action::CastWith`, one per untapped Vampire).
                d.extra_cost = Some(ExtraCost::TapUntappedSubtype("Vampire"));
            },
        ),
        _ => None,
    }
}

pub const PG_LP_JN_SCRIPTED: &[&str] = &["Jinnie Fay, Jetmir's Second", "New Blood"];
