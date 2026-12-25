//! Cards push 5, lane O: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_o.rs.
#![allow(unused_imports)]

use std::sync::Arc;

use super::*;
use bolt_core::{W4cP2Gives, W4cP2Who};

/// Exalted as a granted trigger, as Merchant of Truth's (w4_c_p2).
fn exalted() -> Arc<W4cP2Gives> {
    W4cP2Gives::trigger(When::YouAttack, vec![], vec![Effect::Exalted])
}

/// Outlast, as Ainok Bond-Kin's (w3_l6).
fn outlast(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, true, vec![], vec![Effect::CountersSelf { n: 1 }]);
    d.activated[n].sorcery = true;
}

/// Impending N, as Overlord of the Mistmoors' (w3_d6).
fn impending(d: &mut CardDef, n: u8, cost: &str) {
    d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
        mana: ManaCost::parse(cost).expect("cost"),
        ..Default::default()
    });
    d.lp_pa.impending = n;
    let tick = Effect::LaneLpPa(bolt_core::LpPaEffect::RemoveTimeCounterSelf);
    let end = When::EndStep { your_turn_only: true };
    conditional(d, end, Condition::LpPaSourceHasTimeCounter, vec![], vec![tick]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rashel, Fist of Torm" => s(&["Auras you control have exalted."], |d, _| {
            d.mana_ext.w4c_p2.grant(W4cP2Who::yours("Aura"), exalted());
        }),
        // Saryth's tapped-creature scope, with hexproof.
        "The Wandering Rescuer" => s(&["Convoke", "Other tapped creatures you control have hexproof."], |d, _| {
            d.mana_ext.convoke = true;
            static_on(d, Scope::OtherYourTappedCreatures, false, Keywords::HEXPROOF);
        }),
        "Overlord of the Floodpits" => s(
            &[
                "Impending 4\u{2014}{1}{U}{U}",
                "Whenever this permanent enters or attacks, draw two cards, then discard a card.",
            ],
            |d, _| {
                impending(d, 4, "{1}{U}{U}");
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![draw(2), discard(1)]);
                }
            },
        ),
        "Ral's Reinforcements" => s(&["Create two 1/1 blue and red Elemental creature tokens."], |d, t| {
            let def = t.grown("elemental_1_1_blue_red");
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
        }),
        // As Archetype of Aggression, with first strike.
        "Archetype of Courage" => s(
            &[
                "Creatures you control have first strike.",
                "Creatures your opponents control lose first strike and can't have or gain first strike.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::FIRST_STRIKE);
                d.lp_pb.g9_opp_lose = Keywords::FIRST_STRIKE;
            },
        ),
        // Fatehold Charm's second mode.
        "Unsubstantiate" => s(&["Return target spell or creature to its owner's hand."], |d, _| {
            let spell_or_creature = Filter {
                players: false,
                planeswalkers: false,
                spells: true,
                ..Filter::ANY
            };
            spell(d, vec![spell_or_creature], vec![Effect::BounceSpellOrPermanent(0)]);
        }),
        "Glistener Elf" => s(&["Infect"], |d, _| d.infect = true),
        "Gilded Pinions" => s(
            &[
                "When this Equipment enters, create a Treasure token.",
                "Equipped creature has flying.",
                "Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                attached(d, false, 0, 0, Keywords::FLYING);
                equip(d, "{2}");
            },
        ),
        // Afterlife as Tithe Taker's.
        "Orzhov Enforcer" => s(&["Afterlife 1"], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 }]);
        }),
        "Knight of Dawn's Light" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "{1}{W}: This creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                d.lp_a.life_gain_plus_one = true;
                activated(d, "{1}{W}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Mer-Ek Nightblade" => s(
            &["Outlast {B}", "Each creature you control with a +1/+1 counter on it has deathtouch."],
            |d, _| {
                outlast(d, "{B}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::DEATHTOUCH);
            },
        ),
        // Advanced Reconstruction's level-2 trigger, always on.
        "Fuming Effigy" => s(
            &["Whenever one or more cards leave your graveyard, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::CardsLeaveYourGraveyard, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        // Omnath, Locus of the Roil's count, of Mountains (any permanent with the subtype).
        "Spawn of Thraxes" => s(
            &["When this creature enters, it deals damage to any target equal to the number of Mountains you control."],
            |d, _| {
                let hit = Effect::DamagePerYouControlSubtype { subtype: "Mountain", slot: 0 };
                on(d, When::Enters, vec![Filter::ANY], vec![hit]);
            },
        ),
        _ => None,
    }
}

pub const W5_O_SCRIPTED: &[&str] = &[
    "Rashel, Fist of Torm",
    "The Wandering Rescuer",
    "Overlord of the Floodpits",
    "Ral's Reinforcements",
    "Archetype of Courage",
    "Unsubstantiate",
    "Glistener Elf",
    "Gilded Pinions",
    "Orzhov Enforcer",
    "Knight of Dawn's Light",
    "Mer-Ek Nightblade",
    "Fuming Effigy",
    "Spawn of Thraxes",
];
