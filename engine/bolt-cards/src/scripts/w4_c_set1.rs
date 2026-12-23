//! Cards push 4, lane set1: cards whose engine pieces already exist, in the base and in lanes p910,
//! search and p1. The only engine change is Illusionist's Bracers' trigger, for Battlemage's Bracers
//! (`Game::fire_equipped_activated`).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_set1.rs.
//!
//! Limits, each the engine's:
//! - Mothdust Changeling needs core-w4-bugs60 merged before this lane or with it. Without it, a creature
//!   with shroud can't be tapped for the cost, and a Mothdust that was blinked with the ability on the
//!   stack gains flying.
//! - Stalking Vengeance needs core-w4-lastknown. Without it, the dead creature deals the damage as its
//!   card is now: lifelink or infect that something gave it doesn't count, lifelink gives the life to
//!   its owner, and if it's back on the battlefield the new object deals it. With it one case is left: a
//!   creature that has moved again before the trigger goes on the stack (one effect kills and returns
//!   it) still counts as it is then.
//! - Continue?: the creatures enter one after another, so one that watches creatures enter (Soul Warden)
//!   misses those before it. Lane mass's `w4cmass_enter` does it right; once that's merged, this needs an
//!   effect that gives it the targets.
//! - Mayael's Aria: with three or more players, an opponent's Platinum Angel protects only that opponent;
//!   the others still lose (`Game::win_game`; lane core-w4-bugs102).
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpPaEffect, LpPbEffect, W4cP1Amount, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose,
    W4cP910Effect, W4cSearchEffect,
};

