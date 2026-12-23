//! Push 4 core, lane last3: the last cards some precon decks lack, all with an ability given to other
//! permanents (game/w4c_p2.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_last3.rs.

use std::sync::Arc;

use super::*;
use bolt_core::game::w3c_g::W3cGEffect;
use bolt_core::{
    LpPaEffect, LpPbEffect, W3cHCount, W3cHEffect, W4cBecomeEffect, W4cBecomeForm, W4cBecomePt, W4cBecomeWho,
    W4cLast3Effect, W4cP2Gives, W4cP2Who,
};

/// Depthshaker Titan's artifacts: for good, and sacrificed at the next end step.
static ROBOT: W4cBecomeForm = W4cBecomeForm {
    artifact: true,
    sacrificed_at_end: true,
    ..W4cBecomeForm::new(W4cBecomePt::Fixed(3, 3))
};

/// Melee (CR 702.121a), as w4_c_p2's.
fn melee() -> Arc<W4cP2Gives> {
    let grow = Effect::LaneLpPb(LpPbEffect::GrowMelee);
    W4cP2Gives::trigger(When::Attacks, vec![], vec![grow])
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Glory to the Empire!" => s(
            &[
                "When this enchantment enters, create a number of 2/1 red Klingon Warrior creature tokens with haste equal to the number of opponents you have.",
                "Creatures you control have melee.",
            ],
            |d, t| {
                let klingon = t.grown("klingon_warrior_2_1_red_haste");
                let each = Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(klingon));
                on(d, When::Enters, vec![], vec![each]);
                d.mana_ext.w4c_p2.grant(W4cP2Who::YOUR_CREATURES, melee());
            },
        ),
        "Frenetic Sliver" => s(
            &["All Slivers have \"{0}: If this permanent is on the battlefield, flip a coin. If you win the flip, exile this permanent and return it to the battlefield under its owner's control at the beginning of the next end step. If you lose the flip, sacrifice it.\""],
            |d, _| {
                let sacrifice: &[Effect] = &[Effect::LaneW4cLast3(W4cLast3Effect::SacrificeSource)];
                let flip = Effect::LaneW3cG(W3cGEffect::Flip { win: &[Effect::FlickerSelf], lose: sacrifice });
                let here = W4cLast3Effect::IfSourceOnBattlefield(vec![flip].leak());
                let a = Activated {
                    ability: Ability::new(vec![], vec![Effect::LaneW4cLast3(here)]),
                    ..Activated::default()
                };
                d.mana_ext.w4c_p2.grant(W4cP2Who::all("Sliver"), W4cP2Gives::activated(a));
            },
        ),
        "Level Up" => s(
            &[
                "Enchant creature",
                "When this Aura enters, put a +1/+1 counter on enchanted creature.",
                "Enchanted creature has \"Whenever this creature attacks, double the number of +1/+1 counters on it. Then if it has power 10 or greater, draw a card.\"",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                on(d, When::Enters, vec![], vec![Effect::CountersOnAttached(1)]);
                // `SourcePower` is its last known power once it has left (CR 608.2h).
                let then_draw = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::SourcePower,
                    at_least: 10,
                    then: vec![draw(1)].leak(),
                    otherwise: &[],
                });
                let attacks = W4cP2Gives::trigger(When::Attacks, vec![], vec![Effect::DoubleCountersSelf, then_draw]);
                d.mana_ext.w4c_p2.grant(W4cP2Who::ATTACHED, attacks);
            },
        ),
        "Depthshaker Titan" => s(
            &[
                "When this creature enters, any number of target noncreature artifacts you control become 3/3 artifact creatures. Sacrifice them at the beginning of the next end step.",
                "Each artifact creature you control has melee, trample, and haste.",
            ],
            |d, _| {
                let yours = Filter { noncreature: true, controller: Controller::You, ..ARTIFACT };
                let become_robots = Effect::LaneW4cBecome(W4cBecomeEffect::Become(W4cBecomeWho::Targets, &ROBOT));
                // "Any number": at most twenty.
                on(d, When::Enters, vec![yours; 20], vec![become_robots]);
                d.triggers.last_mut().expect("just added").ability.min_targets = Some(0);
                let artifact_creatures = W4cP2Who { artifact: true, ..W4cP2Who::YOUR_CREATURES };
                d.mana_ext.w4c_p2.grant(artifact_creatures, melee());
                let keywords = Keywords::TRAMPLE.with(Keywords::HASTE);
                static_on(d, Scope::YourArtifactCreatures, false, keywords);
            },
        ),
        _ => None,
    }
}

/// The cards scripted in this module.
pub const W4_C_LAST3_SCRIPTED: &[&str] = &[
    "Glory to the Empire!",
    "Frenetic Sliver",
    "Level Up",
    "Depthshaker Titan",
];
