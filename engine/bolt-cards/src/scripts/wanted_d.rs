//! Wanted lane D (Spr3adsh33t's Jurassic Park dinosaur deck): the cards it needs that the CMD pool
//! can script with existing engine pieces (card-only, no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/wanted_d.rs. Zetalpa, Primal Dawn is keywords only
//! and needs no script.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Kogla, the Titan Ape's entering fight, and the enrage trigger as Illusory Ambusher's
        // "whenever this creature is dealt damage". Each fight is up to one target: the player may
        // decline. "Creature you don't control" is an opponent's (Kogla's `OPP_CREATURE`).
        "Apex Altisaur" => s(
            &[
                "When this creature enters, it fights up to one target creature you don't control.",
                "Enrage — Whenever this creature is dealt damage, it fights up to one target creature you don't control.",
            ],
            |d, _| {
                for when in [When::Enters, When::DealtDamage] {
                    d.triggers.push(Trigger { when, ability: up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]) });
                }
            },
        ),
        // The opponent-or-planeswalker slot as Collective Defiance's and Theater of Horrors'; the
        // creature slot is optional (Karn's Temporal Sundering's `min_targets: Some(1)`).
        "Burning Sun's Avatar" => s(
            &["When this creature enters, it deals 3 damage to target opponent or planeswalker and 3 damage to up to one target creature."],
            |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
                let opp_or_pw = Filter { creatures: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                let mut ability = Ability::new(
                    vec![opp_or_pw, CREATURE],
                    vec![damage(3, Recipient::Target(0)), damage(3, Recipient::Target(1))],
                );
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        // Reach and vigilance come from the oracle's keywords. Moria Marauder's trigger, once for
        // each Dinosaur that deals combat damage to a player.
        "Curious Altisaur" => s(
            &["Whenever a Dinosaur you control deals combat damage to a player, draw a card."],
            |d, _| {
                let when = When::YourCreatureOfSubtypesDealsCombatDamageToPlayer(&["Dinosaur"]);
                on(d, when, vec![], vec![draw(1)]);
            },
        ),
        // Double strike from the oracle's keywords. Agatha's `PumpOthersAndGrant` with +0/+0: the
        // other creatures you control as it resolves (CR 611.2c).
        "Goring Ceratops" => s(
            &["Whenever this creature attacks, other creatures you control gain double strike until end of turn."],
            |d, _| {
                let grant = Effect::PumpOthersAndGrant { power: 0, toughness: 0, keywords: Keywords::DOUBLE_STRIKE };
                on(d, When::Attacks, vec![], vec![grant]);
            },
        ),
        // Flying from the oracle's keywords; as Authority of the Consuls.
        "Kinjalli's Sunwing" => s(&["Creatures your opponents control enter tapped."], |d, _| {
            d.opponents_creatures_enter_tapped = true;
        }),
        // As Undergrowth Leopard.
        "Thrashing Brontodon" => s(&["{1}, Sacrifice this creature: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "{1}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // "This creature or another creature you control" is any creature you control entering,
        // itself included: `YourCreatureEntersWithPowerAtLeast` with no power floor fires for each
        // (the entering creature as the triggering object). The gain is Trostani's.
        "Verdant Sun's Avatar" => s(
            &["Whenever this creature or another creature you control enters, you gain life equal to that creature's toughness."],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                let when = When::YourCreatureEntersWithPowerAtLeast(i32::MIN);
                on(d, when, vec![it], vec![Effect::GainLifeEqualSlotToughness(0)]);
            },
        ),
        // Cyclone Summoner's cast-from-hand condition; Realm-Cloaked Giant's wrath with a subtype.
        "Wakening Sun's Avatar" => s(
            &["When this creature enters, if you cast it from your hand, destroy all non-Dinosaur creatures."],
            |d, _| {
                on_if(d, Condition::CastFromHand, vec![], vec![Effect::DestroyAllCreaturesExceptSubtype("Dinosaur")]);
            },
        ),
        _ => None,
    }
}

pub const WANTED_D_SCRIPTED: &[&str] = &[
    "Apex Altisaur",
    "Burning Sun's Avatar",
    "Curious Altisaur",
    "Goring Ceratops",
    "Kinjalli's Sunwing",
    "Thrashing Brontodon",
    "Verdant Sun's Avatar",
    "Wakening Sun's Avatar",
];
