//! Cards push 4 core, lane fill1: six cards that held up precon decks. Engine:
//! bolt-core/src/game/w4c_fill1.rs. Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_fill1.rs.

use super::*;
use bolt_core::{
    W4cActcostEffect, W4cAtktrigWhen, W4cAtktrigWho, W4cCond, W4cCondCount, W4cCondWho, W4cFill1Effect,
    W4cTargetsRule,
};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const fn fill1(e: W4cFill1Effect) -> Effect {
    Effect::LaneW4cFill1(e)
}

/// "Up to one target [f]", the next one being "up to one target [something else]".
const fn or_not(f: Filter) -> Filter {
    let w4c = W4cTargetsRule {
        skippable: true,
        ..W4cTargetsRule::NONE
    };
    Filter { w4c, ..f }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "The Warring Triad" => s(
            &[
                "As long as there are fewer than eight cards in your graveyard, The Warring Triad isn't a creature.",
                "{T}, Mill a card: Target player adds one mana of any color.",
            ],
            |d, _| {
                const EIGHT: W4cCond = W4cCond::AtLeast(W4cCondWho::You, W4cCondCount::GraveyardCards, 8);
                d.mana_ext.w4c_cond.card = true;
                d.mana_ext.w4c_cond.cond2.creature_only_while = Some(&EIGHT);
                let add = Effect::LaneW4cActcost(W4cActcostEffect::TargetPlayerAddsOneOfAnyColor(0));
                let n = activated(d, "", true, vec![Filter::PLAYER], vec![add]);
                d.activated[n].w4c_actcost.mill = 1;
            },
        ),
        "Jeskai Infiltrator" => s(
            &[
                "This creature can't be blocked as long as you control no other creatures.",
                "When this creature deals combat damage to a player, exile it and the top card of your library in a face-down pile, shuffle that pile, then manifest those cards.",
            ],
            |d, _| {
                const ALONE: W4cCond = W4cCond::AtMost(W4cCondWho::You, W4cCondCount::OtherCreatures, 0);
                d.mana_ext.w4c_cond.card = true;
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W4cCond(&ALONE));
                d.mana_ext.w4c_facedown.card = true;
                let hide = fill1(W4cFill1Effect::ExilePileManifest);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![hide]);
            },
        ),
        "Demonic Covenant" => s(
            &[
                "Whenever one or more Demons you control attack a player, you draw a card and lose 1 life.",
                "At the beginning of your end step, create a 5/5 black Demon creature token with flying, then mill two cards. If two cards that share all their card types were milled this way, sacrifice this enchantment.",
            ],
            |d, t| {
                let who = W4cAtktrigWho {
                    subtype: Some("Demon"),
                    ..W4cAtktrigWho::YOURS
                };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::SomeAttackAPlayer { at_least: 1, who });
                on(d, attack, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
                let demon = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("demon_5_5_black_flying"),
                    n: 1,
                };
                let mill = fill1(W4cFill1Effect::MillTwoSacrificeIfTypesShared);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![demon, mill]);
            },
        ),
        "Convert to Slime" => s(
            &[
                "Destroy up to one target artifact, up to one target creature, and up to one target enchantment.",
                "Delirium — Then if there are four or more card types among cards in your graveyard, create an X/X green Ooze creature token, where X is the total mana value of permanents destroyed this way.",
            ],
            |d, t| {
                d.mana_ext.w4c_cond.card = true;
                let words = vec![or_not(ARTIFACT), or_not(CREATURE), or_not(ENCHANTMENT)];
                // The token's X/X is set as it's created.
                let ooze = t.grown("ooze_1_1_green");
                let melt = fill1(W4cFill1Effect::DestroyTargetsThenOoze { ooze });
                d.spell = Some(up_to(words, vec![melt]));
            },
        ),
        "Akoum Hellkite" => s(
            &["Landfall — Whenever a land you control enters, this creature deals 1 damage to any target. If that land is a Mountain, this creature deals 2 damage instead."],
            |d, _| {
                let burn = fill1(W4cFill1Effect::DamageByLand { subtype: "Mountain" });
                on(d, When::W4cFill1LandYouControlEnters, vec![Filter::ANY], vec![burn]);
            },
        ),
        "Odric, Lunarch Marshal" => s(
            &["At the beginning of each combat, creatures you control gain first strike until end of turn if a creature you control has first strike. The same is true for flying, deathtouch, double strike, haste, hexproof, indestructible, lifelink, menace, reach, skulk, trample, and vigilance."],
            |d, _| on(d, When::BeginCombatEachTurn, vec![], vec![fill1(W4cFill1Effect::ShareKeywords)]),
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const W4_C_FILL1_SCRIPTED: &[&str] = &[
    "The Warring Triad",
    "Jeskai Infiltrator",
    "Demonic Covenant",
    "Convert to Slime",
    "Akoum Hellkite",
    "Odric, Lunarch Marshal",
];
