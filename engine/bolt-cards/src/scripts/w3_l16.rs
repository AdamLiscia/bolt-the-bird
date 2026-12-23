//! Cards push 3, lane L16: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l16.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Nissa, Sage Animist's basic-type search, a Swamp and not optional.
        "Plasmancer" => s(
            &["Dynastic Advisor — When this creature enters, search your library for a basic Swamp card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let swamp = SearchFor::LandTypes { types: [false, false, true, false, false], basic: true };
                on(d, When::Enters, vec![], vec![search(swamp, SearchTo::Hand)]);
            },
        ),
        // As Undead Augur's trigger, for Humans (Xathrid Necromancer is a Human itself).
        "Xathrid Necromancer" => s(
            &["Whenever this creature or another Human creature you control dies, create a tapped 2/2 black Zombie creature token."],
            |d, t| {
                let zombie = Effect::CreateTokensTapped { def: t.zombie, n: 1 };
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Human"), vec![], vec![zombie]);
            },
        ),
        // Grasp of Fate's per-opponent slots (one per opponent, each optional), with the threaten.
        "Mass Mutiny" => s(
            &["For each opponent, gain control of up to one target creature that player controls until end of turn. Untap those creatures. They gain haste until end of turn."],
            |d, _| {
                let targets = per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo);
                let mut effects = per_slot(OPP_CREATURE, Effect::GainControlUntilEot);
                effects.extend(per_slot(OPP_CREATURE, Effect::UntapTarget));
                effects.extend(per_slot(OPP_CREATURE, |k| Effect::Grant { slot: k, keywords: Keywords::HASTE }));
                d.spell = Some(up_to(targets, effects));
            },
        ),
        // Inspired Tinkering's impulse (two cards), with Call the Skybreaker's retrace.
        "Embrace the Unknown" => s(
            &["Exile the top two cards of your library. Until the end of your next turn, you may play those cards.", "Retrace"],
            |d, _| {
                spell(d, vec![], vec![Effect::ExileTopToPlayAll(2)]);
                d.mana_ext.retrace = true;
            },
        ),
        _ => None,
    }
}

pub const W3_L16_SCRIPTED: &[&str] = &[
    "Plasmancer",
    "Xathrid Necromancer",
    "Mass Mutiny",
    "Embrace the Unknown",
];
