//! Cards push 4, core piece "reduce": the precons' last cost reductions (bolt-core game/w3c_d.rs and
//! game/w4c_reduce.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_reduce.rs.

use super::*;
use bolt_core::{
    LpHEffect, W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCond, W3cDCount, W4cReduceEffect,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Tamiyo's Logbook" => s(
            &["{5}{U}, {T}: Draw a card. This ability costs {1} less to activate for each other artifact you control."],
            |d, _| {
                let n = activated(d, "{5}{U}", true, vec![], vec![draw(1)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::OtherArtifactsYouControl, 1));
            },
        ),
        "Professor Hojo" => s(
            &[
                "The first activated ability you activate during your turn that targets a creature you control costs {2} less to activate.",
                "Whenever one or more creatures you control become the target of an activated ability, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                let first = W3cDAbilities::FirstTargetingYourCreature;
                d.mana_ext.w3c_d.ability_costs.push(W3cDAbilityCost::less(first, W3cDAmount::Flat(2)));
                on(d, When::W4cReduceTargeted, vec![], vec![draw(1)]);
            },
        ),
        "Pteramander" => s(
            &[
                "Flying",
                "{7}{U}: Adapt 4. This ability costs {1} less to activate for each instant and sorcery card in your graveyard.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                let n = activated(d, "{7}{U}", false, vec![], vec![Effect::AdaptSelf(4)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::InstantsSorceriesInYourGraveyard, 1));
            },
        ),
        "Rumbleweed" => s(
            &[
                "This spell costs {1} less to cast for each land card in your graveyard.",
                "Reach, vigilance, trample",
                "When this creature enters, other creatures you control get +3/+3 and gain trample until end of turn.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::LandCardsInYourGraveyard, 1));
                d.keywords = d.keywords.with(Keywords::REACH).with(Keywords::VIGILANCE).with(Keywords::TRAMPLE);
                let pump = Effect::PumpOthersAndGrant { power: 3, toughness: 3, keywords: Keywords::TRAMPLE };
                on(d, When::Enters, vec![], vec![pump]);
            },
        ),
        "Blood for the Blood God!" => s(
            &[
                "This spell costs {1} less to cast for each creature that died this turn.",
                "Discard your hand, then draw eight cards. Blood for the Blood God! deals 8 damage to each opponent. Exile Blood for the Blood God!",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::CreaturesDiedThisTurn, 1));
                let burn = damage(8, Recipient::EachOpponent);
                spell(d, vec![], vec![Effect::YouDiscardHand, draw(8), burn, Effect::ExileSourceSpell]);
            },
        ),
        "Hour of Revelation" => s(
            &[
                "This spell costs {3} less to cast if there are ten or more nonland permanents on the battlefield.",
                "Destroy all nonland permanents.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::NonlandPermanents(10), 3));
                spell(d, vec![], vec![Effect::LaneLpH(LpHEffect::DestroyAllNonland)]);
            },
        ),
        "Arm-Mounted Anchor" => s(
            &[
                "Equipped creature gets +2/+2 and has menace.",
                "Whenever equipped creature deals combat damage to a player, draw two cards. Then discard two cards unless you discard a Pirate card.",
                "Equip {2}. This ability costs {2} less to activate if you have one or fewer cards in hand.",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::MENACE);
                let discard = Effect::LaneW4cReduce(W4cReduceEffect::DiscardTwoUnless("Pirate"));
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(2), discard]);
                equip(d, "{2}");
                let n = d.activated.len() - 1;
                d.activated[n].w3c_d_less = Some(W3cDAmount::If(W3cDCond::CardsInYourHandAtMost(1), 2));
            },
        ),
        _ => None,
    }
}

pub const W4_C_REDUCE_SCRIPTED: &[&str] = &[
    "Tamiyo's Logbook",
    "Professor Hojo",
    "Pteramander",
    "Rumbleweed",
    "Blood for the Blood God!",
    "Hour of Revelation",
    "Arm-Mounted Anchor",
];
