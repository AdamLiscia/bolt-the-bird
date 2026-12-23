//! Cards push 4, lane PC2: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc2.rs.
#![allow(unused_imports)]

use super::*;

/// A land card in your graveyard (a target).
const YOUR_GRAVEYARD_LAND: Filter = Filter {
    land_cards: true,
    ..graveyard_cards(false, Controller::You)
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The trigger as The Gitrog Monster's; the player names the three creatures (this one can be
        // among them), as for Westvale Abbey's.
        "Turntimber Sower" => s(
            &[
                "Whenever one or more land cards are put into your graveyard from anywhere, create a 0/1 green Plant creature token.",
                "{G}, Sacrifice three creatures: Return target land card from your graveyard to your hand.",
            ],
            |d, t| {
                let plant = Effect::CreateToken { who: Who::You, def: t.plant, n: 1 };
                on(d, When::LandCardsToYourGraveyard, vec![], vec![plant]);
                let n = activated(d, "{G}", false, vec![YOUR_GRAVEYARD_LAND], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_n_creatures = 3;
            },
        ),
        _ => None,
    }
}

pub const W4_PC2_SCRIPTED: &[&str] = &["Turntimber Sower"];
