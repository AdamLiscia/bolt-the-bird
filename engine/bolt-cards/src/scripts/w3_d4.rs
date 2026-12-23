//! Cards push 3, desktop lane D4: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbEffect, LpPdCheck, LpPdEffect};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Spearbreaker Behemoth" => s(
            &["{1}: Target creature with power 5 or greater gains indestructible until end of turn."],
            |d, _| {
                let big = Filter { creature_min_power: Some(5), ..CREATURE };
                activated(d, "{1}", false, vec![big], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        "Pridemalkin" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature you control.",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        "Flayed One" => s(&["Flesh Flayer — When this creature enters, mill three cards."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
        }),
        // As Seismic Rupture.
        "Rolling Temblor" => s(
            &["Rolling Temblor deals 2 damage to each creature without flying.", "Flashback {4}{R}{R}"],
            |d, _| {
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: true })]);
                d.flashback = ManaCost::parse("{4}{R}{R}");
            },
        ),
        "Hall of Oracles" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{T}: Put a +1/+1 counter on target creature. Activate only as a sorcery and only if you've cast an instant or sorcery spell this turn.",
            ],
            |d, _| {
                colorless(d);
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sorcery = true;
                d.activated[n].lpa_only_if = Some(Condition::InstantsSorceriesCastThisTurnAtLeast(1));
            },
        ),
        "Soaring Seacliff" => s(
            &[
                "This land enters tapped.",
                "When this land enters, target creature gains flying until end of turn.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
                d.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Withered Wretch" => s(&["{1}: Exile target card from a graveyard."], |d, _| {
            activated(d, "{1}", false, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
        }),
        // The mill as Nemesis of Reason's, for the player it hit.
        "Merfolk Windrobber" => s(
            &[
                "Whenever this creature deals combat damage to a player, that player mills a card.",
                "Sacrifice this creature: Draw a card. Activate only if an opponent has eight or more cards in their graveyard.",
            ],
            |d, _| {
                let mill = Effect::Mill { who: Who::OpponentThatPlayer, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![mill]);
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].opponent_min_graveyard = 8;
            },
        ),
        "Endless Cockroaches" => s(&["When this creature dies, return it to its owner's hand."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::ReturnSelfToHand]);
        }),
        "Dunes of the Dead" => s(
            &[
                "{T}: Add {C}.",
                "When this land is put into a graveyard from the battlefield, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                colorless(d);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![token(t.zombie, 1)]);
            },
        ),
        // Itself (a Sliver) and the others, as Thrumming Hivepool's.
        "Venom Sliver" => s(&["Sliver creatures you control have deathtouch."], |d, _| {
            static_on(d, Scope::This, false, Keywords::DEATHTOUCH);
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::DEATHTOUCH);
        }),
        "Maverick Thopterist" => s(
            &[
                "Improvise",
                "When this creature enters, create two 1/1 colorless Thopter artifact creature tokens with flying.",
            ],
            |d, t| {
                d.mana_ext.improvise = true;
                on(d, When::Enters, vec![], vec![token(t.thopter, 2)]);
            },
        ),
        "Sliver Hivelord" => s(&["Sliver creatures you control have indestructible."], |d, _| {
            static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::INDESTRUCTIBLE);
        }),
        // The anthem's scope as Cyberdrive Awakener's, unearth as First-Sphere Gargantua's.
        "Skorpekh Lord" => s(
            &[
                "Command Protocols — Other artifact creatures you control get +1/+0 and have menace.",
                "Unearth {2}{B}",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::MENACE);
                d.statics.last_mut().expect("just added").power = 1;
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Stingerfling Spider" => s(
            &["When this creature enters, you may destroy target creature with flying."],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                may(d, When::Enters, vec![flier], vec![Effect::Destroy(0)]);
            },
        ),
        _ => None,
    }
}

pub const W3_D4_SCRIPTED: &[&str] = &[
    "Spearbreaker Behemoth",
    "Pridemalkin",
    "Flayed One",
    "Rolling Temblor",
    "Hall of Oracles",
    "Soaring Seacliff",
    "Withered Wretch",
    "Merfolk Windrobber",
    "Endless Cockroaches",
    "Dunes of the Dead",
    "Venom Sliver",
    "Maverick Thopterist",
    "Sliver Hivelord",
    "Skorpekh Lord",
    "Stingerfling Spider",
];
