//! Lane PB: the wide sweep (f3, 2026-12-08): in-pool cards missing from the most NL decks. Engine
//! pieces in game/lp_pb.rs; tests in tests/pg_p3_wide.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rest in Peace" => s(
            &[
                "When this enchantment enters, exile all graveyards.",
                "If a card or token would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                let all = vec![
                    Effect::ExileGraveyard { who: Who::You },
                    Effect::ExileGraveyard {
                        who: Who::EachOpponent,
                    },
                ];
                on(d, When::Enters, vec![], all);
                d.lp_pb.all_graveyard_exiled = true;
            },
        ),
        "Leyline of the Void" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "If a card would be put into an opponent's graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                d.leyline = true;
                d.lp_pb.opponents_cards_exiled = true;
            },
        ),
        "Rule of Law" => s(
            &["Each player can't cast more than one spell each turn."],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
            },
        ),
        "Archon of Emeria" => s(
            &[
                "Each player can't cast more than one spell each turn.",
                "Nonbasic lands your opponents control enter tapped.",
            ],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
                d.lp_pb.opponents_nonbasics_enter_tapped = true;
            },
        ),
        "Deafening Silence" => s(
            &["Each player can't cast more than one noncreature spell each turn."],
            |d, _| {
                d.lp_pb.one_noncreature_spell_each_turn = true;
            },
        ),
        _ => None,
    }
}

pub const PG_P3_WIDE_SCRIPTED: &[&str] = &[
    "Rest in Peace",
    "Leyline of the Void",
    "Rule of Law",
    "Archon of Emeria",
    "Deafening Silence",
];
