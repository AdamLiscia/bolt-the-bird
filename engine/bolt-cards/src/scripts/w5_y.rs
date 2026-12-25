//! Cards push 5, lane Y: the next most-used Commander cards (pool round 4), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_y.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{GrowPcEffect, LpPaEffect, W3cFEffect, W3cHCount, W3cHEffect, W3cHKinds};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

fn opponent() -> Filter {
    Filter::PLAYER.controlled_by(Controller::Opponent)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// "Crew N" (as w3_s6's).
fn crew(d: &mut CardDef, n: u8) {
    let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[i].crew = n;
}

/// "Cycling {cost}" (as pg_d1's).
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

/// "Backup N" with the abilities it passes on (as w3_c_f's).
fn backup(d: &mut CardDef, n: i32, keywords: Keywords) {
    let b = Effect::LaneW3cF(W3cFEffect::Backup { slot: 0, n, keywords });
    on(d, When::Enters, vec![CREATURE], vec![b]);
}

/// "Gain control of target creature until end of turn. Untap that creature. It gains haste until end
/// of turn." (as Claim the Firstborn, pg_grow_r6_pc).
fn threaten(d: &mut CardDef, target: Filter) {
    let effects = vec![
        Effect::GainControlUntilEot(0),
        Effect::UntapTarget(0),
        grant(0, Keywords::HASTE),
    ];
    spell(d, vec![target], effects);
}

/// "Enchant creature" and the Aura's static (as Lifelink's, w5_s).
fn aura_creature(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, power, toughness, keywords);
}

