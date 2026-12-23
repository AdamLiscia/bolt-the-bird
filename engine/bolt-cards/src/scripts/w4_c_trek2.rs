//! Cards push 4, core lane trek2: two Star Trek precon cards on lane trek's pieces (bolt-core
//! game/w4c_trek.rs). Card text: assets/TRC_oracle.json, assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_trek2.rs.
use super::*;
use bolt_core::W4cTrekEffect;

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Renegade Silent" => s(
            &["At the beginning of your end step, goad up to one target creature you don't control and put a +1/+1 counter on this creature. This creature phases out."],
            |d, _| {
                // Slot 0 is the goaded creature, which stays; there is no slot 1, so the source phases
                // out alone.
                let away = Effect::LaneW4cTrek(W4cTrekEffect::PhaseOutSourceAndSlot { slot: 1 });
                let ability = up_to(vec![OPP_CREATURE], vec![Effect::Goad(0), Effect::CountersSelf { n: 1 }, away]);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        "Galvanizing Tenor" => s(
            &[
                "Battlefront \u{2014} Whenever this creature attacks, goad up to X target creatures, where X is the number of opponents you attacked this turn.",
            ],
            |d, _| {
                // "Up to X", as Martok's: a slot for each opponent there can be.
                const UP_TO: usize = bolt_core::game::MAX_SEATS - 1;
                d.mana_ext.w4c_trek.on = true;
                d.mana_ext.w4c_trek.x_is_opponents_attacked = true;
                let what = Filter { up_to_x: true, ..CREATURE };
                let goad = (0..UP_TO as u8).map(Effect::Goad).collect();
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![what; UP_TO], goad) });
            },
        ),
        _ => None,
    }
}

pub const W4_C_TREK2_SCRIPTED: &[&str] = &["Renegade Silent", "Galvanizing Tenor"];
