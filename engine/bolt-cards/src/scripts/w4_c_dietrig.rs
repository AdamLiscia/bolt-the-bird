//! Cards push 4 core, lane dietrig: more triggers on dying and leaving (engine:
//! bolt-core/src/game/w4c_dietrig.rs, on top of lane p1's w4c_p1.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_dietrig.rs.

use super::*;
use bolt_core::W4cP1Was::*;
use bolt_core::{
    W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPool, W3cEThen, W3cHEffect, W3cHFrom, W3cHKinds,
    W4cDrEffect, W4cP1Amount, W4cP1Effect, W4cP1Event, W4cP1Return, W4cP1Was, W4cP1When, W4cP1Who,
    W4cP1Whose, W4CDR_BOUNTY, W4CDR_COIN,
};
use W4cP1Who::{Another, Any, Attached, NotAttached, This, ThisOrAnother};
use W4cP1Whose::{Anyone, EnchantedPlayer, Opponent, You};

const YOUR_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};
/// The card that died, for a trigger that returns it.
const THAT_CARD: Filter = Filter {
    triggering: true,
    ..graveyard_cards(false, Controller::Any)
};
const COIN: W3cHKinds = W3cHKinds::One(W4CDR_COIN);
const BOUNTY: W3cHKinds = W3cHKinds::One(W4CDR_BOUNTY);

const fn dies(who: W4cP1Who, whose: W4cP1Whose, was: &'static [W4cP1Was]) -> W4cP1When {
    W4cP1When::new(W4cP1Event::Dies, who, whose, was)
}

const fn leaves(who: W4cP1Who, whose: W4cP1Whose, was: &'static [W4cP1Was]) -> W4cP1When {
    W4cP1When::new(W4cP1Event::Leaves, who, whose, was)
}

fn when(d: &mut CardDef, w: W4cP1When, targets: Vec<Filter>, effects: Vec<Effect>) {
    on(d, When::LaneW4cP1(w), targets, effects);
}

const fn dr(e: W4cDrEffect) -> Effect {
    Effect::LaneW4cDr(e)
}

/// One counter of this kind on the target in `slot`.
const fn put(slot: u8, kind: W3cHKinds) -> Effect {
    Effect::LaneW3cH(W3cHEffect::Put {
        on: W3cHFrom::Slot(slot),
        kind,
        n: 1,
    })
}

