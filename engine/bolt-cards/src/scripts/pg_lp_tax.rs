//! Playgroup decks, Mac lane TAX: attack and block taxes. Norn's Annex completes Faerie Tribal
//! (NL 103), Archangel of Tithes completes Angels (NL 101). Card text: assets/CMD_oracle.json.
//! Tests: tests/pg_lp_tax.rs. Engine pieces: bolt-core/src/game/lp_tax.rs (`CardDef::lp_tax`).

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Its first line is reminder text ("{W/P} can be paid with either {W} or 2 life."), which
        // isn't rules text; the attacking player chooses {W} or 2 life per pip (game/lp_tax.rs).
        "Norn's Annex" => s(
            &["Creatures can't attack you or planeswalkers you control unless their controller pays {W/P} for each of those creatures."],
            |d, _| d.lp_tax.attack_tax_phyrexian_white = 1,
        ),
        "Archangel of Tithes" => s(
            &[
                "As long as this creature is untapped, creatures can't attack you or planeswalkers you control unless their controller pays {1} for each of those creatures.",
                "As long as this creature is attacking, creatures can't block unless their controller pays {1} for each of those creatures.",
            ],
            |d, _| {
                d.lp_tax.attack_tax_while_untapped = 1;
                d.lp_tax.block_tax_while_attacking = 1;
            },
        ),
        _ => None,
    }
}

pub const PG_LP_TAX_SCRIPTED: &[&str] = &["Archangel of Tithes", "Norn's Annex"];
