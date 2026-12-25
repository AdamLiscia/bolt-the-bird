//! Cards push 5, lane H: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_h.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{LpPaEffect, LpPbEffect, W3cEWay, W3cFEffect};

/// Count on resolution, then do it (game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// A branch's effects, kept for the life of the card pool (as w3_c_b's).
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

/// "If `c`, `then`. Otherwise, `otherwise`.", checked as it resolves (game/w3c_b.rs).
fn if_b(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

/// "`who` may `act`. If they do, `then`. If they don't, `otherwise`." (game/w3c_b.rs)
fn may_b(who: W3cBWho, act: W3cBAct, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who,
        act,
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

/// "Target nonland permanent" (anyone's).
const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

/// "Target artifact or creature".
const ARTIFACT_OR_CREATURE: Filter = Filter {
    artifacts: true,
    ..CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Cleave as Wash Away's (pg_d1): the cleave cast is the alternative cast, whose spell is
        // `overload_spell` (the bracketed words removed).
        "Alchemist's Retrieval" => s(
            &["Cleave {1}{U}", "Return target nonland permanent [you control] to its owner's hand."],
            |d, _| {
                d.mana_ext.cleave = ManaCost::parse("{1}{U}");
                let yours = Filter { controller: Controller::You, ..NONLAND };
                spell(d, vec![yours], vec![Effect::Bounce(0)]);
                d.overload_spell = Some(Ability::new(vec![NONLAND], vec![Effect::Bounce(0)]));
            },
        ),
        "Tinker's Tote" => s(
            &["When this artifact enters, create two 1/1 colorless Gnome artifact creature tokens.", "{W}, Sacrifice this artifact: You gain 3 life."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.gnome, n: 2 }]);
                let n = activated(d, "{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Spore Frog (blc_b).
        "Kami of False Hope" => s(&["Sacrifice this creature: Prevent all combat damage that would be dealt this turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
            d.activated[n].sacrifice_self = true;
        }),
        "Ransack the Lab" => s(
            &["Look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                spell(d, vec![], vec![look]);
            },
        ),
        "Jori En, Ruin Diver" => s(&["Whenever you cast your second spell each turn, draw a card."], |d, _| {
            flurry(d, vec![], vec![draw(1)]);
        }),
        // Plot as pg_c's.
        "Slickshot Show-Off" => s(
            &["Whenever you cast a noncreature spell, this creature gets +2/+0 until end of turn.", "Plot {1}{R}"],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
                let n = activated(d, "{1}{R}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Magus of the Candelabra (pg_grow_r9_pb): a slot per possible target, exactly X filled.
        "Candelabra of Tawnos" => s(&["{X}, {T}: Untap X target lands."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            let n = activated(d, "{X}", true, vec![land; 20], (0..20).map(Effect::UntapTarget).collect());
            d.activated[n].ability.targets_exactly_x = true;
        }),
        // The Lairs, as Crosis's Catacombs (pg_d2).
        "Dromar's Cavern" => s(
            &["When this land enters, sacrifice it unless you return a non-Lair land you control to its owner's hand.", "{T}: Add {W}, {U}, or {B}."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnNonSubtypeLandOrSacrificeSelf("Lair")]);
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue, Color::Black]));
            },
        ),
        // Erratic Portal's (w3_c_b), once per cost.
        "Crystal Shard" => s(
            &["{3}, {T} or {U}, {T}: Return target creature to its owner's hand unless its controller pays {1}."],
            |d, _| {
                for cost in ["{3}", "{U}"] {
                    let pay = W3cBAct::PayMana(ManaCost::parse("{1}").expect("cost"));
                    let unless = may_b(W3cBWho::ControllerOfSlot(0), pay, vec![], vec![Effect::Bounce(0)]);
                    activated(d, cost, true, vec![CREATURE], vec![unless]);
                }
            },
        ),
        "Thicket Crasher" => s(&["Other Elementals you control have trample."], |d, _| {
            static_on(d, Scope::OtherYourSubtype("Elemental"), false, Keywords::TRAMPLE);
        }),
        // As Resurgent Belief (pg_p3_church): Auras with nothing to enchant stay in the graveyard.
        "Replenish" => s(&["Return all enchantment cards from your graveyard to the battlefield."], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPb(LpPbEffect::ReturnAllEnchantmentCardsFromGraveyard)]);
        }),
        // The mana as Worn Powerstone's two, restricted as a Powerstone's. The meld is reminder text.
        "The Mightstone and Weakstone" => s(
            &[
                "When The Mightstone and Weakstone enters, choose one \u{2014}",
                "\u{2022} Draw two cards.",
                "\u{2022} Target creature gets -5/-5 until end of turn.",
                "{T}: Add {C}{C}. This mana can't be spent to cast nonartifact spells.",
            ],
            |d, _| {
                let shrink = Effect::Pump { slot: 0, power: -5, toughness: -5 };
                on_modal(d, When::Enters, None, vec![Ability::new(vec![], vec![draw(2)]), Ability::new(vec![CREATURE], vec![shrink])]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 2;
                d.zones.mana_not_for_nonartifact_spells = true;
            },
        ),
        // The sacrificed creature's power as the cost's object (as Momentous Fall, w3_c_a).
        "Kazuul's Fury // Kazuul's Cliffs" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Kazuul's Fury deals damage equal to the sacrificed creature's power to any target.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {R}.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![Filter::ANY], vec![run(N::Extra(Stat::Power), Do::Damage(To::Slot(0)))]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Kazuul's Cliffs");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Red]));
            },
        ),
        "Spitting Spider" => s(&["Sacrifice a land: This creature deals 1 damage to each creature with flying."], |d, _| {
            let fliers = What { creature: true, keywords: Some(Keywords::FLYING), ..What::ANY };
            let ping = run(N::Fixed(1), Do::Damage(To::Objects(On::Each(W::Everyone, fliers))));
            let n = activated(d, "", false, vec![], vec![ping]);
            d.activated[n].sacrifice_land = true;
        }),
        // Gift as Parting Gust's (pg_lp_pc): promised, the spell is cast kicked. The two targets are
        // controlled by different players, so they can't be the same creature.
        "Longstalk Brawl" => s(
            &[
                "Gift a tapped Fish",
                "Choose target creature you control and target creature you don't control. Put a +1/+1 counter on the creature you control if the gift was promised. Then those creatures fight each other.",
            ],
            |d, t| {
                d.kicker = Some(ManaCost::default());
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
                let promised = vec![Effect::GiftTappedToken(t.fish), Effect::Counters { slot: 0, n: 1 }, Effect::FightBetween { a: 0, b: 1 }];
                d.kicked_spell = Some(Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], promised));
            },
        ),
        // "Each opponent's end step": any end step but its controller's. The intervening "if you
        // didn't lose life this turn" is checked as it resolves (life lost this turn stays lost, so
        // a trigger it would have stopped does nothing).
        "Luminarch Ascension" => s(
            &[
                "At the beginning of each opponent's end step, if you didn't lose life this turn, you may put a quest counter on this enchantment.",
                "{1}{W}: Create a 4/4 white Angel creature token with flying. Activate only if this enchantment has four or more quest counters on it.",
            ],
            |d, t| {
                let quest = may_b(W3cBWho::You, W3cBAct::Choose, vec![Effect::QuestCounterSelf], vec![]);
                let lost = W3cBCond::Holds(Condition::YouLostLifeThisTurn);
                let check = if_b(W3cBCond::Not(Box::leak(Box::new(lost))), vec![quest], vec![]);
                conditional(d, When::EndStep { your_turn_only: false }, Condition::NotYourTurn, vec![], vec![check]);
                let n = activated(d, "{1}{W}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 }]);
                d.activated[n].lpa_only_if = Some(Condition::SourceQuestCountersAtLeast(4));
            },
        ),
        "Troi, Winging It" => s(
            &["Whenever an opponent draws a card during your turn, create a 1/1 blue Faerie creature token with flying."],
            |d, t| {
                let faerie = Effect::CreateToken { who: Who::You, def: t.grown("faerie_1_1_blue_flying"), n: 1 };
                conditional(d, When::OpponentDraws, Condition::YourTurn, vec![], vec![faerie]);
            },
        ),
        // Charge counters as the Scepter's own kind (as Lux Cannon's, pre_qb).
        "Magistrate's Scepter" => s(
            &["{4}, {T}: Put a charge counter on this artifact.", "{T}, Remove three charge counters from this artifact: Take an extra turn after this one."],
            |d, _| {
                activated(d, "{4}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", true, vec![], vec![Effect::ExtraTurn]);
                d.activated[n].remove_kind_counters = 3;
            },
        ),
        // Exploit as w3_c_f's.
        "Rot-Tide Gargantua" => s(
            &["Exploit", "When this creature exploits a creature, each opponent sacrifices a creature of their choice."],
            |d, _| {
                on(d, When::W3cFExploitEnters, vec![], vec![Effect::LaneW3cF(W3cFEffect::Exploit)]);
                on(d, When::W3cFExploits, vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        "Aerid Konstrari" => s(
            &[
                "When Aerid Konstrari enters or dies, create a Heartwood token.",
                "{6}: Create a Heartwood token. Then Aerid Konstrari gets +X/+0 until end of turn, where X is the number of artifacts you control.",
            ],
            |d, t| {
                let heartwood = Effect::CreateToken { who: Who::You, def: t.grown("heartwood"), n: 1 };
                for when in [When::Enters, When::Dies] {
                    on(d, when, vec![], vec![heartwood]);
                }
                let pump = run(N::Permanents(W::You, What::ARTIFACT), Do::Pump { on: On::Source, power: 1, toughness: 0 });
                activated(d, "{6}", false, vec![], vec![heartwood, pump]);
            },
        ),
        // The Wistfulness cycle (pg_d1): checked against the mana that paid for it.
        "Deceit" => s(
            &[
                "When this creature enters, if {U}{U} was spent to cast it, return up to one other target nonland permanent to its owner's hand.",
                "When this creature enters, if {B}{B} was spent to cast it, target opponent reveals their hand. You choose a nonland card from it. That player discards that card.",
                "Evoke {U/B}{U/B}",
            ],
            |d, _| {
                let other = Filter { other: true, ..NONLAND };
                let mut bounce = up_to(vec![other], vec![Effect::Bounce(0)]);
                bounce.condition = Some(Condition::ManaSpentToCastIncludes([0, 2, 0, 0, 0]));
                d.triggers.push(Trigger { when: When::Enters, ability: bounce });
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on_if(d, Condition::ManaSpentToCastIncludes([0, 0, 2, 0, 0]), vec![opponent], vec![Effect::ChooseDiscard { slot: 0 }]);
                d.alt_cost = Some((ManaCost::parse("{U/B}{U/B}").expect("cost"), 0));
                d.mana_ext.evoke = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
                d.mana_ext.cast_only_from_single_color_pool = true;
            },
        ),
        // Jump-start as Chemister's Insight's (w3_c_e).
        "Risk Factor" => s(
            &["Target opponent may have Risk Factor deal 4 damage to them. If that player doesn't, you draw three cards.", "Jump-start"],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let choice = may_b(W3cBWho::TargetPlayer(0), W3cBAct::Choose, vec![damage(4, Recipient::Target(0))], vec![draw(3)]);
                spell(d, vec![opponent], vec![choice]);
                d.zones.w3c_e.ways = vec![W3cEWay::JUMP_START];
            },
        ),
        // Sacrificing the Chrysalis itself triggers it too, but by then it can't get the counter.
        "Writhing Chrysalis" => s(
            &[
                "Devoid",
                "When you cast this spell, create two 0/1 colorless Eldrazi Spawn creature tokens with \"Sacrifice this token: Add {C}.\"",
                "Whenever you sacrifice another Eldrazi, put a +1/+1 counter on this creature.",
            ],
            |d, t| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                on(d, When::CastThisSpell, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 2 }]);
                on(d, When::YouSacrificeSubtype("Eldrazi"), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Bebop & Rocksteady" => s(&["Whenever Bebop & Rocksteady attack or block, sacrifice a permanent unless you discard a card."], |d, _| {
            let unless = may_b(W3cBWho::You, W3cBAct::Discard(1), vec![], vec![Effect::SacrificePermanents { who: Who::You, n: 1 }]);
            for when in [When::Attacks, When::Blocks] {
                on(d, when, vec![], vec![unless]);
            }
        }),
        // Spree as Return the Favor's (w3_c_p): a mode for each combination, with its total cost. Each
        // mode's target is its own, so both may be the same creature.
        "Jailbreak Scheme" => s(
            &[
                "Spree",
                "+ {3} \u{2014} Put a +1/+1 counter on target creature. It can't be blocked this turn.",
                "+ {2} \u{2014} Target artifact or creature's owner puts it on their choice of the top or bottom of their library.",
            ],
            |d, _| {
                let grow = [Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }];
                d.modes = vec![
                    Ability::new(vec![CREATURE], grow.to_vec()),
                    Ability::new(vec![ARTIFACT_OR_CREATURE], vec![Effect::Tuck(0)]),
                    Ability::new(vec![CREATURE, ARTIFACT_OR_CREATURE], vec![grow[0], grow[1], Effect::Tuck(1)]),
                ];
                d.mode_costs = ["{3}", "{2}", "{5}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
            },
        ),
        // Prepare as w3_s2's.
        "Lluwen, Exchange Student // Pest Friend" => s(
            &["Lluwen enters prepared.", "Exile a creature card from your graveyard: Lluwen becomes prepared. Activate only as a sorcery."],
            |d, t| {
                let pest = Effect::CreateToken { who: Who::You, def: t.grown("pest_bg_attack_life"), n: 1 };
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Pest Friend".into(),
                    cost: ManaCost::parse("{B/G}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![pest]),
                });
                d.prepare.enters_prepared = true;
                let n = activated(d, "", false, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
                d.activated[n].exile_creature_card = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Annihilator granted as Eldrazi Conscription's (pg_c). The granted
        // steal trigger is kept on the Equipment (as Thief's Knife's, w3_s18) while it's attached.
        "Nazg\u{fb}l Battle-Mace // Nazg\u{fb}l Battle-Mace" => s(
            &[
                "Equipped creature has menace, deathtouch, annihilator 1, and \"Whenever an opponent sacrifices a nontoken permanent, put that card onto the battlefield under your control unless that player pays 3 life.\"",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::MENACE.with(Keywords::DEATHTOUCH));
                on(d, When::EquippedAttacks, vec![], vec![Effect::SacrificePermanents { who: Who::OpponentThatPlayer, n: 1 }]);
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                let steal = may_b(W3cBWho::ThatPlayer, W3cBAct::PayLife(3), vec![], vec![Effect::Reanimate(0)]);
                conditional(d, When::OpponentSacrificesNontoken, Condition::LpPaSourceAttachedToCreature, vec![that], vec![steal]);
                equip(d, "{3}");
            },
        ),
        _ => None,
    }
}

pub const W5_H_SCRIPTED: &[&str] = &[
    "Alchemist's Retrieval",
    "Tinker's Tote",
    "Kami of False Hope",
    "Ransack the Lab",
    "Jori En, Ruin Diver",
    "Slickshot Show-Off",
    "Candelabra of Tawnos",
    "Dromar's Cavern",
    "Crystal Shard",
    "Thicket Crasher",
    "Replenish",
    "The Mightstone and Weakstone",
    "Kazuul's Fury // Kazuul's Cliffs",
    "Spitting Spider",
    "Longstalk Brawl",
    "Luminarch Ascension",
    "Troi, Winging It",
    "Magistrate's Scepter",
    "Rot-Tide Gargantua",
    "Aerid Konstrari",
    "Deceit",
    "Risk Factor",
    "Writhing Chrysalis",
    "Bebop & Rocksteady",
    "Jailbreak Scheme",
    "Lluwen, Exchange Student // Pest Friend",
    "Nazg\u{fb}l Battle-Mace // Nazg\u{fb}l Battle-Mace",
];
