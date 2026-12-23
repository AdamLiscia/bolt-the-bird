//! Push 4 core, lane SINGLES2: the cards of lanes singles and types2 that waited for tokens and pieces
//! of other lanes (tokens, tokens3, tok5-w3, p3, convoke, doublers, type), once those are merged.
//! Engine in bolt-core src/game/w4c_singles.rs, w4c_types2.rs and those lanes' own files.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_singles2.rs.

use super::*;
use bolt_core::effect::{W3cWhen, W3cWhich};
use bolt_core::{LpNEffect, T8Effect, W3cECards, W3cHEffect};
use bolt_core::{
    W4cBecome, W4cP3Effect, W4cP3Keep, W4cP3What, W4cP3Who, W4cPt, W4cSinglesEffect as Op, W4cTypeEffect,
    W4cTypes2Effect as T2,
};

const ARTIFACT_OR_CREATURE: Filter = Filter {
    artifacts: true,
    ..CREATURE
};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cSingles(e)
}

const fn t2(e: T2) -> Effect {
    Effect::LaneW4cTypes2(e)
}

fn make(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Phenomenon Investigators" => s(
            &[
                "As this creature enters, choose Believe or Doubt.",
                "• Believe — Whenever a nontoken creature you control dies, create a 2/2 black Horror enchantment creature token.",
                "• Doubt — At the beginning of your end step, you may return a nonland permanent you own to your hand. If you do, draw a card.",
            ],
            |d, t| {
                d.enter_modes = true;
                let horror = make(t.grown("horror_2_2_black_enchantment"));
                let any = W3cWhich { other: false, ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE }; // itself too
                conditional(d, When::W3cC(W3cWhen::Dies(any)), Condition::ChosenMode(0), vec![], vec![horror]);
                let back = vec![op(Op::MayReturnOwnedNonlandDraw)];
                conditional(d, When::EndStep { your_turn_only: true }, Condition::ChosenMode(1), vec![], back);
            },
        ),
        "Promise of Aclazotz // Foul Rebirth" => s(
            &[
                "At the beginning of your end step, you may sacrifice a non-Demon creature. If you do, populate.",
                "Omen: Sacrifice a non-Demon creature. If you do, create a 4/3 white and black Vampire Demon creature token with flying.",
            ],
            |d, t| {
                d.adventure = true;
                let end = When::EndStep { your_turn_only: true };
                on(d, end, vec![], vec![op(Op::SacrificeNonDemon { may: true }), Effect::Populate]);
                let demon = make(t.grown("vampire_demon_4_3_white_black_flying"));
                omen(d, Ability::new(vec![], vec![op(Op::SacrificeNonDemon { may: false }), demon]));
            },
        ),
        "Liberated Livestock" => s(
            &["When this creature dies, create a 1/1 white Cat creature token with lifelink, a 1/1 white Bird creature token with flying, and a 2/4 white Ox creature token. For each of those tokens, you may put an Aura card from your hand and/or graveyard onto the battlefield attached to it."],
            |d, t| {
                let made = |key| op(Op::TokenForAuras(t.grown(key)));
                let effects = vec![
                    made("cat_1_1_white_lifelink"),
                    made("bird_1_1_white_flying"),
                    made("ox_2_4_white"),
                    op(Op::AurasForTokens),
                ];
                on(d, When::Dies, vec![], effects);
            },
        ),
        "Aether Refinery" => s(
            &[
                "If you would get one or more {E} , you get twice that many {E} instead.",
                "{T}: You get {E}, then you may pay one or more {E}. If you do, create an X/X black Aetherborn creature token, where X is the amount of {E} paid this way.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w4c_singles.energy_doubled = true;
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayAnyEnergy { then: &[] });
                let token = op(Op::TokenXxEnergyPaid(t.grown("aetherborn_x_black")));
                activated(d, "", true, vec![], vec![Effect::Energy(1), pay, token]);
            },
        ),
        "The Master, Transcendent" => s(
            &[
                "When The Master enters, target player gets two rad counters.",
                "{T}: Put target creature card in a graveyard that was milled this turn onto the battlefield under your control. It's a green Mutant with base power and toughness 3/3.",
            ],
            |d, _| {
                d.lp_pb.w4c_singles.notes_milled = true;
                // Trigger 1 is the rad trigger, as Screeching Scorchbeast's.
                let who = Who::TargetPlayer(0);
                let rad = Effect::LaneLpN(LpNEffect::GetRad { who, each_player: false, n: 2, trigger: 1 });
                on(d, When::Enters, vec![Filter::PLAYER], vec![rad]);
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
                let how = W4cBecome {
                    only_creature_type: Some("Mutant"),
                    colors: Some([false, false, false, false, true]),
                    base_pt: Some(W4cPt::Fixed(3, 3)),
                    ..W4cBecome::default()
                };
                let milled = Filter { w3ce: W3cECards::W4cSinglesMilled, ..graveyard_cards(true, Controller::Any) };
                let back = Effect::LaneW4cType(W4cTypeEffect::ReturnAs { slot: 0, how });
                activated(d, "", true, vec![milled], vec![back]);
            },
        ),
        "Saint Traft and Rem Karolus" => s(
            &[
                "Whenever Saint Traft and Rem Karolus becomes tapped, create a 1/1 red Human creature token if this is the first time this ability has resolved this turn. If it's the second time, create a 1/1 blue Spirit creature token with flying. If it's the third time, create a 4/4 white Angel creature token with flying.",
                "Whenever you cast a spell that has convoke, untap Saint Traft and Rem Karolus.",
            ],
            |d, t| {
                d.mana_ext.w4c_convoke.card = true;
                let made = [t.grown("human_1_1_red"), t.grown("spirit_1_1_blue_flying"), t.angel_4];
                on(d, When::BecomesTapped, vec![], vec![t2(T2::TokenByResolution(made))]);
                on(d, When::W4cConvokeYouCastConvokeSpell, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "The Eternal Wanderer" => s(
            &[
                "No more than one creature can attack The Eternal Wanderer each combat.",
                "+1: Exile up to one target artifact or creature. Return that card to the battlefield under its owner's control at the beginning of that player's next end step.",
                "0: Create a 2/2 white Samurai creature token with double strike.",
                "−4: For each player, choose a creature that player controls. Each player sacrifices all creatures they control not chosen this way.",
            ],
            |d, t| {
                d.lp_pb.w4c_types2.one_attacker_each_combat = true;
                loyalty(d, 1, up_to(vec![ARTIFACT_OR_CREATURE], vec![t2(T2::ExileUntilOwnersEndStep(0))]));
                loyalty(d, 0, Ability::new(vec![], vec![make(t.grown("samurai_2_2_white_double_strike"))]));
                let keep = W4cP3Keep {
                    who: W4cP3Who::Each,
                    by_you: true,
                    among: W4cP3What::Creature,
                    keep: &[(W4cP3What::Creature, 1)],
                    up_to: false,
                    max_power: None,
                    destroy: false,
                };
                loyalty(d, -4, Ability::new(vec![], vec![Effect::LaneW4cP3(W4cP3Effect::Keep(keep))]));
            },
        ),
        // ---- Parked ----
        // Blink: scripts/w4_c_types2.rs. Ready once merged: lane p910 and its token.
        // Fealty to the Realm: scripts/w4_c_singles.rs. Ready once merged: lane restrict, with a case
        // for "you" alone.
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_SINGLES2_SCRIPTED: &[&str] = &[
    "Phenomenon Investigators",
    "Promise of Aclazotz // Foul Rebirth",
    "Liberated Livestock",
    "Aether Refinery",
    "The Master, Transcendent",
    "Saint Traft and Rem Karolus",
    "The Eternal Wanderer",
];
