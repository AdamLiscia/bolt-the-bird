//! NL Commander precons, lane RC: the commanders of precons the live engine can't play because the
//! commander is unsupported (round 9 list), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pre_rc.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Emmara, Soul of the Accord" => s(
            &["Whenever Emmara becomes tapped, create a 1/1 white Soldier creature token with lifelink."],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier_lifelink, n: 1 };
                on(d, When::BecomesTapped, vec![], vec![soldier]);
            },
        ),
        // One trigger per attacking creature, as Search the Premises.
        "Isperia, Supreme Judge" => s(
            &["Whenever a creature attacks you or a planeswalker you control, you may draw a card."],
            |d, _| may(d, When::LpNCreatureAttacksYou, vec![], vec![draw(1)]),
        ),
        "Temmet, Naktamun's Will" => s(
            &[
                "Whenever you attack, draw a card, then discard a card.",
                "Whenever you draw a card, Zombies you control get +1/+1 until end of turn.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![draw(1), Effect::Discard { who: Who::You, n: 1 }]);
                let pump = Effect::PumpYourSubtypeEot { sub: "Zombie", power: 1, toughness: 1 };
                on(d, When::YouDraw, vec![], vec![pump]);
            },
        ),
        // The victim's power is the item's amount, as Altar of Dementia.
        "Ghoulcaller Gisa" => s(
            &["{B}, {T}, Sacrifice another creature: Create X 2/2 black Zombie creature tokens, where X is the sacrificed creature's power."],
            |d, t| {
                let n = activated(d, "{B}", true, vec![], vec![Effect::CreateTokensAmount { def: t.zombie }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        _ => None,
    }
}

pub const PRE_RC_SCRIPTED: &[&str] = &[
    "Emmara, Soul of the Accord",
    "Isperia, Supreme Judge",
    "Temmet, Naktamun's Will",
    "Ghoulcaller Gisa",
];
