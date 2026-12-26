//! Cards push 5, lane cnt2: parked count cards that core lane cnt2's pieces (bolt-core
//! game/w5c_cnt2.rs) and the existing lane-A counts unlock. Card text: assets/CMD_oracle.json and
//! assets/CMD_oracle_ext.json. Tests: tests/w5_cnt2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCount};
use bolt_core::{LpPaEffect, LpPdCheck, LpVEffect, W5cCnt2Count, W5cCnt2Effect, W5cCnt2When, W5cMeta5Effect};

fn lane(e: W5cCnt2Effect) -> Effect {
    Effect::LaneW5cCnt2(e)
}

/// Count `n`, then do `what` with it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn mana(n: N, kind: Mana) -> Effect {
    W3cAEffect::Mana(n, kind).effect()
}

/// A static scaled by a count (as w3_c_a's `per`).
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// Earthbend's "When it dies or is exiled, return it to the battlefield tapped" (as lane E's).
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(
        d,
        When::Never,
        vec![],
        vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraTapped)],
    );
}

/// "Station" (CR 702.184), as lane E's: an artifact creature at `at` or more charge counters.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// "It becomes a [subtype] in addition to its other types." (for good; lane V's).
fn becomes(slot: u8, subs: &'static [&'static str]) -> Effect {
    Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(slot, subs))
}

