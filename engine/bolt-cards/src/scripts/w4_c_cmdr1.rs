//! Push 4 core, lane cmdr1: precon commanders that no other lane had (engine: bolt-core/src/game/w4c_cmdr1.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cmdr1.rs. "[This] can be your commander" is a
//! deckbuilding permission: the engine takes any commander.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::{W4cCmdr1Effect as E, W4cCmdr1When as W};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

fn e(effect: E) -> Effect {
    Effect::LaneW4cCmdr1(effect)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Yennett, Cryptic Sovereign" => s(
            &["Whenever Yennett attacks, reveal the top card of your library. You may cast it without paying its mana cost if its mana value is odd. If you don't cast it, draw a card."],
            |d, _| on(d, When::Attacks, vec![], vec![e(E::RevealTopCastFreeIfOddElseDraw)]),
        ),
        "Teferi, Temporal Archmage" => s(
            &[
                "+1: Look at the top two cards of your library. Put one of them into your hand and the other on the bottom of your library.",
                "−1: Untap up to four target permanents.",
                "−10: You get an emblem with \"You may activate loyalty abilities of planeswalkers you control on any player's turn any time you could cast an instant.\"",
                "Teferi, Temporal Archmage can be your commander.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                loyalty(d, 1, Ability::new(vec![], vec![look]));
                let untap = (0..4).map(Effect::UntapTarget).collect();
                loyalty(d, -1, up_to(vec![PERMANENT; 4], untap));
                let emblem = Effect::Emblem(EmblemKind::W4cCmdr1LoyaltyAnyTime);
                loyalty(d, -10, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Commodore Guff" => s(
            &[
                "At the beginning of your end step, put a loyalty counter on another target planeswalker you control.",
                "+1: Create a 1/1 red Wizard creature token with \"{T}: Add {R}. Spend this mana only to cast a planeswalker spell.\"",
                "−3: You draw X cards and Commodore Guff deals X damage to each opponent, where X is the number of planeswalkers you control.",
                "Commodore Guff can be your commander.",
            ],
            |d, t| {
                let walker = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: true,
                    other: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                on(d, When::EndStep { your_turn_only: true }, vec![walker], vec![e(E::LoyaltyCounter(0))]);
                let wizard = t.grown("wizard_1_1_red_planeswalker_mana");
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: wizard, n: 1 }]));
                // One X, counted before the draw.
                let x = W3cAEffect::Keep(N::Permanents(W3cAWho::You, W3cAWhat::PLANESWALKER)).effect();
                let cards = W3cAEffect::Run(N::Kept, Do::Draw(W3cAWho::You)).effect();
                let burn = W3cAEffect::Run(N::Kept, Do::Damage(W3cATo::Players(W3cAWho::Opponents))).effect();
                loyalty(d, -3, Ability::new(vec![], vec![x, cards, burn]));
            },
        ),
        "Gimbal, Gremlin Prodigy" => s(
            &[
                "Artifact creatures you control have trample.",
                "At the beginning of your end step, create a 0/0 red Gremlin artifact creature token. Put X +1/+1 counters on it, where X is the number of differently named artifact tokens you control.",
            ],
            |d, t| {
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::TRAMPLE);
                let def = t.grown("gremlin_0_0_red_artifact");
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![e(E::TokenCountersPerArtifactTokenName { def })]);
            },
        ),
        "Arahbo, Roar of the World" => s(
            &[
                "Eminence — At the beginning of combat on your turn, if Arahbo is in the command zone or on the battlefield, another target Cat you control gets +3/+3 until end of turn.",
                "Whenever another Cat you control attacks, you may pay {1}{G}{W}. If you do, it gains trample and gets +X/+X until end of turn, where X is its power.",
            ],
            |d, _| {
                let cat = Filter { other: true, subtype: Some("Cat"), ..YOUR_CREATURE };
                on(d, When::W4cCmdr1(W::EminenceBeginCombat), vec![cat], vec![e(E::EminencePump { slot: 0, n: 3 })]);
                let it = Filter { triggering: true, ..CREATURE };
                let pay = Effect::MayPay(ManaCost::parse("{1}{G}{W}").expect("cost"));
                let attacks = When::W4cCmdr1(W::AnotherSubtypeYouControlAttacks("Cat"));
                on(d, attacks, vec![it], vec![pay, e(E::TrampleAndPumpByItsPower(0))]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CMDR1_SCRIPTED: &[&str] = &[
    "Yennett, Cryptic Sovereign",
    "Teferi, Temporal Archmage",
    "Commodore Guff",
    "Gimbal, Gremlin Prodigy",
    "Arahbo, Roar of the World",
];
