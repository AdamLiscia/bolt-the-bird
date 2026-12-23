//! Part 3 (lane PD): simple removal and simple counterspells. Card text: assets/CMD_oracle.json.
//! Tests: tests/pg_p3_interact.rs. Every target is the caster's choice (CR 601.2c).
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPdCheck, LpPdEffect};

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

/// No permanent types and no players: set the ones a card names.
const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const ENCHANTMENT: Filter = Filter {
    enchantments: true,
    ..NOTHING
};
const LAND: Filter = Filter {
    lands: true,
    ..NOTHING
};
const PERMANENT: Filter = Filter {
    any_permanent: true,
    ..NOTHING
};
const CREATURE_OR_PLANESWALKER: Filter = Filter {
    creatures: true,
    planeswalkers: true,
    ..NOTHING
};

fn creature(check: LpPdCheck) -> Filter {
    Filter {
        lp_pd_check: check,
        ..CREATURE
    }
}

fn spell_check(check: LpPdCheck) -> Filter {
    Filter {
        lp_pd_check: check,
        ..SPELL
    }
}

fn destroy(d: &mut CardDef, f: Filter) {
    spell(d, vec![f], vec![Effect::Destroy(0)]);
}

fn exile(d: &mut CardDef, f: Filter) {
    spell(d, vec![f], vec![Effect::Exile(0)]);
}

