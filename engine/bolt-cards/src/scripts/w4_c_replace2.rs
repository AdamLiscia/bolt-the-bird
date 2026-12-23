//! Cards push 4, engine lane replace2. Engine piece: bolt-core/src/game/w4c_replace2.rs. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_replace2.rs.

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Its second ability as Lithoform Engine's.
        "Twinning Staff" => s(
            &[
                "If you would copy a spell one or more times, instead copy it that many times plus an additional time. You may choose new targets for the additional copy.",
                "{7}, {T}: Copy target instant or sorcery spell you control. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.spell_copies_plus_one = true;
                let spell = Filter { spell_instant_or_sorcery: true, controller: Controller::You, ..SPELL };
                let copy = Effect::CopyTargetSpellYouControl { slot: 0, permanent: false };
                activated(d, "{7}", true, vec![spell], vec![copy]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_REPLACE2_SCRIPTED: &[&str] = &["Twinning Staff"];
