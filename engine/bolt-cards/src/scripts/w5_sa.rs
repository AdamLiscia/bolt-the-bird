//! Cards push 5, lane SA: post-rotation Standard cards (newest sets first), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_sa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W3cHCount, W3cHEffect, W3cHKinds, W3cHSet, W4cP910Condition,
    W4cP910What as P9What, W4cP910When as P9When,
};

/// Count on resolution, then do it (w3_c_a's).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

const fn p9(when: P9When) -> When {
    When::W4cP910(when)
}

/// "the number of differently named lands you control" (Strange new worlds, as The Traveler's).
const LANDS_NAMED: N = N::DistinctNames(W::You, What::LAND);

/// "Whenever you attack while creatures you control have total power 8 or greater" (Tactical Officer's).
const FORMIDABLE_ATTACK: When = When::W4cP910(P9When::YouAttackWhileTotalPower(8));

/// "If `cond`, `then`; otherwise `otherwise`", checked as it resolves (w3_c_b's).
fn if_else(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "this enchantment has `n` or more quest counters on it".
const fn quests(n: i32) -> W3cBCond {
    W3cBCond::Holds(Condition::SourceQuestCountersAtLeast(n))
}

/// Station (CR 702.184), as trc_ta's (Hearthhull's): tap another creature you control, its power in
/// charge counters, only as a sorcery; an artifact creature at `at`+.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// A static on `scope` giving +`power`/+`toughness` and `keywords`.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    (st.power, st.toughness) = (power, toughness);
}

