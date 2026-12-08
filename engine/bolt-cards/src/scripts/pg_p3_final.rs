//! Part 3 (lane PD): the final sweep of in-pool cards (f3's list, 2026-12-08). Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_final.rs. Engine pieces: bolt-core/src/game/lp_pd.rs.

use super::*;
use bolt_core::LpPdEffect;

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

const PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Life's Legacy" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Draw cards equal to the sacrificed creature's power.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![lane(LpPdEffect::DrawSacrificedPower)]);
            },
        ),
        "Nasty End" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Draw two cards. If the sacrificed creature was legendary, draw three cards instead.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![lane(LpPdEffect::DrawTwoThreeIfSacrificedLegendary)]);
            },
        ),
        "Kitchen Finks" => s(&["When this creature enters, you gain 2 life.", "Persist"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            on(d, When::Dies, vec![], vec![Effect::Persist]);
        }),
        "Woodfall Primus" => s(
            &["When this creature enters, destroy target noncreature permanent.", "Persist"],
            |d, _| {
                let noncreature = Filter { noncreature: true, ..PERMANENT };
                on(d, When::Enters, vec![noncreature], vec![Effect::Destroy(0)]);
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Bloodflow Connoisseur" => s(&["Sacrifice a creature: Put a +1/+1 counter on this creature."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Slate of Ancestry" => s(
            &["{4}, {T}, Discard your hand: Draw a card for each creature you control."],
            |d, _| {
                let n = activated(d, "{4}", true, vec![], vec![Effect::DrawPerCreatureYouControl]);
                d.activated[n].discard_hand = true;
            },
        ),
        "Fiend Hunter" => s(
            &[
                "When this creature enters, you may exile another target creature.",
                "When this creature leaves the battlefield, return the exiled card to the battlefield under its owner's control.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                may(d, When::Enters, vec![other], vec![lane(LpPdEffect::ExileReturnWhenLeaves(0))]);
            },
        ),
        "Leonin Relic-Warder" => s(
            &[
                "When this creature enters, you may exile target artifact or enchantment.",
                "When this creature leaves the battlefield, return the exiled card to the battlefield under its owner's control.",
            ],
            |d, _| {
                may(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![lane(LpPdEffect::ExileReturnWhenLeaves(0))]);
            },
        ),
        "Rocco, Cabaretti Caterer" => s(
            &["When Rocco enters, if you cast it, you may search your library for a creature card with mana value X or less, put it onto the battlefield, then shuffle."],
            |d, _| {
                // X as Rocco was cast (CR 107.3m), not the trigger's.
                let find = lane(LpPdEffect::SearchCreatureMvAtMostSourceX);
                let mut ability = Ability::new(vec![], vec![find]).optional();
                ability.condition = Some(Condition::CastIt);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Samwise the Stouthearted" => s(
            &["When Samwise enters, choose up to one target permanent card in your graveyard that was put there from the battlefield this turn. Return it to your hand. Then the Ring tempts you."],
            |d, _| {
                let f = Filter { permanent_cards: true, from_battlefield_this_turn: true, ..graveyard_cards(false, Controller::You) };
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![f], vec![Effect::Bounce(0), tempts]) });
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_P3_FINAL_SCRIPTED: &[&str] = &[
    "Life's Legacy",
    "Nasty End",
    "Kitchen Finks",
    "Woodfall Primus",
    "Bloodflow Connoisseur",
    "Slate of Ancestry",
    "Fiend Hunter",
    "Leonin Relic-Warder",
    "Rocco, Cabaretti Caterer",
    "Samwise the Stouthearted",
];
