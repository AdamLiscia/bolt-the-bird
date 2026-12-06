//! Playgroup decks, Mac lane DK (engine-wide): disturb, for Katilda, Dawnhart Martyr (Sythis, NL
//! 2293), and granted foretell, for Dream Devourer (Prosper, NL 2346).
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_dk.rs.
//! Engine pieces: bolt-core/src/game/lp_dk.rs.
#![allow(unused_imports)]

use super::*;

/// "[This]'s power and toughness are each equal to the number of permanents you control that are
/// Spirits and/or enchantments." (a characteristic-defining ability on a 0/0, CR 604.3), or an
/// Aura's "+X/+X" with the same X.
fn spirits_or_enchantments(d: &mut CardDef, scope: Scope, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (1, 1, Some(Scale::LpDkSpiritsOrEnchantmentsYouControl));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Katilda, Dawnhart Martyr // Katilda's Rising Dawn" => s(
            &[
                "Flying, lifelink, protection from Vampires",
                "Katilda's power and toughness are each equal to the number of permanents you control that are Spirits and/or enchantments.",
                "Disturb {3}{W}{W}",
                "Back: Enchant creature",
                "Back: Enchanted creature has flying, lifelink, and protection from Vampires, and it gets +X/+X, where X is the number of permanents you control that are Spirits and/or enchantments.",
                "Back: If Katilda's Rising Dawn would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::LIFELINK);
                d.protection_from_subtype = Some("Vampire");
                spirits_or_enchantments(d, Scope::This, Keywords::NONE);
                // Disturb (CR 702.146a): cast from the graveyard transformed for this cost.
                d.lp_dk.disturb = ManaCost::parse("{3}{W}{W}");
                let b = d.back.as_mut().expect("Katilda's Rising Dawn");
                b.aura = true; // Enchant creature (CR 303.4a)
                b.spell = Some(Ability::new(vec![CREATURE], vec![]));
                spirits_or_enchantments(b, Scope::Attached, Keywords::FLYING.with(Keywords::LIFELINK));
                b.lp_dk.grants_protection_from_subtype = Some("Vampire");
                b.lp_dk.exile_instead_of_graveyard = true;
            },
        ),
        "Dream Devourer" => s(
            &[
                "Each nonland card in your hand without foretell has foretell. Its foretell cost is equal to its mana cost reduced by {2}.",
                "Whenever you foretell a card, this creature gets +2/+0 until end of turn.",
            ],
            |d, _| {
                d.lp_dk.grants_foretell = true;
                on(d, When::LpDkYouForetell, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_DK_SCRIPTED: &[&str] = &[
    "Katilda, Dawnhart Martyr // Katilda's Rising Dawn",
    "Dream Devourer",
];
