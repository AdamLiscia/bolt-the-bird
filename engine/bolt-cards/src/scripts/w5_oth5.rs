//! Cards push 5, round 2, core lane oth5: the cards its pieces unlock (bolt-core game/w5c_oth5.rs):
//! protection from creatures / multicolored / each color / each of your opponents, "put into your
//! graveyard this turn" returns, reveal-the-top-N takes, reveal-until effects, searches of library
//! and/or graveyard, graveyards shuffled into libraries, artifact-creature and color changes, and
//! "as long as it's attacking". Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json.
//! Tests: tests/w5_oth5.rs (cards) and tests/w5_core_oth5.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAStat as Stat, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    W5cOth5Card as Card, W5cOth5Effect as E, W5cOth5Ext, W5cOth5N, W5cOth5Pro, W5cOth5Rest as Rest,
    W5cOth5Take as Take, W5cOth5To as To5, W5cOth5Until as Until, W5cOth5While,
};

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

const YOUR_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

const RED: [bool; 5] = [false, false, false, true, false];

fn lane(e: E) -> Effect {
    Effect::LaneW5cOth5(e)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "This creature gets +P/+T for each ..." (as core lane A's `per`).
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

fn crew(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[k].crew = n;
}

/// "Exhaust — [cost]: This Vehicle becomes an artifact creature. Put N +1/+1 counter(s) on it."
fn exhaust_animate(d: &mut CardDef, cost: &str, counters: i32) {
    let fx = vec![
        lane(E::SourceBecomesArtifactCreature),
        Effect::CountersSelf { n: counters },
    ];
    let k = activated(d, cost, false, vec![], fx);
    d.activated[k].exhaust = true;
}

fn reveal_take(n: W5cOth5N, what: Card, take: Take, to: To5, rest: Rest) -> Effect {
    lane(E::RevealTake {
        n,
        what,
        take,
        to,
        rest,
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- protection ----
        "Teysa, Envoy of Ghosts" => s(
            &[
                "Vigilance, protection from creatures",
                "Whenever a creature deals combat damage to you, destroy that creature. Create a 1/1 white and black Spirit creature token with flying.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::VIGILANCE);
                d.lp_pb.w5c_oth5 = W5cOth5Ext { pro: W5cOth5Pro::Creatures };
                let that = Filter { triggering: true, ..CREATURE };
                let token = Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 };
                on(d, When::CreatureDealsCombatDamageToYou, vec![that], vec![Effect::Destroy(0), token]);
            },
        ),
        "Eldritch Immunity" => s(
            &[
                "Target creature you control gains protection from each color until end of turn.",
                "Overload {4}{C}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![lane(E::ProEachColorEot(0))]);
                d.alt_cost = Some((ManaCost::parse("{4}{C}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![], vec![Effect::YourCreaturesProtectionEachColorEot]));
            },
        ),
        "Cliffside Rescuer" => s(
            &["{T}, Sacrifice this creature: Target permanent you control gains protection from each of your opponents until end of turn."],
            |d, _| {
                let n = activated(d, "", true, vec![YOUR_PERMANENT], vec![lane(E::ProOpponentsEot(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Stonecoil Serpent" => s(
            &[
                "Reach, trample, protection from multicolored",
                "This creature enters with X +1/+1 counters on it.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::REACH).with(Keywords::TRAMPLE);
                d.lp_pb.w5c_oth5 = W5cOth5Ext { pro: W5cOth5Pro::Multicolored };
                d.enters_with_x_counters = true;
            },
        ),
        // ---- put into your graveyard this turn ----
        "Twilight Shepherd" => s(
            &[
                "When this creature enters, return to your hand all cards in your graveyard that were put there from the battlefield this turn.",
                "Persist",
            ],
            |d, _| {
                let back = lane(E::ReturnThisTurnToHand { creature: false, from_battlefield: true });
                on(d, When::Enters, vec![], vec![back]);
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Fell Shepherd" => s(
            &[
                "Whenever this creature deals combat damage to a player, you may return to your hand all creature cards that were put into your graveyard from the battlefield this turn.",
                "{B}, Sacrifice another creature: Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                let back = lane(E::ReturnThisTurnToHand { creature: true, from_battlefield: true });
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![back]);
                let shrink = Effect::Pump { slot: 0, power: -2, toughness: -2 };
                let n = activated(d, "{B}", false, vec![CREATURE], vec![shrink]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Garna, the Bloodflame" => s(
            &[
                "When Garna enters, return to your hand all creature cards in your graveyard that were put there from anywhere this turn.",
                "Other creatures you control have haste.",
            ],
            |d, _| {
                let back = lane(E::ReturnThisTurnToHand { creature: true, from_battlefield: false });
                on(d, When::Enters, vec![], vec![back]);
                static_on(d, Scope::OtherYourCreatures, false, Keywords::HASTE);
            },
        ),
        "Continue?" => s(
            &["Choose up to four target creature cards in your graveyard that were put there from the battlefield this turn. Return them to the battlefield."],
            |d, _| {
                let died = Filter { from_battlefield_this_turn: true, ..graveyard_cards(true, Controller::You) };
                d.spell = Some(up_to(vec![died; 4], (0..4).map(Effect::Reanimate).collect()));
            },
        ),
        // ---- reveal the top N and take ----
        "Kruphix's Insight" => s(
            &["Reveal the top six cards of your library. Put up to three enchantment cards from among them into your hand and the rest of the revealed cards into your graveyard."],
            |d, _| {
                let fx = reveal_take(W5cOth5N::Fixed(6), Card::Enchantment, Take::UpTo(3), To5::Hand, Rest::Graveyard);
                spell(d, vec![], vec![fx]);
            },
        ),
        "Sylvan Messenger" => s(
            &["When this creature enters, reveal the top four cards of your library. Put all Elf cards revealed this way into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let elves = Card::AllSubtypes(&["Elf"]);
                let fx = reveal_take(W5cOth5N::Fixed(4), elves, Take::All, To5::Hand, Rest::BottomAnyOrder);
                on(d, When::Enters, vec![], vec![fx]);
            },
        ),
        "Glint Raker" => s(
            &[
                "This creature gets +X/+0, where X is the greatest mana value among artifacts you control.",
                "Whenever this creature deals combat damage to a player, you may reveal that many cards from the top of your library. Put an artifact card revealed this way into your hand and the rest into your graveyard.",
            ],
            |d, _| {
                per(d, Scope::This, 1, 0, N::Greatest(Stat::ManaValue, W::You, What::ARTIFACT));
                let fx = reveal_take(W5cOth5N::Amount, Card::Artifact, Take::One, To5::Hand, Rest::Graveyard);
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![fx]);
            },
        ),
        "Gishath, Sun's Avatar" => s(
            &["Whenever Gishath deals combat damage to a player, reveal that many cards from the top of your library. Put any number of Dinosaur creature cards from among them onto the battlefield and the rest on the bottom of your library in a random order."],
            |d, _| {
                let dinos = Card::CreatureOfType("Dinosaur");
                let fx = reveal_take(W5cOth5N::Amount, dinos, Take::Any, To5::Battlefield, Rest::BottomRandom);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![fx]);
            },
        ),
        "Augury Adept" => s(
            &["Whenever this creature deals combat damage to a player, reveal the top card of your library and put that card into your hand. You gain life equal to its mana value."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(E::RevealTopToHandGainMv)]),
        ),
        // ---- searches ----
        "Transit Mage" => s(
            &["When this creature enters, you may search your library for an artifact card with mana value 4 or 5, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let find = search(SearchFor::W5cOth5(Card::ArtifactMv(4, 5)), SearchTo::Hand);
                may(d, When::Enters, vec![], vec![find]);
            },
        ),
        "Radioactive Spider" => s(
            &["Fateful Bite \u{2014} {2}, Sacrifice this creature: Search your library for a Spider Hero card, reveal it, put it into your hand, then shuffle. Activate only as a sorcery."],
            |d, _| {
                let find = search(SearchFor::W5cOth5(Card::AllSubtypes(&["Spider", "Hero"])), SearchTo::Hand);
                let n = activated(d, "{2}", false, vec![], vec![find]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Delivery Moogle" => s(
            &["When this creature enters, search your library and/or graveyard for an artifact card with mana value 2 or less, reveal it, and put it into your hand. If you search your library this way, shuffle."],
            |d, _| {
                let find = lane(E::SearchZones { what: Card::ArtifactMv(0, 2), to: To5::Hand, hand: false });
                on(d, When::Enters, vec![], vec![find]);
            },
        ),
        // ---- reveal until ----
        "Treasure Hunt" => s(
            &["Reveal cards from the top of your library until you reveal a nonland card, then put all cards revealed this way into your hand."],
            |d, _| spell(d, vec![], vec![lane(E::RevealUntil(Until::NonlandAllToHand))]),
        ),
        "Will Riker, First in the Field" => s(
            &["At the beginning of combat on your turn, reveal cards from the top of your library until you reveal two land cards. Put those land cards onto the battlefield and the rest on the bottom of your library in a random order. Sacrifice those lands at the beginning of your next end step."],
            |d, _| on(d, When::BeginCombatYourTurn, vec![], vec![lane(E::RevealUntil(Until::TwoLandsSacrificeAtEnd))]),
        ),
        "Aspiring Champion" => s(
            &["Ruinous Ascension \u{2014} When this creature deals combat damage to a player, sacrifice it. If you do, reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield, then shuffle the rest into your library. If that creature is a Demon, it deals damage equal to its power to each opponent."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(E::RevealUntil(Until::SacrificeThenCreature))]),
        ),
        // ---- graveyards into libraries ----
        "Learn from the Past" => s(
            &["Target player shuffles their graveyard into their library.", "Draw a card."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![lane(E::ShuffleGraveyard(Some(0))), draw(1)]),
        ),
        // "Any number": capped at 20 cards (Loaming Shaman's cap).
        "Perpetual Timepiece" => s(
            &[
                "{T}: Mill two cards.",
                "{2}, Exile this artifact: Shuffle any number of target cards from your graveyard into your library.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                let yours = graveyard_cards(false, Controller::You);
                let n = activated(d, "{2}", false, vec![yours; 20], vec![lane(E::ShuffleTargetsIntoLibrary)]);
                d.activated[n].exile_self = true;
                d.activated[n].ability.min_targets = Some(0);
            },
        ),
        "Struggle // Survive" => s(
            &[
                "Struggle deals damage to target creature equal to the number of lands you control.",
                "Split: Aftermath",
                "Split: Each player shuffles their graveyard into their library.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![run(N::Permanents(W::You, What::LAND), Do::Damage(To::Slot(0)))]);
                omen(d, Ability::new(vec![], vec![lane(E::ShuffleGraveyard(None))]));
                d.aftermath = true;
            },
        ),
        // ---- type and color changes ----
        "I Am Iron Man" => s(
            &[
                "Until end of turn, target artifact or creature becomes an artifact creature with base power and toughness 4/4 and gains flying.",
                "Draw a card.",
            ],
            |d, _| {
                let become_ = lane(E::BecomeArtifactCreatureEot { slot: 0, power: 4, toughness: 4 });
                let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![become_, fly, draw(1)]);
            },
        ),
        "Mind Transfer Protocol" => s(
            &[
                "Until end of turn, target artifact or creature becomes an artifact creature with base power and toughness 4/5.",
                "Draw a card.",
            ],
            |d, _| {
                let become_ = lane(E::BecomeArtifactCreatureEot { slot: 0, power: 4, toughness: 5 });
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![become_, draw(1)]);
            },
        ),
        "Rocketeer Boostbuggy" => s(
            &[
                "Whenever this Vehicle attacks, create a Treasure token.",
                "Exhaust \u{2014} {3}: This Vehicle becomes an artifact creature. Put a +1/+1 counter on it.",
                "Crew 1",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                exhaust_animate(d, "{3}", 1);
                crew(d, 1);
            },
        ),
        "Marshals' Pathcruiser" => s(
            &[
                "When this Vehicle enters, search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "Exhaust \u{2014} {W}{U}{B}{R}{G}: This Vehicle becomes an artifact creature. Put two +1/+1 counters on it.",
                "Crew 5",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                exhaust_animate(d, "{W}{U}{B}{R}{G}", 2);
                crew(d, 5);
            },
        ),
        "Crimson Wisps" => s(
            &[
                "Target creature becomes red and gains haste until end of turn.",
                "Draw a card.",
            ],
            |d, _| {
                let red = lane(E::BecomeColorEot { slot: 0, colors: RED });
                let haste = Effect::Grant { slot: 0, keywords: Keywords::HASTE };
                spell(d, vec![CREATURE], vec![red, haste, draw(1)]);
            },
        ),
        "Kitesail Corsair" => s(&["This creature has flying as long as it's attacking."], |d, _| {
            static_on(d, Scope::This, false, Keywords::FLYING);
            d.statics.last_mut().expect("just added").condition =
                Some(StaticCondition::W5cOth5(W5cOth5While::SourceAttacking));
        }),
        _ => None,
    }
}

pub const W5_OTH5_SCRIPTED: &[&str] = &[
    "Teysa, Envoy of Ghosts",
    "Eldritch Immunity",
    "Cliffside Rescuer",
    "Stonecoil Serpent",
    "Twilight Shepherd",
    "Fell Shepherd",
    "Garna, the Bloodflame",
    "Continue?",
    "Kruphix's Insight",
    "Sylvan Messenger",
    "Glint Raker",
    "Gishath, Sun's Avatar",
    "Augury Adept",
    "Transit Mage",
    "Radioactive Spider",
    "Delivery Moogle",
    "Treasure Hunt",
    "Will Riker, First in the Field",
    "Aspiring Champion",
    "Learn from the Past",
    "Perpetual Timepiece",
    "Struggle // Survive",
    "I Am Iron Man",
    "Mind Transfer Protocol",
    "Rocketeer Boostbuggy",
    "Marshals' Pathcruiser",
    "Crimson Wisps",
    "Kitesail Corsair",
];
