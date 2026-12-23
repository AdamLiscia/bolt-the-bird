//! Cards push 4, core lane targets: cards with target lists ("up to X", "any number ... with total",
//! "divided", "another target"). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_targets.rs.
//! Engine pieces: bolt-core/src/game/w4c_targets.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpHEffect, LpNEffect, LpPaEffect, LpPdSlot, T8Effect, W4cTargetsCount, W4cTargetsDivide,
    W4cTargetsEffect, W4cTargetsRule, W4cTargetsTotal,
};

/// "Any number of" and "up to X": this many slots, more than a game is likely to have targets for.
const MANY: u8 = 20;

const NO_RULE: W4cTargetsRule = W4cTargetsRule::NONE;

fn fx(e: W4cTargetsEffect) -> Effect {
    Effect::LaneW4cTargets(e)
}

/// `f` with this target-list rule.
fn with(f: Filter, w4c: W4cTargetsRule) -> Filter {
    Filter { w4c, ..f }
}

/// "another [f]": not the target in `slot`.
fn other_than(slot: u8, f: Filter) -> Filter {
    with(
        f,
        W4cTargetsRule {
            other_than: Some(slot),
            ..NO_RULE
        },
    )
}

/// "up to X [f]", X counted as the targets are chosen: every slot of the word, with `effects(k)` for
/// each slot k.
fn up_to_count(f: Filter, at_most: W4cTargetsCount, effects: impl Fn(u8) -> Vec<Effect>) -> Ability {
    let f = with(f, W4cTargetsRule { at_most, ..NO_RULE });
    up_to(vec![f; MANY as usize], (0..MANY).flat_map(effects).collect())
}

