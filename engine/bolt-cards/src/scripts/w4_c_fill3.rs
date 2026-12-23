//! Cards push 4, core lane fill3 (bolt-core/src/game/w4c_fill3.rs): Ashling, the Limitless,
//! Conspicuous Snoop, Havengul Lich.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_fill3.rs.

use super::*;
use bolt_core::{
    W3cECards, W3cEFrom, W3cEWay, W4cBorrow, W4cBorrowCard, W4cBorrowFrom, W4cFill3Effect as E,
    W4cFill3When as On,
};

/// "Elemental permanent spells you cast from your hand gain evoke {4} as you cast them."
fn ashlings_evoke() -> W3cEWay {
    W3cEWay {
        from: W3cEFrom::W4cFill3HandEvoke,
        cards: W3cECards::W4cFill3ElementalPermanentSpell,
        mana: ManaCost::parse("{4}"),
        alternative: true,
        ..W3cEWay::NONE
    }
}

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines: &'static [&'static str], build: fn(&mut CardDef, &Tokens)| Some(Script { lines, build });
    match name {
        "Ashling, the Limitless" => s(
            &[
                "Elemental permanent spells you cast from your hand gain evoke {4} as you cast them.",
                "Whenever you sacrifice a nontoken Elemental, create a token that's a copy of it. The token gains haste until end of turn. At the beginning of your next end step, sacrifice it unless you pay {W}{U}{B}{R}{G}.",
            ],
            |d, _| {
                d.zones.w3c_e.ways.push(ashlings_evoke());
                on(
                    d,
                    When::W4cFill3(On::YouSacrificeNontokenElemental),
                    vec![],
                    vec![Effect::LaneW4cFill3(E::AshlingsCopy)],
                );
            },
        ),
        "Conspicuous Snoop" => s(
            &[
                "Play with the top card of your library revealed.",
                "You may cast Goblin spells from the top of your library.",
                "As long as the top card of your library is a Goblin card, this creature has all activated abilities of that card.",
            ],
            |d, _| {
                d.top_spells_subtype = Some("Goblin");
                let top = W4cBorrow::this(W4cBorrowFrom::LibraryTop(W4cBorrowCard::Subtype("Goblin")));
                d.mana_ext.w4c_borrow.borrows.push(top);
            },
        ),
        "Havengul Lich" => s(
            &["{1}: You may cast target creature card in a graveyard this turn. When you cast it this turn, this creature gains all activated abilities of that card until end of turn."],
            |d, _| {
                d.mana_ext.w4c_borrow.effects = true;
                let card = graveyard_cards(true, Controller::Any);
                activated(d, "{1}", false, vec![card], vec![Effect::LaneW4cFill3(E::MayCastThenGain)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL3_SCRIPTED: &[&str] = &["Ashling, the Limitless", "Conspicuous Snoop", "Havengul Lich"];
