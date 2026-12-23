//! Push 4 core piece names: Psychic Paper (bolt-core/src/game/w4c_names.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_names.rs.

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Ward as Winged Boots; unblockable as Whispersilk Cloak.
        "Psychic Paper" => s(
            &[
                "As this Equipment becomes attached to a creature, choose a creature card name and a creature type.",
                "Equipped creature has ward {1}, it can't be blocked, and its name and creature type are the last chosen name and creature type.",
                "Equip {2}",
            ],
            |d, _| {
                d.zones.w4c_names = bolt_core::game::w4c_names::W4cNames::Chosen;
                attached(d, false, 0, 0, Keywords::UNBLOCKABLE);
                d.enchanted_ward = ManaCost::parse("{1}");
                equip(d, "{2}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_NAMES_SCRIPTED: &[&str] = &["Psychic Paper"];
