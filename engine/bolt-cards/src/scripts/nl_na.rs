//! NL league decks, lane NA: missing cards of near-playable Nerd Leagues Commander decks,
//! card-only (no engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/nl_na.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, Suppression};

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Owlbear" => s(&["Keen Senses — When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Gigantic Big Bear" => s(&["This spell can't be countered."], |d, _| d.uncounterable = true),
        "Steady Progress" => s(&["Proliferate.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Proliferate, draw(1)]);
        }),
        "Atomize" => s(&["Destroy target nonland permanent. Proliferate."], |d, _| {
            spell(d, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0), Effect::Proliferate]);
        }),
        // As Ram Through's bite (pg_grow_r3_pd), without its trample rider.
        "Quarrel" => s(
            &["Target creature you control deals damage equal to its power to target creature an opponent controls."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        "Sandstone Oracle" => s(
            &["When this creature enters, choose an opponent. If that player has more cards in hand than you, draw cards equal to the difference."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::LaneLpPa(LpPaEffect::DrawUpToOpponentsHand)]),
        ),
        "Skyknight Vanguard" => s(
            &["Whenever this creature attacks, create a 1/1 white Soldier creature token that's tapped and attacking."],
            |d, t| on(d, When::Attacks, vec![], vec![Effect::CreateTokensTappedAndAttacking { def: t.soldier, n: 1 }]),
        ),
        // As Sheltering Landscape (pg_d1), with {1} in the cost.
        "Jund Panorama" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}, Sacrifice this land: Search your library for a basic Swamp, Mountain, or Forest card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: land_types(&["Swamp", "Mountain", "Forest"]), basic: true };
                let n = activated(d, "{1}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The discard cost as Yawgmoth's (`discard_cost`, activated with `ActivateWith`).
        "Greenseeker" => s(
            &["{G}, {T}, Discard a card: Search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let n = activated(d, "{G}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].discard_cost = true;
            },
        ),
        // "That player" is the damaged one (`Who::DefendingPlayer` in a combat damage trigger).
        "Demon of Loathing" => s(
            &["Whenever this creature deals combat damage to a player, that player sacrifices a creature of their choice."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::SacrificeCreatures { who: Who::DefendingPlayer, n: 1 }]);
            },
        ),
        // Keywords only (trample, hexproof).
        "Copper Host Crusher" => s(&[], |_, _| {}),
        // As Torpor Orb.
        "Tocatli Honor Guard" => s(&["Creatures entering don't cause abilities to trigger."], |d, _| {
            d.suppresses_triggers = Some(Suppression::CreaturesEntering);
        }),
        // As Berserkers' Onslaught.
        "Blade Historian" => s(&["Attacking creatures you control have double strike."], |d, _| {
            static_on(d, Scope::YourAttackingCreatures, false, Keywords::DOUBLE_STRIKE)
        }),
        "Friendly Teddy" => s(&["When this creature dies, each player draws a card."], |d, _| {
            on(d, When::Dies, vec![], vec![draw(1), Effect::Draw { who: Who::EachOpponent, n: 1 }]);
        }),
        "Long-Bodied Grey Dog" => s(&["When this creature enters, create a tapped Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateTokensTapped { def: t.treasure, n: 1 }]);
        }),
        _ => None,
    }
}

pub const NL_NA_SCRIPTED: &[&str] = &[
    "Owlbear",
    "Gigantic Big Bear",
    "Steady Progress",
    "Atomize",
    "Quarrel",
];
