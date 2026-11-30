//! Playgroup decks: the merger's own cards, scripted with the core hooks they need (attack legality, ...).
//! Conventions: docs/lane-brief.md. Card text: assets/PG_oracle.json (in the CMD pool). Tests: tests/pg_m.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Myrkul's attack restrictions (the merger's hooks in attack_candidates and the Attack action).
        "Ghostly Prison" | "Propaganda" => s(
            &["Creatures can't attack you unless their controller pays {2} for each creature they control that's attacking you."],
            |d, _| {
                d.attack_tax = 2;
                d.attack_tax_player_only = true; // not "or planeswalkers you control"
            },
        ),
        "Sphere of Safety" => s(
            &["Creatures can't attack you or planeswalkers you control unless their controller pays {X} for each of those creatures, where X is the number of enchantments you control."],
            |d, _| d.attack_tax_per_enchantment = true,
        ),
        "Promise of Loyalty" => s(
            &["Each player puts a vow counter on a creature they control and sacrifices the rest. Each of those creatures can't attack you or planeswalkers you control for as long as it has a vow counter on it."],
            |d, _| spell(d, vec![], vec![Effect::EachVowsOneSacrificesRest]),
        ),
        // Zhulodok's deck (Adam's pick, 2026-11-30).
        "Deep Space 9" => s(
            &[
                "When Deep Space 9 enters and at the beginning of your upkeep, exile the top four cards of your library. Put all permanent cards exiled this way onto the battlefield.",
                "Station",
                "9+ | Creatures you control get +3/+3.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ExileTopPutAllPermanents(4)]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ExileTopPutAllPermanents(4)]);
                // Station: tap another creature you control (named as the ability is activated), its
                // power in charge counters, only as a sorcery (Hearthhull's). Never a creature.
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 3;
                st.toughness = 3;
                st.condition = Some(StaticCondition::KindCountersAtLeast(9));
            },
        ),
        // Chulane's deck (lane S, 2026-11-30).
        "Prime Speaker Zegana" => s(
            &[
                "Prime Speaker Zegana enters with X +1/+1 counters on it, where X is the greatest power among other creatures you control.",
                "When Prime Speaker Zegana enters, draw cards equal to its power.",
            ],
            |d, _| {
                d.zones.enters_with_greatest_other_power_counters = true;
                on(d, When::Enters, vec![], vec![Effect::DrawSourcePower]);
            },
        ),
        "Progenitor Mimic" => s(
            &["You may have this creature enter as a copy of any creature on the battlefield, except it has \"At the beginning of your upkeep, if this creature isn't a token, create a token that's a copy of this creature.\""],
            |d, _| {
                d.enter_as_copy = true;
                d.zones.copy_adds_upkeep_token_copy = true;
            },
        ),
        _ => None,
    }
}

pub const PG_M_SCRIPTED: &[&str] = &[
    "Ghostly Prison",
    "Propaganda",
    "Sphere of Safety",
    "Promise of Loyalty",
    "Deep Space 9",
    "Prime Speaker Zegana",
    "Progenitor Mimic",
];
