//! Cards push 4, engine lane phases: cards unlocked by phasing, additional phases, group untaps and
//! the lane's one-offs (bolt-core game/w4c_phases.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_phases.rs.

use super::*;
use bolt_core::{W4cPhasesEffect, W4cPhasesGroup, W4cPhasesPhase};

/// A lane phases effect; every card using one, or a lane static or filter, turns the lane on.
fn lane(d: &mut CardDef, e: W4cPhasesEffect) -> Effect {
    d.mana_ext.w4c_phases.card = true;
    Effect::LaneW4cPhases(e)
}

/// "[scope] get +power/+toughness."
fn bonus(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    d.mana_ext.w4c_phases.card = true;
    static_on(d, scope, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    (st.power, st.toughness) = (power, toughness);
}

/// Enchant creature.
fn aura_on_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

/// "Target permanent", anyone's.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Phasing ----
        "Vanishing" => s(&["Enchant creature", "{U}{U}: Enchanted creature phases out."], |d, _| {
            aura_on_creature(d);
            let e = lane(d, W4cPhasesEffect::PhaseOutAttached);
            d.mana_ext.w4c_phases.remembers_attached = true;
            activated(d, "{U}{U}", false, vec![], vec![e]);
        }),
        "Oubliette" => s(
            &["When this enchantment enters, target creature phases out until this enchantment leaves the battlefield. Tap that creature as it phases in this way."],
            |d, _| {
                let e = lane(d, W4cPhasesEffect::PhaseOutUntilSourceLeaves { slot: 0, tapped: true });
                on(d, When::Enters, vec![CREATURE], vec![e]);
            },
        ),
        "Out of Time" => s(
            &[
                "When this enchantment enters, untap all creatures, then those creatures phase out until this enchantment leaves the battlefield. Put a time counter on this enchantment for each creature that phased out this way.",
                "Vanishing",
            ],
            |d, _| {
                let e = lane(d, W4cPhasesEffect::UntapAndPhaseOutAllCreaturesUntilSourceLeaves);
                on(d, When::Enters, vec![], vec![e]);
                // Vanishing without a number (CR 702.63b): the upkeep trigger only.
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::VanishingTick]);
            },
        ),
        // ---- Additional phases ----
        "Full Throttle" => s(
            &[
                "After this main phase, there are two additional combat phases.",
                "At the beginning of each combat this turn, untap all creatures that attacked this turn.",
            ],
            |d, _| {
                let phases = lane(d, W4cPhasesEffect::AdditionalPhases { phase: W4cPhasesPhase::Combat, n: 2 });
                let each = lane(d, W4cPhasesEffect::EachCombatThisTurn { trigger: 0 });
                let untap = lane(d, W4cPhasesEffect::UntapCreaturesThatAttacked);
                spell(d, vec![], vec![phases, each]);
                on(d, When::Never, vec![], vec![untap]);
            },
        ),
        "Sphinx of the Second Sun" => s(
            &["At the beginning of each of your postcombat main phases, there is an additional beginning phase after this phase."],
            |d, _| {
                let e = lane(d, W4cPhasesEffect::AdditionalPhases { phase: W4cPhasesPhase::Beginning, n: 1 });
                on(d, When::PostcombatMainYourTurn, vec![], vec![e]);
            },
        ),
        "Godo, Bandit Warlord" => s(
            &[
                "When Godo enters, you may search your library for an Equipment card, put it onto the battlefield, then shuffle.",
                "Whenever Godo attacks for the first time each turn, untap it and all Samurai you control. After this phase, there is an additional combat phase.",
            ],
            |d, _| {
                let find = search(SearchFor::Subtype("Equipment"), SearchTo::Battlefield { tapped: false });
                may(d, When::Enters, vec![], vec![find]);
                let untap = lane(d, W4cPhasesEffect::Untap(W4cPhasesGroup::SourceAndYourSubtype("Samurai")));
                on(
                    d,
                    When::AttacksFirstTimeEachTurn,
                    vec![],
                    vec![untap, Effect::AdditionalCombatAfterThisPhase],
                );
            },
        ),
        // ---- Statics ----
        "Murkfiend Liege" => s(
            &[
                "Other green creatures you control get +1/+1.",
                "Other blue creatures you control get +1/+1.",
                "Untap all green and/or blue creatures you control during each other player's untap step.",
            ],
            |d, _| {
                bonus(d, Scope::W4cPhasesOtherYourCreaturesOfColor(4), 1, 1); // green
                bonus(d, Scope::W4cPhasesOtherYourCreaturesOfColor(1), 1, 1); // blue
                d.mana_ext.w4c_phases.others_untap = Some(W4cPhasesGroup::YourGreenOrBlueCreatures);
            },
        ),
        "Druid's Familiar" => s(
            &["Soulbond", "As long as this creature is paired with another creature, each of those creatures gets +2/+2."],
            |d, _| {
                // Soulbond as Tandem Lookout's (pg_d2).
                may(d, When::Enters, vec![], vec![Effect::SoulbondPairOnEnter]);
                let it = Filter { triggering: true, ..CREATURE };
                may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::SoulbondPairWith(0)]);
                bonus(d, Scope::W4cPhasesSoulbondPair, 2, 2);
            },
        ),
        // ---- One-offs ----
        "Goblin Welder" => s(
            &["{T}: Choose target artifact a player controls and target artifact card in that player's graveyard. If both targets are still legal as this ability resolves, that player simultaneously sacrifices the artifact and returns the artifact card to the battlefield."],
            |d, _| {
                let artifact = Filter { w4c_phases_swap: 1, ..ARTIFACT };
                let card = Filter { w4c_phases_swap: 2, ..graveyard_cards(false, Controller::Any) };
                let e = lane(d, W4cPhasesEffect::SwapArtifactWithGraveyard);
                activated(d, "", true, vec![artifact, card], vec![e]);
            },
        ),
        "Overmaster" => s(&["The next instant or sorcery spell you cast this turn can't be countered.", "Draw a card."], |d, _| {
            let e = lane(d, W4cPhasesEffect::NextInstantOrSorceryUncounterable);
            spell(d, vec![], vec![e, draw(1)]);
        }),
        // The two permanents are the first target slots, so the number of damaged targets can vary
        // after them (CR 601.2c: all of a spell's targets are chosen in one step).
        "Magma Opus" => s(
            &[
                "Magma Opus deals 4 damage divided as you choose among any number of targets. Tap two target permanents. Create a 4/4 blue and red Elemental creature token. Draw two cards.",
                "{U/R}{U/R}, Discard this card: Create a Treasure token.",
            ],
            |d, t| {
                let hurt = lane(d, W4cPhasesEffect::DividedDamageAfterSkipped);
                d.mana_ext.w4c_phases.divide_skips = 2;
                let elemental = Effect::CreateToken { who: Who::You, def: t.grown("elemental_4_4_blue_red"), n: 1 };
                let mut targets = vec![PERMANENT; 2];
                targets.extend([Filter::ANY; 4]);
                let mut a = Ability::new(targets, vec![hurt, Effect::Tap(0), Effect::Tap(1), elemental, draw(2)]);
                a.min_targets = Some(2);
                a.divide = 4;
                d.spell = Some(a);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let n = activated(d, "{U/R}{U/R}", false, vec![], vec![treasure]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_PHASES_SCRIPTED: &[&str] = &[
    "Vanishing",
    "Oubliette",
    "Out of Time",
    "Full Throttle",
    "Sphinx of the Second Sun",
    "Godo, Bandit Warlord",
    "Murkfiend Liege",
    "Druid's Familiar",
    "Goblin Welder",
    "Overmaster",
    "Magma Opus",
];
