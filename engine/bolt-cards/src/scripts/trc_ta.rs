//! Star Trek precons (trc), lane TA: the still-unsupported cards of "Federation Fleet" (Jean-Luc
//! Picard, Luminary) and "Landing Party" (Commander Spock), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/trc_ta.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Seek out (`When::YouDrawSecond`, as Erudite Wizard) ----
        "Dr. Pulaski, Cynical Clinician" => s(
            &["Seek out — Whenever you draw your second card each turn, you gain 4 life."],
            |d, _| on(d, When::YouDrawSecond, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]),
        ),
        // The rummage as Mental Discipline's discard cost (the player picks the card).
        "Ro Laren, Double Agent" => s(
            &[
                "Seek out — Whenever you draw your second card each turn, Ro Laren deals 2 damage to each opponent.",
                "{1}, {T}, Discard a card: Draw a card.",
            ],
            |d, _| {
                on(d, When::YouDrawSecond, vec![], vec![damage(2, Recipient::EachOpponent)]);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Rom and Leeta, Unlikely Pair" => s(
            &["Seek out — Whenever you draw your second card each turn, create two tapped Treasure tokens."],
            |d, t| on(d, When::YouDrawSecond, vec![], vec![Effect::CreateTokensTapped { def: t.treasure, n: 2 }]),
        ),
        // "Up to three" as Jaya's Immolating Inferno's slots.
        "Beverly Crusher, Ship's Doctor" => s(
            &["Seek out — Whenever you draw your second card each turn, put a +1/+1 counter on each of up to three target creatures."],
            |d, _| {
                let counters = (0..3).map(|k| Effect::Counters { slot: k, n: 1 }).collect();
                d.triggers.push(Trigger { when: When::YouDrawSecond, ability: up_to(vec![CREATURE; 3], counters) });
            },
        ),
        // Deepglow Skate's doubling, on one target artifact or creature you control.
        "Chief Miles O'Brien" => s(
            &["Seek out — Whenever you draw your second card each turn, double the number of each kind of counter on target artifact or creature you control."],
            |d, _| {
                let f = Filter { creatures: true, ..ARTIFACT }.controlled_by(Controller::You);
                on(d, When::YouDrawSecond, vec![f], vec![Effect::DoubleEachCounter(0)]);
            },
        ),
        "Tom Paris, Risk-Taker" => s(
            &["Seek out — Whenever you draw your second card each turn, creatures you control gain flying, double strike, vigilance, and haste until end of turn."],
            |d, _| {
                let k = Keywords::FLYING.with(Keywords::DOUBLE_STRIKE).with(Keywords::VIGILANCE).with(Keywords::HASTE);
                on(d, When::YouDrawSecond, vec![], vec![Effect::GrantAll { who: Who::You, keywords: k }]);
            },
        ),
        // The attack trigger as Alesha's raid (X is Julian's power, last known if he left).
        "Julian Bashir, Frontier Doctor" => s(
            &[
                "Seek out — Whenever you draw your second card each turn, put a +1/+1 counter on Julian Bashir.",
                "Whenever Julian Bashir attacks, return target creature card with mana value X or less from your graveyard to the battlefield, where X is Julian Bashir's power.",
            ],
            |d, _| {
                on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let f = Filter { mana_value_at_most_source_power: true, ..graveyard_cards(true, Controller::You) };
                on(d, When::Attacks, vec![f], vec![Effect::Reanimate(0)]);
            },
        ),
        // ---- Landfall and the rest ----
        "Syndicate Liquidators" => s(
            &["Landfall — Whenever a land you control enters, put two +1/+1 counters on target creature you control."],
            |d, _| on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
        ),
        // Questing Beast's evasion; basic landcycling as Ash Barrens'.
        "Cold-Blooded Crew" => s(
            &[
                "When this creature enters, put two +1/+1 counters on target creature.",
                "This creature can't be blocked by creatures with power 2 or less.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.not_blocked_by_power_at_most = Some(2);
                let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

pub const TRC_TA_SCRIPTED: &[&str] = &[
    "Dr. Pulaski, Cynical Clinician",
    "Ro Laren, Double Agent",
    "Rom and Leeta, Unlikely Pair",
    "Beverly Crusher, Ship's Doctor",
    "Chief Miles O'Brien",
    "Tom Paris, Risk-Taker",
    "Julian Bashir, Frontier Doctor",
    "Syndicate Liquidators",
    "Cold-Blooded Crew",
];
