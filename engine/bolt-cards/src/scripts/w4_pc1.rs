//! Cards push 4, lane PC1: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho, W3cIf};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{W3cEEffect, W3cEFrom, W3cEMana, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho};
use bolt_core::{
    W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet, W3cHWhen,
};

/// "Whenever a creature with a -1/-1 counter on it dies", anyone's.
const WITH_MINUS_DIES: When = When::W3cH(W3cHWhen::CreatureDiesWith {
    whose: Controller::Any,
    nontoken: false,
    kinds: Kinds::MINUS,
});

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "`who` may `act`. If they do, `then`. If they don't, `otherwise`." (lane B)
fn may_act(who: W3cBWho, act: W3cBAct, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who,
        act,
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The discount as Dwarven Mauler's.
        "Helitrooper" => s(
            &[
                "Whenever this creature attacks, another target attacking creature gains flying until end of turn.",
                "Equip abilities you activate that target this creature cost {2} less to activate.",
            ],
            |d, _| {
                let other = Filter { attacking: true, other: true, ..CREATURE };
                on(d, When::Attacks, vec![other], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
                d.lp_f.equip_discount_targeting_self = 2;
            },
        ),
        // The look as Satyr Wayfinder's. "X target": a slot per possible target, exactly X of them
        // filled (as Magus of the Candelabra); the channel as Roaring Earth's.
        "Shigeki, Jukai Visionary" => s(
            &[
                "{1}{G}, {T}, Return Shigeki to its owner's hand: Reveal the top four cards of your library. You may put a land card from among them onto the battlefield tapped. Put the rest into your graveyard.",
                "Channel — {X}{X}{G}{G}, Discard this card: Return X target nonlegendary cards from your graveyard to your hand.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::Land,
                    chosen_to: LookTo::BattlefieldTapped,
                    rest_to: LookRest::Graveyard,
                };
                let n = activated(d, "{1}{G}", true, vec![], vec![look]);
                d.activated[n].lppb_return_self = true;
                let card = Filter { nonlegendary: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{X}{X}{G}{G}", false, vec![card; 20], (0..20).map(Effect::Bounce).collect());
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].ability.targets_exactly_x = true;
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Casey Jones, Back Alley Brute" => s(
            &[
                "Whenever Casey Jones attacks, put a +1/+1 counter on target attacking creature.",
                "Whenever you put one or more +1/+1 counters on a creature you control, Casey Jones deals that much damage to target opponent.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let attacker = Filter { attacking: true, ..CREATURE };
                on(d, When::Attacks, vec![attacker], vec![Effect::Counters { slot: 0, n: 1 }]);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let put = When::W3cH(W3cHWhen::YouPutPlusCountersOnYourCreature);
                on(d, put, vec![opponent], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        "The Scorpion God" => s(
            &[
                "Whenever a creature with a -1/-1 counter on it dies, draw a card.",
                "{1}{B}{R}: Put a -1/-1 counter on another target creature.",
                "When The Scorpion God dies, return it to its owner's hand at the beginning of the next end step.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                on(d, WITH_MINUS_DIES, vec![], vec![draw(1)]);
                let another = Filter { other: true, ..CREATURE };
                let minus = Effect::LaneW3cH(Op::Put { on: At::Slot(0), kind: Kinds::MINUS, n: 1 });
                activated(d, "{1}{B}{R}", false, vec![another], vec![minus]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfFromGraveyardToHandAtNextEnd]);
            },
        ),
        // The copy as Rimefire Torque's (trigger 1).
        "Adaptive Training Post" => s(
            &[
                "Whenever you cast an instant or sorcery spell, if this artifact has fewer than three charge counters on it, put a charge counter on it.",
                "Remove three charge counters from this artifact: When you next cast an instant or sorcery spell this turn, copy it and you may choose new targets for the copy.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let few = Condition::W3cHLessThan(Count::OnSource(Kinds::OWN), 3);
                conditional(d, When::YouCastInstantOrSorcery, few, vec![], vec![Effect::KindCounterSelf(1)]);
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                let n = activated(d, "", false, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(1)]);
                d.activated[n].remove_kind_counters = 3;
            },
        ),
        "Peema Trailblazer" => s(
            &[
                "Whenever this creature deals combat damage to a player, you get that many {E} .",
                "Exhaust — Pay six {E}: Put two +1/+1 counters on this creature. Then draw cards equal to the greatest power among creatures you control.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![run(N::Amount, Do::Energy)]);
                let effects = vec![Effect::CountersSelf { n: 2 }, Effect::DrawGreatestPowerYouControl];
                let n = activated(d, "", false, vec![], effects);
                d.activated[n].lppa_energy = 6;
                d.activated[n].exhaust = true;
            },
        ),
        // The return as Reassembling Skeleton's.
        "The Falcon, Airship Restored" => s(
            &[
                "Whenever The Falcon deals combat damage to a player, you may sacrifice it. When you do, return target creature card from your graveyard to the battlefield.",
                "{4}{B}: Return this card from your graveyard to the battlefield tapped.",
                "Crew 2",
            ],
            |d, _| {
                let sacrifice = may_act(W3cBWho::You, W3cBAct::SacrificeSource, vec![Effect::Reflexive(1)], vec![]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![sacrifice]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                let n = activated(d, "{4}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
                d.activated[n].from_graveyard = true;
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // The targets as Desecrate Reality's. The draws count who controlled each exiled permanent.
        "King Solomon's Frogs" => s(
            &[
                "When King Solomon's Frogs enters, if you cast it, for each opponent, exile up to one target permanent that player controls with mana value 3 or greater. For each permanent exiled this way, its controller draws a card.",
                "{3}, {T}, Exile King Solomon's Frogs: You become the monarch.",
            ],
            |d, _| {
                let theirs = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    min_mana_value: Some(3),
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let mut effects = per_slot(theirs, |k| W3cAEffect::Exile(On::Slot(k)).effect());
                effects.push(run(N::ThisWay(W::Each, What::ANY), Do::Draw(W::Everyone)));
                let mut ability = up_to(per_player(theirs, bolt_core::LpPdSlot::EachUpTo), effects);
                ability.condition = Some(Condition::CastIt);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let n = activated(d, "{3}", true, vec![], vec![Effect::BecomeMonarch]);
                d.activated[n].exile_self = true;
            },
        ),
        "Aethersquall Ancient" => s(
            &[
                "At the beginning of your upkeep, you get {E}{E}{E} .",
                "Pay eight {E}: Return all other creatures to their owners' hands. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Energy(3)]);
                // Every other creature: any power is at most the greatest number there is.
                let others = What { other: true, ..What::CREATURE };
                let bounce = run(N::Fixed(i32::MAX), Do::ReturnToHandAtMost(Stat::Power, W::Everyone, others));
                let n = activated(d, "", false, vec![], vec![bounce]);
                d.activated[n].lppa_energy = 8;
                d.activated[n].sorcery = true;
            },
        ),
        // Blitz as Jaxis's (trigger 1 is its draw).
        "Star Athlete" => s(
            &[
                "Whenever this creature attacks, choose up to one target nonland permanent. Its controller may sacrifice it. If they don't, this creature deals 5 damage to that player.",
                "Blitz {3}{R}",
            ],
            |d, _| {
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let five = run(N::Fixed(5), Do::Damage(To::Players(W::Slot(0))));
                let choice = may_act(W3cBWho::ControllerOfSlot(0), W3cBAct::SacrificeSlot(0), vec![], vec![five]);
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![nonland], vec![choice]) });
                on(d, When::Never, vec![], vec![draw(1)]);
                d.alt_cost = Some((ManaCost::parse("{3}{R}").expect("cost"), 0));
                d.blitz = Some(1);
            },
        ),
        // ---- Marvel cards ----
        "Franklin Richards, Ascendant" => s(
            &["At the beginning of combat on your turn, if you've cast a noncreature spell this turn, discover 6."],
            |d, _| {
                let cast = Condition::W3cC(W3cIf::CastNoncreatureThisTurn);
                conditional(d, When::BeginCombatYourTurn, cast, vec![], vec![Effect::Discover(6)]);
            },
        ),
        "H.E.R.B.I.E., Lovable Robot" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, surveil 1.",
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
            ],
            |d, _| {
                let cast = Condition::W3cC(W3cIf::CastNoncreatureThisTurn);
                conditional(d, When::BeginCombatYourTurn, cast, vec![], vec![Effect::Surveil { n: 1 }]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                // An activated ability, not `paid_mana`, which doesn't check summoning sickness.
                activated(d, "{1}", true, vec![], vec![Effect::AddManaOneColor(1)]);
            },
        ),
        "Shuri, the Black Panther" => s(
            &["Whenever Shuri attacks, draw a card if you control three or more artifacts. Then if you control six or more artifacts, creatures you control get +2/+2 until end of turn."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                const ARTIFACTS: Filter = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    artifacts: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let if_artifacts = |at_least, then| {
                    let count = Count::Size(W3cHSet::Filter(&ARTIFACTS));
                    Effect::LaneW3cH(Op::If { count, at_least, then, otherwise: &[] })
                };
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                const PUMP: &[Effect] = &[Effect::LaneW3cH(Op::PumpEach {
                    set: W3cHSet::Filter(&YOUR_CREATURE),
                    power: 2,
                    toughness: 2,
                    keywords: Keywords::NONE,
                })];
                on(d, When::Attacks, vec![], vec![if_artifacts(3, DRAW), if_artifacts(6, PUMP)]);
            },
        ),
        "War Machine, Avenging Arsenal" => s(
            &["Whenever War Machine attacks, attacking modified creatures you control gain double strike until end of turn."],
            |d, _| {
                let modified = What { attacking: true, modified: true, ..What::CREATURE };
                let grant = W3cAEffect::Grant(On::Each(W::You, modified), Keywords::DOUBLE_STRIKE);
                on(d, When::Attacks, vec![], vec![grant.effect()]);
            },
        ),
        // The power as Kraven, Proud Predator's, the graveyard cast as Demonic Embrace's.
        "Dragon Man, Reformed Robot" => s(
            &[
                "Dragon Man's power is equal to the greatest mana value among noncreature permanents you control and noncreature cards in your graveyard.",
                "You may cast this card from your graveyard by discarding a card in addition to paying its other costs.",
            ],
            |d, _| {
                const NONCREATURE: What = What { noncreature: true, ..What::ANY };
                const GREATEST: N = N::Max(&[
                    N::Greatest(Stat::ManaValue, W::You, NONCREATURE),
                    N::GreatestCard(Stat::ManaValue, W::You, NONCREATURE),
                ]);
                d.subsystems.w3c_a.cda = Some((Some(GREATEST), None));
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, discard: 1, ..W3cEWay::NONE }];
            },
        ),
        "Extract Power" => s(
            &["Look at the top card of each player's library, then exile those cards face down. You may play them without paying their mana costs for as long as they remain exiled."],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::Free).face_down();
                let exile = W3cEEffect::ExileTop {
                    who: W3cEWho::EachPlayer,
                    n: W3cEN::Fixed(1),
                    play: Some(play),
                    link: false,
                    face_down: true,
                };
                spell(d, vec![], vec![Effect::LaneW3cE(exile)]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC1_SCRIPTED: &[&str] = &[
    "Helitrooper",
    "Shigeki, Jukai Visionary",
    "Casey Jones, Back Alley Brute",
    "The Scorpion God",
    "Adaptive Training Post",
    "Peema Trailblazer",
    "The Falcon, Airship Restored",
    "King Solomon's Frogs",
    "Aethersquall Ancient",
    "Star Athlete",
    "Franklin Richards, Ascendant",
    "H.E.R.B.I.E., Lovable Robot",
    "Shuri, the Black Panther",
    "War Machine, Avenging Arsenal",
    "Dragon Man, Reformed Robot",
    "Extract Power",
];
