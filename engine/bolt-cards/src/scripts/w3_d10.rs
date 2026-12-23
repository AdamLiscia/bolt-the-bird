//! Cards push 3, desktop lane D10: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d10.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Fallowsage" => s(
            &["Whenever this creature becomes tapped, you may draw a card."],
            |d, _| {
                may(d, When::BecomesTapped, vec![], vec![draw(1)]);
            },
        ),
        "Dominate" => s(
            &["Gain control of target creature with mana value X or less."],
            |d, _| {
                let f = Filter {
                    mana_value_at_most_x: true,
                    ..CREATURE
                };
                spell(d, vec![f], vec![Effect::LaneLpPa(LpPaEffect::GainControl(0))]);
            },
        ),
        // The paid mana ability as Planar Nexus'.
        "Conduit Pylons" => s(
            &[
                "When this land enters, surveil 1.",
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((
                    ManaCost::parse("{1}").expect("a mana cost"),
                    [any, ManaSource::default()],
                ));
            },
        ),
        // As Spectral Flight; flash is a keyword line.
        "Epic Proportions" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +5/+5 and has trample.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 5, 5, Keywords::TRAMPLE);
            },
        ),
        "Goblin Medics" => s(
            &["Whenever this creature becomes tapped, it deals 1 damage to any target."],
            |d, _| {
                on(
                    d,
                    When::BecomesTapped,
                    vec![Filter::ANY],
                    vec![damage(1, Recipient::Target(0))],
                );
            },
        ),
        "Lessons from Life" => s(
            &["Draw three cards. You may put a land card from your hand onto the battlefield tapped."],
            |d, _| spell(d, vec![], vec![draw(3), Effect::MayPutLandFromHandTapped]),
        ),
        _ => None,
    }
}

pub const W3_D10_SCRIPTED: &[&str] = &[
    "Fallowsage",
    "Dominate",
    "Conduit Pylons",
    "Epic Proportions",
    "Goblin Medics",
    "Lessons from Life",
];
