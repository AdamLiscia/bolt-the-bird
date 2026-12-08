//! Part 3 (lane PD): staples, simple burn and draw, pain lands. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_staples.rs. Every target is the player's choice.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPdEffect;

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- staples ----
        "Windfall" => s(&[
                "Each player discards their hand, then draws cards equal to the greatest number of cards a player discarded this way.",
            ], |d, _| spell(d, vec![], vec![lane(LpPdEffect::Windfall)])),
        "Reality Shift" => s(&[
                "Exile target creature. Its controller manifests the top card of their library.",
            ], |d, _| {
            spell(d, vec![CREATURE], vec![lane(LpPdEffect::ExileThenControllerManifests(0))])
        }),
        "Shalai, Voice of Plenty" => s(&[
                "You, planeswalkers you control, and other creatures you control have hexproof.",
                "{4}{G}{G}: Put a +1/+1 counter on each creature you control.",
            ], |d, _| {
            d.player_hexproof = true;
            static_on(d, Scope::OtherYourCreatures, false, Keywords::HEXPROOF);
            static_on(d, Scope::LpPdYourPlaneswalkers, false, Keywords::HEXPROOF);
            activated(d, "{4}{G}{G}", false, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
        }),
        "Dualcaster Mage" => s(&[
                "When this creature enters, copy target instant or sorcery spell. You may choose new targets for the copy.",
            ], |d, _| {
            let spell = Filter { spell_instant_or_sorcery: true, ..SPELL };
            on(d, When::Enters, vec![spell], vec![Effect::CopyTargetSpell(0)]);
        }),
        "Bartolomé del Presidio" => s(&[
                "Sacrifice another creature or artifact: Put a +1/+1 counter on Bartolomé del Presidio.",
            ], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_artifact_or_creature = true;
            d.activated[n].sacrifice_another = true;
        }),
        "Rancor" => s(&[
                "Enchant creature",
                "Enchanted creature gets +2/+0 and has trample.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 0, Keywords::TRAMPLE);
            // CR 700.4: "put into a graveyard from the battlefield" is `When::Dies` for any permanent.
            on(d, When::Dies, vec![], vec![Effect::ReturnSelfToHand]);
        }),
        "The Locust God" => s(&[
                "Whenever you draw a card, create a 1/1 blue and red Insect creature token with flying and haste.",
                "{2}{U}{R}: Draw a card, then discard a card.",
                "When The Locust God dies, return it to its owner's hand at the beginning of the next end step.",
            ], |d, t| {
            let insect = Effect::CreateToken { who: Who::You, def: t.insect_ur_flying_haste, n: 1 };
            on(d, When::YouDraw, vec![], vec![insect]);
            activated(d, "{2}{U}{R}", false, vec![], vec![draw(1), discard(1)]);
            on(d, When::Dies, vec![], vec![Effect::ReturnSelfFromGraveyardToHandAtNextEnd]);
        }),
        "Haliya, Guided by Light" => s(&[
                "Whenever Haliya or another creature or artifact you control enters, you gain 1 life.",
                "At the beginning of your end step, draw a card if you've gained 3 or more life this turn.",
                "Warp {W}",
            ], |d, _| {
            let gain = Effect::GainLife { who: Who::You, n: 1 };
            on(d, When::Enters, vec![], vec![gain]);
            on(d, When::AnotherCreatureOrArtifactYouControlEnters, vec![], vec![gain]);
            let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
            conditional(d, When::EndStep { your_turn_only: true }, gained, vec![], vec![draw(1)]);
            d.warp = ManaCost::parse("{W}");
        }),
        "Aurelia, the Law Above" => s(&[
                "Whenever a player attacks with three or more creatures, you draw a card.",
                "Whenever a player attacks with five or more creatures, Aurelia deals 3 damage to each of your opponents and you gain 3 life.",
            ], |d, _| {
            // CR 508.1: the attackers are declared before `When::PlayerAttacks` fires.
            let three = vec![lane(LpPdEffect::GateAttackersAtLeast(3)), draw(1)];
            on(d, When::PlayerAttacks, vec![], three);
            let five = vec![
                lane(LpPdEffect::GateAttackersAtLeast(5)),
                damage(3, Recipient::EachOpponent),
                Effect::GainLife { who: Who::You, n: 3 },
            ];
            on(d, When::PlayerAttacks, vec![], five);
        }),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_P3_STAPLES_SCRIPTED: &[&str] = &[
    "Windfall",
    "Reality Shift",
    "Shalai, Voice of Plenty",
    "Dualcaster Mage",
    "Bartolomé del Presidio",
    "Rancor",
    "The Locust God",
    "Haliya, Guided by Light",
    "Aurelia, the Law Above",
];
