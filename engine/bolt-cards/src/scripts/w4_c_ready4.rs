//! Push 4 core, lane ready4: cards whose pieces other lanes wrote (named at each card). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_ready4.rs.

use std::sync::Arc;

use super::*;
use bolt_core::effect::{W4cC2Effect, W4cC2Only, W4cC2Source, W4cC2Stack, W4cC2Times};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w4c_dmgtrig::W4cDmgtrigEffect;
use bolt_core::game::w4c_prevent::W4cPreventEffect;
use bolt_core::{
    LpPdSlot, P5Is, P5Static, W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCount, W3cDPermanents,
    W4cAddcostEffect, W4cBatchCounters, W4cBatchEffect, W4cBatchGroup, W4cBatchWhen, W4cObjects, W4cP2Gives,
    W4cP2Who, W4cPay, W4cPermanents, W4cRestrict2Effect, W4cRestrictEffect, W4cRestrictRule, W4cRestrictWhen,
    W4cRestrictWho,
};

const OPPONENT: Filter = Filter {
    creatures: false,
    planeswalkers: false,
    controller: Controller::Opponent,
    ..Filter::ANY
};
const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

/// "A creature named Gollum, Obsessed Stalker", whoever controls it.
static GOLLUM: W4cBatchGroup = W4cBatchGroup {
    named: Some("Gollum, Obsessed Stalker"),
    ..W4cBatchGroup::ANYONES
};
/// "One or more creatures you control with counters on them".
const WITH_COUNTERS: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
    counters: Some(W4cBatchCounters::Any),
    ..W4cBatchGroup::YOURS
});

