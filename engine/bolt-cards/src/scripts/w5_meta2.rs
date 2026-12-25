//! Cards push 5, core lane meta2: parked cards of real Modern meta decks, scripted with the
//! additive pieces in bolt-core game/w5c_meta2.rs (and existing ones).
//! Card text: assets/CMD_oracle.json. Tests: tests/w5_meta2.rs (cards), tests/w5_core_meta2.rs
//! (pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, W3cHCount, W3cHEffect, W5cMeta2Effect};

const fn meta2(e: W5cMeta2Effect) -> Effect {
    Effect::LaneW5cMeta2(e)
}

const COLORED_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    colored: true,
    ..Filter::ANY
};

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Birthing Ritual" => s(
            &["At the beginning of your end step, if you control a creature, look at the top seven cards of your library. Then you may sacrifice a creature. If you do, you may put a creature card with mana value X or less from among those cards onto the battlefield, where X is 1 plus the sacrificed creature's mana value. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let mut ability = Ability::new(vec![], vec![meta2(W5cMeta2Effect::BirthingLook(7))]);
                ability.condition = Some(Condition::LpJControlCreaturesAtLeast(1));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        // "Look at" the hand: only information.
        "Salt Vampire" => s(
            &["When this creature enters, look at target opponent's hand. You may choose a nonland card from it. If you do, that player exiles that card, then draws a card."],
            |d, _| {
                // Lifelink: the keyword line.
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![meta2(W5cMeta2Effect::MayChooseNonlandFromHandExileThenDraw { slot: 0 })]);
            },
        ),
        "Chalice of the Void" => s(
            &[
                "This artifact enters with X charge counters on it.",
                "Whenever a player casts a spell with mana value equal to the number of charge counters on this artifact, counter that spell.",
            ],
            |d, _| {
                d.mana_ext.enters_with_x_kind_counters = true; // as Astral Cornucopia's
                on(d, When::Never, vec![], vec![Effect::CounterExtra]);
                d.lp_pb.w5c_meta2.counter_mv_equal_counters = Some((d.triggers.len() - 1) as u8);
            },
        ),
        "Devourer of Destiny" => s(
            &[
                "You may reveal this card from your opening hand. If you do, at the beginning of your first upkeep, look at the top four cards of your library. You may put one of those cards back on top of your library. Exile the rest.",
                "When you cast this spell, exile target permanent that's one or more colors.",
            ],
            |d, _| {
                on(d, When::Never, vec![], vec![meta2(W5cMeta2Effect::LookOneBackExileRest(4))]);
                d.lp_pb.w5c_meta2.opening_hand_reveal = Some((d.triggers.len() - 1) as u8);
                on(d, When::CastThisSpell, vec![COLORED_PERMANENT], vec![Effect::Exile(0)]);
            },
        ),
        // Card-only (lane MM's recipe): X energy; the player pays one or more as they choose
        // (`Mode(n)`), and the paid amount is the X of the sweep; paying none (`No`, or no energy)
        // still destroys the mana value 0 ones.
        "Wrath of the Skies" => s(
            &["You get X {E} , then you may pay any amount of {E}. Destroy each artifact, creature, and enchantment with mana value less than or equal to the amount of {E} paid this way."],
            |d, _| {
                use bolt_core::{W4cMassAct, W4cMassCmp, W4cMassEffect, W4cMassKind, W4cMassNum, W4cMassTest, W4cMassWho};
                const KINDS: &[W4cMassKind] = &[W4cMassKind::Artifact, W4cMassKind::Creature, W4cMassKind::Enchantment];
                const PAID: &[W4cMassTest] =
                    &[W4cMassTest::OneOf(KINDS), W4cMassTest::ManaValue(W4cMassCmp::AtMost, W4cMassNum::XPlus(0))];
                const ZERO: &[W4cMassTest] =
                    &[W4cMassTest::OneOf(KINDS), W4cMassTest::ManaValue(W4cMassCmp::AtMost, W4cMassNum::N(0))];
                const DESTROY: &[W4cMassAct] = &[W4cMassAct::Destroy];
                const SWEEP_PAID: Effect =
                    Effect::LaneW4cMass(W4cMassEffect::All { who: W4cMassWho::Everyone, tests: PAID, acts: DESTROY });
                const SWEEP_ZERO: Effect =
                    Effect::LaneW4cMass(W4cMassEffect::All { who: W4cMassWho::Everyone, tests: ZERO, acts: DESTROY });
                const ENERGY: Effect = Effect::Energy(1);
                const THEN: &[Effect] = &[Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::Removed, e: &SWEEP_PAID })];
                const NONE_PAID: &[Effect] = &[SWEEP_ZERO];
                d.lp_pb.w3c_h.on = true; // core lane H's energy payment
                let get = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::X, e: &ENERGY });
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayAnyEnergy { then: THEN });
                let none = Effect::LaneW3cH(W3cHEffect::If { count: W3cHCount::Removed, at_least: 1, then: &[], otherwise: NONE_PAID });
                spell(d, vec![], vec![get, pay, none]);
            },
        ),
        "Overlord of the Balemurk" => s(
            &[
                "Impending 5\u{2014}{1}{B}",
                "Whenever this permanent enters or attacks, mill four cards, then you may return a non-Avatar creature card or a planeswalker card from your graveyard to your hand.",
            ],
            |d, _| {
                // Impending as Overlord of the Hauntwoods (lane PA, CR 702.176).
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    mana: ManaCost::parse("{1}{B}").expect("cost"),
                    ..Default::default()
                });
                d.lp_pa.impending = 5;
                let mut ability = Ability::new(vec![], vec![Effect::LaneLpPa(LpPaEffect::RemoveTimeCounterSelf)]);
                ability.condition = Some(Condition::LpPaSourceHasTimeCounter);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
                for when in [When::Enters, When::Attacks] {
                    let mill = Effect::Mill { who: Who::You, n: 4 };
                    let back = Effect::ReturnPickFromGraveyardToHand(Pick::W5cMeta2NonAvatarCreatureOrPlaneswalker);
                    on(d, when, vec![], vec![mill, back]);
                }
            },
        ),
        "Unholy Heat" => s(
            &[
                "Unholy Heat deals 2 damage to target creature or planeswalker.",
                "Delirium \u{2014} Unholy Heat deals 6 damage instead if there are four or more card types among cards in your graveyard.",
            ],
            |d, _| {
                let e = meta2(W5cMeta2Effect::DamageOrDelirium { slot: 0, n: 2, delirium: 6 });
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![e]);
            },
        ),
        // The grant as Presence of Gond's; the copy as Kiki-Jiki's and Flameshadow Conjuring's (cap:
        // a copy of the creature's card, haste granted rather than copied).
        "Splinter Twin" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"{T}: Create a token that's a copy of this creature, except it has haste. Exile that token at the beginning of the next end step.\"",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let copy = meta2(W5cMeta2Effect::TokenCopyOfAttachedHasteExileAtEnd);
                let n = activated(d, "", false, vec![], vec![copy]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true; // {T}: the enchanted creature taps
            },
        ),
        "Enlightened Confidant" => s(
            &[
                "At the beginning of your end step, if you gained life this turn, surveil 1. If you put a card with mana value less than or equal to the amount of life you gained this turn into your graveyard this way, put that card into your hand.",
            ],
            |d, _| {
                // Lifelink: the keyword line.
                let effects = vec![
                    meta2(W5cMeta2Effect::NoteTopCard),
                    Effect::Surveil { n: 1 },
                    meta2(W5cMeta2Effect::NotedBinnedToHandIfMvAtMostLifeGained),
                ];
                let mut ability = Ability::new(vec![], effects);
                ability.condition = Some(Condition::YouGainedLifeThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        "Prismatic Ending" => s(
            &["Converge \u{2014} Exile target nonland permanent if its mana value is less than or equal to the number of colors of mana spent to cast this spell."],
            |d, _| spell(d, vec![NONLAND_PERMANENT], vec![meta2(W5cMeta2Effect::ExileSlotIfMvAtMostConverge(0))]),
        ),
        "Phelia, Exuberant Shepherd" => s(
            &["Whenever Phelia attacks, exile up to one other target nonland permanent. At the beginning of the next end step, return that card to the battlefield under its owner's control. If it entered under your control, put a +1/+1 counter on Phelia."],
            |d, _| {
                // Flash: the keyword line.
                on(d, When::Never, vec![], vec![meta2(W5cMeta2Effect::ReturnExiledCounterIfYours)]);
                let trigger = (d.triggers.len() - 1) as u8;
                let other = Filter { other: true, ..NONLAND_PERMANENT };
                let exile = meta2(W5cMeta2Effect::ExileSlotReturnAtNextEnd { slot: 0, trigger });
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![other], vec![exile]) });
            },
        ),
        _ => None,
    }
}

pub const W5_META2_SCRIPTED: &[&str] = &[
    "Birthing Ritual",
    "Salt Vampire",
    "Chalice of the Void",
    "Devourer of Destiny",
    "Wrath of the Skies",
    "Overlord of the Balemurk",
    "Unholy Heat",
    "Splinter Twin",
    "Enlightened Confidant",
    "Prismatic Ending",
    "Phelia, Exuberant Shepherd",
];
