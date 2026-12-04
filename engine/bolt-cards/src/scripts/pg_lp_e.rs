//! Mac lane E: Light-Paws, Emperor's Voice (NL 160), the cards that need three engine-wide rules:
//! damage redirection (Pariah, Saving Grace), combat damage by toughness (Solid Footing) and
//! protection that doesn't remove its own Aura (Cho-Manno's Blessing, Flickering Ward, Ward of
//! Lights, Benevolent Blessing). Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_e.rs.
//! Engine pieces: bolt-core/src/game/lp_e.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpEEffect, ProtectionSpares};

/// "Enchant creature", "As this Aura enters, choose a color.", and "Enchanted creature has
/// protection from the chosen color." with what that doesn't remove.
fn chosen_color_ward(d: &mut CardDef, spares: ProtectionSpares) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    d.choose_color = true;
    d.zones.enchanted_protection_from_chosen_color = Some(spares);
}

const WARD_LINES: [&str; 3] = [
    "Enchant creature",
    "As this Aura enters, choose a color.",
    "Enchanted creature has protection from the chosen color. This effect doesn't remove this Aura.",
];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Pariah" => s(
            &["Enchant creature", "All damage that would be dealt to you is dealt to enchanted creature instead."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.zones.damage_to_you_to_enchanted = true;
            },
        ),
        "Saving Grace" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, all damage that would be dealt this turn to you and permanents you control is dealt to enchanted creature instead.",
                "Enchanted creature gets +0/+3.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::LaneLpE(LpEEffect::RedirectToEnchantedThisTurn)]);
                attached(d, false, 0, 3, Keywords::NONE);
            },
        ),
        "Solid Footing" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1.",
                "As long as enchanted creature has vigilance, it assigns combat damage equal to its toughness rather than its power.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.zones.vigilant_enchanted_assigns_by_toughness = true;
            },
        ),
        "Cho-Manno's Blessing" => s(&WARD_LINES, |d, _| chosen_color_ward(d, ProtectionSpares::ThisAura)),
        "Flickering Ward" => s(
            &[WARD_LINES[0], WARD_LINES[1], WARD_LINES[2], "{W}: Return this Aura to its owner's hand."],
            |d, _| {
                chosen_color_ward(d, ProtectionSpares::ThisAura);
                activated(d, "{W}", false, vec![], vec![Effect::BounceSelf]);
            },
        ),
        "Ward of Lights" => s(
            &[
                "You may cast this spell as though it had flash. If you cast it any time a sorcery couldn't have been cast, the controller of the permanent it becomes sacrifices it at the beginning of the next cleanup step.",
                WARD_LINES[0],
                WARD_LINES[1],
                WARD_LINES[2],
            ],
            |d, _| {
                chosen_color_ward(d, ProtectionSpares::ThisAura);
                d.keywords = d.keywords.with(Keywords::FLASH);
                // As Necromancy: sacrificed at the beginning of the next end step rather than the
                // cleanup step (the same game 1v1 unless an end-step trigger needs it).
                d.flash_cast_sacrificed = true;
            },
        ),
        "Benevolent Blessing" => s(
            &[
                "Enchant creature",
                "As this Aura enters, choose a color.",
                "Enchanted creature has protection from the chosen color. This effect doesn't remove Auras and Equipment you control that are already attached to it.",
            ],
            |d, _| chosen_color_ward(d, ProtectionSpares::YoursAlreadyAttached),
        ),
        _ => None,
    }
}

pub const PG_LP_E_SCRIPTED: &[&str] = &[
    "Benevolent Blessing",
    "Cho-Manno's Blessing",
    "Flickering Ward",
    "Pariah",
    "Saving Grace",
    "Solid Footing",
    "Ward of Lights",
];
