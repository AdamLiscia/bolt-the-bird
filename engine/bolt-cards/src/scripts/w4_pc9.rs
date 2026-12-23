//! Cards push 4, lane PC9: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_g::W3cGEffect;
use bolt_core::{LpPaEffect, W3cDAmount, W3cDCount, W3cDPermanents, W3cHEffect, W3cHFrom, W3cHKinds};

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "This spell costs {1} less to cast for each ..."
fn less_per(d: &mut CardDef, count: W3cDCount) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(count, 1));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Portal Mage, for up to two attackers.
        "Tuvok, Chief Tactical Officer" => s(
            &["When Tuvok enters during the declare attackers step, choose up to two target attacking creatures. For each of them, you may reselect which player or permanent that creature is attacking."],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                let reselect = vec![
                    Effect::LaneLpPa(LpPaEffect::ReselectAttack(0)),
                    Effect::LaneLpPa(LpPaEffect::ReselectAttack(1)),
                ];
                let mut ability = up_to(vec![attacking; 2], reselect);
                ability.condition = Some(Condition::LpPaDuringDeclareAttackers);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        // Prepared as Leech Collector; the Pest is Beledros Witherbloom's.
        "Eccentric Pestfinder" => s(
            &["At the beginning of each end step, if you gained life this turn, this creature becomes prepared."],
            |d, t| {
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Turn Stones".into(),
                    cost: ManaCost::parse("{B}{G}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(t.pest))]),
                });
                conditional(
                    d,
                    When::EndStep { your_turn_only: false },
                    Condition::YouGainedLifeThisTurn,
                    vec![],
                    vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)],
                );
            },
        ),
        // The trigger as Zhao, Ruthless Admiral's: once this enchantment is sacrificed it's gone, so
        // only another permanent counts.
        "Furnace Celebration" => s(
            &["Whenever you sacrifice another permanent, you may pay {2}. If you do, this enchantment deals 2 damage to any target."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::YouSacrifice, vec![Filter::ANY], vec![pay, damage(2, Recipient::Target(0))]);
            },
        ),
        "Collective Override" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "\u{2022} Create a 1/1 colorless Borg artifact creature token for each attacking creature.",
                "\u{2022} Draw a card for each attacking creature.",
            ],
            |d, t| {
                let attackers = N::Permanents(W::Everyone, What { attacking: true, ..What::CREATURE });
                let borgs = run(attackers, Do::Tokens { who: W::You, def: t.grown("borg_1_1_artifact") });
                let cards = run(attackers, Do::Draw(W::You));
                let modes = [vec![borgs], vec![cards], vec![borgs, cards]];
                d.modes = modes.into_iter().map(|e| Ability::new(vec![], e)).collect();
                d.last_mode_needs_commander = true;
            },
        ),
        "Gnarling Targ" => s(
            &["Whenever you attack, Klingons and Warriors you control get +2/+0 and gain trample until end of turn."],
            |d, _| {
                // Each once, a Klingon Warrior too.
                let yours = On::Each(W::You, What { subtypes: &["Klingon", "Warrior"], ..What::CREATURE });
                let pump = run(N::Fixed(1), Do::Pump { on: yours, power: 2, toughness: 0 });
                on(d, When::YouAttack, vec![], vec![pump, W3cAEffect::Grant(yours, Keywords::TRAMPLE).effect()]);
            },
        ),
        // The stolen creature as Flayer of Loyalties's; its granted trigger as Subterfuge's.
        "Grilka, Widowed Warrior" => s(
            &["When Grilka enters, gain control of target creature an opponent controls until end of turn. Untap it. Until end of turn, it gains trample, haste, and \"Whenever this creature deals combat damage to a player, create that many tapped Treasure tokens.\""],
            |d, t| {
                let steal = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE.with(Keywords::HASTE) },
                    Effect::GrantCombatDamageTrigger { slot: 0, trigger: 1 },
                ];
                on(d, When::Enters, vec![OPP_CREATURE], steal);
                on(d, When::Never, vec![], vec![run(N::Amount, Do::TokensTapped { def: t.treasure })]);
            },
        ),
        "Join the Collective" => s(
            &["Destroy all creatures. Create X 1/1 colorless Borg artifact creature tokens, where X is the number of nonartifact creatures destroyed this way."],
            |d, t| {
                // Only creatures are destroyed, so the artifacts among them are the artifact creatures.
                const ARTIFACTS: N = N::ThisWay(W::Everyone, What::ARTIFACT);
                const NONARTIFACTS: N = N::Sum(&[N::ThisWay(W::Everyone, What::ANY), N::Times(-1, &ARTIFACTS)]);
                let all = W3cAEffect::Destroy(On::Each(W::Everyone, What::CREATURE)).effect();
                let borgs = run(NONARTIFACTS, Do::Tokens { who: W::You, def: t.grown("borg_1_1_artifact") });
                spell(d, vec![], vec![all, borgs]);
            },
        ),
        "Sins of the Father" => s(
            &[
                "I \u{2014} Each opponent sacrifices a nontoken creature of their choice.",
                "II \u{2014} For each opponent, you create a 2/1 red Klingon Warrior creature token with haste.",
                "III \u{2014} Exile target player's graveyard. Each opponent loses life equal to the number of creature cards exiled this way.",
            ],
            |d, t| {
                let klingon = LpPaEffect::CreateTokenPerOpponent(t.grown("klingon_warrior_2_1_red_haste"));
                let exile = W3cAEffect::ExileCards(W::Slot(0), What::ANY).effect();
                let lose = run(N::ThisWay(W::Everyone, What::CREATURE), Do::LoseLife(W::Opponents));
                chapter(d, 1, Ability::new(vec![], vec![Effect::OpponentSacrificesOfKind(0)]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::LaneLpPa(klingon)]));
                chapter(d, 3, Ability::new(vec![Filter::PLAYER], vec![exile, lose]));
            },
        ),
        // The cost as Fast Forward's, the rest as Relentless Assault's.
        "Own the Day" => s(
            &[
                "Battlefront \u{2014} This spell costs {1} less to cast for each opponent you attacked this turn.",
                "Untap all creatures that attacked this turn. After this main phase, there is an additional combat phase followed by an additional main phase.",
            ],
            |d, _| {
                less_per(d, W3cDCount::OpponentsYouAttackedThisTurn);
                spell(d, vec![], vec![Effect::UntapCreaturesAttackedThisTurn, Effect::AdditionalCombatAndMain]);
            },
        ),
        // "Unless {W} was spent" as Azorius Herald's.
        "Court Hussar" => s(
            &[
                "When this creature enters, look at the top three cards of your library, then put one of them into your hand and the rest on the bottom of your library in any order.",
                "When this creature enters, sacrifice it unless {W} was spent to cast it.",
            ],
            |d, _| {
                use bolt_core::effect::W3cBCond;
                static SPENT: W3cBCond = W3cBCond::Holds(Condition::ManaSpentToCastIncludes([1, 0, 0, 0, 0]));
                static NOT_SPENT: W3cBCond = W3cBCond::Not(&SPENT);
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                let sacrifice = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &NOT_SPENT,
                    then: &[Effect::SacrificeSource],
                    otherwise: &[],
                });
                on(d, When::Enters, vec![], vec![look]);
                on(d, When::Enters, vec![], vec![sacrifice]);
            },
        ),
        "Plague Boiler" => s(
            &[
                "At the beginning of your upkeep, put a plague counter on this artifact.",
                "{1}{B}{G}: Put a plague counter on this artifact or remove a plague counter from it.",
                "When this artifact has three or more plague counters on it, sacrifice it. If you do, destroy all nonland permanents.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1)]);
                // Chosen as it resolves: yes puts one on, no takes one off.
                const TAKE: Effect = Effect::LaneW3cH(W3cHEffect::Remove {
                    from: W3cHFrom::Source,
                    kinds: W3cHKinds::OWN,
                    n: 1,
                    up_to: false,
                });
                let put_or_take = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Choose,
                    then: &[Effect::KindCounterSelf(1)],
                    otherwise: &[TAKE],
                });
                activated(d, "{1}{B}{G}", false, vec![], vec![put_or_take]);
                // The state trigger as Darksteel Reactor's.
                d.lp_q.state_trigger_kind_counters = 3;
                let boil = Effect::LaneW3cB(W3cBEffect::Must {
                    who: W3cBWho::You,
                    act: W3cBAct::SacrificeSource,
                    then: &[Effect::LaneW3cG(W3cGEffect::DestroyAllNonland)],
                    otherwise: &[],
                });
                on(d, When::LpQKindCountersAtLeast, vec![], vec![boil]);
            },
        ),
        // Any Aura, a bestowed one too, however it enters.
        "Tanglespan Lookout" => s(&["Whenever an Aura you control enters, draw a card."], |d, _| {
            on(d, When::SubtypeYouControlEnters("Aura"), vec![], vec![draw(1)]);
        }),
        "Banquet Guests" => s(
            &[
                "Affinity for Foods",
                "This creature enters with twice X +1/+1 counters on it.",
                "{2}, Sacrifice a Food: This creature gains indestructible until end of turn.",
            ],
            |d, _| {
                less_per(d, W3cDCount::YouControl(W3cDPermanents::Subtype("Food")));
                d.subsystems.w3c_a.enters_counters = Some(N::Times(2, &N::X));
                let n = activated(d, "{2}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].sacrifice_subtype = Some("Food");
            },
        ),
        _ => None,
    }
}

pub const W4_PC9_SCRIPTED: &[&str] = &[
    "Tuvok, Chief Tactical Officer",
    "Eccentric Pestfinder",
    "Furnace Celebration",
    "Collective Override",
    "Gnarling Targ",
    "Grilka, Widowed Warrior",
    "Join the Collective",
    "Sins of the Father",
    "Own the Day",
    "Court Hussar",
    "Plague Boiler",
    "Tanglespan Lookout",
    "Banquet Guests",
];
