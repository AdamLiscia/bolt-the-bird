//! Push 3 core, lane Y: the cards with "whenever another artifact you control enters"
//! (engine/bolt-core/src/game/w3c_y.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_y.rs.

use super::*;

const ANOTHER_ARTIFACT: When = When::W3cYAnotherArtifactYouControlEnters {
    once_each_turn: false,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rook Turret" => s(
            &["Whenever another artifact you control enters, you may draw a card. If you do, discard a card."],
            |d, _| may(d, ANOTHER_ARTIFACT, vec![], vec![draw(1), discard(1)]),
        ),
        "Oreplate Pangolin" => s(
            &["Whenever another artifact you control enters, you may pay {1}. If you do, put a +1/+1 counter on this creature."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, ANOTHER_ARTIFACT, vec![], vec![pay, Effect::CountersSelf { n: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const W3_C_Y_SCRIPTED: &[&str] = &["Rook Turret", "Oreplate Pangolin"];