/// The modes of `all` named by `set`, done in that order.
fn both(all: &[(Vec<Filter>, Vec<Effect>)], set: [usize; 2]) -> Ability {
    let part = |k: usize| &all[set[k]];
    Ability::new(
        [part(0).0.clone(), part(1).0.clone()].concat(),
        [part(0).1.clone(), part(1).1.clone()].concat(),
    )
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Lane p5's groups; with several Armies the player picks (`Decision::W3cPAmassArmy`, push 3).
        "Gleaming Overseer" => s(
            &[
                "When this creature enters, amass Zombies 1.",
                "Zombie tokens you control have hexproof and menace.",
            ],
            |d, t| {
                let amass = Effect::Amass { subtype: "Zombie", n: 1, def: t.grown("zombie_army") };
                on(d, When::Enters, vec![], vec![amass]);
                let who = P5Static::of(&[P5Is::You, P5Is::Token, P5Is::Subtype("Zombie")]);
                static_on(d, Scope::W4cP5(who), false, Keywords::HEXPROOF.with(Keywords::MENACE));
            },
        ),
        // Lane addcost's attacking tokens. "When you do" is trigger 1; each pair of modes is one choice,
        // done in printed order (CR 700.2, 608.2c).
        "Caesar, Legion's Emperor" => s(
            &[
                "Whenever you attack, you may sacrifice another creature. When you do, choose two \u{2014}",
                "\u{2022} Create two 1/1 red and white Soldier creature tokens with haste that are tapped and attacking.",
                "\u{2022} You draw a card and you lose 1 life.",
                "\u{2022} Caesar deals damage equal to the number of creature tokens you control to target opponent.",
            ],
            |d, t| {
                on(d, When::YouAttack, vec![], vec![Effect::MaySacrificeAnother, Effect::Reflexive(1)]);
                let soldier = Effect::LaneW4cAddcost(W4cAddcostEffect::CreateTokenAttacking { def: t.soldier_rw_haste });
                const TOKENS: N = N::Permanents(W::You, What { token: true, ..What::CREATURE });
                let hit = W3cAEffect::Run(TOKENS, Do::Damage(To::Slot(0))).effect();
                let all = [
                    (vec![], vec![soldier, soldier]),
                    (vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]),
                    (vec![OPPONENT], vec![hit]),
                ];
                let pairs = [[0, 1], [0, 2], [1, 2]].map(|set| both(&all, set));
                on_modal(d, When::Never, None, pairs.to_vec());
            },
        ),
        // Lane prevent's effect and lane addcost's flashback cost.
        "Prismatic Strands" => s(
            &[
                "Prevent all damage that sources of the color of your choice would deal this turn.",
                "Flashback\u{2014}Tap an untapped white creature you control.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::LaneW4cPrevent(W4cPreventEffect::ColorOfYourChoiceThisTurn)]);
                d.flashback = Some(ManaCost::default());
                let white = W4cPay::Tap(W4cPermanents::CreatureOfColor(Color::White as u8));
                d.mana_ext.w4c_addcost.flashback_objects = Some(W4cObjects::new(white, 1));
            },
        ),
        // Lane batch's memory of who was hit, and lane restrict's skulk.
        "Gollum, Obsessed Stalker" => s(
            &[
                "Skulk",
                "At the beginning of your end step, each opponent dealt combat damage this game by a creature named Gollum, Obsessed Stalker loses life equal to the amount of life you gained this turn.",
            ],
            |d, _| {
                let skulk = W4cRestrictRule::Skulk(W4cRestrictWho::THIS);
                d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, skulk));
                let drain = Effect::LaneW4cBatch(W4cBatchEffect::HitThisGameLoseLifeYouGained(&GOLLUM));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![drain]);
            },
        ),
        // Lane restrict2's counter of any kind, onto a target other than the first (`lp_pd_pair`), and
        // lane batch's trigger.
        "Tidus, Yuna's Guardian" => s(
            &[
                "At the beginning of combat on your turn, you may move a counter from target creature you control onto a second target creature you control.",
                "Cheer \u{2014} Whenever one or more creatures you control with counters on them deal combat damage to a player, you may draw a card and proliferate. Do this only once each turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_restrict.effects = true;
                let shift = W4cRestrict2Effect::MoveCounter { from: 0, to: 1 };
                let first = Filter { lp_pd_pair: 0x16, ..YOUR_CREATURE };
                let second = Filter { lp_pd_pair: 0x06, ..YOUR_CREATURE };
                let shift = Effect::LaneW4cRestrict(W4cRestrictEffect::Two(shift));
                may(d, When::BeginCombatYourTurn, vec![first, second], vec![shift]);
                let once = Effect::LaneW4cBatch(W4cBatchEffect::MayOnceEachTurn);
                on(d, When::W4cBatch(&WITH_COUNTERS), vec![], vec![once, draw(1), Effect::Proliferate]);
            },
        ),
        // Lane dmgtrig's effect.
        "Shellshock" => s(
            &["For each opponent, choose up to one target creature that player controls. Shellshock deals X damage to each of those creatures. You create a Mutagen token for each creature dealt damage this way."],
            |d, t| {
                let hit = W4cDmgtrigEffect::DamageXTokenEach { def: t.grown("mutagen") };
                let each = per_player(OPP_CREATURE, LpPdSlot::EachUpTo);
                d.spell = Some(up_to(each, vec![Effect::LaneW4cDmgtrig(hit)]));
            },
        ),
        // Lane actcost2's boast; what they cost is push 3's lane D (`W3cDAbilities::Boast`).
        "Dragonkin Berserker" => s(
            &[
                "Boast abilities you activate cost {1} less to activate for each Dragon you control.",
                "Boast \u{2014} {4}{R}: Create a 5/5 red Dragon creature token with flying.",
            ],
            |d, t| {
                let dragons = W3cDCount::YouControl(W3cDPermanents::Subtype("Dragon"));
                let less = W3cDAbilityCost::less(W3cDAbilities::Boast, W3cDAmount::Per(dragons, 1));
                d.mana_ext.w3c_d.ability_costs.push(less);
                let dragon = Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 1 };
                let n = activated(d, "{4}{R}", false, vec![], vec![dragon]);
                d.activated[n].w4c_actcost2.boast = true;
            },
        ),
        // Lane p2's given abilities: Locutus is an artifact creature too. "You" in what they give is the
        // creature's controller (CR 109.5).
        "Locutus of Borg" => s(
            &[
                "Artifact creatures you control have \"Whenever this creature deals combat damage to a player, create a 1/1 colorless Borg artifact creature token.\"",
            ],
            |d, t| {
                let borg = Effect::CreateToken { who: Who::You, def: t.grown("borg_1_1_artifact"), n: 1 };
                let assimilate = W4cP2Gives::trigger(When::DealsCombatDamageToPlayer, vec![], vec![borg]);
                let who = W4cP2Who { artifact: true, ..W4cP2Who::YOUR_CREATURES };
                d.mana_ext.w4c_p2.grant(who, assimilate);
            },
        ),
        // Lane C2's copies, with the source's colors from game/w4c_ready4.rs.
        "Abstruse Archaic" => s(
            &[
                "{1}, {T}: Copy target activated or triggered ability you control from a colorless source. You may choose new targets for the copy.",
            ],
            |d, _| {
                let colorless = W4cC2Stack { source: W4cC2Source::Colorless, ..W4cC2Stack::YOUR_ABILITY };
                let target = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    w4c_c2: W4cC2Only::Stack(colorless),
                    ..Filter::ANY
                };
                let copy = W4cC2Effect::CopyAbility { slot: 0, n: W4cC2Times::N(1) };
                activated(d, "{1}", true, vec![target], vec![Effect::LaneW4cC2(copy)]);
            },
        ),
        // Lane p2's given abilities, lane tokens' Monk. Power, toughness and reach say nothing about an
        // artifact that isn't a creature, so only the mana ability asks what it is.
        "Careful Cultivation" => s(
            &[
                "Enchant artifact or creature",
                "As long as enchanted permanent is a creature, it gets +1/+3 and has reach and \"{T}: Add {G}{G}.\"",
                "Channel \u{2014} {1}{G}, Discard this card: Create a 1/1 green Human Monk creature token with \"{T}: Add {G}.\"",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![ARTIFACT_OR_CREATURE], vec![]));
                attached(d, false, 1, 3, Keywords::REACH);
                let mana = W4cP2Gives::Mana { source: ManaSource::of(&[Color::Green]), amount: 2 };
                let who = W4cP2Who { creature: true, ..W4cP2Who::ATTACHED };
                d.mana_ext.w4c_p2.grant(who, Arc::new(mana));
                let monk = Effect::CreateToken { who: Who::You, def: t.grown("human_monk_1_1_green_mana"), n: 1 };
                let n = activated(d, "{1}{G}", false, vec![], vec![monk]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_READY4_SCRIPTED: &[&str] = &[
    "Gleaming Overseer",
    "Caesar, Legion's Emperor",
    "Prismatic Strands",
    "Gollum, Obsessed Stalker",
    "Tidus, Yuna's Guardian",
    "Shellshock",
    "Dragonkin Berserker",
    "Locutus of Borg",
    "Abstruse Archaic",
    "Careful Cultivation",
];
