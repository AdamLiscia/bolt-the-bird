//! Playgroup decks, Mac lane T: Light-Paws, Emperor's Voice (NL 160), the Auras and Aura helpers
//! that needed engine pieces. Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json.
//! Tests: tests/pg_lp_t.rs. Engine pieces: bolt-core/src/game/lp_t.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpTEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Retether" => s(
            &["Return each Aura card from your graveyard to the battlefield. Only creatures can be enchanted this way."],
            |d, _| {
                let back = LpTEffect::ReturnFromGraveyards { artifacts_and_enchantments: false, creatures_only: true };
                spell(d, vec![], vec![Effect::LaneLpT(back)]);
            },
        ),
        "Open the Vaults" => s(
            &["Return all artifact and enchantment cards from all graveyards to the battlefield under their owners' control."],
            |d, _| {
                let back = LpTEffect::ReturnFromGraveyards { artifacts_and_enchantments: true, creatures_only: false };
                spell(d, vec![], vec![Effect::LaneLpT(back)]);
            },
        ),
        "Mantle of the Ancients" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, return any number of target Aura and/or Equipment cards from your graveyard to the battlefield attached to enchanted creature.",
                "Enchanted creature gets +1/+1 for each Aura and Equipment attached to it.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                // "Any number": ten optional slots of one target word (as Eerie Interlude).
                let card = Filter { subtypes_any: &["Aura", "Equipment"], ..graveyard_cards(false, Controller::You) };
                let mut ability = Ability::new(vec![card; 10], vec![Effect::LaneLpT(LpTEffect::ReturnSlotsAttachedToEnchanted)]);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Enters, ability });
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerAuraOrEquipmentAttachedToIt);
            },
        ),
        "Flickerform" => s(
            &[
                "Enchant creature",
                "{2}{W}{W}: Exile enchanted creature and all Auras attached to it. At the beginning of the next end step, return that card to the battlefield under its owner's control. If you do, return the other cards exiled this way to the battlefield under their owners' control attached to that creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                activated(d, "{2}{W}{W}", false, vec![], vec![Effect::LaneLpT(LpTEffect::ExileEnchantedWithAurasReturnAtEnd)]);
            },
        ),
        "Hero of Iroas" => s(
            &[
                "Aura spells you cast cost {1} less to cast.",
                "Heroic \u{2014} Whenever you cast a spell that targets this creature, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Aura", 1));
                on(d, When::YouCastSpellTargetingThis, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Transcendent Envoy" => s(&["Aura spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Aura", 1));
        }),
        "Angelic Destiny" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +4/+4, has flying and first strike, and is an Angel in addition to its other types.",
                "When enchanted creature dies, return this card to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 4, 4, Keywords::FLYING.with(Keywords::FIRST_STRIKE));
                d.statics.last_mut().expect("just added").subtype = Some("Angel");
                // The trigger carries the creature's controller in a triggering slot (as Pattern of
                // Rebirth); the card goes back to its owner's hand from the graveyard.
                let controller = Filter { triggering: true, ..Filter::ANY };
                on(d, When::EnchantedCreatureDies, vec![controller], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Sunbond" => s(
            &["Enchant creature", "Enchanted creature has \"Whenever you gain life, put that many +1/+1 counters on this creature.\""],
            |d, _| lifegain_counters_aura(d),
        ),
        "Light of Promise" => s(
            &["Enchant creature", "Enchanted creature has \"Whenever you gain life, put that many +1/+1 counters on this creature.\""],
            |d, _| lifegain_counters_aura(d),
        ),
        "Umbra Mystic" => s(&["Auras attached to permanents you control have umbra armor."], |d, _| {
            d.zones.auras_have_umbra_armor = true;
        }),
        "Spirit Mantle" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1 and has protection from creatures."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.attached_type_protection = 1 << 1; // creatures (as Unquestioned Authority)
            },
        ),
        _ => None,
    }
}

/// Sunbond, Light of Promise: the enchanted creature's "Whenever you gain life, put that many
/// +1/+1 counters on this creature." (its controller's life gain, the creature in `extra`).
fn lifegain_counters_aura(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    on(
        d,
        When::EnchantedControllerGainsLife,
        vec![],
        vec![Effect::LaneLpT(LpTEffect::CountersAmountOnExtra)],
    );
}

pub const PG_LP_T_SCRIPTED: &[&str] = &[
    "Angelic Destiny",
    "Flickerform",
    "Hero of Iroas",
    "Light of Promise",
    "Mantle of the Ancients",
    "Open the Vaults",
    "Retether",
    "Spirit Mantle",
    "Sunbond",
    "Transcendent Envoy",
    "Umbra Mystic",
];
