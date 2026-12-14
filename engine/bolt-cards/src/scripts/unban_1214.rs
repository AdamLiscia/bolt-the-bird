//! 12-14 unbans (f3): Griselbrand and Sylvan Primordial into the CMD pool (Commander unbanned both).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/unban_1214.rs. Engine piece:
//! `LpPaEffect::SearchTappedPerSlotsDestroyed` (game/lp_pa.rs).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

/// "target permanent": any permanent, lands included.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Flying and lifelink come from the oracle's keywords (as Vona's lifelink).
        "Griselbrand" => s(&["Pay 7 life: Draw seven cards."], |d, _| {
            let n = activated(d, "", false, vec![], vec![draw(7)]);
            d.activated[n].life = 7;
        }),
        "Sylvan Primordial" => s(
            &["When this creature enters, for each opponent, destroy target noncreature permanent that player controls. Search your library for up to X Forest cards, where X is the number of permanents destroyed this way, put those cards onto the battlefield tapped, then shuffle."],
            |d, _| {
                // One target per opponent who has one (lane PD's per-player slots; the player picks
                // each), as Blatant Thievery. Then one search for up to X Forests.
                let f = Filter { noncreature: true, controller: Controller::Opponent, ..PERMANENT };
                let targets = per_player(f, bolt_core::LpPdSlot::Each);
                let slots = targets.len() as u8;
                let mut effects = per_slot(f, Effect::Destroy);
                effects.push(Effect::LaneLpPa(LpPaEffect::SearchTappedPerSlotsDestroyed {
                    slots,
                    what: SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false },
                }));
                let mut ability = Ability::new(targets, effects);
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        _ => None,
    }
}

pub const UNBAN_1214_SCRIPTED: &[&str] = &["Griselbrand", "Sylvan Primordial"];
