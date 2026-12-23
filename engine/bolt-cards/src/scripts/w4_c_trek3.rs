//! Cards push 4, core lane trek3: cards of lane trek's list whose pieces came with lane gaps1
//! (assimilate, tokens that enter attacking) and lane restrict (the Gingerbrute token). Card text:
//! assets/TRC_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_trek3.rs.
use super::*;
use bolt_core::{W4cGaps1Effect, W4cTrekEffect};

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Gift of Perfection" => s(
            &["Each opponent reveals cards from the top of their library until they reveal a creature card. Assimilate one of the creature cards revealed this way. Then each opponent puts the other cards they revealed this way on the bottom of their library in a random order."],
            |d, _| spell(d, vec![], vec![Effect::LaneW4cTrek(W4cTrekEffect::OpponentsRevealAssimilateOne)]),
        ),
        "U.S.S. Stargazer, Here and There" => s(
            &[
                "Station",
                "6+ | Flying",
                "Picard Maneuver \u{2014} Whenever U.S.S. Stargazer attacks, create a tapped and attacking 4/3 colorless Spacecraft Illusion artifact creature token with flying. Exile that token at end of combat.",
            ],
            |d, t| {
                // Station (CR 702.184), as trc_ta's.
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                d.station_creature_at = 6;
                d.keywords = d.keywords.with(Keywords::FLYING);
                // The choice of whom it attacks is asked last (CR 508.4).
                let def = t.grown("spacecraft_illusion_4_3_artifact_flying");
                let maneuver = vec![
                    Effect::LaneW4cGaps1(W4cGaps1Effect::ForgetCreated),
                    Effect::CreateToken { who: Who::You, def, n: 1 },
                    Effect::LaneW4cTrek(W4cTrekEffect::ExileCreatedAtEndOfCombat),
                    Effect::LaneW4cGaps1(W4cGaps1Effect::CreatedEnterAttacking),
                ];
                conditional(d, When::Attacks, Condition::W4cTrekStationAtLeast(6), vec![], maneuver);
            },
        ),
        "Ginger, Queen of Sweets" => s(
            &[
                "When Ginger enters, you become the monarch.",
                "{2}, {T}, Sacrifice Ginger: You gain 6 life.",
                "At the beginning of each upkeep, if you're the monarch, create a Gingerbrute token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 6 }]);
                d.activated[n].sacrifice_self = true;
                let brute = Effect::CreateToken { who: Who::You, def: t.grown("gingerbrute"), n: 1 };
                let each = When::Upkeep { your_turn_only: false };
                conditional(d, each, Condition::W4cTrekYouAreMonarch, vec![], vec![brute]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_TREK3_SCRIPTED: &[&str] = &[
    "Gift of Perfection",
    "U.S.S. Stargazer, Here and There",
    "Ginger, Queen of Sweets",
];
