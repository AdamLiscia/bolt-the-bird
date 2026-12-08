//! Lane PB: the missing cards of Adam's Chaos (NL 44, Yidris, Maelstrom Wielder). Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_chaos.rs. Engine pieces: bolt-core/src/game/lp_pb.rs.
//! "Each player's" triggers act on the active player, so they're right at any number of seats.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "Enchant creature" / "Enchanted creature gets +P/+P and is goaded." (CR 701.15)
fn goad_aura(d: &mut CardDef, pump: i32) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, pump, pump, Keywords::NONE);
    d.goads_enchanted = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Yidris, Maelstrom Wielder" => s(
            &["Whenever Yidris deals combat damage to a player, as you cast spells from your hand this turn, they gain cascade."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(LpPbEffect::CascadeYourHandSpellsThisTurn)]);
                // Trigger 1: the cascade (CR 702.85a) each such spell gains, for the spell in `extra`.
                on(d, When::Never, vec![], vec![Effect::Cascade]);
                d.lp_pb.cascade_trigger = Some(1);
            },
        ),
        "Dictate of Kruphix" => s(&["At the beginning of each player's draw step, that player draws an additional card."], |d, _| {
            on(d, When::EachDrawStep, vec![], vec![Effect::ActivePlayerDraws(1)]);
        }),
        "Ghirapur Orrery" => s(
            &[
                "Each player may play an additional land on each of their turns.",
                "At the beginning of each player's upkeep, if that player has no cards in hand, that player draws three cards.",
            ],
            |d, _| {
                d.extra_land_drop_each_player = true;
                // An intervening "if" (CR 603.4).
                let empty = Condition::LpPbActivePlayerHandEmpty;
                conditional(d, When::Upkeep { your_turn_only: false }, empty, vec![], vec![Effect::ActivePlayerDraws(3)]);
            },
        ),
        "Well of Ideas" => s(
            &[
                "When this enchantment enters, draw two cards.",
                "At the beginning of each other player's draw step, that player draws an additional card.",
                "At the beginning of your draw step, draw two additional cards.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(2)]);
                on(d, When::EachDrawStep, vec![], vec![lane(LpPbEffect::WellOfIdeasDraw)]);
            },
        ),
        "Sire of Insanity" => s(&["At the beginning of each end step, each player discards their hand."], |d, _| {
            on(d, When::EndStep { your_turn_only: false }, vec![], vec![lane(LpPbEffect::EachPlayerDiscardsHand)]);
        }),
        "Crimson Honor Guard" => s(
            &["At the beginning of each player's end step, this creature deals 4 damage to that player unless they control a commander."],
            |d, _| {
                let hit = lane(LpPbEffect::DamageActivePlayerUnlessCommander(4));
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![hit]);
            },
        ),
        "Havoc Festival" => s(
            &["Players can't gain life.", "At the beginning of each player's upkeep, that player loses half their life, rounded up."],
            |d, _| {
                d.lp_pb.players_cant_gain_life = true;
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![lane(LpPbEffect::ActivePlayerLosesHalfLife)]);
            },
        ),
        "Keeper of Secrets" => s(
            &["Symphony of Pain — Whenever you cast a spell from anywhere other than your hand, this creature deals damage equal to that spell's mana value to target opponent."],
            |d, _| {
                on(d, When::LpPbYouCastNotFromHand, vec![OPPONENT], vec![lane(LpPbEffect::SourceDamageSlotAmount(0))]);
            },
        ),
        "Evolutionary Escalation" => s(
            &["At the beginning of your upkeep, put three +1/+1 counters on target creature you control and three +1/+1 counters on target creature an opponent controls."],
            |d, _| {
                let counters = vec![Effect::Counters { slot: 0, n: 3 }, Effect::Counters { slot: 1, n: 3 }];
                on(d, When::Upkeep { your_turn_only: true }, vec![YOUR_CREATURE, OPP_CREATURE], counters);
            },
        ),
        "Psychic Impetus" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2 and is goaded.", "Whenever enchanted creature attacks, you scry 2."],
            |d, _| {
                goad_aura(d, 2);
                on(d, When::EnchantedAttacks, vec![], vec![Effect::Scry { n: 2 }]);
            },
        ),
        "Parasitic Impetus" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2 and is goaded.",
                "Whenever enchanted creature attacks, its controller loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                goad_aura(d, 2);
                on(d, When::EnchantedAttacks, vec![], vec![lane(LpPbEffect::EnchantedControllerLosesYouGain(2))]);
            },
        ),
        "Predatory Impetus" => s(
            &["Enchant creature", "Enchanted creature gets +3/+3, must be blocked if able, and is goaded."],
            |d, _| {
                goad_aura(d, 3);
                // "Must be blocked if able" matters only while it's attacking: set as it attacks.
                on(d, When::EnchantedAttacks, vec![], vec![lane(LpPbEffect::EnchantedMustBeBlocked)]);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_CHAOS_SCRIPTED: &[&str] = &[
    "Yidris, Maelstrom Wielder",
    "Dictate of Kruphix",
    "Ghirapur Orrery",
    "Well of Ideas",
    "Sire of Insanity",
    "Crimson Honor Guard",
    "Havoc Festival",
    "Keeper of Secrets",
    "Evolutionary Escalation",
    "Psychic Impetus",
    "Parasitic Impetus",
    "Predatory Impetus",
];
