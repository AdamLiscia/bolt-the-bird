//! Cards push 4, lane gaps7: targets changed by a reveal, permanents that enter the way another is, and
//! life paid for mana (bolt-core game/w4c_gaps7.rs).
//! Card text: assets/CMD_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_gaps7.rs.

use super::*;
use bolt_core::{W4cGaps7Effect, W4cGaps7When};

fn fx(e: W4cGaps7Effect) -> Effect {
    Effect::LaneW4cGaps7(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Psychic Battle" => s(
            &["Whenever a player chooses one or more targets, each player reveals the top card of their library. The player who reveals the card with the greatest mana value may change the target or targets. If two or more cards are tied for greatest, the target or targets remain unchanged. Changing targets this way doesn't trigger abilities of permanents named Psychic Battle."],
            |d, _| {
                let chosen = When::W4cGaps7(W4cGaps7When::PlayerChoosesTargets);
                on(d, chosen, vec![], vec![fx(W4cGaps7Effect::RevealToChangeTargets)]);
            },
        ),
        "Archelos, Lagoon Mystic" => s(
            &[
                "As long as Archelos is tapped, other permanents enter tapped.",
                "As long as Archelos is untapped, other permanents enter untapped.",
            ],
            |d, _| d.lp_pb.w4c_gaps7.others_enter_as_this_is = true,
        ),
        // Prepare (game/prepare.rs): Channel, {G}{G}, cast as a copy while prepared.
        "Yavimaya Bloomsage" => s(
            &["At the beginning of your end step, put a +1/+1 counter on target creature you control. Then if that creature has power 7 or greater, this creature becomes prepared."],
            |d, _| {
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Channel".into(),
                    cost: ManaCost::parse("{G}{G}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![fx(W4cGaps7Effect::LifeForMana)]),
                });
                let strong = W4cGaps7Effect::PreparedIfPower { slot: 0, at_least: 7 };
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, fx(strong)];
                on(d, When::EndStep { your_turn_only: true }, vec![YOUR_CREATURE], grow);
            },
        ),
        _ => None,
    }
}

pub const W4_C_GAPS7_SCRIPTED: &[&str] = &["Psychic Battle", "Archelos, Lagoon Mystic", "Yavimaya Bloomsage"];
