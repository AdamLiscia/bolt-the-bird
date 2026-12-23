//! Cards push 4, core lane defender: a card its exile link fix completes.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_defender.rs.

use super::*;
use bolt_core::{W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPool, W3cEThen};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "Cast any number of cards" as Villainous Wealth's, from the cards exiled with the source.
        "Izzet Chemister" => s(
            &[
                "{R}, {T}: Exile target instant or sorcery card from your graveyard.",
                "{1}{R}, {T}, Sacrifice this creature: Cast any number of cards exiled with this creature without paying their mana costs.",
            ],
            |d, _| {
                let card = Filter {
                    instant_or_sorcery: true,
                    ..graveyard_cards(false, Controller::You)
                };
                activated(d, "{R}", true, vec![card], vec![Effect::ExileCardWithSource(0)]);
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::ExiledWithSource,
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: false,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                let n = activated(d, "{1}{R}", true, vec![], vec![cast]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/w4_c_defender.rs`).
pub const W4_C_DEFENDER_SCRIPTED: &[&str] = &["Izzet Chemister"];
