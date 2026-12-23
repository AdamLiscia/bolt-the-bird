//! Cards push 4, engine lane "grist": a card that's a creature everywhere except on the battlefield
//! (bolt-core game/w4c_grist.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_grist.rs.

use super::*;

use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWhat as What, W3cAWho as W};
use bolt_core::GristEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Grist, the Hunger Tide" => s(
            &[
                "As long as Grist isn't on the battlefield, it's a 1/1 Insect creature in addition to its other types.",
                "+1: Create a 1/1 black and green Insect creature token, then mill a card. If an Insect card was milled this way, put a loyalty counter on Grist and repeat this process.",
                "−2: You may sacrifice a creature. When you do, destroy target creature or planeswalker.",
                "−5: Each opponent loses life equal to the number of creature cards in your graveyard.",
            ],
            |d, t| {
                let token = t.grown("insect_1_1_black_green");
                let mill = Effect::LaneW4cGrist(GristEffect::TokenMillRepeat { token });
                loyalty(d, 1, Ability::new(vec![], vec![mill]));
                let sacrifice = Effect::LaneW4cGrist(GristEffect::MaySacrificeACreature);
                loyalty(d, -2, Ability::new(vec![], vec![sacrifice, Effect::Reflexive(0)]));
                on(d, When::Never, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]); // trigger 0: "when you do"
                let yard = N::Cards(W::You, What::CREATURE);
                let lose = W3cAEffect::Run(yard, Do::LoseLife(W::Opponents)).effect();
                loyalty(d, -5, Ability::new(vec![], vec![lose]));
                // Last: what the card is so far is what it is on the battlefield.
                d.grist_creature_off_battlefield("Insect", 1, 1);
            },
        ),
        _ => None,
    }
}

pub const W4_C_GRIST_SCRIPTED: &[&str] = &["Grist, the Hunger Tide"];
