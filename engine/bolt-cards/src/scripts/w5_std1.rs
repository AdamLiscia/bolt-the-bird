//! Cards push 5, lane std1: the post-rotation Standard cards core lane std1's pieces unlock
//! (bolt-core game/w5c_std1.rs): converge, tokens with counters, power-up and teamwork.
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_std1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cIf};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::{W5cStd1Count, W5cStd1Effect};

/// Converge: the colors of mana spent to cast this spell (or this permanent).
const CONVERGE: W3cACount = W3cACount::W5cStd1(W5cStd1Count::ConvergeSource);

/// Count `count`, then do `what` with it (lane A).
fn run(count: W3cACount, what: W3cADo) -> Effect {
    W3cAEffect::Run(count, what).effect()
}

/// "Create `n` [token]s. Put X +1/+1 counters on each of them", X `count` as it resolves.
fn tokens_with_counters(def: usize, n: u8, count: W3cACount) -> Effect {
    Effect::LaneW5cStd1(W5cStd1Effect::TokensWithCounters {
        def,
        n,
        count: Box::leak(Box::new(count)),
    })
}

/// "Power-up — `cost`: `effects`." (activate only once; costs its mana cost less the turn it
/// entered).
fn power_up(d: &mut CardDef, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> usize {
    let n = activated(d, cost, false, targets, effects);
    d.activated[n].w5c_power_up = true;
    n
}

fn counters(n: i32) -> Effect {
    Effect::CountersSelf { n }
}

/// Teamwork N, with the spell's ability cast using teamwork (`kicked_spell`).
fn teamwork(d: &mut CardDef, n: u8, plain: Ability, with: Ability) {
    d.lp_pb.w5c_std1.teamwork = n;
    d.spell = Some(plain);
    d.kicked_spell = Some(with);
}

/// Teamwork N on "Choose one. If this spell was cast using teamwork, choose both instead.": the
/// two modes, then both together (the teamwork cast's mode).
fn teamwork_modes(d: &mut CardDef, n: u8, a: Ability, b: Ability) {
    d.lp_pb.w5c_std1.teamwork = n;
    let mut targets = a.targets.clone();
    let mut second = b.targets.clone();
    // Two "target" words may pick the same object (CR 115.3), but a run of identical filters is
    // one word to the engine (`Game::same_word_slots`): an equivalent, non-identical filter splits it.
    if let (Some(last), Some(next)) = (a.targets.last(), second.first_mut()) {
        if last == next {
            assert!(
                next.creature_max_power.is_none() && !next.players,
                "teamwork_modes: {next:?}"
            );
            next.creature_max_power = Some(i32::MAX);
        }
    }
    targets.extend(second);
    let shift = a.targets.len() as u8;
    let mut effects = a.effects.clone();
    effects.extend(b.effects.iter().map(|&e| shift_slots(e, shift)));
    d.modes = vec![a, b, Ability::new(targets, effects)];
}

/// `e` with its target slots moved up by `by` (for the second mode of a both-modes ability).
fn shift_slots(e: Effect, by: u8) -> Effect {
    match e {
        Effect::Grant { slot, keywords } => Effect::Grant {
            slot: slot + by,
            keywords,
        },
        Effect::Pump {
            slot,
            power,
            toughness,
        } => Effect::Pump {
            slot: slot + by,
            power,
            toughness,
        },
        Effect::Counters { slot, n } => Effect::Counters { slot: slot + by, n },
        Effect::Destroy(s) => Effect::Destroy(s + by),
        Effect::Bite { from, to } => Effect::Bite {
            from: from + by,
            to: to + by,
        },
        Effect::FightBetween { a, b } => Effect::FightBetween { a: a + by, b: b + by },
        other => panic!("shift_slots: {other:?}"),
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- converge ----
        "Together as One" => s(
            &["Converge — Target player draws X cards, Together as One deals X damage to any target, and you gain X life, where X is the number of colors of mana spent to cast this spell."],
            |d, _| {
                // Two target words: the same player may be both (CR 115.3).
                spell(
                    d,
                    vec![Filter::PLAYER, Filter::ANY],
                    vec![
                        run(CONVERGE, W3cADo::Draw(W3cAWho::Slot(0))),
                        run(CONVERGE, W3cADo::Damage(W3cATo::Slot(1))),
                        run(CONVERGE, W3cADo::GainLife(W3cAWho::You)),
                    ],
                );
            },
        ),
        "Arcane Omens" => s(
            &["Converge — Target player discards X cards, where X is the number of colors of mana spent to cast this spell."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![run(CONVERGE, W3cADo::Discard(W3cAWho::Slot(0)))]),
        ),
        "Radiant Flames" => s(
            &["Converge — Radiant Flames deals X damage to each creature, where X is the number of colors of mana spent to cast this spell."],
            |d, _| {
                let each = W3cATo::Objects(W3cAOn::Each(W3cAWho::Everyone, W3cAWhat::CREATURE));
                spell(d, vec![], vec![run(CONVERGE, W3cADo::Damage(each))]);
            },
        ),
        "Crystalline Crawler" => s(
            &[
                "Converge — This creature enters with a +1/+1 counter on it for each color of mana spent to cast it.",
                "Remove a +1/+1 counter from this creature: Add one mana of any color.",
                "{T}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.lp_pb.w5c_std1.converge_enters = true;
                let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].remove_plus_counters = 1;
                activated(d, "", true, vec![], vec![counters(1)]);
            },
        ),
        "Magmablood Archaic" => s(
            &[
                "Converge — This creature enters with a +1/+1 counter on it for each color of mana spent to cast it.",
                "Whenever you cast an instant or sorcery spell, creatures you control get +1/+0 until end of turn for each color of mana spent to cast that spell.",
            ],
            |d, _| {
                d.lp_pb.w5c_std1.converge_enters = true;
                let that = W3cACount::W5cStd1(W5cStd1Count::ConvergeExtra);
                let yours = W3cAOn::Each(W3cAWho::You, W3cAWhat::CREATURE);
                let pump = W3cADo::Pump { on: yours, power: 1, toughness: 0 };
                on(d, When::YouCastInstantOrSorcery, vec![], vec![run(that, pump)]);
            },
        ),
        "Wildgrowth Archaic" => s(
            &[
                "Converge — This creature enters with a +1/+1 counter on it for each color of mana spent to cast it.",
                "Whenever you cast a creature spell, that creature enters with X additional +1/+1 counters on it, where X is the number of colors of mana spent to cast it.",
            ],
            |d, _| {
                d.lp_pb.w5c_std1.converge_enters = true;
                let e = Effect::LaneW5cStd1(W5cStd1Effect::CastCreatureEntersWithConverge);
                on(d, When::YouCastCreature, vec![], vec![e]);
            },
        ),
        "Rancorous Archaic" => s(
            &["Converge — This creature enters with a +1/+1 counter on it for each color of mana spent to cast it."],
            |d, _| d.lp_pb.w5c_std1.converge_enters = true,
        ),
        "Snarl Song" => s(
            &["Converge — Create two 0/0 green and blue Fractal creature tokens. Put X +1/+1 counters on each of them and you gain X life, where X is the number of colors of mana spent to cast this spell."],
            |d, t| {
                let fractals = tokens_with_counters(t.grown("fractal"), 2, CONVERGE);
                spell(d, vec![], vec![fractals, run(CONVERGE, W3cADo::GainLife(W3cAWho::You))]);
            },
        ),

        // ---- Fractals: "put X +1/+1 counters on it" ----
        "Fractal Anomaly" => s(
            &["Create a 0/0 green and blue Fractal creature token and put X +1/+1 counters on it, where X is the number of cards you've drawn this turn."],
            |d, t| spell(d, vec![], vec![tokens_with_counters(t.grown("fractal"), 1, W3cACount::Drawn(W3cAWho::You))]),
        ),
        "Wild Hypothesis" => s(
            &["Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it.", "Surveil 2."],
            |d, t| {
                let fractal = tokens_with_counters(t.grown("fractal"), 1, W3cACount::X);
                spell(d, vec![], vec![fractal, Effect::Surveil { n: 2 }]);
            },
        ),
        "Emil, Vastlands Roamer" => s(
            &[
                "Creatures you control with +1/+1 counters on them have trample.",
                "{4}{G}, {T}: Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is the number of differently named lands you control.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
                let lands = W3cACount::DistinctNames(W3cAWho::You, W3cAWhat::LAND);
                activated(d, "{4}{G}", true, vec![], vec![tokens_with_counters(t.grown("fractal"), 1, lands)]);
            },
        ),
        "Berta, Wise Extrapolator" => s(
            &[
                "Increment",
                "Whenever one or more +1/+1 counters are put on Berta, add one mana of any color.",
                "{X}, {T}: Create a 0/0 green and blue Fractal creature token and put X +1/+1 counters on it.",
            ],
            |d, t| {
                on(d, When::YouCast, vec![], vec![Effect::IncrementSelf]);
                on(d, When::PlusCountersPutOnThis, vec![], vec![Effect::AddManaAnyColor]);
                activated(d, "{X}", true, vec![], vec![tokens_with_counters(t.grown("fractal"), 1, W3cACount::X)]);
            },
        ),

        // ---- power-up ----
        "Captain Marvel, Earth's Protector" => s(
            &["Power-up — {5}{W}{W}: Put a +1/+1 counter and an indestructible counter on Captain Marvel."],
            |d, _| {
                power_up(d, "{5}{W}{W}", vec![], vec![counters(1), Effect::KeywordCounterSelf(Keywords::INDESTRUCTIBLE)]);
            },
        ),
        "Quicksilver, Brash Blur" => s(
            &[
                "If Quicksilver, Brash Blur is in your opening hand, you may begin the game with him on the battlefield.",
                "Power-up — {4}{R}: Put a +1/+1 counter and a double strike counter on Quicksilver.",
            ],
            |d, _| {
                d.leyline = true;
                power_up(d, "{4}{R}", vec![], vec![counters(1), Effect::KeywordCounterSelf(Keywords::DOUBLE_STRIKE)]);
            },
        ),
        "Human Torch, Johnny Storm" => s(
            &[
                "Whenever you draw a card, if you control another Hero, Human Torch deals 1 damage to target opponent.",
                "Power-up — {6}{R}: Put three +1/+1 counters on Human Torch.",
            ],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let mut ability = Ability::new(vec![opp], vec![damage(1, Recipient::Target(0))]);
                ability.condition = Some(Condition::ControlAnother("Hero".into()));
                d.triggers.push(Trigger { when: When::YouDraw, ability });
                power_up(d, "{6}{R}", vec![], vec![counters(3)]);
            },
        ),
        "Hercules, Prince of Power" => s(
            &["Power-up — {4}{G}: Put a +1/+1 counter on Hercules. He gains vigilance, indestructible, and haste until end of turn."],
            |d, _| {
                let k = Keywords::VIGILANCE.with(Keywords::INDESTRUCTIBLE).with(Keywords::HASTE);
                power_up(d, "{4}{G}", vec![], vec![counters(1), Effect::GrantSelf { keywords: k }]);
            },
        ),
        "She-Hulk, Jade Defender" => s(
            &["Power-up — {4}{G}{G}: Destroy up to one target artifact or enchantment. Put a +1/+1 counter on She-Hulk."],
            |d, _| {
                let n = power_up(d, "{4}{G}{G}", vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), counters(1)]);
                d.activated[n].ability.min_targets = Some(0);
            },
        ),
        "Viv Vision, Teen Synthezoid" => s(
            &[
                "Cybernetic Senses — Whenever Viv Vision attacks, draw a card if her power is 4 or greater.",
                "Power-up — {7}: Put two +1/+1 counters on Viv Vision.",
            ],
            |d, _| {
                // Her power as the trigger resolves.
                let four = W3cBCond::Holds(Condition::W3cC(W3cIf::PowerAtLeast(4)));
                let draw = Effect::LaneW3cB(W3cBEffect::If {
                    cond: Box::leak(Box::new(four)),
                    then: vec![draw(1)].leak(),
                    otherwise: &[],
                });
                on(d, When::Attacks, vec![], vec![draw]);
                power_up(d, "{7}", vec![], vec![counters(2)]);
            },
        ),
        "Brave Brawler" => s(&["Power-up — {4}{W}: Put two +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{4}{W}", vec![], vec![counters(2)]);
        }),
        "Aerial Doombot" => s(&["Power-up — {5}{U}: Put three +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{5}{U}", vec![], vec![counters(3)]);
        }),
        "Bold Biochemist" => s(
            &["Power-up — {5}{U}: Put a +1/+1 counter on this creature and draw two cards."],
            |d, _| {
                power_up(d, "{5}{U}", vec![], vec![counters(1), draw(2)]);
            },
        ),
        "Ninja of the Hand" => s(
            &["Power-up — {4}{B}: Each opponent discards a card. Put a +1/+1 counter on this creature."],
            |d, _| {
                let each = Effect::Discard { who: Who::EachOpponent, n: 1 };
                power_up(d, "{4}{B}", vec![], vec![each, counters(1)]);
            },
        ),
        "Unliving Legionnaire" => s(
            &["Power-up — {5}{B}{B}: Return up to one target creature card from your graveyard to your hand. Put two +1/+1 counters on this creature."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let n = power_up(d, "{5}{B}{B}", vec![card], vec![Effect::Bounce(0), counters(2)]);
                d.activated[n].ability.min_targets = Some(0);
            },
        ),
        "Volcanic Villain" => s(&["Power-up — {5}{R}: Put two +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{5}{R}", vec![], vec![counters(2)]);
        }),
        "Pet Avengers" => s(
            &["Power-up — {6}{G}: Put a +1/+1 counter on this creature and create a 3/2 white Hero creature token with vigilance."],
            |d, t| {
                let hero = Effect::CreateToken { who: Who::You, def: t.grown("hero_3_2_white_vigilance"), n: 1 };
                power_up(d, "{6}{G}", vec![], vec![counters(1), hero]);
            },
        ),
        "Serpent Specialist" => s(&["Power-up — {3}{G}: Put two +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{3}{G}", vec![], vec![counters(2)]);
        }),
        "Ultron Drone" => s(
            &["Power-up — {6}: Put two +1/+1 counters on this creature and create a 2/2 colorless Robot Villain artifact creature token."],
            |d, t| {
                let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_villain_2_2_artifact"), n: 1 };
                power_up(d, "{6}", vec![], vec![counters(2), robot]);
            },
        ),
        "Hulk, Gamma Goliath" => s(
            &[
                "Power-up abilities of other creatures you control cost {3} less to activate.",
                "Power-up — {6}{R}{G}: Put five +1/+1 counters on Hulk.",
            ],
            |d, _| {
                d.lp_pb.w5c_std1.power_up_less_others = 3;
                power_up(d, "{6}{R}{G}", vec![], vec![counters(5)]);
            },
        ),
        "Wonder Man, Hollywood Hero" => s(
            &[
                "Each power-up ability of permanents you control can be activated an additional time.",
                "Power-up — {5}{R}{R}: Put two +1/+1 counters on Wonder Man.",
            ],
            |d, _| {
                d.lp_pb.w5c_std1.power_up_extra_use = true;
                power_up(d, "{5}{R}{R}", vec![], vec![counters(2)]);
            },
        ),
        "Black Panther, Most Dangerous" => s(
            &[
                "Whenever Black Panther is dealt damage, he deals that much damage to any other target.",
                "Power-up — {5}{W}{W}: Put two +1/+1 counters on Black Panther. Other creatures you control get +2/+2 until end of turn.",
            ],
            |d, _| {
                let other = Filter { other: true, ..Filter::ANY };
                on(d, When::DealtDamage, vec![other], vec![Effect::DamageAmountToAny(0)]);
                let others = W3cAOn::Each(W3cAWho::You, W3cAWhat::CREATURE.other());
                let pump = run(W3cACount::Fixed(1), W3cADo::Pump { on: others, power: 2, toughness: 2 });
                power_up(d, "{5}{W}{W}", vec![], vec![counters(2), pump]);
            },
        ),
        "Shang-Chi, Martial Mentor" => s(
            &[
                "If one or more +1/+1 counters would be put on a creature you control, twice that many +1/+1 counters are put on that creature instead.",
                "Power-up — {5}{G}{G}: Put three +1/+1 counters on Shang-Chi.",
            ],
            |d, _| {
                d.doubles_plus_counters_on_your_creatures = true;
                power_up(d, "{5}{G}{G}", vec![], vec![counters(3)]);
            },
        ),
        "Goliath, Mass Manipulator" => s(
            &["Power-up — {4}{G}: Put two +1/+1 counters on Goliath. Then draw a card for each creature you control with power 4 or greater."],
            |d, _| {
                power_up(d, "{4}{G}", vec![], vec![counters(2), Effect::DrawPerCreaturePowerAtLeast(4)]);
            },
        ),
        "Iron Fist, Hero for Hire" => s(
            &[
                "Prowess",
                "Power-up — {7}{R}: Iron Fist deals 5 damage divided as you choose among up to five targets. Put five +1/+1 counters on Iron Fist.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                // "Up to five targets": each one dealt at least 1 (as Inferno Titan's ETB-style division).
                let n = power_up(d, "{7}{R}", vec![Filter::ANY; 5], vec![Effect::DividedDamage, counters(5)]);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].ability.divide = 5;
            },
        ),
        "Abomination, Terrifying Titan" => s(
            &["Power-up — {5}{R/G}{R/G}: Put a +1/+1 counter on Abomination. He fights up to one target creature an opponent controls."],
            |d, _| {
                let n = power_up(d, "{5}{R/G}{R/G}", vec![OPP_CREATURE], vec![counters(1), Effect::Fight(0)]);
                d.activated[n].ability.min_targets = Some(0);
            },
        ),

        // ---- teamwork ----
        "Team Tactics" => s(
            &[
                "Teamwork 1",
                "Target creature gains double strike until end of turn. If this spell was cast using teamwork, that creature also gains trample until end of turn.",
            ],
            |d, _| {
                let ds = Keywords::DOUBLE_STRIKE;
                let plain = Ability::new(vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: ds }]);
                let with = Ability::new(
                    vec![CREATURE],
                    vec![Effect::Grant { slot: 0, keywords: ds.with(Keywords::TRAMPLE) }],
                );
                teamwork(d, 1, plain, with);
            },
        ),
        "Too Evil to Stay Dead" => s(
            &[
                "Teamwork 4",
                "Choose target creature card in your graveyard with mana value 4 or less. If this spell was cast using teamwork, instead choose target creature card in your graveyard. Return the chosen card to the battlefield.",
            ],
            |d, _| {
                let any = graveyard_cards(true, Controller::You);
                let small = Filter { max_mana_value: Some(4), ..any };
                teamwork(
                    d,
                    4,
                    Ability::new(vec![small], vec![Effect::Reanimate(0)]),
                    Ability::new(vec![any], vec![Effect::Reanimate(0)]),
                );
            },
        ),
        "Helicarrier Strike" => s(
            &[
                "Teamwork 2",
                "Helicarrier Strike deals 2 damage to target attacking or blocking creature. If this spell was cast using teamwork, it deals 4 damage to that creature instead.",
            ],
            |d, _| {
                let fighting = Filter { lpo_attacking_or_blocking: true, ..CREATURE };
                let hit = |n| Ability::new(vec![fighting], vec![damage(n, Recipient::Target(0))]);
                teamwork(d, 2, hit(2), hit(4));
            },
        ),
        "We Say Thee Nay!" => s(
            &[
                "Teamwork 2",
                "Counter target spell unless its controller pays {2}. Counter that spell unless its controller pays {4} instead if this spell was cast using teamwork.",
            ],
            |d, _| {
                // `CounterUnlessPays`'s kicked amount is the teamwork one.
                let nay = Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 4)]);
                teamwork(d, 2, nay.clone(), nay);
            },
        ),
        "Cruel Alliance" => s(
            &[
                "Teamwork 2",
                "Exile target creature with mana value 3 or less. If this spell was cast using teamwork, instead exile target creature and you gain 3 life.",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(3), ..CREATURE };
                let gain = Effect::GainLife { who: Who::You, n: 3 };
                teamwork(
                    d,
                    2,
                    Ability::new(vec![small], vec![Effect::Exile(0)]),
                    Ability::new(vec![CREATURE], vec![Effect::Exile(0), gain]),
                );
            },
        ),
        "Widow's Bite" => s(
            &[
                "Teamwork 3",
                "Choose one. If this spell was cast using teamwork, choose both instead.",
                "• Target creature gains deathtouch until end of turn.",
                "• Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                // Two target words: both modes may pick the same creature (CR 115.3).
                let a = Ability::new(vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
                let b = Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
                teamwork_modes(d, 3, a, b);
            },
        ),
        "HULK SMASH!" => s(
            &[
                "Teamwork 4",
                "Choose one. If this spell was cast using teamwork, choose both instead.",
                "• Destroy target noncreature artifact.",
                "• Target creature you control deals damage equal to its power to target creature an opponent controls.",
            ],
            |d, _| {
                let artifact = Filter { noncreature: true, ..ARTIFACT };
                let a = Ability::new(vec![artifact], vec![Effect::Destroy(0)]);
                let b = Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]);
                teamwork_modes(d, 4, a, b);
            },
        ),
        "Repulsor Blast" => s(
            &[
                "Teamwork 2",
                "Repulsor Blast deals 5 damage to target creature. If this spell was cast using teamwork, it also deals 2 damage to that creature's controller.",
            ],
            |d, _| {
                let five = damage(5, Recipient::Target(0));
                let controller = run(W3cACount::Fixed(2), W3cADo::Damage(W3cATo::Players(W3cAWho::Slot(0))));
                teamwork(
                    d,
                    2,
                    Ability::new(vec![CREATURE], vec![five]),
                    Ability::new(vec![CREATURE], vec![five, controller]),
                );
            },
        ),
        "Go Nuts!" => s(
            &[
                "Teamwork 3",
                "Choose one. If this spell was cast using teamwork, choose both instead.",
                "• Put a +1/+1 counter on target creature.",
                "• Target creature you control fights target creature an opponent controls.",
            ],
            |d, _| {
                let a = Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let b = Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
                teamwork_modes(d, 3, a, b);
            },
        ),
        "Crossover Collaboration" => s(
            &[
                "Teamwork 2",
                "Exile the top two cards of your library. Until the end of your next turn, you may play those cards. If this spell was cast using teamwork, create a Treasure token.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                teamwork(
                    d,
                    2,
                    Ability::new(vec![], vec![Effect::ExileTopToPlayAll(2)]),
                    Ability::new(vec![], vec![Effect::ExileTopToPlayAll(2), treasure]),
                );
            },
        ),
        _ => None,
    }
}

