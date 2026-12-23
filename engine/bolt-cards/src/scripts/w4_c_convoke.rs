//! Push 4 core, lane convoke: cards that give spells convoke or ask for it (bolt-core
//! src/game/w4c_convoke.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_convoke.rs.

use super::*;
use bolt_core::{W4cConvokeEffect, W4cConvokeSpells};

const NEXT: Effect = Effect::LaneW4cConvoke(W4cConvokeEffect::NextSpellConvoke);

/// Turns the lane's hooks on: every card here does.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_convoke.card = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Flockchaser Phantom" => s(
            &["Convoke", "Whenever this creature attacks, the next spell you cast this turn has convoke."],
            |d, _| {
                lane(d);
                d.mana_ext.convoke = true;
                on(d, When::Attacks, vec![], vec![NEXT]);
            },
        ),
        "Wand of the Worldsoul" => s(
            &["This artifact enters tapped.", "{T}: Add {W}.", "{T}: The next spell you cast this turn has convoke."],
            |d, _| {
                lane(d);
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                activated(d, "", true, vec![], vec![NEXT]);
            },
        ),
        "Joyful Stormsculptor" => s(
            &[
                "When this creature enters, create two 1/1 blue and red Elemental creature tokens.",
                "Whenever you cast a spell that has convoke, this creature deals 1 damage to each opponent and each battle they protect.",
            ],
            |d, t| {
                lane(d);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("elemental_1_1_blue_red"), n: 2 }]);
                let hit = Effect::LaneW4cConvoke(W4cConvokeEffect::DamageEachOpponentAndTheirBattles(1));
                on(d, When::W4cConvokeYouCastConvokeSpell, vec![], vec![hit]);
            },
        ),
        // "Another": Kasla isn't on the battlefield as she becomes cast.
        "Kasla, the Broken Halo" => s(
            &["Convoke", "Whenever you cast another spell that has convoke, scry 2, then draw a card."],
            |d, _| {
                lane(d);
                d.mana_ext.convoke = true;
                on(d, When::W4cConvokeYouCastConvokeSpell, vec![], vec![Effect::Scry { n: 2 }, draw(1)]);
            },
        ),
        "Fallaji Wayfarer" => s(
            &[
                "Fallaji Wayfarer is all colors. This ability doesn't affect its color identity.",
                "Multicolored spells you cast have convoke.",
            ],
            |d, _| {
                lane(d);
                d.colors = [true; 5]; // (CR 604.3: everywhere)
                d.mana_ext.w4c_convoke.your_spells = Some(W4cConvokeSpells::Multicolored);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CONVOKE_SCRIPTED: &[&str] = &[
    "Flockchaser Phantom",
    "Wand of the Worldsoul",
    "Joyful Stormsculptor",
    "Kasla, the Broken Halo",
    "Fallaji Wayfarer",
];
