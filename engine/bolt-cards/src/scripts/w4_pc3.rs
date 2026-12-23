//! Cards push 4, lane PC3: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::S13Effect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Graft as Vigean Graftmage's (pg_s13), on a land.
        "Llanowar Reborn" => s(&["This land enters tapped.", "{T}: Add {G}.", "Graft 1"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.enters_counters = Some((1, Condition::Always));
            let it = Filter { triggering: true, ..CREATURE };
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                let give = Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0));
                let mut ability = Ability::new(vec![it], vec![give]).optional();
                ability.condition = Some(Condition::SourceHasCounters);
                d.triggers.push(Trigger { when, ability });
            }
        }),
        "Nymris, Oona's Trickster" => s(
            &["Whenever you cast your first spell during each opponent's turn, look at the top two cards of your library. Put one of those cards into your hand and the other into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeOne,
                };
                conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::NotYourTurn, vec![], vec![look]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC3_SCRIPTED: &[&str] = &["Llanowar Reborn", "Nymris, Oona's Trickster"];