pub const W5_STD1_SCRIPTED: &[&str] = &[
    "Together as One",
    "Arcane Omens",
    "Radiant Flames",
    "Crystalline Crawler",
    "Magmablood Archaic",
    "Wildgrowth Archaic",
    "Rancorous Archaic",
    "Snarl Song",
    "Fractal Anomaly",
    "Wild Hypothesis",
    "Emil, Vastlands Roamer",
    "Berta, Wise Extrapolator",
    "Captain Marvel, Earth's Protector",
    "Quicksilver, Brash Blur",
    "Human Torch, Johnny Storm",
    "Hercules, Prince of Power",
    "She-Hulk, Jade Defender",
    "Viv Vision, Teen Synthezoid",
    "Brave Brawler",
    "Aerial Doombot",
    "Bold Biochemist",
    "Ninja of the Hand",
    "Unliving Legionnaire",
    "Volcanic Villain",
    "Pet Avengers",
    "Serpent Specialist",
    "Ultron Drone",
    "Hulk, Gamma Goliath",
    "Wonder Man, Hollywood Hero",
    "Black Panther, Most Dangerous",
    "Shang-Chi, Martial Mentor",
    "Goliath, Mass Manipulator",
    "Iron Fist, Hero for Hire",
    "Abomination, Terrifying Titan",
    "Team Tactics",
    "Too Evil to Stay Dead",
    "Helicarrier Strike",
    "We Say Thee Nay!",
    "Cruel Alliance",
    "Widow's Bite",
    "HULK SMASH!",
    "Repulsor Blast",
    "Go Nuts!",
    "Crossover Collaboration",
];
