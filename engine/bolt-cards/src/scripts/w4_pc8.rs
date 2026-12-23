//! Cards push 4, lane PC8: Commander precon cards, newest sets first (handoff/push4/w4_pc8.json).
//! Tests, and why the other cards are parked: tests/w4_pc8.rs.
#![allow(unused_imports)]
use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCount};
use bolt_core::game::w3c_e::{W3cECards, W3cEEffect, W3cEGrant, W3cEWay};
use bolt_core::game::w3c_g::{W3cGCard, W3cGEffect, W3cGPool};
use bolt_core::{
    LpHEffect, LpPdEffect, LpVEffect, W3cBAct, W3cBEffect, W3cBWho, W3cFEffect, W3cHCount, W3cHEffect,
    W3cHKinds, W3cHSet,
};

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "You may [act]. If you do, [then]" (lane B). Card pools are built once, so this leaks a few
/// small lists, once.
fn you_may(act: W3cBAct, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act,
        then: then.leak(),
        otherwise: &[],
    })
}

fn cost(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("a mana cost")
}

/// `e`, `n` times that (lane H).
fn with(count: W3cHCount, e: Effect) -> Effect {
    Effect::LaneW3cH(W3cHEffect::With {
        count,
        e: Box::leak(Box::new(e)),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Level up as Guul Draz Assassin's.
        "Hada Spy Patrol" => s(
            &[
                "Level up {2}{U}",
                "LEVEL 1-2",
                "2/2",
                "This creature can't be blocked.",
                "LEVEL 3+",
                "3/3",
                "This creature can't be blocked.",
            ],
            |d, _| {
                let n = activated(d, "{2}{U}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true; // "Level up only as a sorcery."
                d.mana_ext.level_pt = [(1, 2, 2), (3, 3, 3)];
                // The loader reads the "Shroud" line as the card's own; it's only the last level's.
                d.keywords = Keywords::NONE;
                for (level, k) in [(1, Keywords::UNBLOCKABLE), (3, Keywords::SHROUD)] {
                    static_on(d, Scope::This, false, k);
                    let st = d.statics.last_mut().expect("just added");
                    st.condition = Some(StaticCondition::KindCountersAtLeast(level));
                }
            },
        ),
        "Hunting Triad" => s(
            &["Create three 1/1 green Elf Warrior creature tokens.", "Reinforce 3\u{2014}{3}{G}"],
            |d, t| {
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 3 }]);
                let n = activated(d, "{3}{G}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 3 }]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Act of Authority" => s(
            &[
                "When this enchantment enters, you may exile target artifact or enchantment.",
                "At the beginning of your upkeep, you may exile target artifact or enchantment. If you do, its controller gains control of this enchantment.",
            ],
            |d, _| {
                may(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
                // Control first: once it's exiled, its last controller can't be read any more.
                let given = Effect::LaneLpPd(LpPdEffect::SourceToControllerOf(0));
                let upkeep = When::Upkeep { your_turn_only: true };
                may(d, upkeep, vec![ARTIFACT_OR_ENCHANTMENT], vec![given, Effect::Exile(0)]);
            },
        ),
        // ---- Round two, on the merged engine lanes ----
        "Licia, Sanguine Tribune" => s(
            &[
                "This spell costs {1} less to cast for each 1 life you gained this turn.",
                "Pay 5 life: Put three +1/+1 counters on Licia. Activate only during your turn and only once each turn.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::LifeYouGainedThisTurn, 1));
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 3 }]);
                d.activated[n].life = 5;
                d.activated[n].your_turn_only = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Bloodspore Thrinax" => s(
            &[
                "Devour 1",
                "Each other creature you control enters with an additional X +1/+1 counters on it, where X is the number of +1/+1 counters on this creature.",
            ],
            |d, _| {
                d.mana_ext.devour = 1;
                d.subsystems.w3c_a.others_enter_counters = Some((What::CREATURE, N::Source(Stat::PlusCounters)));
            },
        ),
        "Phantom Nantuko" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "If damage would be dealt to this creature, prevent that damage. Remove a +1/+1 counter from this creature.",
                "{T}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.phantom = true;
                d.enters_counters = Some((2, Condition::Always));
                activated(d, "", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Akroan Horse" => s(
            &[
                "When this creature enters, an opponent gains control of it.",
                "At the beginning of your upkeep, each opponent creates a 1/1 white Soldier creature token.",
            ],
            |d, t| {
                // Not a target: its controller picks the opponent as it resolves.
                on(d, When::Enters, vec![], vec![Effect::OpponentGainsControlOfSource]);
                let soldier = Effect::CreateToken { who: Who::EachOpponent, def: t.grown("soldier_1_1_white"), n: 1 };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![soldier]);
            },
        ),
        "Arbor Colossus" => s(
            &[
                "{3}{G}{G}{G}: Monstrosity 3.",
                "When this creature becomes monstrous, destroy target creature with flying an opponent controls.",
            ],
            |d, _| {
                let monstrosity = with(W3cHCount::Fixed(3), Effect::LaneLpH(LpHEffect::MonstrosityX));
                activated(d, "{3}{G}{G}{G}", false, vec![], vec![monstrosity]);
                let flier = Filter { creature_needs_flying: true, ..OPP_CREATURE };
                on(d, When::LpHBecomesMonstrous, vec![flier], vec![Effect::Destroy(0)]);
            },
        ),
        "Crater Hellion" => s(
            &["Echo {4}{R}{R}", "When this creature enters, it deals 4 damage to each other creature."],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(cost("{4}{R}{R}"))]);
                let others = To::Objects(On::Each(W::Everyone, What::CREATURE.other()));
                on(d, When::Enters, vec![], vec![run(N::Fixed(4), Do::Damage(others))]);
            },
        ),
        "Fell Shepherd" => s(
            &[
                "Whenever this creature deals combat damage to a player, you may return to your hand all creature cards that were put into your graveyard from the battlefield this turn.",
                "{B}, Sacrifice another creature: Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                let back = Effect::LaneW3cG(W3cGEffect::ReturnCreaturesDiedThisTurn { battlefield: false });
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![back]);
                let shrink = Effect::Pump { slot: 0, power: -2, toughness: -2 };
                let n = activated(d, "{B}", false, vec![CREATURE], vec![shrink]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Cruel Ultimatum" => s(
            &["Target opponent sacrifices a creature of their choice, discards three cards, then loses 5 life. You return a creature card from your graveyard to your hand, draw three cards, then gain 5 life."],
            |d, _| {
                let them = Who::TargetPlayer(0);
                // The card isn't targeted: it's picked (not optional) into slot 1 as this resolves.
                let card = W3cGEffect::Choose {
                    pool: W3cGPool::YourGraveyard(W3cGCard::Creature),
                    at: 1,
                    optional: false,
                };
                spell(
                    d,
                    vec![Filter::PLAYER.controlled_by(Controller::Opponent)],
                    vec![
                        Effect::SacrificeCreatures { who: them, n: 1 },
                        Effect::Discard { who: them, n: 3 },
                        Effect::LoseLife { who: them, n: 5 },
                        Effect::LaneW3cG(card),
                        Effect::Bounce(1),
                        draw(3),
                        Effect::GainLife { who: Who::You, n: 5 },
                    ],
                );
            },
        ),
        "Sierra, Nuka's Biggest Fan" => s(
            &[
                "The Nuka-Cola Challenge — Whenever one or more creatures you control deal combat damage to a player, put a quest counter on Sierra and create a Food token.",
                "Whenever you sacrifice a Food, target creature you control gets +X/+X until end of turn, where X is the number of quest counters on Sierra.",
            ],
            |d, t| {
                // Lane H remembers the counters of a Sierra that left (CR 608.2h).
                d.lp_pb.w3c_h.on = true;
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::QuestCounterSelf, food]);
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                let pump = with(W3cHCount::OnSource(W3cHKinds::QUEST), pump);
                on(d, When::YouSacrificeSubtype("Food"), vec![YOUR_CREATURE], vec![pump]);
            },
        ),
        "Vault 87: Forced Evolution" => s(
            &[
                "I — Gain control of target non-Mutant creature for as long as you control this Saga.",
                "II — Put a +1/+1 counter on target creature you control. It becomes a Mutant in addition to its other types.",
                "III — Draw cards equal to the greatest power among Mutants you control.",
            ],
            |d, _| {
                let other = Filter { not_subtype: Some("Mutant"), ..CREATURE };
                chapter(d, 1, Ability::new(vec![other], vec![Effect::GainControlWhileSource(0)]));
                let mutate = Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(0, &["Mutant"]));
                chapter(d, 2, Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, mutate]));
                let mutants = N::Greatest(Stat::Power, W::You, What::sub(&["Mutant"]));
                chapter(d, 3, Ability::new(vec![], vec![run(mutants, Do::Draw(W::You))]));
            },
        ),
        "Disorder in the Court" => s(
            &["Exile X target creatures, then investigate X times. Return the exiled cards to the battlefield tapped under their owners' control at the beginning of the next end step."],
            |d, t| {
                // "X target": a slot per possible target, exactly X of them filled (as Hide on the
                // Ceiling).
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                let mut effects: Vec<Effect> = (0..20).map(Effect::ExileSlotReturnTappedAtEnd).collect();
                effects.push(Effect::LaneW3cH(W3cHEffect::Repeat { count: W3cHCount::X, e: Box::leak(Box::new(clue)) }));
                let mut a = Ability::new(vec![CREATURE; 20], effects);
                a.min_targets = Some(0);
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Master of Death" => s(
            &[
                "When this creature enters, surveil 2.",
                "At the beginning of your upkeep, if this card is in your graveyard, you may pay 1 life. If you do, return it to your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
                let back = you_may(W3cBAct::PayLife(1), vec![Effect::ReturnSelfToHand]);
                on(d, When::LpAYourUpkeepInGraveyard, vec![], vec![back]);
            },
        ),
        "Notion Rain" => s(
            &["Surveil 2, then draw two cards. Notion Rain deals 2 damage to you."],
            |d, _| spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(2), damage(2, Recipient::You)]),
        ),
        "Carmen, Cruel Skymarcher" => s(
            &[
                "Whenever a player sacrifices a permanent, put a +1/+1 counter on Carmen and you gain 1 life.",
                "Whenever Carmen attacks, return up to one target permanent card with mana value less than or equal to Carmen's power from your graveyard to the battlefield.",
            ],
            |d, _| {
                let grow = vec![Effect::CountersSelf { n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::W3cKPlayerSacrificesAPermanent, vec![], grow);
                let card = Filter {
                    permanent_cards: true,
                    mana_value_at_most_source_power: true,
                    ..graveyard_cards(false, Controller::You)
                };
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![card], vec![Effect::Reanimate(0)]) });
            },
        ),
        "Fathom Fleet Captain" => s(
            &["Whenever this creature attacks, if you control another nontoken Pirate, you may pay {2}. If you do, create a 2/2 black Pirate creature token with menace."],
            |d, t| {
                const PIRATES: Filter = Filter {
                    players: false,
                    any_permanent: true,
                    other: true,
                    nontoken: true,
                    subtype: Some("Pirate"),
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let another = Condition::W3cHAtLeast(W3cHCount::Size(W3cHSet::Filter(&PIRATES)), 1);
                let pirate = Effect::CreateToken { who: Who::You, def: t.grown("pirate_2_2_black_menace"), n: 1 };
                let pay = you_may(W3cBAct::PayMana(cost("{2}")), vec![pirate]);
                conditional(d, When::Attacks, another, vec![], vec![pay]);
            },
        ),
        "The Grim Captain's Locker" => s(
            &[
                "{T}: Surveil 1.",
                "{T}: Until end of turn, each creature card in your graveyard gains \"Escape—{3}{B}, Exile four other cards from your graveyard.\"",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::Surveil { n: 1 }]);
                let escape = W3cEWay { mana: ManaCost::parse("{3}{B}"), ..W3cEWay::escape(4) };
                let grant = W3cEEffect::GrantYourGraveyard {
                    cards: W3cECards::Creature,
                    grant: W3cEGrant::Way(escape),
                };
                activated(d, "", true, vec![], vec![Effect::LaneW3cE(grant)]);
            },
        ),
        "Warkite Marauder" => s(
            &["Whenever this creature attacks, target creature defending player controls loses all abilities and has base power and toughness 0/1 until end of turn."],
            |d, _| {
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                let lose = W3cFEffect::LoseAbilitiesBasePtEot { slot: 0, power: 0, toughness: 1 };
                on(d, When::Attacks, vec![theirs], vec![Effect::LaneW3cF(lose)]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts.
pub const W4_PC8_SCRIPTED: &[&str] = &[
    "Hada Spy Patrol",
    "Hunting Triad",
    "Act of Authority",
    "Licia, Sanguine Tribune",
    "Bloodspore Thrinax",
    "Phantom Nantuko",
    "Akroan Horse",
    "Arbor Colossus",
    "Crater Hellion",
    "Fell Shepherd",
    "Cruel Ultimatum",
    "Sierra, Nuka's Biggest Fan",
    "Vault 87: Forced Evolution",
    "Disorder in the Court",
    "Master of Death",
    "Notion Rain",
    "Carmen, Cruel Skymarcher",
    "Fathom Fleet Captain",
    "The Grim Captain's Locker",
    "Warkite Marauder",
];
