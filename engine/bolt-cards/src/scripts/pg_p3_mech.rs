//! Lane PB: playgroup parks unparked by new engine pieces (game/lp_pb.rs): Spr3adsh33t's Wheel of
//! Snakes (NL 82) and The Lich King (NL 138). Tests: tests/pg_p3_mech.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Wheel of Snakes ----
        "Crawlspace" => s(&["No more than two creatures can attack you each combat."], |d, _| {
            d.lp_pb.at_most_two_attack_you = true; // CR 508.1c, per defending player
        }),
        "Minds Aglow" => s(
            &["Join forces — Starting with you, each player may pay any amount of mana. Each player draws X cards, where X is the total amount of mana paid this way."],
            |d, _| spell(d, vec![], vec![lane(LpPbEffect::JoinForcesDraw)]),
        ),
        "Khorvath's Fury" => s(
            &["For each player, choose friend or foe. Each friend discards all cards from their hand, then draws that many cards plus one. Khorvath's Fury deals damage to each foe equal to the number of cards in their hand."],
            |d, _| spell(d, vec![], vec![lane(LpPbEffect::FriendOrFoeFury)]),
        ),
        "Wheel of Misfortune" => s(
            &["Each player secretly chooses a number 0 or greater, then all players reveal those numbers simultaneously and determine the highest and lowest numbers revealed this way. Wheel of Misfortune deals damage equal to the highest number to each player who chose that number. Each player who didn't choose the lowest number discards their hand, then draws seven cards."],
            |d, _| spell(d, vec![], vec![lane(LpPbEffect::SecretNumbersWheel)]),
        ),
        "Game Plan" => s(
            &[
                "Assist",
                "Each player shuffles their hand and graveyard into their library, then draws seven cards. Exile Game Plan.",
            ],
            |d, _| {
                d.lp_pb.assist = true; // CR 702.132a
                let effects = vec![lane(LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven), Effect::ExileSourceSpell];
                spell(d, vec![], effects);
            },
        ),
        // ---- The Lich King ----
        "Mogis, God of Slaughter" => s(
            &[
                "As long as your devotion to black and red is less than seven, Mogis isn't a creature.",
                "At the beginning of each opponent's upkeep, Mogis deals 2 damage to that player unless they sacrifice a creature of their choice.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([false, false, true, true, false], 7));
                let punish = lane(LpPbEffect::ActivePlayerSacrificesCreatureOrDamage(2));
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::NotYourTurn, vec![], vec![punish]);
            },
        ),
        "Keranos, God of Storms" => s(
            &[
                "As long as your devotion to blue and red is less than seven, Keranos isn't a creature.",
                "Reveal the first card you draw on each of your turns. Whenever you reveal a land card this way, draw a card. Whenever you reveal a nonland card this way, Keranos deals 3 damage to any target.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([false, true, false, true, false], 7));
                on(d, When::LpPbFirstDrawRevealedLand, vec![], vec![draw(1)]);
                on(d, When::LpPbFirstDrawRevealedNonland, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        "Sycorax Commander" => s(
            &["Sanctified Rules of Combat — When this creature enters, each opponent faces a villainous choice — That opponent discards all the cards in their hand, then draws that many cards minus one, or this creature deals damage to that player equal to the number of cards in their hand."],
            |d, _| on(d, When::Enters, vec![], vec![lane(LpPbEffect::VillainousDiscardOrDamage)]),
        ),
        "Diminishing Returns" => s(
            &["Each player shuffles their hand and graveyard into their library. You exile the top ten cards of your library. Then each player draws up to seven cards."],
            |d, _| {
                let effects = vec![lane(LpPbEffect::ShuffleHandGraveyardExileTen), lane(LpPbEffect::EachPlayerDrawsUpTo(7))];
                spell(d, vec![], effects);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_MECH_SCRIPTED: &[&str] = &[
    "Crawlspace",
    "Minds Aglow",
    "Khorvath's Fury",
    "Wheel of Misfortune",
    "Game Plan",
    "Mogis, God of Slaughter",
    "Keranos, God of Storms",
    "Sycorax Commander",
    "Diminishing Returns",
];
