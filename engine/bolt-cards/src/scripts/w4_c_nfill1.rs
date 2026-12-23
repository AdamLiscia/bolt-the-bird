//! Push 4 core, lane nfill1: the last cards some Commander precons miss. Engine in
//! bolt-core/src/game/w4c_nfill1.rs, tests in tests/w4_c_nfill1.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};
use bolt_core::W4cNfill1Effect as Op;
use bolt_core::{W4cCond, W4cCondCount, W4cCondWho, W4cSinglesEffect, W4cSinglesKind};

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
        "The Pandorica" => s(
            &[
                "You may choose not to untap The Pandorica during your untap step.",
                "{1}{W}, {T}: Untap another target nonland permanent, then it phases out. It can't phase in for as long as The Pandorica remains tapped. When The Pandorica becomes untapped or leaves the battlefield, that permanent phases in. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana_ext.w4c_control.may_stay_tapped = true;
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![op(Op::PhaseIn)]);
                let other = Filter {
                    other: true,
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    ..Filter::ANY
                };
                let out = op(Op::PhaseOutWhileTapped { slot: 0, trigger });
                let n = activated(d, "{1}{W}", true, vec![other], vec![out]);
                d.activated[n].sorcery = true;
            },
        ),
        "Jason Bright, Glowing Prophet" => s(
            &[
                "Whenever a Zombie or Mutant you control dies, if its power was different from its base power, draw a card.",
                "Come Fly With Me — {2}, Sacrifice a creature: Put a +1/+1 counter on target creature you control. It gains flying until end of turn.",
            ],
            |d, _| {
                on(d, When::W4cNfill1YoursDiesPowerChanged(&["Zombie", "Mutant"]), vec![], vec![draw(1)]);
                let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, fly];
                let n = activated(d, "{2}", false, vec![YOUR_CREATURE], effects);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Squad Commander" => s(
            &[
                "When this creature enters, create a 1/1 white Kor Warrior creature token for each creature in your party.",
                "At the beginning of combat on your turn, if you have a full party, creatures you control get +1/+0 and gain indestructible until end of turn.",
            ],
            |d, t| {
                let def = t.grown("kor_warrior_1_1_white");
                let tokens = W3cADo::Tokens { who: W3cAWho::You, def };
                on(d, When::Enters, vec![], vec![W3cAEffect::Run(W3cACount::Party, tokens).effect()]);
                let full = &W4cCond::AtLeast(W4cCondWho::You, W4cCondCount::Party, 4);
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                let grant = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
                let full = Condition::W4cCond(full);
                conditional(d, When::BeginCombatYourTurn, full, vec![], vec![pump, grant]);
            },
        ),
        "Ultron, Unlimited" => s(
            &[
                "Whenever Ultron attacks, he connives.",
                "Whenever a creature you control connives, you may pay {1}. If you do, create a 2/2 colorless Robot Villain artifact creature token.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::ConniveSelf]);
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let robot = t.grown("robot_villain_2_2_artifact");
                let robot = Effect::CreateToken { who: Who::You, def: robot, n: 1 };
                on(d, When::W3cFYourCreatureConnives, vec![], vec![pay, robot]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_NFILL1_SCRIPTED: &[&str] = &[
    "Tezzeret, Betrayer of Flesh",
    "Angelic Aberration",
    "Wreck and Rebuild",
    "The Pandorica",
    "Jason Bright, Glowing Prophet",
    "Squad Commander",
    "Ultron, Unlimited",
];
