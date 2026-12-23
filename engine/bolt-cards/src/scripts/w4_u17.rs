//! Cards push 4, lane U17: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u17.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPdSlot, T8Effect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // A Saga creature, as Summon: Ixion. Chapter III's reflexive trigger as The Ancient One's.
        "Summon: Kujata" => s(
            &[
                "I — Lightning — This creature deals 3 damage to each of up to two target creatures.",
                "II — Ice — Up to three target creatures can't block this turn.",
                "III — Fire — Discard a card, then draw two cards. When you discard a card this way, this creature deals damage equal to that card's mana value to each opponent.",
            ],
            |d, _| {
                let hits = (0..2).map(|k| damage(3, Recipient::Target(k))).collect();
                chapter(d, 1, up_to(vec![CREATURE; 2], hits));
                let frozen = (0..3).map(|slot| Effect::Grant { slot, keywords: Keywords::CANT_BLOCK }).collect();
                chapter(d, 2, up_to(vec![CREATURE; 3], frozen));
                let burn = d.triggers.len() + 1;
                let fire = vec![
                    Effect::LaneT8(T8Effect::DiscardOneRemembered),
                    Effect::LaneT8(T8Effect::ReflexiveWithDiscardedManaValue(burn)),
                    draw(2),
                ];
                chapter(d, 3, Ability::new(vec![], fire));
                on(d, When::Never, vec![], vec![Effect::DamageEachOpponentAmount]); // trigger `burn`
            },
        ),
        "Imperial Recovery Unit" => s(
            &[
                "Whenever this Vehicle attacks, return target creature or Vehicle card with mana value 2 or less from your graveyard to your hand.",
                "Crew 2",
            ],
            |d, _| {
                let card = Filter {
                    grpc_creature_or_vehicle: true,
                    max_mana_value: Some(2),
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::Attacks, vec![card], vec![Effect::Bounce(0)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // The Balrog of Moria's per-opponent slots, each with Swords to Plowshares' effect.
        "Luminate Primordial" => s(
            &["When this creature enters, for each opponent, exile up to one target creature that player controls and that player gains life equal to its power."],
            |d, _| {
                let targets = per_player(OPP_CREATURE, LpPdSlot::EachUpTo);
                let ability = up_to(targets, per_slot(OPP_CREATURE, Effect::ExileControllerGainsPower));
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        // As Treachery's untap: the player picks each land, among their own (accepted cap).
        "Great Whale" => s(&["When this creature enters, untap up to seven lands."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::UntapLandsUpToChosen(7)]);
        }),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/w4_u17.rs`).
pub const W4_U17_SCRIPTED: &[&str] = &[
    "Summon: Kujata",
    "Imperial Recovery Unit",
    "Luminate Primordial",
    "Great Whale",
];