/// "Madness {cost}" (as Dark Withering's, w3_d2).
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        // Madness as Dark Withering's (w3_d2).
        "Alms of the Vein" => s(
            &["Target opponent loses 3 life and you gain 3 life.", "Madness {B}"],
            |d, _| {
                spell(
                    d,
                    vec![opponent()],
                    vec![
                        Effect::LoseLife {
                            who: Who::TargetPlayer(0),
                            n: 3,
                        },
                        gain(3),
                    ],
                );
                madness(d, "{B}");
            },
        ),
        // Up to three targets as Baral's Expertise's (week_wa): same-filter slots can't overlap.
        "Barrier Breach" => s(
            &["Exile up to three target enchantments.", "Cycling {2}"],
            |d, _| {
                let e = ENCHANTMENT;
                let effects = vec![Effect::Exile(0), Effect::Exile(1), Effect::Exile(2)];
                d.spell = Some(up_to(vec![e, e, e], effects));
                cycling(d, "{2}");
            },
        ),
        // As Exclude (pg_d1).
        "Bone to Ash" => s(&["Counter target creature spell.", "Draw a card."], |d, _| {
            spell(
                d,
                vec![Filter {
                    spell_creature: Some(true),
                    ..SPELL
                }],
                vec![Effect::Counter(0), draw(1)],
            )
        }),
        "Mobile Garrison" => s(
            &[
                "Whenever this Vehicle attacks, untap another target artifact or creature you control.",
                "Crew 2",
            ],
            |d, _| {
                let other = Filter {
                    other: true,
                    ..ARTIFACT_OR_CREATURE.controlled_by(Controller::You)
                };
                on(d, When::Attacks, vec![other], vec![Effect::UntapTarget(0)]);
                crew(d, 2);
            },
        ),
        // As Winged Sliver (w3_d12).
        "Spinneret Sliver" => s(&["All Sliver creatures have reach."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::REACH);
        }),
        // The damage goes to the artifact's controller as it last existed (W3cAWho::Slot).
        "Smash to Smithereens" => s(
            &["Destroy target artifact. Smash to Smithereens deals 3 damage to that artifact's controller."],
            |d, _| {
                spell(
                    d,
                    vec![ARTIFACT],
                    vec![
                        Effect::Destroy(0),
                        run(N::Fixed(3), Do::Damage(To::Players(W::Slot(0)))),
                    ],
                );
            },
        ),
        "Raise Dead" => s(
            &["Return target creature card from your graveyard to your hand."],
            |d, _| {
                spell(
                    d,
                    vec![graveyard_cards(true, Controller::You)],
                    vec![Effect::Bounce(0)],
                );
            },
        ),
        "Terror" => s(
            &["Destroy target nonartifact, nonblack creature. It can't be regenerated."],
            |d, _| {
                let f = Filter {
                    nonartifact: true,
                    not_color: Some(Color::Black as u8),
                    ..CREATURE
                };
                spell(d, vec![f], vec![Effect::DestroyNoRegen(0)]);
            },
        ),
        // ---- batch 2 ----
        "Boon-Bringer Valkyrie" => s(&["Backup 1"], |d, _| {
            backup(d, 1, Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::LIFELINK));
        }),
        // Populate as Sundering Growth's (pg_p3_interact).
        "Eyes in the Skies" => s(&["Create a 1/1 white Bird creature token with flying, then populate."], |d, t| {
            let bird = Effect::CreateToken { who: Who::You, def: t.grown("bird_1_1_white_flying"), n: 1 };
            spell(d, vec![], vec![bird, Effect::Populate]);
        }),
        "Wrangle" => s(
            &["Gain control of target creature with power 4 or less until end of turn. Untap that creature. It gains haste until end of turn."],
            |d, _| threaten(d, Filter { creature_max_power: Some(4), ..CREATURE }),
        ),
        "Threaten" => s(
            &["Untap target creature and gain control of it until end of turn. That creature gains haste until end of turn."],
            |d, _| threaten(d, CREATURE),
        ),
        // As Stall Out (w3_s23).
        "Impede Momentum" => s(&["Tap target creature and put three stun counters on it.", "Scry 1."], |d, _| {
            let stun = Effect::TapAndStun(0);
            spell(d, vec![CREATURE], vec![stun, stun, stun, Effect::Scry { n: 1 }]);
        }),
        "Unlikely Aid" => s(&["Target creature gets +2/+0 and gains indestructible until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 2, 0), grant(0, Keywords::INDESTRUCTIBLE)]);
        }),
        // As Saber-Tooth Moose-Lion (w3_s10).
        "Slavering Branchsnapper" => s(&["Forestcycling {2}"], |d, _| {
            let forest = search(SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false }, SearchTo::Hand);
            let n = activated(d, "{2}", false, vec![], vec![forest]);
            d.activated[n].from_hand_discard = true;
        }),
        "Boomerang, Blade Flinger" => s(
            &["Whenever Boomerang attacks, he deals 1 damage to each opponent and you gain 1 life."],
            |d, _| on(d, When::Attacks, vec![], vec![damage(1, Recipient::EachOpponent), gain(1)]),
        ),
        // As Ultimecia's (w3_s14): the creatures you don't control are your opponents'.
        "Githzerai Monk" => s(&["Psychic Defense — When this creature enters, tap all creatures you don't control."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GrowPc(GrowPcEffect::TapOpponentsCreatures)]);
        }),
        "Scroll Thief" => s(&["Whenever this creature deals combat damage to a player, draw a card."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
        }),
        "Vampire's Kiss" => s(&["Target player loses 2 life and you gain 2 life. Create two Blood tokens."], |d, t| {
            let blood = Effect::CreateToken { who: Who::You, def: t.blood, n: 2 };
            spell(d, vec![Filter::PLAYER], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }, gain(2), blood]);
        }),
        "Raking Claws" => s(&["Target creature gains double strike until end of turn.", "Cycling {2}"], |d, _| {
            spell(d, vec![CREATURE], vec![grant(0, Keywords::DOUBLE_STRIKE)]);
            cycling(d, "{2}");
        }),
        "Pyroclasm" => s(&["Pyroclasm deals 2 damage to each creature."], |d, _| {
            spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]);
        }),
        "Wilt" => s(&["Destroy target artifact or enchantment.", "Cycling {2}"], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            cycling(d, "{2}");
        }),
        // ---- batch 3 ----
        // Battle cry as Goblin Wardriver's (w2_l6); heroic as pg_lp_t's; the token is Kher Keep's.
        "Rosnakht, Heir of Rohgahh" => s(
            &[
                "Battle cry",
                "Heroic — Whenever you cast a spell that targets Rosnakht, create a 0/1 red Kobold creature token named Kobolds of Kher Keep.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BattleCry)]);
                let kobold = Effect::CreateToken { who: Who::You, def: t.kobold, n: 1 };
                on(d, When::YouCastSpellTargetingThis, vec![], vec![kobold]);
            },
        ),
        // "Sacrifice a creature" can be this one (the player picks, as Ghave's).
        "Dross Hopper" => s(&["Sacrifice a creature: This creature gains flying until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Leeching Sliver" => s(&["Whenever a Sliver you control attacks, defending player loses 1 life."], |d, _| {
            on(d, When::SubtypeYouControlAttacks("Sliver"), vec![], vec![Effect::LoseLife { who: Who::DefendingPlayer, n: 1 }]);
        }),
        // "If it's your turn" as Unbreakable Formation's addendum (pg_lp_gu): checked as it resolves.
        "Feed the Cauldron" => s(
            &["Destroy target creature with mana value 3 or less. If it's your turn, create a Food token."],
            |d, t| {
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                let target = Filter { max_mana_value: Some(3), ..CREATURE };
                let mut a = Ability::new(vec![target], vec![Effect::Destroy(0), Effect::StopUnlessCondition, food]);
                a.condition = Some(Condition::YourTurn);
                d.spell = Some(a);
            },
        ),
        // "One or both" as Pinecone Strike's (w3_s6); Human and non-Human can't be the same creature.
        "Fight as One" => s(
            &[
                "Choose one or both —",
                "• Target Human creature you control gets +1/+1 and gains indestructible until end of turn.",
                "• Target non-Human creature you control gets +1/+1 and gains indestructible until end of turn.",
            ],
            |d, _| {
                let human = Filter { subtype: Some("Human"), ..YOUR_CREATURE };
                let other = Filter { not_subtype: Some("Human"), ..YOUR_CREATURE };
                let buff = |s: u8| [pump(s, 1, 1), grant(s, Keywords::INDESTRUCTIBLE)];
                modes(
                    d,
                    vec![
                        Ability::new(vec![human], buff(0).to_vec()),
                        Ability::new(vec![other], buff(0).to_vec()),
                        Ability::new(vec![human, other], [buff(0), buff(1)].concat()),
                    ],
                );
            },
        ),
        // Yours and not yours can't overlap.
        "Clear Shot" => s(
            &["Target creature you control gets +1/+1 until end of turn. It deals damage equal to its power to target creature you don't control."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![pump(0, 1, 1), Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        // Chapter I as Amok Time's (w3_s6).
        "Arni Slays the Troll" => s(
            &[
                "I — Target creature you control fights up to one target creature you don't control.",
                "II — Add {R}. Put two +1/+1 counters on up to one target creature you control.",
                "III — You gain life equal to the greatest power among creatures you control.",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                let mut fight = Ability::new(vec![YOUR_CREATURE, theirs], vec![Effect::FightBetween { a: 0, b: 1 }]);
                fight.min_targets = Some(1);
                chapter(d, 1, fight);
                let red = Effect::AddMana { color: Color::Red, n: 1 };
                chapter(d, 2, up_to(vec![YOUR_CREATURE], vec![red, Effect::Counters { slot: 0, n: 2 }]));
                let creatures = What { creature: true, ..What::ANY };
                let life = run(N::Greatest(Stat::Power, W::You, creatures), Do::GainLife(W::You));
                chapter(d, 3, Ability::new(vec![], vec![life]));
            },
        ),
        "Head of the Homestead" => s(&["When this creature enters, create two 1/1 white Rabbit creature tokens."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.rabbit, n: 2 }]);
        }),
        "Soulreaper of Mogis" => s(&["{2}{B}, Sacrifice a creature: Draw a card."], |d, _| {
            let n = activated(d, "{2}{B}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_creature = true;
        }),
        // ---- batch 4 ----
        "Barricade Breaker" => s(&["Improvise", "This creature attacks each combat if able."], |d, _| {
            d.mana_ext.improvise = true;
            d.must_attack = true;
        }),
        // As week_wa's sac lands (Crystal Vein).
        "Svyelunite Temple" => s(&["This land enters tapped.", "{T}: Add {U}.", "{T}, Sacrifice this land: Add {U}{U}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Blue, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Gift of Orzhova" => s(&["Enchant creature", "Enchanted creature gets +1/+1 and has flying and lifelink."], |d, _| {
            aura_creature(d, 1, 1, Keywords::FLYING.with(Keywords::LIFELINK));
        }),
        "Warren Elder" => s(&["{3}{W}: Creatures you control get +1/+1 until end of turn."], |d, _| {
            activated(d, "{3}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        // Modular as Arcbound Ravager's (w3_c_h).
        "Arcbound Stinger" => s(&["Modular 1"], |d, _| {
            d.lp_pb.w3c_h.on = true;
            d.enters_counters = Some((1, Condition::Always));
            const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
            let machine = Filter { artifact_cards: true, ..CREATURE };
            let moved = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::OnSource(W3cHKinds::PLUS), e: &SHARE });
            may(d, When::Dies, vec![machine], vec![moved]);
        }),
        "Cloakwood Swarmkeeper" => s(
            &["Gathered Swarm — Whenever one or more tokens you control enter, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::OneOrMoreTokensYouControlEnter, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Tyrant's Scorn" => s(
            &["Choose one —", "• Destroy target creature with mana value 3 or less.", "• Return target creature to its owner's hand."],
            |d, _| {
                let small = Filter { max_mana_value: Some(3), ..CREATURE };
                modes(d, vec![Ability::new(vec![small], vec![Effect::Destroy(0)]), Ability::new(vec![CREATURE], vec![Effect::Bounce(0)])]);
            },
        ),
        // "You may tap or untap" as Fatestitcher's (w5_s, Hidden Strings).
        "Puppeteer" => s(&["{U}, {T}: You may tap or untap target creature."], |d, _| {
            activated(d, "{U}", true, vec![CREATURE], vec![Effect::GrowPc(GrowPcEffect::MayTapOrUntap(0))]);
            d.gr_pc.round11 = true;
        }),
        // As Falcon's Wing Harness (w3_s3).
        "Dueling Rapier" => s(
            &["When this Equipment enters, attach it to target creature you control.", "Equipped creature gets +2/+0.", "Equip {4}"],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 2, 0, Keywords::NONE);
                equip(d, "{4}");
            },
        ),
        "Downpour" => s(&["Tap up to three target creatures."], |d, _| {
            let c = CREATURE;
            d.spell = Some(up_to(vec![c, c, c], vec![Effect::Tap(0), Effect::Tap(1), Effect::Tap(2)]));
        }),
        "Serrated Scorpion" => s(&["When this creature dies, it deals 2 damage to each opponent and you gain 2 life."], |d, _| {
            on(d, When::Dies, vec![], vec![damage(2, Recipient::EachOpponent), gain(2)]);
        }),
        "Symbiote Spawn" => s(&["When this creature dies, each opponent loses 2 life and you gain 2 life."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, gain(2)]);
        }),
        "Tattered Mummy" => s(&["When this creature dies, each opponent loses 2 life."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
        }),
        "Geist of the Archives" => s(&["At the beginning of your upkeep, scry 1."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Incorrigible Youths" => s(&["Madness {2}{R}"], |d, _| madness(d, "{2}{R}")),
        "Weirded Vampire" => s(&["Madness {2}{B}"], |d, _| madness(d, "{2}{B}")),
        "Not on My Watch" => s(&["Exile target attacking creature."], |d, _| {
            spell(d, vec![Filter { attacking: true, ..CREATURE }], vec![Effect::Exile(0)]);
        }),
        "Kor Celebrant" => s(&["Whenever this creature or another creature you control enters, you gain 1 life."], |d, _| {
            on(d, When::Enters, vec![], vec![gain(1)]);
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain(1)]);
        }),
        // -X/-X as pg_d2's PumpMinusXMinusX.
        "Battle at the Bridge" => s(&["Improvise", "Target creature gets -X/-X until end of turn. You gain X life."], |d, _| {
            d.mana_ext.improvise = true;
            spell(d, vec![CREATURE], vec![Effect::PumpMinusXMinusX(0), run(N::X, Do::GainLife(W::You))]);
        }),
        _ => None,
    }
}

pub const W5_Y_SCRIPTED: &[&str] = &[
    "Alms of the Vein",
    "Barrier Breach",
    "Bone to Ash",
    "Mobile Garrison",
    "Spinneret Sliver",
    "Smash to Smithereens",
    "Raise Dead",
    "Terror",
    "Boon-Bringer Valkyrie",
    "Eyes in the Skies",
    "Wrangle",
    "Threaten",
    "Impede Momentum",
    "Unlikely Aid",
    "Slavering Branchsnapper",
    "Boomerang, Blade Flinger",
    "Githzerai Monk",
    "Scroll Thief",
    "Vampire's Kiss",
    "Raking Claws",
    "Pyroclasm",
    "Wilt",
    "Rosnakht, Heir of Rohgahh",
    "Dross Hopper",
    "Leeching Sliver",
    "Feed the Cauldron",
    "Fight as One",
    "Clear Shot",
    "Arni Slays the Troll",
    "Head of the Homestead",
    "Soulreaper of Mogis",
    "Barricade Breaker",
    "Svyelunite Temple",
    "Gift of Orzhova",
    "Warren Elder",
    "Arcbound Stinger",
    "Cloakwood Swarmkeeper",
    "Tyrant's Scorn",
    "Puppeteer",
    "Dueling Rapier",
    "Downpour",
    "Serrated Scorpion",
    "Symbiote Spawn",
    "Tattered Mummy",
    "Geist of the Archives",
    "Incorrigible Youths",
    "Weirded Vampire",
    "Not on My Watch",
    "Kor Celebrant",
    "Battle at the Bridge",
];