fn when(d: &mut CardDef, when: When, ability: Ability) {
    d.triggers.push(Trigger { when, ability });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ulvenwald Tracker" => s(&["{1}{G}, {T}: Target creature you control fights another target creature."], |d, _| {
            let fight = vec![Effect::FightBetween { a: 0, b: 1 }];
            activated(d, "{1}{G}", true, vec![YOUR_CREATURE, other_than(0, CREATURE)], fight);
        }),
        // X is chosen as it's cast, up to its caster's life (at most 30), so 30 slots are enough: each
        // target gets at least 1 (CR 601.2d).
        "Fire Covenant" => s(
            &[
                "As an additional cost to cast this spell, pay X life.",
                "Fire Covenant deals X damage divided as you choose among any number of target creatures.",
            ],
            |d, _| {
                d.mana_ext.pay_x_life = true;
                let creature = with(CREATURE, W4cTargetsRule { divide: W4cTargetsDivide::X, ..NO_RULE });
                d.spell = Some(up_to(vec![creature; 30], vec![Effect::DividedDamage]));
            },
        ),
        "Monstrous Onslaught" => s(
            &["Monstrous Onslaught deals X damage divided as you choose among any number of target creatures, where X is the greatest power among creatures you control as you cast this spell."],
            |d, _| {
                let rule = W4cTargetsRule { divide: W4cTargetsDivide::GreatestPowerYouControl, ..NO_RULE };
                d.spell = Some(up_to(vec![with(CREATURE, rule); MANY as usize], vec![Effect::DividedDamage]));
            },
        ),
        "Rampaging Yao Guai" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature enters, destroy any number of target artifacts and/or enchantments with total mana value X or less.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                let rule = W4cTargetsRule { total: W4cTargetsTotal::ManaValueAtMostX, ..NO_RULE };
                let targets = vec![with(ARTIFACT_OR_ENCHANTMENT, rule); MANY as usize];
                when(d, When::Enters, up_to(targets, (0..MANY).map(Effect::Destroy).collect()));
            },
        ),
        "Marshal's Anthem" => s(
            &[
                "Multikicker {1}{W}",
                "Creatures you control get +1/+1.",
                "When this enchantment enters, return up to X target creature cards from your graveyard to the battlefield, where X is the number of times this enchantment was kicked.",
            ],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{1}{W}");
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let anthem = d.statics.last_mut().expect("just added");
                (anthem.power, anthem.toughness) = (1, 1);
                let mut a = up_to_count(graveyard_cards(true, Controller::You), W4cTargetsCount::TimesKicked, |_| vec![]);
                a.effects = vec![fx(W4cTargetsEffect::ReturnTargets)];
                when(d, When::Enters, a);
            },
        ),
        "Rot Hulk" => s(
            &["When this creature enters, return up to X target Zombie cards from your graveyard to the battlefield, where X is the number of opponents you have."],
            |d, _| {
                // A Zombie card is a permanent card or a kindred one, which can't enter (CR 304.4).
                let zombie = Filter { subtype: Some("Zombie"), ..graveyard_cards(false, Controller::You) };
                let mut a = up_to_count(zombie, W4cTargetsCount::Opponents, |_| vec![]);
                a.effects = vec![fx(W4cTargetsEffect::ReturnTargets)];
                when(d, When::Enters, a);
            },
        ),
        "Reunion of the House" => s(
            &[
                "Return any number of target creature cards with total power 10 or less from your graveyard to the battlefield. Exile Reunion of the House.",
            ],
            |d, _| {
                let rule = W4cTargetsRule { total: W4cTargetsTotal::PowerAtMost(10), ..NO_RULE };
                let card = with(graveyard_cards(true, Controller::You), rule);
                let effects = vec![fx(W4cTargetsEffect::ReturnTargets), Effect::ExileSourceSpell];
                d.spell = Some(up_to(vec![card; MANY as usize], effects));
            },
        ),
        "Scout for Survivors" => s(
            &["Return up to three target creature cards with total mana value 3 or less from your graveyard to the battlefield. Put a +1/+1 counter on each of them."],
            |d, _| {
                let rule = W4cTargetsRule { total: W4cTargetsTotal::ManaValueAtMost(3), ..NO_RULE };
                let card = with(graveyard_cards(true, Controller::You), rule);
                let mut effects = vec![fx(W4cTargetsEffect::ReturnTargets)];
                effects.extend((0..3).map(|slot| Effect::Counters { slot, n: 1 }));
                d.spell = Some(up_to(vec![card; 3], effects));
            },
        ),
        "Behold the Sinister Six!" => s(
            &["Return up to six target creature cards with different names from your graveyard to the battlefield."],
            |d, _| {
                let rule = W4cTargetsRule { different_names: true, ..NO_RULE };
                let card = with(graveyard_cards(true, Controller::You), rule);
                d.spell = Some(up_to(vec![card; 6], vec![fx(W4cTargetsEffect::ReturnTargets)]));
            },
        ),
        "Yawgmoth's Vile Offering" => s(
            &[
                "Put up to one target creature or planeswalker card from a graveyard onto the battlefield under your control. Destroy up to one target creature or planeswalker. Exile Yawgmoth's Vile Offering.",
            ],
            |d, _| {
                // The legendary sorcery's restriction is the engine's (CR 205.4e).
                let rule = W4cTargetsRule { skippable: true, creature_or_planeswalker_card: true, ..NO_RULE };
                let card = with(graveyard_cards(false, Controller::Any), rule);
                let effects = vec![Effect::Reanimate(0), Effect::Destroy(1), Effect::ExileSourceSpell];
                d.spell = Some(up_to(vec![card, CREATURE_OR_PLANESWALKER], effects));
            },
        ),
        "Katsumasa, the Animator" => s(
            &[
                "{2}{U}: Until end of turn, target noncreature artifact you control becomes an artifact creature and gains flying. If it's not a Vehicle, it has base power and toughness 1/1 until end of turn.",
                "At the beginning of your upkeep, put a +1/+1 counter on each of up to three target noncreature artifacts.",
            ],
            |d, _| {
                let artifact = Filter { noncreature: true, ..ARTIFACT };
                let animate = fx(W4cTargetsEffect::BecomesArtifactCreature(0));
                let flying = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                activated(d, "{2}{U}", false, vec![artifact.controlled_by(Controller::You)], vec![animate, flying]);
                let counters = (0..3).map(|slot| Effect::Counters { slot, n: 1 }).collect();
                when(d, When::Upkeep { your_turn_only: true }, up_to(vec![artifact; 3], counters));
            },
        ),
        "Bronzebeak Foragers" => s(
            &[
                "When this creature enters, for each opponent, exile up to one target nonland permanent that player controls until this creature leaves the battlefield.",
                "{X}{W}: Put target card with mana value X exiled with this creature into its owner's graveyard. You gain X life.",
            ],
            |d, _| {
                let exile = per_slot(OPP_NONLAND, Effect::ExileUntilSourceLeaves);
                when(d, When::Enters, up_to(per_player(OPP_NONLAND, LpPdSlot::EachUpTo), exile));
                let card = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    mana_value_is_x: true,
                    w4c: W4cTargetsRule { exiled_with_source: true, ..NO_RULE },
                    ..Filter::ANY
                };
                let bury = fx(W4cTargetsEffect::ExiledCardToGraveyard(0));
                activated(d, "{X}{W}", false, vec![card], vec![bury, Effect::LaneLpPa(LpPaEffect::GainLifeX)]);
            },
        ),
        "Parker Luck" => s(
            &["At the beginning of your end step, two target players each reveal the top card of their library. They each lose life equal to the mana value of the card revealed by the other player. Then they each put the card they revealed into their hand."],
            |d, _| {
                let reveal = fx(W4cTargetsEffect::RevealTopsLoseOthersManaValue { a: 0, b: 1 });
                on(
                    d,
                    When::EndStep { your_turn_only: true },
                    vec![Filter::PLAYER, other_than(0, Filter::PLAYER)],
                    vec![reveal],
                );
            },
        ),
        "The Super Hero Civil War" => s(
            &[
                "I — Gain control of up to two target creatures with total mana value 6 or less for as long as this Saga remains on the battlefield.",
                "II — Creatures you control get +1/+1 and gain vigilance until end of turn.",
                "III — Target creature you control fights up to one other target creature.",
            ],
            |d, _| {
                let rule = W4cTargetsRule { total: W4cTargetsTotal::ManaValueAtMost(6), ..NO_RULE };
                let steal = |n| Effect::LaneLpPa(LpPaEffect::GainControlWhileSourceOnBattlefield(n));
                chapter(d, 1, up_to(vec![with(CREATURE, rule); 2], vec![steal(0), steal(1)]));
                let all = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE },
                ];
                chapter(d, 2, Ability::new(vec![], all));
                let fight = vec![Effect::FightBetween { a: 0, b: 1 }];
                let mut third = Ability::new(vec![YOUR_CREATURE, other_than(0, CREATURE)], fight);
                third.min_targets = Some(1);
                chapter(d, 3, third);
            },
        ),
        "Vile Requiem" => s(
            &[
                "At the beginning of your upkeep, you may put a verse counter on this enchantment.",
                "{1}{B}, Sacrifice this enchantment: Destroy up to X target nonblack creatures, where X is the number of verse counters on this enchantment. They can't be regenerated.",
            ],
            |d, _| {
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1)]);
                // Targets are chosen before the sacrifice (CR 602.2b, 601.2c): the counters are there.
                let n = activated(d, "{1}{B}", false, vec![], vec![]);
                d.activated[n].sacrifice_self = true;
                let nonblack = Filter { not_color: Some(2), ..CREATURE };
                d.activated[n].ability =
                    up_to_count(nonblack, W4cTargetsCount::KindCountersOnSource, |k| vec![Effect::DestroyNoRegen(k)]);
            },
        ),
        "Endurance Bobblehead" => s(
            &[
                "{T}: Add one mana of any color.",
                "{3}, {T}: Up to X target creatures you control get +1/+0 and gain indestructible until end of turn, where X is the number of Bobbleheads you control as you activate this ability. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "{3}", true, vec![], vec![]);
                d.activated[n].sorcery = true;
                d.activated[n].ability = up_to_count(YOUR_CREATURE, W4cTargetsCount::YouControl("Bobblehead"), |slot| {
                    vec![
                        Effect::Pump { slot, power: 1, toughness: 0 },
                        Effect::Grant { slot, keywords: Keywords::INDESTRUCTIBLE },
                    ]
                });
            },
        ),
        "Vitality Hunter" => s(
            &[
                "{X}{W}{W}: Monstrosity X.",
                "When this creature becomes monstrous, put a lifelink counter on each of up to X target creatures.",
            ],
            |d, _| {
                activated(d, "{X}{W}{W}", false, vec![], vec![Effect::LaneLpH(LpHEffect::MonstrosityX)]);
                let counter = |slot| vec![Effect::KeywordCounter { slot, keywords: Keywords::LIFELINK }];
                when(d, When::LpHBecomesMonstrous, up_to_count(CREATURE, W4cTargetsCount::Amount, counter));
            },
        ),
        "The Wise Mothman" => s(
            &[
                "Whenever The Wise Mothman enters or attacks, each player gets a rad counter.",
                "Whenever one or more nonland cards are milled, put a +1/+1 counter on each of up to X target creatures, where X is the number of nonland cards milled this way.",
            ],
            |d, _| {
                // Trigger 3 is the rad trigger (as Screeching Scorchbeast's).
                let rad = Effect::LaneLpN(LpNEffect::GetRad { who: Who::You, each_player: true, n: 1, trigger: 3 });
                on(d, When::Enters, vec![], vec![rad]);
                on(d, When::Attacks, vec![], vec![rad]);
                let counter = |slot| vec![Effect::Counters { slot, n: 1 }];
                when(d, When::LpNNonlandCardsMilled, up_to_count(CREATURE, W4cTargetsCount::Amount, counter));
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Special Move" => s(
            &[
                "Choose two —",
                "• Jump Kick — Destroy target artifact.",
                "• Dash Attack — Put two +1/+1 counters on target attacking or blocking creature you control.",
                "• Foot Toss — Target creature you control deals damage equal to its power to any other target. Then sacrifice it.",
            ],
            |d, _| {
                // The two modes chosen, as one mode for each pair (CR 700.2), in the printed order.
                let kick = Effect::Destroy(0);
                let fighting = Filter { in_combat: true, ..YOUR_CREATURE };
                let dash = |slot| Effect::Counters { slot, n: 2 };
                let toss = fx(W4cTargetsEffect::SlotDealsPowerThenSacrificed { from: 1, to: 2 });
                let any_other = other_than(1, Filter::ANY);
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT, fighting], vec![kick, dash(1)]),
                        Ability::new(vec![ARTIFACT, YOUR_CREATURE, any_other], vec![kick, toss]),
                        Ability::new(vec![fighting, YOUR_CREATURE, any_other], vec![dash(0), toss]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W4_C_TARGETS_SCRIPTED: &[&str] = &[
    "Ulvenwald Tracker",
    "Fire Covenant",
    "Monstrous Onslaught",
    "Rampaging Yao Guai",
    "Marshal's Anthem",
    "Rot Hulk",
    "Reunion of the House",
    "Scout for Survivors",
    "Behold the Sinister Six!",
    "Yawgmoth's Vile Offering",
    "Katsumasa, the Animator",
    "Bronzebeak Foragers",
    "Parker Luck",
    "The Super Hero Civil War",
    "Vile Requiem",
    "Endurance Bobblehead",
    "Vitality Hunter",
    "The Wise Mothman",
    "Special Move",
];