const fn create(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Energy as Chthonian Nightmare's; the cast as Cosmic Cube's, with no limit on mana value.
        "Aetherworks Marvel" => s(
            &[
                "Whenever a permanent you control is put into a graveyard, you get {E} .",
                "{T}, Pay six {E}: Look at the top six cards of your library. You may cast a spell from among them without paying its mana cost. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                when(d, dies(Any, You, &[]), vec![], vec![Effect::Energy(1)]);
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::TopOfLibrary(6),
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                let n = activated(d, "", true, vec![], vec![cast]);
                d.activated[n].lppa_energy = 6;
            },
        ),
        "Resourceful Defense" => s(
            &[
                "Whenever a permanent you control leaves the battlefield, if it had counters on it, put those counters on target permanent you control.",
                "{4}{W}: Move any number of counters from target permanent you control onto a second target permanent you control.",
            ],
            |d, _| {
                let w = leaves(Any, You, &[HadCounters(W3cHKinds::Any)]).amount(W4cP1Amount::ItsZoneChange);
                when(d, w, vec![YOUR_PERMANENT], vec![dr(W4cDrEffect::PutItsCounters(0))]);
                let shift = Effect::LaneW3cH(W3cHEffect::MoveAnyBetweenSlots { from: 0, to: 1 });
                activated(d, "{4}{W}", false, vec![YOUR_PERMANENT; 2], vec![shift]);
            },
        ),
        "The Reaper, King No More" => s(
            &[
                "When The Reaper enters, put a -1/-1 counter on each of up to two target creatures.",
                "Whenever a creature an opponent controls with a -1/-1 counter on it dies, you may put that card onto the battlefield under your control. Do this only once each turn.",
            ],
            |d, _| {
                let shrink = vec![put(0, W3cHKinds::MINUS), put(1, W3cHKinds::MINUS)];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE; 2], shrink) });
                let take = vec![
                    Effect::StopIfDoneThisTurn,
                    Effect::MayContinue,
                    Effect::MarkDoneThisTurn,
                    Effect::LaneW4cP1(W4cP1Effect::ReturnIt(W4cP1Return::YOURS)),
                ];
                when(d, dies(Any, Opponent, &[Creature, HadCounters(W3cHKinds::MINUS)]), vec![THAT_CARD], take);
            },
        ),
        "Athreos, Shroud-Veiled" => s(
            &[
                "As long as your devotion to white and black is less than seven, Athreos isn't a creature.",
                "At the beginning of your end step, put a coin counter on another target creature.",
                "Whenever a creature with a coin counter on it dies or is put into exile, return that card to the battlefield under your control.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([true, false, true, false, false], 7));
                let another = Filter { other: true, ..CREATURE };
                on(d, When::EndStep { your_turn_only: true }, vec![another], vec![put(0, COIN)]);
                let w = W4cP1When::new(W4cP1Event::DiesOrExiled, Any, Anyone, &[Creature, HadCounters(COIN)]);
                when(d, w.amount(W4cP1Amount::ItsZoneChange), vec![], vec![dr(W4cDrEffect::ReturnThatCard)]);
            },
        ),
        "Bounty Board" => s(
            &[
                "{T}: Add one mana of any color.",
                "{1}, {T}: Put a bounty counter on target creature. Activate only as a sorcery.",
                "Whenever a creature with a bounty counter on it dies, each of its controller's opponents draws a card and gains 2 life.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "{1}", true, vec![CREATURE], vec![put(0, BOUNTY)]);
                d.activated[n].sorcery = true;
                let w = dies(Any, Anyone, &[Creature, HadCounters(BOUNTY)]).amount(W4cP1Amount::ItsController);
                when(d, w, vec![], vec![dr(W4cDrEffect::ItsControllersOpponentsDraw), dr(W4cDrEffect::ItsControllersOpponentsGain(2))]);
            },
        ),
        "Grismold, the Dreadsower" => s(
            &[
                "At the beginning of your end step, each player creates a 1/1 green Plant creature token.",
                "Whenever a creature token dies, put a +1/+1 counter on Grismold.",
            ],
            |d, t| {
                let def = t.grown("plant_1_1_green");
                let each = [Who::You, Who::EachOpponent].map(|who| Effect::CreateToken { who, def, n: 1 });
                on(d, When::EndStep { your_turn_only: true }, vec![], each.to_vec());
                when(d, dies(Any, Anyone, &[Creature, Token]), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Flesh Carver" => s(
            &[
                "{1}{B}, Sacrifice another creature: Put two +1/+1 counters on this creature.",
                "When this creature dies, create an X/X black Horror creature token, where X is this creature's power.",
            ],
            |d, t| {
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::CountersSelf { n: 2 }]);
                d.activated[n].sacrifice_other_creature = true;
                let horror = Effect::CreateTokenXxAmount { def: t.grown("horror_x_black") };
                when(d, dies(This, Anyone, &[]).amount(W4cP1Amount::Power), vec![], vec![horror]);
            },
        ),
        // Mentor as Danny Pink's.
        "Felisa, Fang of Silverquill" => s(
            &[
                "Mentor",
                "Whenever a nontoken creature you control dies, if it had counters on it, create X tapped 2/1 white and black Inkling creature tokens with flying, where X is the number of counters it had on it.",
            ],
            |d, t| {
                let lesser = Filter { attacking: true, power_less_than_source: true, ..CREATURE };
                on(d, When::Attacks, vec![lesser], vec![Effect::Counters { slot: 0, n: 1 }]);
                let w = dies(Any, You, &[Creature, Nontoken, HadCounters(W3cHKinds::Any)]);
                let inklings = Effect::CreateTokensAmountTapped { def: t.inkling };
                when(d, w.amount(W4cP1Amount::CountersOnIt), vec![], vec![inklings]);
            },
        ),
        // Two triggers for one: the enchanted creature, or another that's modified; never both.
        "One with the Kami" => s(
            &[
                "Enchant creature you control",
                "Whenever enchanted creature or another modified creature you control dies, create X 1/1 colorless Spirit creature tokens, where X is that creature's power.",
            ],
            |d, t| {
                d.aura = true;
                spell(d, vec![YOUR_CREATURE], vec![]);
                for w in [dies(Attached, Anyone, &[Creature]), dies(NotAttached, You, &[Creature, Modified])] {
                    let spirits = Effect::CreateTokensAmount { def: t.spirit_colorless };
                    when(d, w.amount(W4cP1Amount::Power), vec![], vec![spirits]);
                }
            },
        ),
        "Curse of Clinging Webs" => s(
            &[
                "Enchant player",
                "Whenever a nontoken creature enchanted player controls dies, exile it and you create a 1/2 green Spider creature token with reach.",
            ],
            |d, t| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let w = dies(Any, EnchantedPlayer, &[Creature, Nontoken]).amount(W4cP1Amount::ItsZoneChange);
                let exile = dr(W4cDrEffect::ExileThatCard);
                when(d, w, vec![], vec![exile, create(t.grown("spider_1_2_green_reach"))]);
            },
        ),
        "Extractor Demon" => s(
            &[
                "Whenever another creature leaves the battlefield, you may have target player mill two cards.",
                "Unearth {2}{B}",
            ],
            |d, _| {
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 2 };
                may(d, When::LaneW4cP1(leaves(Another, Anyone, &[Creature])), vec![Filter::PLAYER], vec![mill]);
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Partner with as Silvar's.
        "Nikara, Lair Scavenger" => s(
            &[
                "Partner with Yannik, Scavenging Sentinel",
                "Whenever another creature you control leaves the battlefield, if it had one or more counters on it, you draw a card and you lose 1 life.",
            ],
            |d, _| {
                let what = SearchFor::Named(&["Yannik, Scavenging Sentinel"]);
                let find = Effect::SlotPlayerSearches { slot: 0, what, to: SearchTo::Hand };
                on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
                let w = leaves(Another, You, &[Creature, HadCounters(W3cHKinds::Any)]);
                when(d, w, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Requiem Angel" => s(
            &["Whenever another non-Spirit creature you control dies, create a 1/1 white Spirit creature token with flying."],
            |d, t| when(d, dies(Another, You, &[Creature, NotSubtype("Spirit")]), vec![], vec![create(t.spirit)]),
        ),
        "Skola Grovedancer" => s(
            &[
                "Whenever a land card is put into your graveyard from anywhere, you gain 1 life.",
                "{2}{G}: Mill a card.",
            ],
            |d, _| {
                on(d, When::W4cDrLandCardToYourGraveyard, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                activated(d, "{2}{G}", false, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
            },
        ),
        // "Partner—Character select" is deck building only (CR 702.124), as Michelangelo's.
        "Splinter, the Mentor" => s(
            &[
                "Whenever Splinter or another nontoken creature you control leaves the battlefield, create a Mutagen token.",
                "Partner—Character select",
            ],
            |d, t| {
                let w = leaves(ThisOrAnother, You, &[Creature, Nontoken]);
                when(d, w, vec![], vec![create(t.grown("mutagen"))]);
            },
        ),
        "Tokka & Rahzar, Unsupervised" => s(
            &[
                "Whenever another nontoken creature you control leaves the battlefield, put a +1/+1 counter on Tokka & Rahzar and create a Treasure token. This ability triggers only once each turn.",
            ],
            |d, t| {
                let w = leaves(Another, You, &[Creature, Nontoken]).once_each_turn();
                when(d, w, vec![], vec![Effect::CountersSelf { n: 1 }, create(t.treasure)]);
            },
        ),
        "Screams from Within" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets -1/-1.",
                "When enchanted creature dies, return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                attached(d, false, -1, -1, Keywords::NONE);
                when(d, dies(Attached, Anyone, &[Creature]), vec![], vec![dr(W4cDrEffect::ReturnSourceAuraFromYours)]);
            },
        ),
        // The first ability is a mana ability (CR 605.1a) you activate yourself, as Springleaf Drum's.
        // Its "when you next cast" is this card's trigger 0.
        "Yuna, Grand Summoner" => s(
            &[
                "Grand Summon — {T}: Add one mana of any color. When you next cast a creature spell this turn, that creature enters with two additional +1/+1 counters on it.",
                "Whenever another permanent you control is put into a graveyard from the battlefield, if it had one or more counters on it, you may put that number of +1/+1 counters on target creature.",
            ],
            |d, _| {
                on(d, When::Never, vec![], vec![dr(W4cDrEffect::ThatSpellEntersWithPlus(2))]);
                activated(d, "", true, vec![], vec![Effect::AddManaAnyColor, Effect::NextCreatureSpellThisTurn(0)]);
                let w = dies(Another, You, &[HadCounters(W3cHKinds::Any)]).amount(W4cP1Amount::CountersOnIt);
                may(d, When::LaneW4cP1(w), vec![CREATURE], vec![Effect::CountersAmount(0)]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const W4_C_DIETRIG_SCRIPTED: &[&str] = &[
    "Aetherworks Marvel",
    "Resourceful Defense",
    "The Reaper, King No More",
    "Athreos, Shroud-Veiled",
    "Bounty Board",
    "Grismold, the Dreadsower",
    "Flesh Carver",
    "Felisa, Fang of Silverquill",
    "One with the Kami",
    "Curse of Clinging Webs",
    "Extractor Demon",
    "Nikara, Lair Scavenger",
    "Requiem Angel",
    "Skola Grovedancer",
    "Splinter, the Mentor",
    "Tokka & Rahzar, Unsupervised",
    "Screams from Within",
    "Yuna, Grand Summoner",
];
