//! Cards push 3, lane C_K: cards unlocked by this lane's piece (tokens or a fenced bolt-core theme).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_k.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Violent Eruption" => s(
            &[
                "Violent Eruption deals 4 damage divided as you choose among any number of targets.",
                "Madness {1}{R}{R}",
            ],
            |d, _| {
                // "Any number": up to four targets, each dealt at least 1 (as Bogardan Hellkite's).
                let mut divided = up_to(vec![Filter::ANY; 4], vec![Effect::DividedDamage]);
                divided.divide = 4;
                d.spell = Some(divided);
                // Madness: no life paid (game/w3c_k.rs).
                d.mana_ext.madness = Some(ManaCost::parse("{1}{R}{R}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        "Aerial Surveyor" => s(
            &[
                "Whenever this Vehicle attacks, if defending player controls more lands than you, search your library for a basic Plains card, put it onto the battlefield tapped, then shuffle.",
                "Crew 2",
            ],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                conditional(
                    d,
                    When::Attacks,
                    // The player it attacks, not any opponent (game/w3c_k.rs).
                    Condition::W3cKDefendingPlayerControlsMoreLands,
                    vec![],
                    vec![search(plains, SearchTo::Battlefield { tapped: true })],
                );
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        _ => None,
    }
}

pub const W3_C_K_SCRIPTED: &[&str] = &["Violent Eruption", "Aerial Surveyor"];
