//! Cards push 4, engine lane "counters": counters, bonuses that grow with something, and cards with
//! precedents in earlier lanes (bolt-core game/w4c_counters.rs has the new pieces).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_counters.rs.

use super::*;

use bolt_core::effect::W3cHKinds;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGEffect, W3cGPlus};
use bolt_core::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W4cCountersEffect, W4cCountersExt};

const NO_TEXT: W4cCountersExt = W4cCountersExt {
    extra_loyalty: false,
    double_strike_with_equipment: 0,
    imprinted_size: false,
    counters_remain: false,
};
static OATH: W4cCountersExt = W4cCountersExt {
    extra_loyalty: true,
    ..NO_TEXT
};
static BALAN: W4cCountersExt = W4cCountersExt {
    double_strike_with_equipment: 2,
    ..NO_TEXT
};
static INGESTER: W4cCountersExt = W4cCountersExt {
    imprinted_size: true,
    ..NO_TEXT
};
static SKULLBRIAR: W4cCountersExt = W4cCountersExt {
    counters_remain: true,
    ..NO_TEXT
};

/// "Any number of other target creatures": this many optional slots (never more than X are filled).
const ANY_NUMBER: usize = 12;

/// Count on resolution, then do it.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "[scope] get +power/+toughness for each ...", continuously.
fn per(d: &mut CardDef, scope: Scope, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (1, 1, Some(n.scale()));
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn piece(e: W4cCountersEffect) -> Effect {
    Effect::LaneW4cCounters(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Hamletback Goliath" => s(
            &["Whenever another creature enters, you may put X +1/+1 counters on this creature, where X is that creature's power."],
            |d, _| {
                let grow = run(N::Extra(Stat::Power), Do::Counters(On::Source));
                may(d, When::W4cCountersAnotherCreatureEnters, vec![], vec![grow]);
            },
        ),
        // Everflowing Chalice's multikicker, Kyler's static.
        "Joraga Warcaller" => s(
            &[
                "Multikicker {1}{G}",
                "This creature enters with a +1/+1 counter on it for each time it was kicked.",
                "Other Elf creatures you control get +1/+1 for each +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{1}{G}");
                d.subsystems.w3c_a.enters_counters = Some(N::X); // the times it was kicked
                per(d, Scope::OtherYourSubtype("Elf"), N::Source(Stat::PlusCounters));
            },
        ),
        "Haruspex" => s(
            &[
                "Rapacious Hunger — Whenever another creature dies, put a +1/+1 counter on this creature.",
                "Devouring Monster — {T}, Remove X +1/+1 counters from this creature: Add X mana of any one color.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.lp_pb.w3c_h.on = true;
                let mana = W3cAEffect::Mana(N::X, W3cAMana::OneColor).effect();
                let n = activated(d, "", true, vec![], vec![mana]);
                d.activated[n].w3c_h.remove_x = Some(W3cHKinds::PLUS);
            },
        ),
        // Ravenous as Jacked Rabbit's, but its draw remembers X.
        "Broodlord" => s(
            &[
                "Ravenous",
                "Brood Telepathy — When this creature enters, distribute X +1/+1 counters among any number of other target creatures you control.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                on(d, When::W4cCountersEntersWithX(5), vec![], vec![draw(1)]);
                let other = Filter { other: true, ..YOUR_CREATURE };
                let ability = up_to(vec![other; ANY_NUMBER], vec![piece(W4cCountersEffect::DistributeX)]);
                d.triggers.push(Trigger { when: When::W4cCountersEntersWithX(1), ability });
            },
        ),
        "Phyrexian Ingester" => s(
            &[
                "Imprint — When this creature enters, you may exile target nontoken creature.",
                "This creature gets +X/+Y, where X is the exiled creature card's power and Y is its toughness.",
            ],
            |d, _| {
                let nontoken = Filter { nontoken: true, ..CREATURE };
                may(d, When::Enters, vec![nontoken], vec![piece(W4cCountersEffect::ImprintTarget(0))]);
                d.mana_ext.w4c_counters = Some(&INGESTER);
            },
        ),
        "Righteous Authority" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 for each card in its controller's hand.",
                "At the beginning of the draw step of enchanted creature's controller, that player draws an additional card.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                per(d, Scope::Attached, N::Hand(W::Each));
                on(d, When::W4cCountersEnchantedDrawStep, vec![], vec![Effect::ActivePlayerDraws(1)]);
            },
        ),
        "Balan, Wandering Knight" => s(
            &[
                "Balan has double strike as long as two or more Equipment are attached to it.",
                "{1}{W}: Attach all Equipment you control to Balan.",
            ],
            |d, _| {
                d.mana_ext.w4c_counters = Some(&BALAN);
                activated(d, "{1}{W}", false, vec![], vec![piece(W4cCountersEffect::AttachAllEquipment)]);
            },
        ),
        "Oath of Gideon" => s(
            &[
                "When Oath of Gideon enters, create two 1/1 white Kor Ally creature tokens.",
                "Each planeswalker you control enters with an additional loyalty counter on it.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("kor_ally_1_1_white"), 2)]);
                d.mana_ext.w4c_counters = Some(&OATH);
            },
        ),
        "Biomantic Mastery" => s(
            &["Draw a card for each creature target player controls, then draw a card for each creature another target player controls."],
            |d, _| {
                d.lp_pb.distinct_player_targets = true; // "another"
                let per_creature = |slot| run(N::Permanents(W::Slot(slot), What::CREATURE), Do::Draw(W::You));
                spell(d, vec![Filter::PLAYER, Filter::PLAYER], vec![per_creature(0), per_creature(1)]);
            },
        ),
        // Azorius Herald's (w3_c_b).
        "Patagia Viper" => s(
            &[
                "When this creature enters, create two 1/1 green and blue Snake creature tokens.",
                "When this creature enters, sacrifice it unless {U} was spent to cast it.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("snake_1_1_green_blue"), 2)]);
                const SPENT: W3cBCond = W3cBCond::Holds(Condition::ManaSpentToCastIncludes([0, 1, 0, 0, 0]));
                let sacrifice = Effect::LaneW3cB(W3cBEffect::If {
                    cond: W3cBCond::Not(&SPENT),
                    then: &[Effect::SacrificeSource],
                    otherwise: &[],
                });
                on(d, When::Enters, vec![], vec![sacrifice]);
            },
        ),
        // The player picks one of the two as it resolves: `Yes` is +2/-2, `No` is -2/+2.
        "Shaper Parasite" => s(
            &["Morph {2}{U}", "When this creature is turned face up, target creature gets +2/-2 or -2/+2 until end of turn."],
            |d, _| {
                d.morph = ManaCost::parse("{2}{U}");
                let either = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Choose,
                    then: &[Effect::Pump { slot: 0, power: 2, toughness: -2 }],
                    otherwise: &[Effect::Pump { slot: 0, power: -2, toughness: 2 }],
                });
                on(d, When::TurnedFaceUp, vec![CREATURE], vec![either]);
            },
        ),
        "Component Pouch" => s(
            &[
                "{T}, Remove a component counter from this artifact: Add two mana of different colors.",
                "{T}: Roll a d20.",
                "1—9 | Put a component counter on this artifact.",
                "10—20 | Put two component counters on this artifact.",
            ],
            |d, _| {
                // One ability per pair of colors, picked as it's activated (as Redshift's).
                for (i, &a) in Color::ALL.iter().enumerate() {
                    for &b in &Color::ALL[i + 1..] {
                        let pair = [a, b].map(|color| Effect::AddMana { color, n: 1 });
                        let n = activated(d, "", true, vec![], pair.to_vec());
                        d.activated[n].remove_kind_counters = 1;
                    }
                }
                const ONE: &[Effect] = &[Effect::KindCounterSelf(1)];
                const TWO: &[Effect] = &[Effect::KindCounterSelf(2)];
                let roll = Effect::LaneW3cG(W3cGEffect::RollTable {
                    sides: 20,
                    plus: W3cGPlus::Nothing,
                    rows: &[(1, ONE), (10, TWO)],
                });
                activated(d, "", true, vec![], vec![roll]);
            },
        ),
        "Skullbriar, the Walking Grave" => s(
            &[
                "Whenever Skullbriar deals combat damage to a player, put a +1/+1 counter on it.",
                "Counters remain on Skullbriar as it moves to any zone other than a player's hand or library.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.mana_ext.w4c_counters = Some(&SKULLBRIAR);
            },
        ),
        _ => None,
    }
}

