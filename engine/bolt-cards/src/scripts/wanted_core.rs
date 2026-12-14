//! 12-14 wanted batch, core group (f3): cards that needed new bolt-core pieces. Muldrotha's two:
//! Oko, Thief of Crowns (`LpPaEffect::BecomeCreatureForm`, `TypeChange::creature_form`) and
//! Pernicious Deed (`LpPaEffect::DestroyEachMvAtMostX`). Tests: tests/wanted_core.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

/// "target artifact or creature": anyone's.
const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

const GREEN: [bool; 5] = [false, false, false, false, true];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Oko, Thief of Crowns" => s(
            &[
                "+2: Create a Food token.",
                "+1: Target artifact or creature loses all abilities and becomes a green Elk creature with base power and toughness 3/3.",
                "\u{2212}5: Exchange control of target artifact or creature you control and target creature an opponent controls with power 3 or less.",
            ],
            |d, t| {
                loyalty(d, 2, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]));
                let elk = LpPaEffect::BecomeCreatureForm { slot: 0, subtype: "Elk", pt: (3, 3), colors: GREEN };
                loyalty(d, 1, Ability::new(vec![ARTIFACT_OR_CREATURE], vec![Effect::LaneLpPa(elk)]));
                // CR 701.12b: neither changes unless both are still legal (LpPaEffect::ExchangeControl).
                let yours = ARTIFACT_OR_CREATURE.controlled_by(Controller::You);
                let theirs = Filter { creature_max_power: Some(3), ..CREATURE.controlled_by(Controller::Opponent) };
                loyalty(d, -5, Ability::new(vec![yours, theirs], vec![Effect::LaneLpPa(LpPaEffect::ExchangeControl(0, 1))]));
            },
        ),
        "Pernicious Deed" => s(
            &["{X}, Sacrifice this enchantment: Destroy each artifact, creature, and enchantment with mana value X or less."],
            |d, _| {
                let deed = LpPaEffect::DestroyEachMvAtMostX { nonland: false };
                let n = activated(d, "{X}", false, vec![], vec![Effect::LaneLpPa(deed)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const WANTED_CORE_SCRIPTED: &[&str] = &["Oko, Thief of Crowns", "Pernicious Deed"];