/// Other creatures you control.
const YOUR_OTHER_CREATURE: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Excalbian Gamemaster" => s(
            &[
                "Strange new worlds — When this creature enters, create X 1/1 red Officer creature tokens, where X is the number of differently named lands you control.",
                "Whenever this creature or another creature you control dies, put a +1/+1 counter on target creature you control.",
            ],
            |d, t| {
                let officers = run(LANDS_NAMED, Do::Tokens { who: W::You, def: t.grown("officer_1_1_red") });
                on(d, When::Enters, vec![], vec![officers]);
                on(d, When::CreatureYouControlDies, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // One trigger for each of your creatures an opponent's spell or ability targets (Fey Steed's).
        "MACO Strike Team" => s(
            &["Whenever a creature you control becomes the target of a spell or ability an opponent controls, create a tapped 1/1 red Officer creature token."],
            |d, t| {
                let officer = Effect::CreateTokensTapped { def: t.grown("officer_1_1_red"), n: 1 };
                on(d, p9(P9When::YoursTargetedByOpponent(P9What::Any)), vec![], vec![officer]);
            },
        ),
        "Hologram Janeway" => s(
            &["Whenever you attack while creatures you control have total power 8 or greater, put a +1/+1 counter on target creature."],
            |d, _| on(d, FORMIDABLE_ATTACK, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
        ),
        // The impulse as Professional Face-Breaker's.
        "Kirk, Commanding Officer" => s(
            &[
                "Whenever you attack while creatures you control have total power 8 or greater, exile the top card of your library. You may play that card this turn.",
                "{2}, Sacrifice Kirk: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                on(d, FORMIDABLE_ATTACK, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                let n = activated(d, "{2}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // "Can't block this turn" as Zog's.
        "La'An Noonien-Singh, Security" => s(
            &["Whenever you attack while creatures you control have total power 8 or greater, target creature can't block this turn."],
            |d, _| {
                let cant = Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK };
                on(d, FORMIDABLE_ATTACK, vec![CREATURE], vec![cant]);
            },
        ),
        "Una Chin-Riley, Number One" => s(
            &["Whenever you attack while creatures you control have total power 8 or greater, target attacking creature gets +2/+0 and gains first strike until end of turn."],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                let strike = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE };
                on(d, FORMIDABLE_ATTACK, vec![attacker], vec![pump, strike]);
            },
        ),
        // X is Picard's power as the ability resolves (last known if he's gone).
        "Picard, Leading by Example" => s(
            &["{1}, {T}: Another target creature gets +X/+X until end of turn, where X is Picard's power. Activate only as a sorcery."],
            |d, _| {
                let another = Filter { other: true, ..CREATURE };
                let pump = run(N::Source(Stat::Power), Do::Pump { on: On::Slot(0), power: 1, toughness: 1 });
                let n = activated(d, "{1}", true, vec![another], vec![pump]);
                d.activated[n].sorcery = true;
            },
        ),
        // Nev's "creatures you control with counters on them" (any kind).
        "Dominion Supervisor" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature.",
                "Creatures you control with counters on them have trample.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                static_on(d, Scope::W4cP910YourCreaturesWithAnyCounter, false, Keywords::TRAMPLE);
            },
        ),
        // The discard is "unless" three or more quest counters, counted after this one.
        "Anthropological Mission" => s(
            &["Whenever you cast a noncreature spell, put a quest counter on this enchantment. Draw a card. Then discard a card unless this enchantment has three or more quest counters on it."],
            |d, _| {
                let rummage = if_else(quests(3), vec![], vec![discard(1)]);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::QuestCounterSelf, draw(1), rummage]);
            },
        ),
        // "That creature" as Juniper Order Ranger's (a `triggering` slot).
        "Support Mission" => s(
            &["Whenever a creature you control enters, put a quest counter on this enchantment. Put a +1/+1 counter on that creature. If this enchantment has five or more quest counters on it, instead put two +1/+1 counters on that creature."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                let one = Effect::Counters { slot: 0, n: 1 };
                let grow = if_else(quests(5), vec![Effect::Counters { slot: 0, n: 2 }], vec![one]);
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::QuestCounterSelf, grow]);
            },
        ),
        // An enchantment, so "another creature" is every creature.
        "Vengeance Mission" => s(
            &["Whenever a creature dies, put a quest counter on this enchantment. Target opponent loses 1 life. That player loses 2 life instead if there are seven or more quest counters on this enchantment."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let lose = |n| Effect::LoseLife { who: Who::TargetPlayer(0), n };
                let drain = if_else(quests(7), vec![lose(2)], vec![lose(1)]);
                on(d, When::AnotherCreatureDies, vec![opp], vec![Effect::QuestCounterSelf, drain]);
            },
        ),
        "Planetary Bombardment" => s(
            &["Planetary Bombardment deals 2 damage to target creature. Planetary Bombardment deals 4 damage to that creature instead if a creature died this turn."],
            |d, _| {
                let died = W3cBCond::Holds(Condition::CreatureDiedThisTurn);
                let hit = if_else(died, vec![damage(4, Recipient::Target(0))], vec![damage(2, Recipient::Target(0))]);
                spell(d, vec![CREATURE], vec![hit]);
            },
        ),
        "Shields Up!" => s(
            &["Target artifact or creature you control gains hexproof and indestructible until end of turn. If it's a creature, put a +1/+1 counter on it."],
            |d, _| {
                let yours = Filter { creatures: true, ..ARTIFACT }.controlled_by(Controller::You);
                let shields = Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE) };
                let grow = if_else(W3cBCond::SlotIsCreature(0), vec![Effect::Counters { slot: 0, n: 1 }], vec![]);
                spell(d, vec![yours], vec![shields, grow]);
            },
        ),
        // The exile replacement as Bot Bashing Time's.
        "Khaaaaaaaaaaaannn!" => s(
            &["Khaaaaaaaaaaaannn! deals twice X damage to target creature. If that creature would die this turn, exile it instead."],
            |d, _| {
                let hit = run(N::Times(2, &N::X), Do::Damage(To::Slot(0)));
                spell(d, vec![CREATURE], vec![hit, Effect::ExileIfDiesThisTurn(0)]);
            },
        ),
        // I as Sheoldred's Edict's first mode; III as Midgar's Reactor Raid's sacrifice.
        "In the Pale Moonlight" => s(
            &[
                "I — Each opponent sacrifices a nontoken creature of their choice.",
                "II — Investigate.",
                "III — You may sacrifice an artifact or creature. If you do, create two 2/2 black Romulan creature tokens.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::OpponentSacrificesOfKind(0)]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]));
                let romulans = Effect::CreateToken { who: Who::You, def: t.grown("romulan_2_2_black"), n: 2 };
                chapter(d, 3, Ability::new(vec![], vec![Effect::MaySacrificeArtifactOrCreature, romulans]));
            },
        ),
        // Gorma's "other creatures you control enter with an additional +1/+1 counter".
        "Deanna Troi, Psychic Counsel" => s(
            &["Other creatures you control enter with an additional +1/+1 counter on them."],
            |d, _| d.subsystems.w3c_a.others_enter_counters = Some((What::CREATURE, N::Fixed(1))),
        ),
        // The Traveler's count for both; Courser of Kruphix's lands from the top (looking at the
        // top card is information only).
        "Captain Pike, Fullness of Time" => s(
            &[
                "Strange new worlds — Captain Pike's power and toughness are each equal to the number of differently named lands you control.",
                "You may look at the top card of your library any time.",
                "You may play lands from the top of your library.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(LANDS_NAMED), Some(LANDS_NAMED)));
                d.lands_from_top = true;
            },
        ),
        // X counted once as it resolves; the tokens check the same lands.
        "The Destruction of Praxis" => s(
            &["Strange new worlds — All creatures get -X/-X until end of turn, where X is the number of differently named lands you control. If X is 6 or more, create two 2/1 red Klingon Warrior creature tokens with haste."],
            |d, t| {
                let all = On::Each(W::Everyone, What::CREATURE);
                let shrink = run(LANDS_NAMED, Do::Pump { on: all, power: -1, toughness: -1 });
                let klingons = Effect::CreateToken { who: Who::You, def: t.grown("klingon_warrior_2_1_red_haste"), n: 2 };
                let six = W3cBCond::Holds(Condition::ControlLandsWithDifferentNamesAtLeast(6));
                spell(d, vec![], vec![shrink, if_else(six, vec![klingons], vec![])]);
            },
        ),
        "Cantankerous Captain" => s(
            &["At the beginning of combat on your turn, target creature you control gets +1/+0 until end of turn. Then that creature gains menace until end of turn if creatures you control have total power 8 or greater."],
            |d, _| {
                let big = W3cBCond::Holds(Condition::W4cP910(W4cP910Condition::YourTotalPowerAtLeast(8)));
                let menace = if_else(big, vec![Effect::Grant { slot: 0, keywords: Keywords::MENACE }], vec![]);
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 0 };
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![pump, menace]);
            },
        ),
        // "Isn't a creature": fewer than ten charge counters (cap: a Sarcophagus animated by
        // another effect still counts as not a creature).
        "Sarcophagus, Ship of the Dead" => s(
            &[
                "Other creatures you control get +1/+0.",
                "Whenever a creature dies, if Sarcophagus isn't a creature, put a charge counter on it.",
                "Station",
                "10+ | Flying",
            ],
            |d, _| {
                anthem(d, Scope::OtherYourCreatures, 1, 0, Keywords::NONE);
                let not_yet = Condition::W3cHLessThan(W3cHCount::OnSource(W3cHKinds::OWN), 10);
                conditional(d, When::AnotherCreatureDies, not_yet, vec![], vec![Effect::KindCounterSelf(1)]);
                station(d, 10);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        // The cost as Heritage Druid's (Worf may be one of the two).
        "Worf, Honor-Bound Warrior" => s(
            &[
                "Whenever you attack while creatures you control have total power 8 or greater, double Worf's power until end of turn.",
                "Tap two untapped artifacts and/or creatures you control: Put a +1/+1 counter on Worf. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, FORMIDABLE_ATTACK, vec![], vec![Effect::DoublePowerSelf]);
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let a = &mut d.activated[n];
                a.tap_named_permanent = Some(Filter { creatures: true, ..ARTIFACT }.controlled_by(Controller::You));
                a.tap_named_count = 2;
                a.tap_named_includes_source = true;
                a.sorcery = true;
            },
        ),
        // The remove-then-spread as w3_c_h's attack "may remove a +1/+1 counter" (asked only with one).
        "Guiding Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "At the beginning of combat on your turn, you may remove a +1/+1 counter from this creature. If you do, put a +1/+1 counter on each other creature you control.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.enters_with_x_counters = true;
                const THEN: &[Effect] = &[
                    Effect::LaneW3cH(W3cHEffect::Remove { from: bolt_core::W3cHFrom::Source, kinds: W3cHKinds::PLUS, n: 1, up_to: false }),
                    Effect::LaneW3cH(W3cHEffect::PutEach { set: W3cHSet::Filter(&YOUR_OTHER_CREATURE), n: 1, untap: false }),
                ];
                let ask = Effect::LaneW3cH(W3cHEffect::May { count: W3cHCount::OnSource(W3cHKinds::PLUS), at_least: 1, then: THEN });
                on(d, When::BeginCombatYourTurn, vec![], vec![ask]);
            },
        ),
        // "Can't be beamed up": nothing beams up in the engine yet.
        "Marooned" => s(
            &[
                "Enchant artifact or creature",
                "When this Aura enters, you may pay {3}. If you do, tap enchanted permanent.",
                "Enchanted permanent doesn't untap during its controller's untap step and can't be beamed up.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![Filter { artifacts: true, ..CREATURE }], vec![]));
                let pay = W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::PayMana(ManaCost::parse("{3}").expect("cost")),
                    then: &[Effect::TapAttached],
                    otherwise: &[],
                };
                on(d, When::Enters, vec![], vec![Effect::LaneW3cB(pay)]);
                d.enchanted_doesnt_untap = true;
            },
        ),
        _ => None,
    }
}

pub const W5_SA_SCRIPTED: &[&str] = &[
    "Excalbian Gamemaster",
    "MACO Strike Team",
    "Hologram Janeway",
    "Kirk, Commanding Officer",
    "La'An Noonien-Singh, Security",
    "Una Chin-Riley, Number One",
    "Picard, Leading by Example",
    "Dominion Supervisor",
    "Anthropological Mission",
    "Support Mission",
    "Vengeance Mission",
    "Planetary Bombardment",
    "Shields Up!",
    "Khaaaaaaaaaaaannn!",
    "In the Pale Moonlight",
    "Deanna Troi, Psychic Counsel",
    "Captain Pike, Fullness of Time",
    "The Destruction of Praxis",
    "Cantankerous Captain",
    "Sarcophagus, Ship of the Dead",
    "Worf, Honor-Bound Warrior",
    "Guiding Hydra",
    "Marooned",
];
