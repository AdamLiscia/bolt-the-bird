//! Playgroup decks, Mac lane F: Cloud Strife (NL 398, commander Cloud, Ex-SOLDIER; equipment
//! voltron). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_f.rs. Engine pieces: bolt-core/src/game/lp_f.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpFEffect, LpFExt, LpSEffect, TriggerDoubler};

fn lpf(e: LpFEffect) -> Effect {
    Effect::LaneLpF(e)
}

/// An Equipment you control.
const YOUR_EQUIPMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    subtype: Some("Equipment"),
    controller: Controller::You,
    ..Filter::ANY
};

/// An Aura or Equipment you control.
const YOUR_AURA_OR_EQUIPMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    subtypes_any: &["Aura", "Equipment"],
    controller: Controller::You,
    ..Filter::ANY
};

/// "Equipped creature gets +P/+T [and has <keywords>]." plus "Equip {cost}".
fn equipment(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords, cost: &str) {
    attached(d, false, power, toughness, keywords);
    equip(d, cost);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Loxodon Warhammer" => s(
            &["Equipped creature gets +3/+0 and has trample and lifelink.", "Equip {3}"],
            |d, _| equipment(d, 3, 0, Keywords::TRAMPLE.with(Keywords::LIFELINK), "{3}"),
        ),
        "Steelshaper's Gift" => s(
            &["Search your library for an Equipment card, reveal that card, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::Subtype("Equipment"), SearchTo::Hand)]),
        ),
        "Stoneforge Mystic" => s(
            &[
                "When this creature enters, you may search your library for an Equipment card, reveal it, put it into your hand, then shuffle.",
                "{1}{W}, {T}: You may put an Equipment card from your hand onto the battlefield.",
            ],
            |d, _| {
                let find = search(SearchFor::Subtype("Equipment"), SearchTo::Hand);
                may(d, When::Enters, vec![], vec![find]);
                activated(d, "{1}{W}", true, vec![], vec![lpf(LpFEffect::MayPutEquipmentFromHand)]);
            },
        ),
        "Hammer of Nazahn" => s(
            &[
                "Whenever Hammer of Nazahn or another Equipment you control enters, you may attach that Equipment to target creature you control.",
                "Equipped creature gets +2/+0 and has indestructible.",
                "Equip {4}",
            ],
            |d, _| {
                // Sigarda's Aid's trigger (lane S): every Equipment you control entering, this one too.
                let it = Filter { triggering: true, ..ARTIFACT };
                let attach = Effect::LaneLpS(LpSEffect::AttachSlotTo { what: 0, to: 1 });
                may(d, When::LpSEquipmentYouControlEnters, vec![it, YOUR_CREATURE], vec![attach]);
                equipment(d, 2, 0, Keywords::INDESTRUCTIBLE, "{4}");
            },
        ),
        "Red XIII, Proud Warrior" => s(
            &[
                "Other modified creatures you control have vigilance and trample.",
                "Cosmo Memory \u{2014} When Red XIII enters, return target Aura or Equipment card from your graveyard to your hand.",
            ],
            |d, _| {
                // Red XIII has both itself, so the scope including it changes nothing.
                static_on(d, Scope::LpHModifiedYourCreatures, false, Keywords::VIGILANCE.with(Keywords::TRAMPLE));
                let card = Filter { subtypes_any: &["Aura", "Equipment"], ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Starting Town" => s(
            &[
                "This land enters tapped unless it's your first, second, or third turn of the game.",
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add one mana of any color.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&Color::ALL) });
                d.mana_ext.colored_life_cost = true;
                d.lp_f.enters_tapped_after_third_turn = true;
            },
        ),
        "Danitha Capashen, Paragon" => s(&["Aura and Equipment spells you cast cost {1} less to cast."], |d, _| {
            d.lp_f.spell_discount_subtypes = &["Aura", "Equipment"];
        }),
        "Bureau Headmaster" => s(
            &[
                "Equipment spells you cast cost {1} less to cast.",
                "Equip abilities you activate cost {1} less to activate.",
            ],
            |d, _| {
                d.lp_f.spell_discount_subtypes = &["Equipment"];
                d.lp_f.equip_discount = 1;
            },
        ),
        "Cid, Freeflier Pilot" => s(
            &[
                "Equipment and Vehicle spells you cast cost {1} less to cast.",
                "Jump \u{2014} During your turn, Cid has flying.",
                "{2}, {T}: Return target Equipment or Vehicle card from your graveyard to your hand.",
            ],
            |d, _| {
                d.lp_f.spell_discount_subtypes = &["Equipment", "Vehicle"];
                static_on(d, Scope::This, true, Keywords::FLYING);
                let card = Filter { subtypes_any: &["Equipment", "Vehicle"], ..graveyard_cards(false, Controller::You) };
                activated(d, "{2}", true, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Bruenor Battlehammer" => s(
            &[
                "Each creature you control gets +2/+0 for each Equipment attached to it.",
                "You may pay {0} rather than pay the equip cost of the first equip ability you activate each turn.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (2, Some(Scale::LpFEquipmentAttachedToIt));
                d.lp_f.first_equip_free_each_turn = true;
            },
        ),
        "Puresteel Paladin" => s(
            &[
                "Whenever an Equipment you control enters, you may draw a card.",
                "Metalcraft \u{2014} Equipment you control have equip {0} as long as you control three or more artifacts.",
            ],
            |d, _| {
                may(d, When::LpSEquipmentYouControlEnters, vec![], vec![draw(1)]);
                // Equip {0} beside their own equip abilities: the engine pays {0} for any of them.
                d.lp_f.metalcraft_equip_zero = true;
            },
        ),
        "Kellan, the Fae-Blooded // Birthright Boon" => s(
            &[
                "Other creatures you control get +1/+0 for each Aura and Equipment attached to Kellan.",
                "Omen: Search your library for an Aura or Equipment card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::LpFAuraOrEquipmentAttachedToThis));
                omen(d, Ability::new(vec![], vec![search(SearchFor::AuraOrEquipment, SearchTo::Hand)]));
                d.adventure = true;
            },
        ),
        "Cloud, Midgar Mercenary" => s(
            &[
                "When Cloud enters, search your library for an Equipment card, reveal it, put it into your hand, then shuffle.",
                "As long as Cloud is equipped, if a triggered ability of Cloud or an Equipment attached to it triggers, that ability triggers an additional time.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Equipment"), SearchTo::Hand)]);
                d.doubles_triggers_of = Some(TriggerDoubler::LpFSelfOrItsEquipmentWhileEquipped);
            },
        ),
        "Cloud, Planet's Champion" => s(
            &[
                "During your turn, as long as Cloud is equipped, it has double strike and indestructible.",
                "Equip abilities you activate that target Cloud cost {2} less to activate.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::DOUBLE_STRIKE.with(Keywords::INDESTRUCTIBLE));
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::LpFSourceEquipped);
                d.lp_f.equip_discount_targeting_self = 2;
            },
        ),
        "Cloud, Ex-SOLDIER" => s(
            &[
                "When Cloud enters, attach up to one target Equipment you control to it.",
                "Whenever Cloud attacks, draw a card for each equipped attacking creature you control. Then if Cloud has power 7 or greater, create two Treasure tokens.",
            ],
            |d, t| {
                let attach = up_to(vec![YOUR_EQUIPMENT], vec![lpf(LpFEffect::AttachSlotToSource(0))]);
                d.triggers.push(Trigger { when: When::Enters, ability: attach });
                let draw = lpf(LpFEffect::DrawPerEquippedAttacker);
                let treasures = lpf(LpFEffect::TwoTokensIfSourcePowerSevenOrMore { def: t.treasure });
                on(d, When::Attacks, vec![], vec![draw, treasures]);
            },
        ),
        "Codsworth, Handy Helper" => s(
            &[
                "Commanders you control have ward {2}.",
                "{T}: Add {W}{W}. Spend this mana only to cast Aura and/or Equipment spells.",
                "{T}: Attach target Aura or Equipment you control to target creature you control. Activate only as a sorcery.",
            ],
            |d, _| {
                d.lp_f.commanders_ward = 2;
                d.mana = Some(ManaSource::of(&[Color::White]));
                d.mana_amount = 2;
                d.lp_f.mana_only_aura_equipment = true;
                let attach = lpf(LpFEffect::AttachSlotTo { what: 0, to: 1 });
                let n = activated(d, "", true, vec![YOUR_AURA_OR_EQUIPMENT, YOUR_CREATURE], vec![attach]);
                d.activated[n].sorcery = true;
            },
        ),
        "Excalibur, Sword of Eden" => s(
            &[
                "This spell costs {X} less to cast, where X is the total mana value of historic permanents you control.",
                "Equipped creature gets +10/+0 and has vigilance.",
                "Equip legendary creature {2}",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpFHistoricManaValue);
                attached(d, false, 10, 0, Keywords::VIGILANCE);
                let legendary = Filter { legendary_only: true, ..YOUR_CREATURE };
                let n = activated(d, "{2}", false, vec![legendary], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Hexplate Wallbreaker" => s(
            &[
                "For Mirrodin!",
                "Equipped creature gets +2/+2.",
                "Whenever equipped creature attacks, if it's the first combat phase of the turn, untap each attacking creature. After this phase, there is an additional combat phase.",
                "Equip {3}{R}",
            ],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::Enters, vec![], vec![rebel, Effect::AttachToCreated]);
                let again = vec![Effect::UntapAttackersAndGrant(Keywords::NONE), Effect::AdditionalCombatAfterThisPhase];
                conditional(d, When::EquippedAttacks, Condition::FirstCombatOfTurn, vec![], again);
                equipment(d, 2, 2, Keywords::NONE, "{3}{R}");
            },
        ),
        "Buster Sword" => s(
            &[
                "Equipped creature gets +3/+2.",
                "Whenever equipped creature deals combat damage to a player, draw a card, then you may cast a spell from your hand with mana value less than or equal to that damage without paying its mana cost.",
                "Equip {2}",
            ],
            |d, _| {
                let free = lpf(LpFEffect::CastFromHandFreeMvAtMostAmount);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(1), free]);
                equipment(d, 3, 2, Keywords::NONE, "{2}");
            },
        ),
        "Nahiri, Forged in Fury" => s(
            &[
                "Affinity for Equipment",
                "Whenever an equipped creature you control attacks, exile the top card of your library. You may play that card this turn. You may cast Equipment spells this way without paying their mana costs.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerYouControl("Equipment"));
                let exile = lpf(LpFEffect::ExileTopPlayableEquipmentFree);
                on(d, When::LpFEquippedYouControlAttacks, vec![], vec![exile]);
            },
        ),
        "Akiri, Fearless Voyager" => s(
            &[
                "Whenever you attack a player with one or more equipped creatures, draw a card.",
                "{W}: You may unattach an Equipment from a creature you control. If you do, tap that creature and it gains indestructible until end of turn.",
            ],
            |d, _| {
                on(d, When::LpFYouAttackPlayerWithEquipped, vec![], vec![draw(1)]);
                activated(d, "{W}", false, vec![], vec![lpf(LpFEffect::UnattachEquipmentTapIndestructible)]);
            },
        ),
        "Ardenn, Intrepid Archaeologist" => s(
            &[
                "At the beginning of combat on your turn, you may attach any number of Auras and Equipment you control to target permanent or player.",
                "Partner",
            ],
            |d, _| {
                // "Partner" is deck building only (CR 702.124). "Any number" includes none, so the
                // "you may" is the decision's `No`.
                let to = Filter { creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                on(d, When::BeginCombatYourTurn, vec![to], vec![lpf(LpFEffect::AttachAnyNumberToSlot(0))]);
            },
        ),
        "Inventory Management" => s(
            &["Split second", "For each Aura and Equipment you control, you may attach it to a creature you control."],
            |d, _| {
                d.split_second = true;
                spell(d, vec![], vec![lpf(LpFEffect::AttachEachToYourCreature)]);
            },
        ),
        "Forge Anew" => s(
            &[
                "When this enchantment enters, return target Equipment card from your graveyard to the battlefield.",
                "During your turn, you may activate equip abilities any time you could cast an instant.",
                "You may pay {0} rather than pay the equip cost of the first equip ability you activate during each of your turns.",
            ],
            |d, _| {
                let card = Filter { subtype: Some("Equipment"), ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Reanimate(0)]);
                d.lp_f.instant_equip_your_turn = true;
                d.lp_f.first_equip_free_your_turn = true;
            },
        ),
        "Firion, Wild Rose Warrior" => s(
            &[
                "Equipped creatures you control have haste.",
                "Whenever a nontoken Equipment you control enters, create a token that's a copy of it, except it has \"This Equipment's equip abilities cost {2} less to activate.\" Sacrifice that token at the beginning of the next upkeep.",
            ],
            |d, _| {
                static_on(d, Scope::LpFYourEquippedCreatures, false, Keywords::HASTE);
                on(d, When::LpFNontokenEquipmentYouControlEnters, vec![], vec![lpf(LpFEffect::FirionCopy)]);
            },
        ),
        "Halvar, God of Battle // Sword of the Realms" => s(
            &[
                "Creatures you control that are enchanted or equipped have double strike.",
                "At the beginning of each combat, you may attach target Aura or Equipment attached to a creature you control to target creature you control.",
                "Back: Equipped creature gets +2/+0 and has vigilance.",
                "Back: Whenever equipped creature dies, return it to its owner's hand.",
                "Back: Equip {1}{W}",
            ],
            |d, _| {
                static_on(d, Scope::LpFYourEnchantedOrEquippedCreatures, false, Keywords::DOUBLE_STRIKE);
                let gear = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtypes_any: &["Aura", "Equipment"],
                    lpf_attached_to_your_creature: true,
                    ..Filter::ANY
                };
                let attach = lpf(LpFEffect::AttachSlotTo { what: 0, to: 1 });
                may(d, When::BeginCombatEachTurn, vec![gear, YOUR_CREATURE], vec![attach]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Sword of the Realms");
                equipment(b, 2, 0, Keywords::VIGILANCE, "{1}{W}");
                on(b, When::LpFEquippedDies, vec![], vec![lpf(LpFEffect::ReturnExtraToOwnersHand)]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_F_SCRIPTED: &[&str] = &[
    "Loxodon Warhammer",
    "Steelshaper's Gift",
    "Stoneforge Mystic",
    "Hammer of Nazahn",
    "Red XIII, Proud Warrior",
    "Starting Town",
    "Danitha Capashen, Paragon",
    "Bureau Headmaster",
    "Cid, Freeflier Pilot",
    "Bruenor Battlehammer",
    "Puresteel Paladin",
    "Kellan, the Fae-Blooded // Birthright Boon",
    "Cloud, Midgar Mercenary",
    "Cloud, Planet's Champion",
    "Cloud, Ex-SOLDIER",
    "Codsworth, Handy Helper",
    "Excalibur, Sword of Eden",
    "Hexplate Wallbreaker",
    "Buster Sword",
    "Nahiri, Forged in Fury",
    "Akiri, Fearless Voyager",
    "Ardenn, Intrepid Archaeologist",
    "Inventory Management",
    "Forge Anew",
    "Firion, Wild Rose Warrior",
    "Halvar, God of Battle // Sword of the Realms",
];