// Parked, with the finished scripts. Each goes live by moving its arm above and its name into the list.
//
// Silverblade Paladin: ready once merged: lane phases (`Scope::W4cPhasesSoulbondPair`)
// "Silverblade Paladin" => s(
//     &["Soulbond", "As long as this creature is paired with another creature, both creatures have double strike."],
//     |d, _| {
//         may(d, When::Enters, vec![], vec![Effect::SoulbondPairOnEnter]);
//         let it = Filter { triggering: true, ..CREATURE };
//         may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::SoulbondPairWith(0)]);
//         d.mana_ext.w4c_phases.card = true;
//         static_on(d, Scope::W4cPhasesSoulbondPair, false, Keywords::DOUBLE_STRIKE);
//     },
// ),
//
// Chandra, Flamecaller: ready once merged: lanes phases (tokens exiled at the next end step) and tokens
// ("elemental_3_1_red_haste")
// "Chandra, Flamecaller" => s(
//     &[
//         "+1: Create two 3/1 red Elemental creature tokens with haste. Exile them at the beginning of the next end step.",
//         "0: Discard all the cards in your hand, then draw that many cards plus one.",
//         "\u{2212}X: Chandra deals X damage to each creature.",
//     ],
//     |d, t| {
//         d.mana_ext.w4c_phases.card = true;
//         on(d, When::Never, vec![], vec![Effect::LaneW4cPhases(W4cPhasesEffect::ExileNotedTokens)]);
//         let two = W4cPhasesEffect::TokensExiledNextEnd {
//             def: t.grown("elemental_3_1_red_haste"),
//             n: W4cPhasesAmount::Fixed(2),
//             xx: None,
//             trigger: 0,
//         };
//         loyalty(d, 1, Ability::new(vec![], vec![Effect::LaneW4cPhases(two)]));
//         let away = Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false });
//         loyalty(d, 0, Ability::new(vec![], vec![away, draw(1)]));
//         let burn = run(N::X, Do::Damage(To::Objects(On::Each(W::Everyone, What::CREATURE))));
//         loyalty(d, bolt_core::card::LOYALTY_MINUS_X, Ability::new(vec![], vec![burn]));
//     },
// ),
//
// Ox Drover: [needs:token=2/4 white Ox creature, no abilities] proposed key "ox_2_4_white"; the rest exists
// "Ox Drover" => s(
//     &[
//         "This creature can't be blocked by Oxen.",
//         "Whenever this creature enters or attacks, target opponent creates a 2/4 white Ox creature token and you draw a card.",
//     ],
//     |d, t| {
//         d.not_blocked_by = Some("Ox");
//         let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
//         let ox = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.grown("ox_2_4_white"), n: 1 };
//         for when in [When::Enters, When::Attacks] {
//             on(d, when, vec![opponent], vec![ox, draw(1)]);
//         }
//     },
// ),
//
// Promise of Power: [needs:token=0/0 black Demon creature with flying, its size set to X/X as it's made]
// proposed key "demon_x_black_flying"; the rest exists
// "Promise of Power" => s(
//     &[
//         "Choose one —",
//         "• You draw five cards and you lose 5 life.",
//         "• Create an X/X black Demon creature token with flying, where X is the number of cards in your hand.",
//         "Entwine {4}",
//     ],
//     |d, t| {
//         let cards = [draw(5), Effect::LoseLife { who: Who::You, n: 5 }];
//         let demon = run(N::Hand(W::You), Do::TokenXx { def: t.grown("demon_x_black_flying") });
//         modes(
//             d,
//             vec![
//                 Ability::new(vec![], cards.to_vec()),
//                 Ability::new(vec![], vec![demon]),
//                 Ability::new(vec![], vec![cards[0], cards[1], demon]), // entwined
//             ],
//         );
//         d.entwine = ManaCost::parse("{4}");
//     },
// ),

pub const W4_C_COUNTERS_SCRIPTED: &[&str] = &[
    "Hamletback Goliath",
    "Joraga Warcaller",
    "Haruspex",
    "Broodlord",
    "Phyrexian Ingester",
    "Righteous Authority",
    "Balan, Wandering Knight",
    "Oath of Gideon",
    "Biomantic Mastery",
    "Patagia Viper",
    "Shaper Parasite",
    "Component Pouch",
    "Skullbriar, the Walking Grave",
];
