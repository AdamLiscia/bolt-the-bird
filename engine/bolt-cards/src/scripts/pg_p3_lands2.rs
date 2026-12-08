//! Part 3, Mac lane PA: small mana families (Talismans, scry lands, snarls, karoos). Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_lands2.rs. Pure scripts: no engine changes.

use super::*;

fn dual(d: &mut CardDef, a: Color, b: Color) {
    d.mana = Some(ManaSource::of(&[a, b]));
}

/// "This land enters tapped." / "When this land enters, scry 1." (the temples)
fn temple(d: &mut CardDef, colors: &[Color]) {
    d.enters_tapped = true;
    on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
    d.mana = Some(ManaSource::of(colors));
}

/// "As this land enters, you may reveal a [subtype] card from your hand. If you don't, this land
/// enters tapped." (the snarls and the Lorwyn tribal lands)
fn reveal_or_tapped(d: &mut CardDef, a: &'static str, b: &'static str) {
    d.enters_tapped_unless_reveal = Some([a, b]);
}

/// "This land enters tapped." / "When this land enters, return a land you control to its owner's
/// hand." (the karoos)
fn karoo(d: &mut CardDef) {
    d.enters_tapped = true;
    on(d, When::Enters, vec![], vec![Effect::ReturnLandYouControl]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Talismans ----
        "Talisman of Creativity" => s(&["{T}: Add {C}.", "{T}: Add {U} or {R}. This artifact deals 1 damage to you."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::Blue, Color::Red]) });
            d.pain_colored = true;
        }),
        // ---- Scry lands (temples) ----
        "Temple of Deceit" => s(&["This land enters tapped.", "When this land enters, scry 1.", "{T}: Add {U} or {B}."], |d, _| {
            temple(d, &[Color::Blue, Color::Black])
        }),
        "Temple of Malice" => s(&["This land enters tapped.", "When this land enters, scry 1.", "{T}: Add {B} or {R}."], |d, _| {
            temple(d, &[Color::Black, Color::Red])
        }),
        "New Benalia" => s(&["This land enters tapped.", "When this land enters, scry 1.", "{T}: Add {W}."], |d, _| {
            temple(d, &[Color::White])
        }),
        // ---- Snarl lands (and the Lorwyn reveal lands) ----
        "Frostboil Snarl" => s(
            &[
                "As this land enters, you may reveal an Island or Mountain card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {U} or {R}.",
            ],
            |d, _| {
                reveal_or_tapped(d, "Island", "Mountain");
                dual(d, Color::Blue, Color::Red);
            },
        ),
        "Flamekin Village" => s(
            &[
                "As this land enters, you may reveal an Elemental card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {R}.",
                "{R}, {T}: Target creature gains haste until end of turn.",
            ],
            |d, _| {
                reveal_or_tapped(d, "Elemental", "Elemental");
                d.mana = Some(ManaSource::of(&[Color::Red]));
                activated(d, "{R}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            },
        ),
        "Secluded Glen" => s(
            &[
                "As this land enters, you may reveal a Faerie card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {U} or {B}.",
            ],
            |d, _| {
                reveal_or_tapped(d, "Faerie", "Faerie");
                dual(d, Color::Blue, Color::Black);
            },
        ),
        "Ancient Amphitheater" => s(
            &[
                "As this land enters, you may reveal a Giant card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {R} or {W}.",
            ],
            |d, _| {
                reveal_or_tapped(d, "Giant", "Giant");
                dual(d, Color::Red, Color::White);
            },
        ),
        "Gilt-Leaf Palace" => s(
            &[
                "As this land enters, you may reveal an Elf card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {B} or {G}.",
            ],
            |d, _| {
                reveal_or_tapped(d, "Elf", "Elf");
                dual(d, Color::Black, Color::Green);
            },
        ),
        "Auntie's Hovel" => s(
            &[
                "As this land enters, you may reveal a Goblin card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {B} or {R}.",
            ],
            |d, _| {
                reveal_or_tapped(d, "Goblin", "Goblin");
                dual(d, Color::Black, Color::Red);
            },
        ),
        "Wanderwine Hub" => s(
            &[
                "As this land enters, you may reveal a Merfolk card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {W} or {U}.",
            ],
            |d, _| {
                reveal_or_tapped(d, "Merfolk", "Merfolk");
                dual(d, Color::White, Color::Blue);
            },
        ),
        // ---- Bounce lands (karoos) ----
        "Azorius Chancery" => s(
            &["This land enters tapped.", "When this land enters, return a land you control to its owner's hand.", "{T}: Add {W}{U}."],
            |d, _| {
                karoo(d);
                d.paid_mana = Some((ManaCost::default(), [ManaSource::of(&[Color::White]), ManaSource::of(&[Color::Blue])]));
            },
        ),
        "Selesnya Sanctuary" => s(
            &["This land enters tapped.", "When this land enters, return a land you control to its owner's hand.", "{T}: Add {G}{W}."],
            |d, _| {
                karoo(d);
                d.paid_mana = Some((ManaCost::default(), [ManaSource::of(&[Color::Green]), ManaSource::of(&[Color::White])]));
            },
        ),
        "Guildless Commons" => s(
            &["This land enters tapped.", "When this land enters, return a land you control to its owner's hand.", "{T}: Add {C}{C}."],
            |d, _| {
                karoo(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 2;
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_lands2.rs`).
pub const PG_P3_LANDS2_SCRIPTED: &[&str] = &[
    "Talisman of Creativity",
    "Temple of Deceit",
    "Temple of Malice",
    "New Benalia",
    // Snarls (parked: Primal Beyond, "any color, only for an Elemental spell or ability" next to an
    // unrestricted {C}; Temple of the Dragon Queen, a chosen color and "unless you control a Dragon")
    "Frostboil Snarl",
    "Flamekin Village",
    "Secluded Glen",
    "Ancient Amphitheater",
    "Gilt-Leaf Palace",
    "Auntie's Hovel",
    "Wanderwine Hub",
    "Azorius Chancery",
    "Selesnya Sanctuary",
    "Guildless Commons",
];