static MULTICOLORED: N = N::W5cCnt2(W5cCnt2Count::MulticoloredPermanents);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "Colors among permanents you control" counts Kithkeeper itself. The three creatures may
        // include it (it's a creature you control), named as Heritage Druid's.
        "Kithkeeper" => s(
            &[
                "Vivid — When this creature enters, create X 1/1 green and white Kithkin creature tokens, where X is the number of colors among permanents you control.",
                "Tap three untapped creatures you control: This creature gets +3/+0 and gains flying until end of turn.",
            ],
            |d, t| {
                let make = run(N::ColorsAmong(W::You, What::ANY), Do::Tokens { who: W::You, def: t.kithkin });
                on(d, When::Enters, vec![], vec![make]);
                let pump = vec![Effect::PumpSelf { power: 3, toughness: 0 }, Effect::GrantSelf { keywords: Keywords::FLYING }];
                let n = activated(d, "", false, vec![], pump);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 3;
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        // Allies' colors in a static read printed subtypes (lane A's continuous rule); it counts
        // itself (green).
        "Earthen Ally" => s(
            &[
                "This creature gets +1/+0 for each color among Allies you control.",
                "{2}{W}{U}{B}{R}{G}: Earthbend 5.",
            ],
            |d, _| {
                per(d, Scope::This, 1, 0, N::ColorsAmong(W::You, What::sub(&["Ally"])));
                let bend = Effect::LaneLpPa(LpPaEffect::Earthbend { slot: 0, n: 5 });
                activated(d, "{2}{W}{U}{B}{R}{G}", false, vec![YOUR_LAND], vec![bend]);
                earthbend_return(d);
            },
        ),
        // Every kind of counter on Hancock (lane A's `AnyCounters`); undying from its keyword.
        "Hancock, Ghoulish Mayor" => s(
            &["Each other creature you control that's a Zombie or Mutant gets +X/+X, where X is the number of counters on Hancock."],
            |d, _| {
                let scope = Scope::W5cSmallYourEither("Zombie", "Mutant", true);
                per(d, scope, 1, 1, N::Source(Stat::AnyCounters));
            },
        ),
        // A creature that's also a Spacecraft counts once.
        "Focus Fire" => s(
            &["Focus Fire deals X damage to target attacking or blocking creature, where X is 2 plus the number of creatures and/or Spacecraft you control."],
            |d, _| {
                static X: N = N::Sum(&[
                    N::Fixed(2),
                    N::Permanents(W::You, What::CREATURE),
                    N::Permanents(W::You, What { noncreature: true, subtypes: &["Spacecraft"], ..What::ANY }),
                ]);
                let target = Filter { lpo_attacking_or_blocking: true, ..CREATURE };
                spell(d, vec![target], vec![run(X, Do::Damage(To::Slot(0)))]);
            },
        ),
        "Summon: Esper Ramuh" => s(
            &[
                "I — Judgment Bolt — This creature deals damage equal to the number of noncreature, nonland cards in your graveyard to target creature an opponent controls.",
                "II, III — Wizards you control get +1/+0 until end of turn.",
            ],
            |d, _| {
                let cards = N::Cards(W::You, What { noncreature: true, nonland: true, ..What::ANY });
                chapter(d, 1, Ability::new(vec![OPP_CREATURE], vec![run(cards, Do::Damage(To::Slot(0)))]));
                for n in [2, 3] {
                    let pump = Effect::PumpYourSubtypeEot { sub: "Wizard", power: 1, toughness: 0 };
                    chapter(d, n, Ability::new(vec![], vec![pump]));
                }
            },
        ),
        // X is its power as the trigger resolves (last known if it has left).
        "Halana and Alena, Partners" => s(
            &["At the beginning of combat on your turn, put X +1/+1 counters on another target creature you control, where X is Halana and Alena's power. That creature gains haste until end of turn."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                let counters = run(N::Source(Stat::Power), Do::Counters(On::Slot(0)));
                let haste = Effect::Grant { slot: 0, keywords: Keywords::HASTE };
                on(d, When::BeginCombatYourTurn, vec![other], vec![counters, haste]);
            },
        ),
        // "Another Insect you control dies" as The Great Goblin's.
        "Aatchik, Emerald Radian" => s(
            &[
                "When Aatchik enters, create a 1/1 green Insect creature token for each artifact and/or creature card in your graveyard.",
                "Whenever another Insect you control dies, put a +1/+1 counter on Aatchik. Each opponent loses 1 life.",
            ],
            |d, t| {
                let cards = N::Cards(W::You, What { artifact: true, creature: true, ..What::ANY });
                on(d, When::Enters, vec![], vec![run(cards, Do::Tokens { who: W::You, def: t.insect_green })]);
                d.lp_pb.another_dies_subtypes = Some(&["Insect"]);
                let lose = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![Effect::CountersSelf { n: 1 }, lose]);
            },
        ),
        // Only creatures are destroyed, so the artifacts among them are the artifact creatures:
        // X = creatures destroyed this way minus artifacts destroyed this way.
        "Join the Collective" => s(
            &["Destroy all creatures. Create X 1/1 colorless Borg artifact creature tokens, where X is the number of nonartifact creatures destroyed this way."],
            |d, t| {
                static DESTROYED: N = N::ThisWay(W::Everyone, What::CREATURE);
                static ARTIFACTS: N = N::ThisWay(W::Everyone, What::ARTIFACT);
                let destroy = W3cAEffect::Destroy(On::Each(W::Everyone, What::CREATURE)).effect();
                let borg = t.grown("borg_1_1_artifact");
                let make = run(N::Minus(&DESTROYED, &ARTIFACTS), Do::Tokens { who: W::You, def: borg });
                spell(d, vec![], vec![destroy, make]);
            },
        ),
        "Bumi Bash" => s(
            &[
                "Choose one —",
                "• Bumi Bash deals damage equal to the number of lands you control to target creature.",
                "• Destroy target land creature or nonbasic land.",
            ],
            |d, _| {
                let hit = run(N::Permanents(W::You, What::LAND), Do::Damage(To::Slot(0)));
                let land = Filter {
                    controller: Controller::Any,
                    lp_pd_check: LpPdCheck::W5cCnt2LandCreatureOrNonbasicLand,
                    ..YOUR_LAND
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![hit]),
                        Ability::new(vec![land], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        // Its power as the trigger resolves; "its power" is the Mutant's as it last existed.
        "Jenova, Ancient Calamity" => s(
            &[
                "At the beginning of combat on your turn, put a number of +1/+1 counters equal to Jenova's power on up to one other target creature. That creature becomes a Mutant in addition to its other types.",
                "Whenever a Mutant you control dies during your turn, you draw cards equal to its power.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let counters = run(N::Source(Stat::Power), Do::Counters(On::Slot(0)));
                d.triggers.push(Trigger {
                    when: When::BeginCombatYourTurn,
                    ability: up_to(vec![other], vec![counters, becomes(0, &["Mutant"])]),
                });
                let draw_power = run(N::W5cCnt2(W5cCnt2Count::DiedPower), Do::Draw(W::You));
                let dies = When::LaneW5cCnt2(W5cCnt2When::SubtypeYouControlDies("Mutant"));
                conditional(d, dies, Condition::YourTurn, vec![], vec![draw_power]);
            },
        ),
        "Vault 87: Forced Evolution" => s(
            &[
                "I — Gain control of target non-Mutant creature for as long as you control this Saga.",
                "II — Put a +1/+1 counter on target creature you control. It becomes a Mutant in addition to its other types.",
                "III — Draw cards equal to the greatest power among Mutants you control.",
            ],
            |d, _| {
                let non_mutant = Filter { not_subtype: Some("Mutant"), ..CREATURE };
                chapter(d, 1, Ability::new(vec![non_mutant], vec![Effect::GainControlWhileSource(0)]));
                let mutate = vec![Effect::Counters { slot: 0, n: 1 }, becomes(0, &["Mutant"])];
                chapter(d, 2, Ability::new(vec![YOUR_CREATURE], mutate));
                let greatest = N::Greatest(Stat::Power, W::You, What::sub(&["Mutant"]));
                chapter(d, 3, Ability::new(vec![], vec![run(greatest, Do::Draw(W::You))]));
            },
        ),
        "Butch DeLoria, Tunnel Snake" => s(
            &[
                "Tunnel Snakes Rule! — Whenever Butch DeLoria attacks, it gets +1/+1 until end of turn for each other Rogue and/or Snake you control.",
                "{1}{B}: Put a menace counter on another target creature. It becomes a Rogue in addition to its other types.",
            ],
            |d, _| {
                let others = N::Permanents(W::You, What::sub(&["Rogue", "Snake"]).other());
                let pump = run(others, Do::Pump { on: On::Source, power: 1, toughness: 1 });
                on(d, When::Attacks, vec![], vec![pump]);
                let other = Filter { other: true, ..CREATURE };
                let menace = Effect::KeywordCounter { slot: 0, keywords: Keywords::MENACE };
                activated(d, "{1}{B}", false, vec![other], vec![menace, becomes(0, &["Rogue"])]);
            },
        ),
        // The enters trigger keeps the X it was cast with (core lane cond's last-known X).
        "Morlun, Devourer of Spiders" => s(
            &[
                "Morlun enters with X +1/+1 counters on him.",
                "When Morlun enters, he deals X damage to target opponent.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                d.lp_pb.w5c_cond.enters_x_last_known = true;
                on(d, When::Enters, vec![OPPONENT], vec![run(N::X, Do::Damage(To::Slot(0)))]);
            },
        ),
        // Core lane meta5's look at the top X; revealing is information only.
        "Seismic Sense" => s(
            &["Look at the top X cards of your library, where X is the number of lands you control. You may reveal a creature or land card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                static LANDS: N = N::Permanents(W::You, What::LAND);
                let look = W5cMeta5Effect::LookAtTop {
                    count: &LANDS,
                    pick: Pick::CreatureOrLand,
                    to: LookTo::Hand,
                    rest: LookRest::BottomRandom,
                };
                spell(d, vec![], vec![Effect::LaneW5cMeta5(look)]);
            },
        ),
        // Counted as the trigger resolves.
        "Wojek Investigator" => s(
            &["At the beginning of your upkeep, investigate once for each opponent who has more cards in hand than you."],
            |d, t| {
                static MORE: N = N::W5cCnt2(W5cCnt2Count::OpponentsWithMoreCardsInHand);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![lane(W5cCnt2Effect::Investigate { def: t.clue, count: &MORE })]);
            },
        ),
        // Commanders you control: on the battlefield (or a spell of yours on the stack).
        "Command Chair" => s(
            &[
                "This artifact enters tapped.",
                "{T}: Add three mana of any one color.",
                "{T}: Add X mana of any one color, where X is the greatest mana value among commanders you control.",
            ],
            |d, _| {
                d.enters_tapped = true;
                activated(d, "", true, vec![], vec![Effect::AddManaOneColor(3)]);
                let x = N::W5cCnt2(W5cCnt2Count::GreatestCommanderMv { controlled: true });
                activated(d, "", true, vec![], vec![mana(x, Mana::OneColor)]);
            },
        ),
        // "Your commanders": the commanders you own, in any zone. Living weapon as Kaldra
        // Compleat's.
        "Tangleweave Armor" => s(
            &[
                "Living weapon",
                "Equipped creature gets +X/+X, where X is the greatest mana value among your commanders.",
                "Equip {4}",
            ],
            |d, t| {
                let germ = Effect::CreateToken { who: Who::You, def: t.germ, n: 1 };
                on(d, When::Enters, vec![], vec![germ, Effect::AttachToCreated]);
                let x = N::W5cCnt2(W5cCnt2Count::GreatestCommanderMv { controlled: false });
                per(d, Scope::Attached, 1, 1, x);
                equip(d, "{4}");
            },
        ),
        // Flying as lane E's Warmaker Gunship (it matters only while it's a creature).
        "Infinite Guideline Station" => s(
            &[
                "When Infinite Guideline Station enters, create a tapped 2/2 colorless Robot artifact creature token for each multicolored permanent you control.",
                "Station",
                "12+ | Flying",
                "Whenever Infinite Guideline Station attacks, draw a card for each multicolored permanent you control.",
            ],
            |d, t| {
                let robot = t.grown("robot_2_2_artifact");
                on(d, When::Enters, vec![], vec![run(MULTICOLORED, Do::TokensTapped { def: robot })]);
                station(d, 12);
                static_on(d, Scope::This, false, Keywords::FLYING);
                let st = d.statics.last_mut().expect("just added");
                st.condition = Some(StaticCondition::KindCountersAtLeast(12));
                on(d, When::Attacks, vec![], vec![run(MULTICOLORED, Do::Draw(W::You))]);
            },
        ),
        "White Lotus Tile" => s(
            &[
                "This artifact enters tapped.",
                "{T}: Add X mana of any one color, where X is the greatest number of creatures you control that have a creature type in common.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let x = N::W5cCnt2(W5cCnt2Count::MostCreaturesSharingAType);
                activated(d, "", true, vec![], vec![mana(x, Mana::OneColor)]);
            },
        ),
        "The Boulder, Ready to Rumble" => s(
            &["Whenever The Boulder attacks, earthbend X, where X is the number of creatures you control with power 4 or greater."],
            |d, _| {
                static BIG: N = N::Permanents(W::You, What { min_power: Some(4), ..What::CREATURE });
                on(d, When::Attacks, vec![YOUR_LAND], vec![lane(W5cCnt2Effect::Earthbend { slot: 0, count: &BIG })]);
                earthbend_return(d);
            },
        ),
        // X counts the Plaza itself.
        "Kyoshi Island Plaza" => s(
            &[
                "When Kyoshi Island Plaza enters, search your library for up to X basic land cards, where X is the number of Shrines you control. Put those cards onto the battlefield tapped, then shuffle.",
                "Whenever another Shrine you control enters, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                static SHRINES: N = N::Permanents(W::You, What::sub(&["Shrine"]));
                on(d, When::Enters, vec![], vec![lane(W5cCnt2Effect::SearchBasicsTapped(&SHRINES))]);
                let basic = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                on(d, When::AnotherYouControlEntersWithSubtype("Shrine"), vec![], vec![basic]);
            },
        ),
        // Only the active player can play a land (CR 305.2), so "you play a land" is a land played
        // during your turn.
        "The Endstone" => s(
            &[
                "Whenever you play a land or cast a spell, draw a card.",
                "At the beginning of your end step, your life total becomes half your starting life total, rounded up.",
            ],
            |d, _| {
                conditional(d, When::PlayerPlaysLand, Condition::YourTurn, vec![], vec![draw(1)]);
                on(d, When::YouCast, vec![], vec![draw(1)]);
                let half = lane(W5cCnt2Effect::LifeBecomesHalfStarting);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![half]);
            },
        ),
        "Elixir" => s(
            &[
                "This artifact enters tapped.",
                "{5}, {T}, Exile this artifact: Shuffle all nonland cards from your graveyard into your library. You gain life equal to the number of cards shuffled into your library this way.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "{5}", true, vec![], vec![lane(W5cCnt2Effect::ShuffleNonlandGraveyardGainLife)]);
                d.activated[n].exile_self = true;
            },
        ),
        // An artifact creature Hero gets it once; Artificers in a static read printed subtypes.
        "Cid, Timeless Artificer" => s(
            &[
                "Artifact creatures and Heroes you control get +1/+1 for each Artificer you control and each Artificer card in your graveyard.",
                "A deck can have any number of cards named Cid, Timeless Artificer.",
                "Cycling {W}{U}",
            ],
            |d, _| {
                static ARTIFICERS: N = N::Sum(&[
                    N::Permanents(W::You, What::sub(&["Artificer"])),
                    N::Cards(W::You, What::sub(&["Artificer"])),
                ]);
                per(d, Scope::W5cCnt2YourArtifactCreaturesOrSubtype("Hero"), 1, 1, ARTIFICERS);
                let n = activated(d, "{W}{U}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // "That many": the creatures this exiled (lane A's `ThisWay`).
        "Mass Polymorph" => s(
            &["Exile all creatures you control, then reveal cards from the top of your library until you reveal that many creature cards. Put all creature cards revealed this way onto the battlefield, then shuffle the rest of the revealed cards into your library."],
            |d, _| {
                static EXILED: N = N::ThisWay(W::You, What::CREATURE);
                let exile = W3cAEffect::Exile(On::Each(W::You, What::CREATURE)).effect();
                spell(d, vec![], vec![exile, lane(W5cCnt2Effect::RevealUntilCreatureCards(&EXILED))]);
            },
        ),
        // Counted as it enters (core lane cnt2's counted kind counters); "suspect" is its kind.
        "Investigator's Journal" => s(
            &[
                "This artifact enters with a number of suspect counters on it equal to the greatest number of creatures a player controls.",
                "{2}, {T}, Remove a suspect counter from this artifact: Draw a card.",
                "{2}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                d.lp_pb.w5c_cnt2.enters_kind_counters = Some(N::W5cCnt2(W5cCnt2Count::GreatestCreaturesAPlayerControls));
                let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
                d.activated[n].remove_kind_counters = 1;
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Permanent cards: lands, creatures, artifacts, enchantments, planeswalkers and battles
        // (core lane post1's count reduction); "Immune" prevents only combat damage to it.
        "Diamond Weapon" => s(
            &[
                "This spell costs {1} less to cast for each permanent card in your graveyard.",
                "Immune — Prevent all combat damage that would be dealt to Diamond Weapon.",
            ],
            |d, _| {
                static PERMANENT_CARDS: N = N::Cards(
                    W::You,
                    What {
                        land: true,
                        creature: true,
                        artifact: true,
                        enchantment: true,
                        planeswalker: true,
                        battle: true,
                        ..What::ANY
                    },
                );
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&PERMANENT_CARDS), 1));
                d.lp_pb.w5c_cnt2.immune_to_combat_damage = true;
            },
        ),
        _ => None,
    }
}

pub const W5_CNT2_SCRIPTED: &[&str] = &[
    "Kithkeeper",
    "Earthen Ally",
    "Hancock, Ghoulish Mayor",
    "Focus Fire",
    "Summon: Esper Ramuh",
    "Halana and Alena, Partners",
    "Aatchik, Emerald Radian",
    "Join the Collective",
    "Bumi Bash",
    "Jenova, Ancient Calamity",
    "Vault 87: Forced Evolution",
    "Butch DeLoria, Tunnel Snake",
    "Morlun, Devourer of Spiders",
    "Seismic Sense",
    "Wojek Investigator",
    "Command Chair",
    "Tangleweave Armor",
    "Infinite Guideline Station",
    "White Lotus Tile",
    "The Boulder, Ready to Rumble",
    "Kyoshi Island Plaza",
    "The Endstone",
    "Elixir",
    "Cid, Timeless Artificer",
    "Mass Polymorph",
    "Investigator's Journal",
    "Diamond Weapon",
];
