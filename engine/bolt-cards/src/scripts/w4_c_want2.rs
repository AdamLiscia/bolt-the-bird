//! Cards push 4, core lane want2: planeswalkers and their friends (game/w4c_want2.rs in bolt-core).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want2.rs.

use bolt_core::{EmblemKind, W4cWant2Effect, W4cWant2When};

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ajani Resolute" => s(
            &[
                "Whenever you gain life, put a loyalty counter on Ajani.",
                "0: You gain 1 life.",
                "−4: Create a 2/2 white Cat Soldier creature token named Ajani's Pridemate with \"Whenever you gain life, put a +1/+1 counter on this token.\"",
                "−10: You get an emblem with \"Creatures you control get +2/+2.\"",
            ],
            |d, t| {
                on(d, When::YouGainLife, vec![], vec![Effect::LoyaltySelf(1)]);
                loyalty(d, 0, Ability::new(vec![], vec![Effect::GainLife { who: Who::You, amount: 1 }]));
                let cat = Effect::CreateToken { who: Who::You, def: t.ajanis_pridemate, n: 1 };
                loyalty(d, -4, Ability::new(vec![], vec![cat]));
                let emblem = Effect::Emblem(EmblemKind::W4cWant2YourCreaturesGet(2));
                loyalty(d, -10, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Ajani Unrelenting" => s(
            &[
                "Whenever you activate a loyalty ability, create a 2/2 colorless Wizard Soldier creature token named Cadet.",
                "+1: Creatures you control get +1/+0 and gain haste until end of turn.",
                "−2: Discard your hand, then draw a card for each creature you control.",
                "−3: Ajani deals 4 damage to each creature except for tokens you control.",
            ],
            |d, t| {
                let cadet = Effect::CreateToken { who: Who::You, def: t.grown("cadet"), n: 1 };
                on(d, When::W4cWant2(W4cWant2When::YouActivateLoyalty), vec![], vec![cadet]);
                let pump = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 0 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE },
                ];
                loyalty(d, 1, Ability::new(vec![], pump));
                let cards = vec![Effect::YouDiscardHand, Effect::DrawPerCreatureYouControl];
                loyalty(d, -2, Ability::new(vec![], cards));
                let hit = Effect::LaneW4cWant2(W4cWant2Effect::DamageEachCreatureExceptYourTokens(4));
                loyalty(d, -3, Ability::new(vec![], vec![hit]));
            },
        ),
        "Liliana the Faultless" => s(
            &[
                "Whenever another creature or planeswalker you control enters, you gain 1 life.",
                "{1}, {T}, Discard a card: Another target creature or planeswalker you control gains hexproof until end of turn.",
            ],
            |d, _| {
                let when = When::W4cWant2(W4cWant2When::AnotherCreatureOrPlaneswalkerYouControlEnters);
                on(d, when, vec![], vec![Effect::GainLife { who: Who::You, amount: 1 }]);
                let other = Filter { other: true, controller: Controller::You, ..CREATURE_OR_PLANESWALKER };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF };
                let n = activated(d, "{1}", true, vec![other], vec![grant]);
                d.activated[n].discard_cost = true;
            },
        ),
        "Tomik, Orzhov Lawmage" => s(
            &[
                "Flying",
                "Planeswalkers you control have \"No more than one creature can attack this planeswalker each combat.\"",
                "{T}: Target creature with a +1/+1 counter on it gains flying until end of turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_want2.one_attacker_per_walker = true;
                let with_counter = Filter { plus_counter: true, ..CREATURE };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                activated(d, "", true, vec![with_counter], vec![grant]);
            },
        ),
        "Gideon, Ally of Zendikar" => s(
            &[
                "+1: Until end of turn, Gideon becomes a 5/5 Human Soldier Ally creature with indestructible that's still a planeswalker. Prevent all damage that would be dealt to him this turn.",
                "0: Create a 2/2 white Knight Ally creature token.",
                "−4: You get an emblem with \"Creatures you control get +1/+1.\"",
            ],
            |d, t| {
                let soldier = Effect::BecomeCreatureUntilEotWith {
                    power: 5,
                    toughness: 5,
                    subtypes: &["Human", "Soldier", "Ally"],
                    keywords: Keywords::INDESTRUCTIBLE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                let prevent = Effect::LaneW4cWant2(W4cWant2Effect::PreventDamageToSource);
                let same = Effect::LaneW4cWant2(W4cWant2Effect::StopIfSourceIsNew);
                loyalty(d, 1, Ability::new(vec![], vec![same, soldier, prevent]));
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_ally_2_2_white"), n: 1 };
                loyalty(d, 0, Ability::new(vec![], vec![knight]));
                let emblem = Effect::Emblem(EmblemKind::W4cWant2YourCreaturesGet(1));
                loyalty(d, -4, Ability::new(vec![], vec![emblem]));
            },
        ),
        _ => None,
    }
}

/// The cards this file scripts.
pub const W4_C_WANT2_SCRIPTED: &[&str] = &[
    "Ajani Resolute",
    "Ajani Unrelenting",
    "Liliana the Faultless",
    "Tomik, Orzhov Lawmage",
    "Gideon, Ally of Zendikar",
];
