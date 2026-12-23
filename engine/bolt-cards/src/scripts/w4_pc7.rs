//! Cards push 4, lane PC7: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc7.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cObjs, W3cRider, W3cTokens};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_c::{w3c_also, w3c_only_color};
use bolt_core::game::w3c_e::{W3cEEffect, W3cEGrant, W3cEN, W3cEWay, W3cEWho};
use bolt_core::{LpHEffect, LpOEffect, LpPaEffect, LpPbEffect};
use bolt_core::{W3cBAct, W3cBEffect, W3cBWho, W3cDAmount, W3cDCount, W3cHCount, W3cHEffect, W3cHSet};

/// Black permanents you control (a condition's set, not a target).
const BLACK_YOURS: Filter = Filter {
    any_permanent: true,
    color: Some(2),
    controller: Controller::You,
    ..Filter::ANY
};

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Undaunted (CR 702.125), as w3_c_d's Seeds of Renewal.
fn undaunted(d: &mut CardDef) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::Opponents, 1));
}

/// What an embalmed token is "except" (CR 702.128a).
fn embalmed(d: &mut CardDef) {
    w3c_only_color(d, Color::White);
    w3c_also(d, &["Zombie"]);
    d.cost = ManaCost::default();
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Morph as Nantuko Vigilante (w3_l12), the exchange as Spawnbroker (pg_p3_wizards).
        "Chromeshell Crab" => s(
            &[
                "Morph {4}{U}",
                "When this creature is turned face up, you may exchange control of target creature you control and target creature an opponent controls.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{4}{U}");
                let swap = Effect::LaneLpPa(LpPaEffect::ExchangeControl(0, 1));
                may(d, When::TurnedFaceUp, vec![YOUR_CREATURE, OPP_CREATURE], vec![swap]);
            },
        ),
        // Entwine as Tooth and Nail (pg_d3), the commander as Command Beacon (pg_c). Cap from that recipe:
        // with two commanders in the command zone it takes the first one.
        "Road of Return" => s(
            &[
                "Choose one —",
                "• Return target permanent card from your graveyard to your hand.",
                "• Put your commander into your hand from the command zone.",
                "Entwine {2}",
            ],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let (back, commander) = (Effect::Bounce(0), Effect::CommanderFromCommandZoneToHand);
                modes(
                    d,
                    vec![
                        Ability::new(vec![card], vec![back]),
                        Ability::new(vec![], vec![commander]),
                        Ability::new(vec![card], vec![back, commander]), // entwined
                    ],
                );
                d.entwine = ManaCost::parse("{2}");
            },
        ),
        // As it attacks, every attacking creature is one its controller controls (CR 508.1a).
        "Victory's Herald" => s(
            &["Whenever this creature attacks, attacking creatures gain flying and lifelink until end of turn."],
            |d, _| {
                let keywords = Keywords::FLYING.with(Keywords::LIFELINK);
                on(d, When::Attacks, vec![], vec![Effect::LaneLpO(LpOEffect::GrantYourAttackersEot(keywords))]);
            },
        ),
        // ---- Round two ----
        "Orim's Thunder" => s(
            &[
                "Kicker {R}",
                "Destroy target artifact or enchantment. If this spell was kicked, it deals damage equal to that permanent's mana value to target creature.",
            ],
            |d, _| {
                spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.kicker = ManaCost::parse("{R}");
                d.kicked_spell = Some(Ability::new(
                    vec![ARTIFACT_OR_ENCHANTMENT, CREATURE],
                    vec![
                        W3cAEffect::Keep(N::Slot(0, Stat::ManaValue)).effect(),
                        Effect::Destroy(0),
                        run(N::Kept, Do::Damage(To::Slot(1))),
                    ],
                ));
            },
        ),
        "Sublime Exhalation" => s(&["Undaunted", "Destroy all creatures."], |d, _| {
            undaunted(d);
            spell(d, vec![], vec![Effect::DestroyAllCreatures]);
        }),
        "Curtains' Call" => s(&["Undaunted", "Destroy two target creatures."], |d, _| {
            undaunted(d);
            spell(d, vec![CREATURE, CREATURE], vec![Effect::Destroy(0), Effect::Destroy(1)]);
        }),
        "Full Flowering" => s(&["Populate X times."], |d, _| {
            let populate = W3cHEffect::Repeat { count: W3cHCount::X, e: &Effect::Populate };
            d.lp_pb.w3c_h.on = true;
            spell(d, vec![], vec![Effect::LaneW3cH(populate)]);
        }),
        // The sacrifice as Ziatora, the Incinerator (pg_grow_r1_pb): trigger 1 is "when you do", its amount
        // the sacrificed creature's last-known power.
        "Heart-Piercer Manticore" => s(
            &[
                "When this creature enters, you may sacrifice another creature. When you do, this creature deals damage equal to that creature's power to any target.",
                "Embalm {5}{R}",
            ],
            |d, _| {
                let when_you_do = Effect::LaneLpPb(LpPbEffect::GrowReflexiveSacrificedPower(1));
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeAnother, when_you_do]);
                on(d, When::Never, vec![Filter::ANY], vec![Effect::DamageAmountToAny(0)]);
                let copy = W3cTokens { rider: Some(W3cRider(embalmed)), ..W3cTokens::of(W3cObjs::Source) };
                renew(d, "{5}{R}", vec![], vec![copy.effect()]);
            },
        ),
        // The enchantment is the damage's source.
        "Enchanter's Bane" => s(
            &["At the beginning of your end step, target enchantment deals damage equal to its mana value to its controller unless that player sacrifices it."],
            |d, _| {
                let burn = run(N::Slot(0, Stat::ManaValue), Do::DamageBy(On::Slot(0), To::Players(W::Slot(0))));
                let enchantment = Filter { artifacts: false, ..ARTIFACT_OR_ENCHANTMENT };
                let unless = W3cBEffect::May {
                    who: W3cBWho::ControllerOfSlot(0),
                    act: W3cBAct::SacrificeSlot(0),
                    then: &[],
                    otherwise: vec![burn].leak(), // kept for the life of the card pool, as w3_c_b's
                };
                on(d, When::EndStep { your_turn_only: true }, vec![enchantment], vec![Effect::LaneW3cB(unless)]);
            },
        ),
        // Monstrosity as Hydra Broodmaster's (pg_lp_h), with 5 for its X.
        "Giggling Skitterspike" => s(
            &[
                "Whenever this creature attacks, blocks, or becomes the target of a spell, it deals damage equal to its power to each opponent.",
                "{5}: Monstrosity 5.",
            ],
            |d, _| {
                const MONSTROSITY: Effect = Effect::LaneLpH(LpHEffect::MonstrosityX);
                let hit = run(N::Source(Stat::Power), Do::Damage(To::Players(W::Opponents)));
                for when in [When::Attacks, When::Blocks, When::BecomesTargetOfSpell] {
                    on(d, when, vec![], vec![hit]);
                }
                let five = W3cHEffect::With { count: W3cHCount::Fixed(5), e: &MONSTROSITY };
                activated(d, "{5}", false, vec![], vec![Effect::LaneW3cH(five)]);
                d.lp_pb.w3c_h.on = true;
            },
        ),
        // Undying is a keyword the engine carries out.
        "Gleeful Arsonist" => s(
            &["Whenever an opponent casts a noncreature spell, this creature deals damage equal to its power to that player."],
            |d, _| {
                let hit = run(N::Source(Stat::Power), Do::Damage(To::Players(W::About)));
                on(d, When::OpponentCastsNoncreature, vec![], vec![hit]);
            },
        ),
        "Leechridden Swamp" => s(
            &["This land enters tapped.", "{B}, {T}: Each opponent loses 1 life. Activate only if you control two or more black permanents."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black]));
                d.enters_tapped = true;
                d.lp_pb.w3c_h.on = true;
                let n = activated(d, "{B}", true, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
                let black = W3cHCount::Size(W3cHSet::Filter(&BLACK_YOURS));
                d.activated[n].lpa_only_if = Some(Condition::W3cHAtLeast(black, 2));
            },
        ),
        // With every creature exiled, the creatures on the battlefield are the Fractals just created.
        "Oversimplify" => s(
            &["Exile all creatures. Each player creates a 0/0 green and blue Fractal creature token and puts a number of +1/+1 counters on it equal to the total power of creatures they controlled that were exiled this way."],
            |d, t| {
                let fractals = What { token: true, ..What::CREATURE };
                let effects = vec![
                    W3cAEffect::Exile(On::Each(W::Everyone, What::CREATURE)).effect(),
                    run(N::Fixed(1), Do::Tokens { who: W::Everyone, def: t.grown("fractal") }),
                    run(N::ThisWayTotal(Stat::Power, W::Each), Do::Counters(On::Each(W::Everyone, fractals))),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Filigree Racer" => s(
            &[
                "When this Vehicle enters, you get {E}{E}{E}{E} .",
                "Whenever this Vehicle attacks, you may pay {E}{E}. When you do, target instant or sorcery card in your graveyard gains jump-start until end of turn.",
                "Crew 1",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                on(d, When::Enters, vec![], vec![Effect::Energy(4)]);
                let pay = W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(2), then: &[Effect::Reflexive(2)] };
                on(d, When::Attacks, vec![], vec![Effect::LaneW3cH(pay)]);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let grant = W3cEGrant::Way(W3cEWay::JUMP_START);
                let gain = Effect::LaneW3cE(W3cEEffect::GrantSlot { slot: 0, grant });
                on(d, When::Never, vec![card], vec![gain]); // trigger 2: "when you do"
                let crew = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[crew].crew = 1;
            },
        ),
        "Find // Finality" => s(
            &[
                "Return up to two target creature cards from your graveyard to your hand.",
                "Split: You may put two +1/+1 counters on a creature you control. Then all creatures get -4/-4 until end of turn.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let card = graveyard_cards(true, Controller::You);
                d.spell = Some(up_to(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]));
                const YOURS: W3cHSet = W3cHSet::Filter(&YOUR_CREATURE);
                const PUT: Effect = Effect::LaneW3cH(W3cHEffect::PutOnChosen { set: YOURS, count: W3cHCount::Fixed(2) });
                let may = W3cHEffect::May { count: W3cHCount::Size(YOURS), at_least: 1, then: &[PUT] };
                let shrink = Do::Pump { on: On::Each(W::Everyone, What::CREATURE), power: -1, toughness: -1 };
                omen(d, Ability::new(vec![], vec![Effect::LaneW3cH(may), run(N::Fixed(4), shrink)]));
            },
        ),
        "Sire of Stagnation" => s(
            &["Devoid", "Whenever a land an opponent controls enters, that player exiles the top two cards of their library and you draw two cards."],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let exile = W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::ThatPlayer),
                    n: W3cEN::Fixed(2),
                    play: None,
                    link: false,
                    face_down: false,
                };
                on(d, When::LandOpponentControlsEnters, vec![], vec![Effect::LaneW3cE(exile), draw(2)]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC7_SCRIPTED: &[&str] = &[
    "Chromeshell Crab",
    "Road of Return",
    "Victory's Herald",
    "Orim's Thunder",
    "Sublime Exhalation",
    "Curtains' Call",
    "Full Flowering",
    "Heart-Piercer Manticore",
    "Enchanter's Bane",
    "Giggling Skitterspike",
    "Gleeful Arsonist",
    "Leechridden Swamp",
    "Oversimplify",
    "Filigree Racer",
    "Find // Finality",
    "Sire of Stagnation",
];
