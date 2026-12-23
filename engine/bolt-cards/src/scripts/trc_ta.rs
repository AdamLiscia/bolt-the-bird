//! Star Trek precons (trc), lane TA: the still-unsupported cards of "Federation Fleet" (Jean-Luc
//! Picard, Luminary) and "Landing Party" (Commander Spock), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/trc_ta.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbEffect};

const YOUR_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// A static on the card itself while `condition` holds (pg_p3_dorks's Drover of the Mighty).
fn static_if(d: &mut CardDef, condition: StaticCondition, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(condition),
        power: 0,
        toughness: 0,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

/// Station (CR 702.184), as Hearthhull's: tap another creature you control, its power in charge
/// counters, only as a sorcery; an artifact creature at `at`+.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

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
                d.activated[n].cycling = true;
            },
        ),
        "Data, Exploring Humanity" => s(
            &["Seek out — Whenever you draw your second card each turn, discover 4."],
            |d, _| on(d, When::YouDrawSecond, vec![], vec![Effect::Discover(4)]),
        ),
        // "One or two targets": two slots, at least one filled.
        "Vic Fontaine, One Night Only" => s(
            &["Seek out — Whenever you draw your second card each turn, one or two target creatures each get +2/+0 and gain lifelink until end of turn."],
            |d, _| {
                let mut effects = vec![];
                for slot in 0..2 {
                    effects.push(Effect::Pump { slot, power: 2, toughness: 0 });
                    effects.push(Effect::Grant { slot, keywords: Keywords::LIFELINK });
                }
                let mut a = Ability::new(vec![CREATURE; 2], effects);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::YouDrawSecond, ability: a });
            },
        ),
        // Claws Out's affinity.
        "Amanda Grayson, Logic's Link" => s(
            &[
                "Affinity for Vulcans",
                "Landfall — Whenever a land you control enters, put two +1/+1 counters on target creature you control.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerYouControl("Vulcan"));
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
            },
        ),
        // The flicker as Ephemerate-style `Flicker` (back at the beginning of the next end step).
        "Chief Kyle, Transporter Tech" => s(
            &["Landfall — Whenever a land you control enters, exile up to one other target creature you control. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                d.triggers.push(Trigger { when: When::LandYouControlEnters, ability: up_to(vec![another], vec![Effect::Flicker(0)]) });
            },
        ),
        "Temporal Tribulation" => s(
            &[
                "Exile two target permanents you control. Return those cards to the battlefield under their owner's control at the beginning of the next end step.",
                "Flashback {5}{U}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{5}{U}");
                spell(d, vec![YOUR_PERMANENT; 2], vec![Effect::Flicker(0), Effect::Flicker(1)]);
            },
        ),
        // Week WB's exile-until-this-leaves; Ward {2} as pg_b's.
        "Malfunctioning Holodeck" => s(
            &[
                "Ward {2}",
                "When this artifact enters, exile target nonland permanent an opponent controls until this artifact leaves the battlefield.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        // Loran's "You and target opponent each draw", two cards.
        "Commander William Riker" => s(
            &["{1}, {T}: You and target opponent each draw two cards."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                activated(d, "{1}", true, vec![opp], vec![draw(2), Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        "Fleet Captain Christopher Pike" => s(
            &[
                "Yes — {1}, {T}: Untap two other target creatures.",
                "No — {2}, {T}: Tap two other target creatures.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                activated(d, "{1}", true, vec![other; 2], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]);
                activated(d, "{2}", true, vec![other; 2], vec![Effect::Tap(0), Effect::Tap(1)]);
            },
        ),
        // The defending player's creature as The Tarrasque's; the copy is `CopyToken` of the source.
        "Giant Space Amoeba" => s(
            &["Whenever this creature attacks, target creature defending player controls gets -3/-0 until end of turn, then create a token that's a copy of this creature."],
            |d, _| {
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::Attacks, vec![theirs], vec![Effect::Pump { slot: 0, power: -3, toughness: 0 }, copy]);
            },
        ),
        // ---- Spacecraft (station as Hearthhull's; the N+ keywords are printed and matter only
        // while it's a creature) ----
        "U.S.S. Defiant, Tough Little Ship" => s(
            &[
                "When U.S.S. Defiant enters, destroy up to one target artifact or enchantment.",
                "Station",
                "5+ | Flying, hexproof",
            ],
            |d, _| {
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]) });
                station(d, 5);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::HEXPROOF);
            },
        ),
        // Sunblast Angel's sweep.
        "U.S.S. Enterprise-E, Sovereign" => s(
            &[
                "When U.S.S. Enterprise-E enters, destroy all tapped creatures.",
                "Station",
                "8+ | Flying, vigilance",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpPb(LpPbEffect::GrowDestroyAllTappedCreatures)]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
            },
        ),
        // Otherworld Atlas's charge counters on itself; "draw that many" as Cold-Eyed Selkie's.
        "Starship Enterprise" => s(
            &[
                "Landfall — Whenever a land you control enters, put four charge counters on Starship Enterprise.",
                "Station",
                "16+ | Flying",
                "Whenever Starship Enterprise deals combat damage to a player, draw that many cards.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::KindCounterSelf(4)]);
                station(d, 16);
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::DrawAmount]);
            },
        ),
        // Drover of the Mighty's "as long as you control a [subtype]" (printed subtypes: a
        // Spacecraft is one whether or not it's a creature yet).
        "Geordi La Forge, Innovator" => s(
            &[
                "Geordi La Forge can't be blocked if you control a Spacecraft.",
                "Whenever Geordi La Forge deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                static_if(d, StaticCondition::LpPbControlSubtype("Spacecraft"), Keywords::UNBLOCKABLE);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // "He explores" as Path of Discovery's "it explores" (the triggering object is Sulu);
        // the evasion as Manifold Key's.
        "Lieutenant Hikaru Sulu" => s(
            &[
                "Whenever Lieutenant Sulu becomes tapped, he explores.",
                "{2}{U}: Target creature can't be blocked this turn.",
            ],
            |d, _| {
                let him = Filter { triggering: true, ..CREATURE };
                on(d, When::BecomesTapped, vec![him], vec![Effect::Explore(0)]);
                activated(d, "{2}{U}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // Saga chapters as Roar of Endless Song's; the flickers as Chief Kyle's.
        "Balance of Terror" => s(
            &[
                "I — Destroy up to one other target artifact or enchantment.",
                "II, III — Exile up to one other target permanent you control. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
            ],
            |d, _| {
                let other = Filter { other: true, ..ARTIFACT_OR_ENCHANTMENT };
                chapter(d, 1, up_to(vec![other], vec![Effect::Destroy(0)]));
                let mine = Filter { other: true, ..YOUR_PERMANENT };
                for n in [2, 3] {
                    chapter(d, n, up_to(vec![mine], vec![Effect::Flicker(0)]));
                }
            },
        ),
        // 8+: Hydra Omnivore's "that much to each other opponent" (more than two players), only
        // while it has eight charge counters.
        "U.S.S. Prometheus, Prototype" => s(
            &[
                "Station",
                "4+ | Flying",
                "8+ | Multivector Assault Mode — Whenever U.S.S. Prometheus deals combat damage to an opponent, it deals that much damage to each other opponent.",
            ],
            |d, _| {
                station(d, 4);
                d.keywords = d.keywords.with(Keywords::FLYING);
                let rest = Effect::LaneMpPd(bolt_core::MpPdEffect::ThatMuchToEachOtherOpponent);
                conditional(d, When::MpPdDealsCombatDamageToOpponent, Condition::SourceKindCountersAtLeast(8), vec![], vec![rest]);
            },
        ),
        // Filigree Vector's charge counter, twice; Manifold Key's evasion; the draw as Explore's
        // land drop, tapped.
        "Jefferies Tube" => s(
            &[
                "{2}, {T}: Put two charge counters on target artifact.",
                "{3}, {T}: Target creature you control can't be blocked this turn.",
                "{4}, {T}: Draw a card. You may put a land card from your hand onto the battlefield tapped.",
            ],
            |d, _| {
                activated(d, "{2}", true, vec![ARTIFACT], vec![Effect::LaneLpPa(LpPaEffect::ChargeCounter(0)), Effect::LaneLpPa(LpPaEffect::ChargeCounter(0))]);
                activated(d, "{3}", true, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                activated(d, "{4}", true, vec![], vec![draw(1), Effect::MayPutLandFromHandTapped]);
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
    "Data, Exploring Humanity",
    "Vic Fontaine, One Night Only",
    "Amanda Grayson, Logic's Link",
    "Chief Kyle, Transporter Tech",
    "Temporal Tribulation",
    "Malfunctioning Holodeck",
    "Commander William Riker",
    "Fleet Captain Christopher Pike",
    "Giant Space Amoeba",
    "U.S.S. Defiant, Tough Little Ship",
    "U.S.S. Enterprise-E, Sovereign",
    "Starship Enterprise",
    "Geordi La Forge, Innovator",
    "Lieutenant Hikaru Sulu",
    "Balance of Terror",
    "U.S.S. Prometheus, Prototype",
    "Jefferies Tube",
];