const FLIER: Filter = Filter {
    creature_needs_flying: true,
    ..CREATURE
};
const NONFLIER: Filter = Filter {
    creature_without_flying: true,
    ..CREATURE
};
const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Bestow (CR 702.103) as Nighthowler's (pg_lp_n). Its own keywords come from the oracle.
        "Celestial Archon" => s(
            &[
                "Bestow {5}{W}{W}",
                "Enchanted creature gets +4/+4 and has flying and first strike.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{5}{W}{W}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                attached(d, false, 4, 4, Keywords::FLYING.with(Keywords::FIRST_STRIKE));
            },
        ),
        // As Illusionist's Bracers, with Rings of Brighthearth's payment (both pg_d1).
        "Battlemage's Bracers" => s(
            &[
                "Equipped creature has haste.",
                "Whenever an ability of equipped creature is activated, if it isn't a mana ability, you may pay {1}. If you do, copy that ability. You may choose new targets for the copy.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::HASTE);
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::YouActivateNonManaAbility, vec![], vec![pay, Effect::CopyExtraAbility]);
                d.mana_ext.copies_equipped_abilities = true;
                equip(d, "{2}");
            },
        ),
        "Clan Defiance" => s(
            &[
                "Choose one or more —",
                "• Clan Defiance deals X damage to target creature with flying.",
                "• Clan Defiance deals X damage to target creature without flying.",
                "• Clan Defiance deals X damage to target player or planeswalker.",
            ],
            |d, _| {
                // Every nonempty set of the three, as Kill! Maim! Burn! (w3_d7). Bit i: mode i.
                let kinds = [FLIER, NONFLIER, PLAYER_OR_PLANESWALKER];
                let sets = (1u32..8).map(|m| {
                    let targets: Vec<Filter> = (0..3).filter(|i| m & (1 << i) != 0).map(|i| kinds[i]).collect();
                    let hit = |k| Effect::DamageX { to: Recipient::Target(k) };
                    let effects = (0..targets.len() as u8).map(hit).collect();
                    Ability::new(targets, effects)
                });
                modes(d, sets.collect());
            },
        ),
        // Each gate looks at the board as it is then, and stops the rest: with no power 5 there is
        // no power 10 or 20 either.
        "Mayael's Aria" => s(
            &["At the beginning of your upkeep, put a +1/+1 counter on each creature you control if you control a creature with power 5 or greater. Then you gain 10 life if you control a creature with power 10 or greater. Then you win the game if you control a creature with power 20 or greater."],
            |d, _| {
                let steps = vec![
                    Effect::GateControlPowerAtLeast(5),
                    Effect::CountersAll { who: Who::You, n: 1 },
                    Effect::GateControlPowerAtLeast(10),
                    Effect::GainLife { who: Who::You, n: 10 },
                    Effect::GateControlPowerAtLeast(20),
                    Effect::WinTheGame,
                ];
                on(d, When::Upkeep { your_turn_only: true }, vec![], steps);
            },
        ),
        "Cloudshredder Sliver" => s(&["Sliver creatures you control have flying and haste."], |d, _| {
            let k = Keywords::FLYING.with(Keywords::HASTE);
            static_on(d, Scope::This, false, k);
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, k);
        }),
        // Targets as Brought Back's (pg_d3). They return together, as Dance of the Manse's
        // (pg_p3_church); X is 0 here, so nothing is animated.
        "Continue?" => s(
            &["Choose up to four target creature cards in your graveyard that were put there from the battlefield this turn. Return them to the battlefield."],
            |d, _| {
                let f = Filter { from_battlefield_this_turn: true, ..graveyard_cards(true, Controller::You) };
                let back = Effect::LaneLpPb(LpPbEffect::ReturnTargetsAnimatedIfX { min_x: u8::MAX });
                d.spell = Some(up_to(vec![f; 4], vec![back]));
            },
        ),
        // Not "another": it can tap itself, summoning sick or not (rulings).
        "Mothdust Changeling" => s(
            &["Changeling", "Tap an untapped creature you control: This creature gains flying until end of turn."],
            |d, _| {
                d.changeling = true;
                let fly = Effect::GrantSelf { keywords: Keywords::FLYING };
                let n = activated(d, "", false, vec![], vec![fly]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        // As Gaea's Blessing (w4_c_p910). "Any number": 100 slots after the player, all the cards a
        // Commander deck has.
        "Loaming Shaman" => s(
            &["When this creature enters, target player shuffles any number of target cards from their graveyard into their library."],
            |d, _| {
                let theirs = Filter { w4c_p910_first_targets_graveyard: true, ..graveyard_cards(false, Controller::Any) };
                let mut targets = vec![theirs; 101];
                targets[0] = Filter::PLAYER;
                let mut a = Ability::new(targets, vec![Effect::LaneW4cP910(W4cP910Effect::ShufflesTargetsIntoLibrary)]);
                a.min_targets = Some(1); // the player
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        // Lane p1's trigger: the creature as it last was, its power as the amount, and it deals the
        // damage (as Wrathful Red Dragon's Dragons).
        "Stalking Vengeance" => s(
            &["Whenever another creature you control dies, it deals damage equal to its power to target player or planeswalker."],
            |d, _| {
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Another, W4cP1Whose::You, &[W4cP1Was::Creature]);
                let when = When::LaneW4cP1(dies.amount(W4cP1Amount::Power));
                let hit = Effect::LaneLpPa(LpPaEffect::ExtraDealsAmountToSlot(0));
                on(d, when, vec![PLAYER_OR_PLANESWALKER], vec![hit]);
            },
        ),
        // Lane p1's trigger sees creatures that die together with the Gate (ruling); lane search's
        // three-zone search. "Any": the Gate itself, should it be a creature.
        "Gate to the Afterlife" => s(
            &[
                "Whenever a nontoken creature you control dies, you gain 1 life. Then you may draw a card. If you do, discard a card.",
                "{2}, {T}, Sacrifice this artifact: Search your graveyard, hand, and/or library for a card named God-Pharaoh's Gift and put it onto the battlefield. If you search your library this way, shuffle. Activate only if there are six or more creature cards in your graveyard.",
            ],
            |d, _| {
                let what = &[W4cP1Was::Creature, W4cP1Was::Nontoken];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::You, what);
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::LaneW4cP1(dies), vec![], vec![gain, Effect::MayContinue, draw(1), discard(1)]);
                let find = Effect::LaneW4cSearch(W4cSearchEffect::FromZones(&["God-Pharaoh's Gift"]));
                let n = activated(d, "{2}", true, vec![], vec![find]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].lpa_only_if = Some(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(6));
            },
        ),
        _ => None,
    }
}

pub const W4_C_SET1_SCRIPTED: &[&str] = &[
    "Celestial Archon",
    "Battlemage's Bracers",
    "Clan Defiance",
    "Mayael's Aria",
    "Cloudshredder Sliver",
    "Continue?",
    "Mothdust Changeling",
    "Loaming Shaman",
    "Stalking Vengeance",
    "Gate to the Afterlife",
];
