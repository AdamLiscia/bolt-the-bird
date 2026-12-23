//! Part 3 (lane PD): staples, simple burn and draw, pain lands. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_staples.rs. Every target is the player's choice.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPdEffect;

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

/// "[This] deals N damage to [target]."
fn burn(d: &mut CardDef, f: Filter, n: i32) {
    spell(d, vec![f], vec![damage(n, Recipient::Target(0))]);
}

/// "This land enters tapped." / "{T}: Add {C}." / "{T}: Add {A} or {B}. This land deals 1
/// damage to you."
fn tapped_pain(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::of(&[a, b])
    });
    d.pain_colored = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- staples ----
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
        // ---- simple burn ----
        "Lightning Strike" => s(&[
                "Lightning Strike deals 3 damage to any target.",
            ], |d, _| burn(d, Filter::ANY, 3)),
        "Gut Shot" => s(&[
                "Gut Shot deals 1 damage to any target.",
            ], |d, _| burn(d, Filter::ANY, 1)),
        "Shock" => s(&[
                "Shock deals 2 damage to any target.",
            ], |d, _| burn(d, Filter::ANY, 2)),
        "Flame Slash" => s(&[
                "Flame Slash deals 4 damage to target creature.",
            ], |d, _| burn(d, CREATURE, 4)),
        "Scorching Shot" => s(&[
                "Scorching Shot deals 5 damage to target creature.",
            ], |d, _| burn(d, CREATURE, 5)),
        "Repulsor Rays" => s(&[
                "Repulsor Rays deals 3 damage to target creature.",
            ], |d, _| burn(d, CREATURE, 3)),
        "Bathe in Dragonfire" => s(&[
                "Bathe in Dragonfire deals 4 damage to target creature.",
            ], |d, _| burn(d, CREATURE, 4)),
        "Last Kiss" => s(&[
                "Last Kiss deals 2 damage to target creature and you gain 2 life.",
            ], |d, _| {
            let gain = Effect::GainLife { who: Who::You, n: 2 };
            spell(d, vec![CREATURE], vec![damage(2, Recipient::Target(0)), gain]);
        }),
        "Judgment Bolt" => s(&[
                "Judgment Bolt deals 5 damage to target creature and X damage to that creature's controller, where X is the number of Equipment you control.",
            ], |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
            let x = LpPdEffect::DamageSlotControllerPerYourSubtype { slot: 0, subtype: "Equipment" };
            spell(d, vec![CREATURE], vec![damage(5, Recipient::Target(0)), lane(x)]);
        }),
        "Conduct Electricity" => s(&[
                "Conduct Electricity deals 6 damage to target creature and 2 damage to up to one target creature token.",
            ], |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
            let token = Filter { tokens_only: true, ..CREATURE };
            let mut a = Ability::new(
                vec![CREATURE, token],
                vec![damage(6, Recipient::Target(0)), damage(2, Recipient::Target(1))],
            );
            a.min_targets = Some(1); // "up to one target creature token"
            d.spell = Some(a);
        }),
        // ---- simple draw ----
        "Ancient Craving" => s(&[
                "You draw three cards and you lose 3 life.",
            ], |d, _| {
            spell(d, vec![], vec![draw(3), Effect::LoseLife { who: Who::You, n: 3 }])
        }),
        "Concentrate" => s(&[
                "Draw three cards.",
            ], |d, _| spell(d, vec![], vec![draw(3)])),
        "Brilliant Plan" => s(&[
                "Draw three cards.",
            ], |d, _| spell(d, vec![], vec![draw(3)])),
        "Reach Through Mists" => s(&[
                "Draw a card.",
            ], |d, _| spell(d, vec![], vec![draw(1)])),
        "Quick Study" => s(&[
                "Draw two cards.",
            ], |d, _| spell(d, vec![], vec![draw(2)])),
        "Divination" => s(&[
                "Draw two cards.",
            ], |d, _| spell(d, vec![], vec![draw(2)])),
        // ---- pain / horizon lands ----
        "Skyshroud Forest" => s(&[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{T}: Add {G} or {U}. This land deals 1 damage to you.",
            ], |d, _| tapped_pain(d, Color::Green, Color::Blue)),
        "Pine Barrens" => s(&[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{T}: Add {B} or {G}. This land deals 1 damage to you.",
            ], |d, _| tapped_pain(d, Color::Black, Color::Green)),
        "Caldera Lake" => s(&[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{T}: Add {U} or {R}. This land deals 1 damage to you.",
            ], |d, _| tapped_pain(d, Color::Blue, Color::Red)),
        "Centaur Garden" => s(&[
                "{T}: Add {G}. This land deals 1 damage to you.",
                "Threshold — {G}, {T}, Sacrifice this land: Target creature gets +3/+3 until end of turn. Activate only if there are seven or more cards in your graveyard.",
            ], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.pain_colored = true;
            let pump = Effect::Pump { slot: 0, power: 3, toughness: 3 };
            let n = activated(d, "{G}", true, vec![CREATURE], vec![pump]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].needs_threshold = true;
        }),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_P3_STAPLES_SCRIPTED: &[&str] = &[
    "Shalai, Voice of Plenty",
    "Dualcaster Mage",
    "Bartolomé del Presidio",
    "Haliya, Guided by Light",
    "Aurelia, the Law Above",
    "Lightning Strike",
    "Gut Shot",
    "Shock",
    "Flame Slash",
    "Scorching Shot",
    "Repulsor Rays",
    "Bathe in Dragonfire",
    "Last Kiss",
    "Judgment Bolt",
    "Conduct Electricity",
    "Ancient Craving",
    "Concentrate",
    "Brilliant Plan",
    "Reach Through Mists",
    "Quick Study",
    "Divination",
    "Skyshroud Forest",
    "Pine Barrens",
    "Caldera Lake",
    "Centaur Garden",
];
