//! Cards push 5, lane Y: the next most-used Commander cards (pool round 4), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_y.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{GrowPcEffect, W3cFEffect};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

fn opponent() -> Filter {
    Filter::PLAYER.controlled_by(Controller::Opponent)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// "Crew N" (as w3_s6's).
fn crew(d: &mut CardDef, n: u8) {
    let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[i].crew = n;
}

/// "Cycling {cost}" (as pg_d1's).
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

/// "Backup N" with the abilities it passes on (as w3_c_f's).
fn backup(d: &mut CardDef, n: i32, keywords: Keywords) {
    let b = Effect::LaneW3cF(W3cFEffect::Backup { slot: 0, n, keywords });
    on(d, When::Enters, vec![CREATURE], vec![b]);
}

/// "Gain control of target creature until end of turn. Untap that creature. It gains haste until end
/// of turn." (as Claim the Firstborn, pg_grow_r6_pc).
fn threaten(d: &mut CardDef, target: Filter) {
    let effects = vec![
        Effect::GainControlUntilEot(0),
        Effect::UntapTarget(0),
        grant(0, Keywords::HASTE),
    ];
    spell(d, vec![target], effects);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        // Madness as Dark Withering's (w3_d2).
        "Alms of the Vein" => s(
            &["Target opponent loses 3 life and you gain 3 life.", "Madness {B}"],
            |d, _| {
                spell(
                    d,
                    vec![opponent()],
                    vec![
                        Effect::LoseLife {
                            who: Who::TargetPlayer(0),
                            n: 3,
                        },
                        gain(3),
                    ],
                );
                d.mana_ext.madness = Some(ManaCost::parse("{B}").expect("cost"));
            },
        ),
        // Up to three targets as Baral's Expertise's (week_wa): same-filter slots can't overlap.
        "Barrier Breach" => s(
            &["Exile up to three target enchantments.", "Cycling {2}"],
            |d, _| {
                let e = ENCHANTMENT;
                let effects = vec![Effect::Exile(0), Effect::Exile(1), Effect::Exile(2)];
                d.spell = Some(up_to(vec![e, e, e], effects));
                cycling(d, "{2}");
            },
        ),
        // As Exclude (pg_d1).
        "Bone to Ash" => s(&["Counter target creature spell.", "Draw a card."], |d, _| {
            spell(
                d,
                vec![Filter {
                    spell_creature: Some(true),
                    ..SPELL
                }],
                vec![Effect::Counter(0), draw(1)],
            )
        }),
        "Mobile Garrison" => s(
            &[
                "Whenever this Vehicle attacks, untap another target artifact or creature you control.",
                "Crew 2",
            ],
            |d, _| {
                let other = Filter {
                    other: true,
                    ..ARTIFACT_OR_CREATURE.controlled_by(Controller::You)
                };
                on(d, When::Attacks, vec![other], vec![Effect::UntapTarget(0)]);
                crew(d, 2);
            },
        ),
        // As Winged Sliver (w3_d12).
        "Spinneret Sliver" => s(&["All Sliver creatures have reach."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::REACH);
        }),
        // The damage goes to the artifact's controller as it last existed (W3cAWho::Slot).
        "Smash to Smithereens" => s(
            &["Destroy target artifact. Smash to Smithereens deals 3 damage to that artifact's controller."],
            |d, _| {
                spell(
                    d,
                    vec![ARTIFACT],
                    vec![
                        Effect::Destroy(0),
                        run(N::Fixed(3), Do::Damage(To::Players(W::Slot(0)))),
                    ],
                );
            },
        ),
        "Raise Dead" => s(
            &["Return target creature card from your graveyard to your hand."],
            |d, _| {
                spell(
                    d,
                    vec![graveyard_cards(true, Controller::You)],
                    vec![Effect::Bounce(0)],
                );
            },
        ),
        "Terror" => s(
            &["Destroy target nonartifact, nonblack creature. It can't be regenerated."],
            |d, _| {
                let f = Filter {
                    nonartifact: true,
                    not_color: Some(Color::Black as u8),
                    ..CREATURE
                };
                spell(d, vec![f], vec![Effect::DestroyNoRegen(0)]);
            },
        ),
        // ---- batch 2 ----
        "Boon-Bringer Valkyrie" => s(&["Backup 1"], |d, _| {
            backup(d, 1, Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::LIFELINK));
        }),
        // Populate as Sundering Growth's (pg_p3_interact).
        "Eyes in the Skies" => s(&["Create a 1/1 white Bird creature token with flying, then populate."], |d, t| {
            let bird = Effect::CreateToken { who: Who::You, def: t.grown("bird_1_1_white_flying"), n: 1 };
            spell(d, vec![], vec![bird, Effect::Populate]);
        }),
        "Wrangle" => s(
            &["Gain control of target creature with power 4 or less until end of turn. Untap that creature. It gains haste until end of turn."],
            |d, _| threaten(d, Filter { creature_max_power: Some(4), ..CREATURE }),
        ),
        "Threaten" => s(
            &["Untap target creature and gain control of it until end of turn. That creature gains haste until end of turn."],
            |d, _| threaten(d, CREATURE),
        ),
        // As Stall Out (w3_s23).
        "Impede Momentum" => s(&["Tap target creature and put three stun counters on it.", "Scry 1."], |d, _| {
            let stun = Effect::TapAndStun(0);
            spell(d, vec![CREATURE], vec![stun, stun, stun, Effect::Scry { n: 1 }]);
        }),
        "Unlikely Aid" => s(&["Target creature gets +2/+0 and gains indestructible until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 2, 0), grant(0, Keywords::INDESTRUCTIBLE)]);
        }),
        // As Saber-Tooth Moose-Lion (w3_s10).
        "Slavering Branchsnapper" => s(&["Forestcycling {2}"], |d, _| {
            let forest = search(SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false }, SearchTo::Hand);
            let n = activated(d, "{2}", false, vec![], vec![forest]);
            d.activated[n].from_hand_discard = true;
        }),
        "Boomerang, Blade Flinger" => s(
            &["Whenever Boomerang attacks, he deals 1 damage to each opponent and you gain 1 life."],
            |d, _| on(d, When::Attacks, vec![], vec![damage(1, Recipient::EachOpponent), gain(1)]),
        ),
        // As Ultimecia's (w3_s14): the creatures you don't control are your opponents'.
        "Githzerai Monk" => s(&["Psychic Defense — When this creature enters, tap all creatures you don't control."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GrowPc(GrowPcEffect::TapOpponentsCreatures)]);
        }),
        "Scroll Thief" => s(&["Whenever this creature deals combat damage to a player, draw a card."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
        }),
        "Vampire's Kiss" => s(&["Target player loses 2 life and you gain 2 life. Create two Blood tokens."], |d, t| {
            let blood = Effect::CreateToken { who: Who::You, def: t.blood, n: 2 };
            spell(d, vec![Filter::PLAYER], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }, gain(2), blood]);
        }),
        "Raking Claws" => s(&["Target creature gains double strike until end of turn.", "Cycling {2}"], |d, _| {
            spell(d, vec![CREATURE], vec![grant(0, Keywords::DOUBLE_STRIKE)]);
            cycling(d, "{2}");
        }),
        "Pyroclasm" => s(&["Pyroclasm deals 2 damage to each creature."], |d, _| {
            spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]);
        }),
        "Wilt" => s(&["Destroy target artifact or enchantment.", "Cycling {2}"], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            cycling(d, "{2}");
        }),
        _ => None,
    }
}

pub const W5_Y_SCRIPTED: &[&str] = &[
    "Alms of the Vein",
    "Barrier Breach",
    "Bone to Ash",
    "Mobile Garrison",
    "Spinneret Sliver",
    "Smash to Smithereens",
    "Raise Dead",
    "Terror",
    "Boon-Bringer Valkyrie",
    "Eyes in the Skies",
    "Wrangle",
    "Threaten",
    "Impede Momentum",
    "Unlikely Aid",
    "Slavering Branchsnapper",
    "Boomerang, Blade Flinger",
    "Githzerai Monk",
    "Scroll Thief",
    "Vampire's Kiss",
    "Raking Claws",
    "Pyroclasm",
    "Wilt",
];
