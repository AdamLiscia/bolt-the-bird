//! Push 4 core, lane TYPES2: changed types, lost abilities and a few plain cards (bolt-core
//! src/game/w4c_types2.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_types2.rs.
//! Archangel needs no script: a pool row alone supports a card with only keywords.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::W4cTypes2Effect as T2;

fn op(e: T2) -> Effect {
    Effect::LaneW4cTypes2(e)
}

/// `power`*X/`toughness`*X until end of turn.
fn pump_x(on: On, power: i32, toughness: i32) -> Effect {
    W3cAEffect::Run(N::X, Do::Pump { on, power, toughness }).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Turn to Frog" => s(
            &["Until end of turn, target creature loses all abilities and becomes a blue Frog with base power and toughness 1/1."],
            |d, _| spell(d, vec![CREATURE], vec![op(T2::BecomesOneOne { slot: 0, subtype: "Frog", color: 1 })]),
        ),
        "Snakeform" => s(
            &[
                "Until end of turn, target creature loses all abilities and becomes a green Snake with base power and toughness 1/1.",
                "Draw a card.",
            ],
            |d, _| {
                let snake = op(T2::BecomesOneOne { slot: 0, subtype: "Snake", color: 4 });
                spell(d, vec![CREATURE], vec![snake, draw(1)]);
            },
        ),
        "Abyssal Persecutor" => s(&["You can't win the game and your opponents can't lose the game."], |d, _| {
            d.lp_pb.w4c_types2.opponents_cant_lose = true;
        }),
        "Arlinn Kord" => s(
            &[
                "+1: Until end of turn, up to one target creature gets +2/+2 and gains vigilance and haste.",
                "0: Create a 2/2 green Wolf creature token. Transform Arlinn Kord.",
                "Back: +1: Creatures you control get +1/+1 and gain trample until end of turn.",
                "Back: \u{2212}1: Arlinn deals 3 damage to any target. Transform Arlinn.",
                "Back: \u{2212}6: You get an emblem with \"Creatures you control have haste and '{T}: This creature deals damage equal to its power to any target.'\"",
            ],
            |d, t| {
                let keywords = Keywords::VIGILANCE.with(Keywords::HASTE);
                let pump = vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }, Effect::Grant { slot: 0, keywords }];
                loyalty(d, 1, up_to(vec![CREATURE], pump));
                let wolf = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                loyalty(d, 0, Ability::new(vec![], vec![wolf, Effect::TransformSelf]));
                let b = d.back.as_mut().expect("Arlinn, Embraced by the Moon");
                let all = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE },
                ];
                loyalty(b, 1, Ability::new(vec![], all));
                let hit = vec![damage(3, Recipient::Target(0)), Effect::TransformSelf];
                loyalty(b, -1, Ability::new(vec![Filter::ANY], hit));
                loyalty(b, -6, Ability::new(vec![], vec![op(T2::ArlinnEmblem)]));
            },
        ),
        "Brine Elemental" => s(
            &["Morph {5}{U}{U}", "When this creature is turned face up, each opponent skips their next untap step."],
            |d, _| {
                d.morph = ManaCost::parse("{5}{U}{U}");
                on(d, When::TurnedFaceUp, vec![], vec![op(T2::EachOpponentSkipsUntap)]);
            },
        ),
        "Drana, Kalastria Bloodchief" => s(
            &["{X}{B}{B}: Target creature gets -0/-X until end of turn and Drana gets +X/+0 until end of turn."],
            |d, _| {
                let fx = vec![pump_x(On::Slot(0), 0, -1), pump_x(On::Source, 1, 0)];
                activated(d, "{X}{B}{B}", false, vec![CREATURE], fx);
            },
        ),
        // The halves as Fire // Ice's.
        "Rough // Tumble" => s(
            &["Rough deals 2 damage to each creature without flying.", "Split: Tumble deals 6 damage to each creature with flying."],
            |d, _| {
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: true })]);
                let fliers = What { keywords: Some(Keywords::FLYING), ..What::CREATURE };
                let hit = Do::Damage(To::Objects(On::Each(W::Everyone, fliers)));
                omen(d, Ability::new(vec![], vec![W3cAEffect::Run(N::Fixed(6), hit).effect()]));
            },
        ),
        // As Languish.
        "Infest" => s(&["All creatures get -2/-2 until end of turn."], |d, _| {
            let all = [Who::You, Who::EachOpponent].map(|who| Effect::PumpAll { who, power: -2, toughness: -2 });
            spell(d, vec![], all.to_vec());
        }),
        "Ever After" => s(
            &["Return up to two target creature cards from your graveyard to the battlefield. Each of those creatures is a black Zombie in addition to its other colors and types. Put Ever After on the bottom of its owner's library."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let fx = vec![op(T2::ReanimateBlackZombie(0)), op(T2::ReanimateBlackZombie(1)), op(T2::SpellToBottom)];
                d.spell = Some(up_to(vec![card, card], fx));
            },
        ),
        // ---- Ready once merged ----
        //
        // Saint Traft and Rem Karolus. Ready once merged: lanes tokens (human_1_1_red,
        // spirit_1_1_blue_flying) and convoke (`When::W4cConvokeYouCastConvokeSpell`). The count of
        // resolutions is here and tested (`TokenByResolution`).
        // "Saint Traft and Rem Karolus" => s(
        //     &[
        //         "Whenever Saint Traft and Rem Karolus becomes tapped, create a 1/1 red Human creature token if this is the first time this ability has resolved this turn. If it's the second time, create a 1/1 blue Spirit creature token with flying. If it's the third time, create a 4/4 white Angel creature token with flying.",
        //         "Whenever you cast a spell that has convoke, untap Saint Traft and Rem Karolus.",
        //     ],
        //     |d, t| {
        //         d.mana_ext.w4c_convoke.card = true;
        //         let made = [t.grown("human_1_1_red"), t.grown("spirit_1_1_blue_flying"), t.angel_4];
        //         on(d, When::BecomesTapped, vec![], vec![op(T2::TokenByResolution(made))]);
        //         on(d, When::W4cConvokeYouCastConvokeSpell, vec![], vec![Effect::UntapSelf]);
        //     },
        // ),
        //
        // The Eternal Wanderer. Ready once merged: lane p3 (`W4cP3Effect::Keep`), and once the token
        // samurai_2_2_white_double_strike exists. The attack limit and the +1 are here and tested.
        // "The Eternal Wanderer" => s(
        //     &[
        //         "No more than one creature can attack The Eternal Wanderer each combat.",
        //         "+1: Exile up to one target artifact or creature. Return that card to the battlefield under its owner's control at the beginning of that player's next end step.",
        //         "0: Create a 2/2 white Samurai creature token with double strike.",
        //         "\u{2212}4: For each player, choose a creature that player controls. Each player sacrifices all creatures they control not chosen this way.",
        //     ],
        //     |d, t| {
        //         d.lp_pb.w4c_types2.one_attacker_each_combat = true;
        //         loyalty(d, 1, up_to(vec![ARTIFACT_OR_CREATURE], vec![op(T2::ExileUntilOwnersEndStep(0))]));
        //         let samurai = Effect::CreateToken { who: Who::You, def: t.grown("samurai_2_2_white_double_strike"), n: 1 };
        //         loyalty(d, 0, Ability::new(vec![], vec![samurai]));
        //         let keep = W4cP3Keep { by_you: true, among: W4cP3What::Creature, keep: &[(W4cP3What::Creature, 1)], ..KEEP };
        //         loyalty(d, -4, Ability::new(vec![], vec![Effect::LaneW4cP3(W4cP3Effect::Keep(keep))]));
        //     },
        // ),
        //
        // Blink (its pool row is in). Ready once merged: lane p910 (its "whenever an opponent casts a
        // creature spell"), which the token needs: alien_angel_2_2_black_first_strike_vigilance, a 2/2
        // black Alien Angel artifact creature with first strike, vigilance and "Whenever an opponent
        // casts a creature spell, this token isn't a creature until end of turn." (that trigger with
        // `T2::SourceNotCreature`). Both effects are here and tested.
        // "Blink" => s(
        //     &[
        //         "I, III \u{2014} Choose target creature. Its owner shuffles it into their library, then investigates.",
        //         "II, IV \u{2014} Create a 2/2 black Alien Angel artifact creature token with first strike, vigilance, and \"Whenever an opponent casts a creature spell, this token isn't a creature until end of turn.\"",
        //     ],
        //     |d, t| {
        //         for n in [1, 3] {
        //             let gone = op(T2::OwnerShufflesAwayInvestigates { slot: 0, clue: t.clue });
        //             chapter(d, n, Ability::new(vec![CREATURE], vec![gone]));
        //         }
        //         let angel = t.grown("alien_angel_2_2_black_first_strike_vigilance");
        //         for n in [2, 4] {
        //             chapter(d, n, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: angel, n: 1 }]));
        //         }
        //     },
        // ),
        //
        // ---- Needs a new piece ----
        // Psychic Paper: naming a card and a creature type as it becomes attached, and an Equipment that
        // sets the creature's name (what a permanent is called isn't changeable yet) and creature type.
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_TYPES2_SCRIPTED: &[&str] = &[
    "Turn to Frog",
    "Snakeform",
    "Abyssal Persecutor",
    "Arlinn Kord",
    "Brine Elemental",
    "Drana, Kalastria Bloodchief",
    "Rough // Tumble",
    "Infest",
    "Ever After",
];
