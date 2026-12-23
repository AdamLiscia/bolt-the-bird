//! Push 4 core, lane nfill1: the last cards some Commander precons miss. Engine in
//! bolt-core/src/game/w4c_nfill1.rs, tests in tests/w4_c_nfill1.rs.

use super::*;
use bolt_core::W4cNfill1Effect as Op;
use bolt_core::{W4cSinglesEffect, W4cSinglesKind};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cNfill1(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Tezzeret, Betrayer of Flesh" => s(
            &[
                "The first activated ability of an artifact you activate each turn costs {2} less to activate.",
                "+1: Draw two cards. Then discard two cards unless you discard an artifact card.",
                "−2: Target artifact becomes an artifact creature. If it isn't a Vehicle, it has base power and toughness 4/4.",
                "−6: You get an emblem with \"Whenever an artifact you control becomes tapped, draw a card.\"",
            ],
            |d, _| {
                d.mana_ext.w4c_nfill1.first_artifact_ability_less = 2;
                let discard = W4cSinglesEffect::DiscardTwoUnless(W4cSinglesKind::Artifact);
                loyalty(d, 1, Ability::new(vec![], vec![draw(2), Effect::LaneW4cSingles(discard)]));
                let animate = op(Op::BecomesArtifactCreature { slot: 0, pt: (4, 4) });
                loyalty(d, -2, Ability::new(vec![ARTIFACT], vec![animate]));
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![draw(1)]);
                let when = When::W4cNfill1YourArtifactBecomesTapped;
                let emblem = Effect::Emblem(EmblemKind::Triggered { when, trigger });
                loyalty(d, -6, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Angelic Aberration" => s(
            &[
                "Devoid",
                "When this creature enters, sacrifice any number of creatures each with base power or toughness 1 or less. Create that many 4/4 colorless Eldrazi Angel creature tokens with flying and vigilance.",
            ],
            |d, t| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let angel = t.grown("eldrazi_angel_4_4_flying_vigilance");
                on(d, When::Enters, vec![], vec![op(Op::SacrificeSmallForTokens(angel))]);
            },
        ),
        "Wreck and Rebuild" => s(
            &[
                "Choose one —",
                "• Destroy target artifact or enchantment.",
                "• Mill five cards, then you may put a land card from your graveyard onto the battlefield tapped.",
                "Flashback {3}{R}{G}",
            ],
            |d, _| {
                let mill = Effect::Mill { who: Who::You, n: 5 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![mill, Effect::ReturnLandFromGraveyardTapped]),
                    ],
                );
                d.flashback = ManaCost::parse("{3}{R}{G}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_NFILL1_SCRIPTED: &[&str] = &[
    "Tezzeret, Betrayer of Flesh",
    "Angelic Aberration",
    "Wreck and Rebuild",
];