fn counter(d: &mut CardDef, f: Filter) {
    spell(d, vec![f], vec![Effect::Counter(0)]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- destroy ----
        "Disenchant" => s(&[
                "Destroy target artifact or enchantment.",
            ], |d, _| destroy(d, ARTIFACT_OR_ENCHANTMENT)),
        "Naturalize" => s(&[
                "Destroy target artifact or enchantment.",
            ], |d, _| destroy(d, ARTIFACT_OR_ENCHANTMENT)),
        "Fracture" => s(&[
                "Destroy target artifact, enchantment, or planeswalker.",
            ], |d, _| {
            destroy(d, Filter { planeswalkers: true, ..ARTIFACT_OR_ENCHANTMENT })
        }),
        "Murder" => s(&[
                "Destroy target creature.",
            ], |d, _| destroy(d, CREATURE)),
        "Bilbo's Deadly Slice" => s(&[
                "Destroy target creature.",
            ], |d, _| destroy(d, CREATURE)),
        "Shoot the Sheriff" => s(&[
                "Destroy target non-outlaw creature.",
            ], |d, _| destroy(d, creature(LpPdCheck::NonOutlaw))),
        "Power Word Kill" => s(&[
                "Destroy target non-Angel, non-Demon, non-Devil, non-Dragon creature.",
            ], |d, _| {
            destroy(d, creature(LpPdCheck::NotAngelDemonDevilDragon))
        }),
        "Victim of Night" => s(&[
                "Destroy target non-Vampire, non-Werewolf, non-Zombie creature.",
            ], |d, _| {
            destroy(d, creature(LpPdCheck::NotVampireWerewolfZombie))
        }),
        "Eyeblight's Ending" => s(&[
                "Destroy target non-Elf creature.",
            ], |d, _| {
            destroy(d, Filter { not_subtype: Some("Elf"), ..CREATURE })
        }),
        "Desert Twister" => s(&[
                "Destroy target permanent.",
            ], |d, _| destroy(d, PERMANENT)),
        "Cut Down" => s(&[
                "Destroy target creature with total power and toughness 5 or less.",
            ], |d, _| destroy(d, creature(LpPdCheck::TotalPowerToughnessAtMost5))),
        "Wrecking Ball" => s(&[
                "Destroy target creature or land.",
            ], |d, _| destroy(d, Filter { creatures: true, ..LAND })),
        "Ghastly Demise" => s(&[
                "Destroy target nonblack creature if its toughness is less than or equal to the number of cards in your graveyard.",
            ], |d, _| {
            destroy(d, Filter { not_color: Some(2), ..creature(LpPdCheck::ToughnessAtMostYourGraveyard) })
        }),
        "Dreadbore" => s(&[
                "Destroy target creature or planeswalker.",
            ], |d, _| destroy(d, CREATURE_OR_PLANESWALKER)),
        "Cast Down" => s(&[
                "Destroy target nonlegendary creature.",
            ], |d, _| destroy(d, Filter { nonlegendary: true, ..CREATURE })),
        "Wing Snare" => s(&[
                "Destroy target creature with flying.",
            ], |d, _| destroy(d, Filter { creature_needs_flying: true, ..CREATURE })),
        "Plummet" => s(&[
                "Destroy target creature with flying.",
            ], |d, _| destroy(d, Filter { creature_needs_flying: true, ..CREATURE })),
        "Vanquish the Weak" => s(&[
                "Destroy target creature with power 3 or less.",
            ], |d, _| {
            destroy(d, Filter { creature_max_power: Some(3), ..CREATURE })
        }),
        "Stone Rain" => s(&[
                "Destroy target land.",
            ], |d, _| destroy(d, LAND)),
        "Demolish" => s(&[
                "Destroy target artifact or land.",
            ], |d, _| destroy(d, Filter { artifacts: true, ..LAND })),
        "Repel Calamity" => s(&[
                "Destroy target creature with power or toughness 4 or greater.",
            ], |d, _| destroy(d, creature(LpPdCheck::PowerOrToughnessAtLeast4))),
        "Quiet Purity" => s(&[
                "Destroy target enchantment.",
            ], |d, _| destroy(d, ENCHANTMENT)),
        "Demystify" => s(&[
                "Destroy target enchantment.",
            ], |d, _| destroy(d, ENCHANTMENT)),
        "Puncturing Light" => s(&[
                "Destroy target attacking or blocking creature with power 3 or less.",
            ], |d, _| {
            destroy(d, Filter { lpo_attacking_or_blocking: true, creature_max_power: Some(3), ..CREATURE })
        }),
        "Fragmentize" => s(&[
                "Destroy target artifact or enchantment with mana value 4 or less.",
            ], |d, _| {
            destroy(d, Filter { max_mana_value: Some(4), ..ARTIFACT_OR_ENCHANTMENT })
        }),
        "Cradle to Grave" => s(&[
                "Destroy target nonblack creature that entered this turn.",
            ], |d, _| {
            destroy(d, Filter { not_color: Some(2), entered_this_turn: true, ..CREATURE })
        }),
        "Atraxa's Fall" => s(&[
                "Destroy target artifact, battle, enchantment, or creature with flying.",
            ], |d, _| {
            let f = Filter {
                creatures: true,
                creature_needs_flying: true,
                lp_pd_check: LpPdCheck::OrBattle,
                ..ARTIFACT_OR_ENCHANTMENT
            };
            destroy(d, f)
        }),
        "Assassinate" => s(&[
                "Destroy target tapped creature.",
            ], |d, _| destroy(d, Filter { tapped_only: true, ..CREATURE })),
        "Relic Crush" => s(&[
                "Destroy target artifact or enchantment and up to one other target artifact or enchantment.",
            ], |d, _| {
            d.mana_ext.w4c_bugs18.leaves_at_once = true;
            let mut a = Ability::new(
                vec![ARTIFACT_OR_ENCHANTMENT, ARTIFACT_OR_ENCHANTMENT],
                vec![Effect::Destroy(0), Effect::Destroy(1)],
            );
            a.min_targets = Some(1); // "and up to one other target"
            d.spell = Some(a);
        }),
        "Sundering Growth" => s(&[
                "Destroy target artifact or enchantment, then populate.",
            ], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), Effect::Populate])
        }),
        "Echoing Calm" => s(&[
                "Destroy target enchantment and all other enchantments with the same name as that enchantment.",
            ], |d, _| {
            let e = LpPdEffect::AndSameName { slot: 0, exile: false, tokens_of_controller: false };
            spell(d, vec![ENCHANTMENT], vec![lane(e)])
        }),
        "Roiling Terrain" => s(&[
                "Destroy target land, then Roiling Terrain deals damage to that land's controller equal to the number of land cards in that player's graveyard.",
            ], |d, _| {
            spell(d, vec![LAND], vec![lane(LpPdEffect::DestroyLandDamagePerGraveyardLands(0))])
        }),
        // ---- exile ----
        "Vanishing Verse" => s(&[
                "Exile target monocolored permanent.",
            ], |d, _| exile(d, Filter { monocolored: true, ..PERMANENT })),
        "Erase" => s(&[
                "Exile target enchantment.",
            ], |d, _| exile(d, ENCHANTMENT)),
        "Scour from Existence" => s(&[
                "Exile target permanent.",
            ], |d, _| exile(d, PERMANENT)),
        "Exorcise" => s(&[
                "Exile target artifact, enchantment, or creature with power 4 or greater.",
            ], |d, _| {
            exile(d, Filter { creatures: true, creature_min_power: Some(4), ..ARTIFACT_OR_ENCHANTMENT })
        }),
        "Wander Off" => s(&[
                "Exile target creature.",
            ], |d, _| exile(d, CREATURE)),
        "Revoke Existence" => s(&[
                "Exile target artifact or enchantment.",
            ], |d, _| exile(d, ARTIFACT_OR_ENCHANTMENT)),
        "Reciprocate" => s(&[
                "Exile target creature that dealt damage to you this turn.",
            ], |d, _| {
            exile(d, Filter { lpo_dealt_damage_to_you_this_turn: true, ..CREATURE })
        }),
        "Isolate" => s(&[
                "Exile target permanent with mana value 1.",
            ], |d, _| {
            exile(d, Filter { min_mana_value: Some(1), max_mana_value: Some(1), ..PERMANENT })
        }),
        "Grotesque Demise" => s(&[
                "Exile target creature with power 3 or less.",
            ], |d, _| {
            exile(d, Filter { creature_max_power: Some(3), ..CREATURE })
        }),
        "Epic Downfall" => s(&[
                "Exile target creature with mana value 3 or greater.",
            ], |d, _| exile(d, Filter { min_mana_value: Some(3), ..CREATURE })),
        "Trostani's Judgment" => s(&[
                "Exile target creature, then populate.",
            ], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Exile(0), Effect::Populate])
        }),
        "Legions to Ashes" => s(&[
                "Exile target nonland permanent an opponent controls and all tokens that player controls with the same name as that permanent.",
            ], |d, _| {
            let e = LpPdEffect::AndSameName { slot: 0, exile: true, tokens_of_controller: true };
            spell(d, vec![OPP_NONLAND], vec![lane(e)])
        }),
        // ---- flicker ----
        "Cloudshift" => s(&[
                "Exile target creature you control, then return that card to the battlefield under your control.",
            ], |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::BlinkSlot(0)])),
        "Flicker of Fate" => s(&[
                "Exile target creature or enchantment, then return it to the battlefield under its owner's control.",
            ], |d, _| {
            spell(d, vec![Filter { creatures: true, ..ENCHANTMENT }], vec![Effect::BlinkSlotToOwner(0)])
        }),
        "Planar Incision" => s(&[
                "Exile target artifact or creature, then return it to the battlefield under its owner's control with a +1/+1 counter on it.",
            ], |d, _| {
            let f = Filter { creatures: true, artifacts: true, ..NOTHING };
            spell(d, vec![f], vec![lane(LpPdEffect::BlinkToOwnerWithCounter(0))])
        }),
        // ---- counters ----
        "Cancel" => s(&[
                "Counter target spell.",
            ], |d, _| counter(d, SPELL)),
        "Dispel" => s(&[
                "Counter target instant spell.",
            ], |d, _| counter(d, spell_check(LpPdCheck::InstantSpell))),
        "Miscast" => s(&[
                "Counter target instant or sorcery spell unless its controller pays {3}.",
            ], |d, _| {
            spell(d, vec![Filter { spell_instant_or_sorcery: true, ..SPELL }], vec![Effect::CounterUnlessPays(0, 3, 3)])
        }),
        "Disallow" => s(&[
                "Counter target spell, activated ability, or triggered ability.",
            ], |d, _| {
            spell(d, vec![Filter { abilities: true, ..SPELL }], vec![Effect::CounterSpellOrAbility(0)])
        }),
        "Stifle" => s(&[
                "Counter target activated or triggered ability.",
            ], |d, _| {
            let f = Filter { abilities: true, spells: false, ..SPELL };
            spell(d, vec![f], vec![Effect::CounterSpellOrAbility(0)])
        }),
        "Tale's End" => s(&[
                "Counter target activated ability, triggered ability, or legendary spell.",
            ], |d, _| {
            let f = Filter { abilities: true, ..spell_check(LpPdCheck::LegendarySpell) };
            spell(d, vec![f], vec![Effect::CounterSpellOrAbility(0)])
        }),
        "Mana Tithe" => s(&[
                "Counter target spell unless its controller pays {1}.",
            ], |d, _| spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)])),
        "Force Spike" => s(&[
                "Counter target spell unless its controller pays {1}.",
            ], |d, _| spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)])),
        "Quench" => s(&[
                "Counter target spell unless its controller pays {2}.",
            ], |d, _| spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 2)])),
        "Spell Stutter" => s(&[
                "Counter target spell unless its controller pays {2} plus an additional {1} for each Faerie you control.",
            ], |d, _| {
            let e = LpPdEffect::CounterUnlessPaysPlusPerSubtype { slot: 0, n: 2, subtype: "Faerie" };
            spell(d, vec![SPELL], vec![lane(e)])
        }),
        "Guttural Response" => s(&[
                "Counter target blue instant spell.",
            ], |d, _| {
            counter(d, Filter { color: Some(1), ..spell_check(LpPdCheck::InstantSpell) })
        }),
        "Remove Soul" => s(&[
                "Counter target creature spell.",
            ], |d, _| counter(d, Filter { spell_creature: Some(true), ..SPELL })),
        "Stern Scolding" => s(&[
                "Counter target creature spell with power or toughness 2 or less.",
            ], |d, _| {
            counter(d, spell_check(LpPdCheck::CreatureSpellPowerOrToughnessAtMost2))
        }),
        "Spell Snare" => s(&[
                "Counter target spell with mana value 2.",
            ], |d, _| {
            counter(d, Filter { max_mana_value: Some(2), spell_min_mana_value: Some(2), ..SPELL })
        }),
        "Minor Misstep" => s(&[
                "Counter target spell with mana value 1 or less.",
            ], |d, _| counter(d, Filter { max_mana_value: Some(1), ..SPELL })),
        "Rebuff the Wicked" => s(&[
                "Counter target spell that targets a permanent you control.",
            ], |d, _| {
            counter(d, Filter { targets_your_permanent: true, ..SPELL })
        }),
        "Turn Aside" => s(&[
                "Counter target spell that targets a permanent you control.",
            ], |d, _| counter(d, Filter { targets_your_permanent: true, ..SPELL })),
        "Avoid Fate" => s(&[
                "Counter target instant or Aura spell that targets a permanent you control.",
            ], |d, _| {
            counter(d, Filter { targets_your_permanent: true, ..spell_check(LpPdCheck::InstantOrAuraSpell) })
        }),
        "Annul" => s(&[
                "Counter target artifact or enchantment spell.",
            ], |d, _| counter(d, spell_check(LpPdCheck::ArtifactOrEnchantmentSpell))),
        "Neutralizing Blast" => s(&[
                "Counter target multicolored spell.",
            ], |d, _| counter(d, spell_check(LpPdCheck::Multicolored))),
        "Flashfreeze" => s(&[
                "Counter target red or green spell.",
            ], |d, _| counter(d, spell_check(LpPdCheck::RedOrGreen))),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_P3_INTERACT_SCRIPTED: &[&str] = &[
    "Disenchant",
    "Naturalize",
    "Fracture",
    "Murder",
    "Bilbo's Deadly Slice",
    "Shoot the Sheriff",
    "Power Word Kill",
    "Victim of Night",
    "Eyeblight's Ending",
    "Desert Twister",
    "Cut Down",
    "Wrecking Ball",
    "Ghastly Demise",
    "Dreadbore",
    "Cast Down",
    "Wing Snare",
    "Plummet",
    "Vanquish the Weak",
    "Stone Rain",
    "Demolish",
    "Repel Calamity",
    "Quiet Purity",
    "Demystify",
    "Puncturing Light",
    "Fragmentize",
    "Cradle to Grave",
    "Atraxa's Fall",
    "Assassinate",
    "Relic Crush",
    "Sundering Growth",
    "Echoing Calm",
    "Roiling Terrain",
    "Vanishing Verse",
    "Erase",
    "Scour from Existence",
    "Exorcise",
    "Wander Off",
    "Revoke Existence",
    "Reciprocate",
    "Isolate",
    "Grotesque Demise",
    "Epic Downfall",
    "Trostani's Judgment",
    "Legions to Ashes",
    "Cloudshift",
    "Flicker of Fate",
    "Planar Incision",
    "Cancel",
    "Dispel",
    "Miscast",
    "Disallow",
    "Stifle",
    "Tale's End",
    "Mana Tithe",
    "Force Spike",
    "Quench",
    "Spell Stutter",
    "Guttural Response",
    "Remove Soul",
    "Stern Scolding",
    "Spell Snare",
    "Minor Misstep",
    "Rebuff the Wicked",
    "Turn Aside",
    "Avoid Fate",
    "Annul",
    "Neutralizing Blast",
    "Flashfreeze",
];
