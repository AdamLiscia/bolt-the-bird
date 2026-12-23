//! Cards push 4, core lane trek4: the last cards of the Star Trek decks. Card text:
//! assets/TRC_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_trek4.rs.
use super::*;
use bolt_core::{W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEN, W3cEPool, W3cEThen, W3cEWho};

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Pavel Chekov, First Posting" => s(
            &["If you would draw a card, you may instead choose land or nonland and reveal cards from the top of your library until you reveal a card of the chosen kind. Put that card into your hand and put all other cards revealed this way on the bottom of your library in a random order."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.draw_land_or_nonland_random = true;
            },
        ),
        "Lieutenant Nyota Uhura" => s(
            &["Strange new worlds \u{2014} {4}, {T}: Target opponent exiles the top X cards of their library, where X is the number of differently named lands you control. You may cast an instant or sorcery spell from among them without paying its mana cost. Then that player puts the rest on the bottom of their library in a random order."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::TargetPlayer(0)),
                    n: W3cEN::LandNamesYouControl,
                    play: None,
                    link: false,
                    face_down: false,
                });
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::JustExiled,
                    cards: W3cECards::InstantOrSorcery,
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: true,
                    then: W3cEThen::Nothing,
                });
                activated(d, "{4}", true, vec![opponent], vec![exile, cast]);
            },
        ),
        "Ambulatory Reactor" => s(
            &["Artifact creatures you control have \"{T}: Add {C}. Spend this mana only to cast an artifact spell or activate an ability of an artifact source.\""],
            |d, _| {
                d.mana_ext.w4c_trek.on = true;
                d.mana_ext.w4c_trek.artifact_creatures_tap_for_artifacts = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_TREK4_SCRIPTED: &[&str] = &[
    "Pavel Chekov, First Posting",
    "Lieutenant Nyota Uhura",
    "Ambulatory Reactor",
];
