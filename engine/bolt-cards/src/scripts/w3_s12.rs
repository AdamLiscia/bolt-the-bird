//! Cards push 3, Standard lane S12: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s12.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Pyrrhic Strike's optional blight: the last mode is the spell with its additional cost paid.
        "Requiting Hex" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Destroy target creature with mana value 2 or less. If this spell's additional cost was paid, you gain 2 life.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                let small = Filter { max_mana_value: Some(2), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![small], vec![Effect::Destroy(0)]),
                        Ability::new(vec![small], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 2 }]),
                    ],
                );
            },
        ),
        "Sizzling Changeling" => s(
            &[
                "Changeling",
                "When this creature dies, exile the top card of your library. Until the end of your next turn, you may play that card.",
            ],
            |d, _| {
                d.changeling = true;
                on(d, When::Dies, vec![], vec![pb(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None })]);
            },
        ),
        // As Eclipsed Elf.
        "Eclipsed Kithkin" => s(
            &["When this creature enters, look at the top four cards of your library. You may reveal a Kithkin, Forest, or Plains card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Kithkin", "Forest", "Plains"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Silvergill Peddler" => s(&["Whenever this creature becomes tapped, draw a card, then discard a card."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![draw(1), discard(1)]);
        }),
        "Boggart Prankster" => s(
            &["Whenever you attack, target attacking Goblin you control gets +1/+0 until end of turn."],
            |d, _| {
                let goblin = Filter { attacking: true, subtype: Some("Goblin"), ..YOUR_CREATURE };
                on(d, When::YouAttack, vec![goblin], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }]);
            },
        ),
        "Enraged Flamecaster" => s(
            &["Whenever you cast a spell with mana value 4 or greater, this creature deals 2 damage to each opponent."],
            |d, _| on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![damage(2, Recipient::EachOpponent)]),
        ),
        "Crossroads Watcher" => s(
            &["Whenever another creature you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        "Chitinous Graspling" => s(&["Changeling"], |d, _| d.changeling = true),
        _ => None,
    }
}

fn pb(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

pub const W3_S12_SCRIPTED: &[&str] = &[
    "Requiting Hex",
    "Sizzling Changeling",
    "Eclipsed Kithkin",
    "Silvergill Peddler",
    "Boggart Prankster",
    "Enraged Flamecaster",
    "Crossroads Watcher",
    "Chitinous Graspling",
];
