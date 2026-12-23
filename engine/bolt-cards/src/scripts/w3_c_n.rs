//! Push 3 core, lane N: "Start your engines!", speed and "Max speed —" cards (bolt-core game/w3c_n.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_n.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W3cNEffect;

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
/// "Creature or Vehicle".
const RIDE: Filter = Filter {
    artifacts: true,
    grpc_creature_or_vehicle: true,
    ..CREATURE
};
const YOUR_RIDE: Filter = RIDE.controlled_by(Controller::You);
const OPP_RIDE: Filter = RIDE.controlled_by(Controller::Opponent);

const ENGINES: &str = "Start your engines!";
const SURVEYOR: &str = "Max speed — {3}, Exile this card from your graveyard: Draw a card.";

fn lane(e: W3cNEffect) -> Effect {
    Effect::LaneW3cN(e)
}

/// "Start your engines!"
fn engines(d: &mut CardDef) {
    d.zones.w3c_n.card = true;
    d.zones.w3c_n.start_engines = true;
}

/// "Max speed — ...": written last. `f` adds the abilities as if they were ordinary ones.
fn max_speed(d: &mut CardDef, f: impl FnOnce(&mut CardDef)) {
    d.w3cn_max_speed(f);
}

/// "This creature gets +P/+T and has [keywords]."
fn this_gets(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::This, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness) = (power, toughness);
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Max speed — {3}, Exile this card from your graveyard: Draw a card."
fn surveyor(d: &mut CardDef) {
    max_speed(d, |m| {
        let n = activated(m, "{3}", false, vec![], vec![draw(1)]);
        m.activated[n].from_graveyard = true;
        m.activated[n].exile_self = true;
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines: &'static [&'static str], build: fn(&mut CardDef, &Tokens)| Some(Script { lines, build });
    #[rustfmt::skip]
    let out = match name {
        "Aether Syphon" => s(
            &[ENGINES, "{2}, {T}: Draw a card.", "Max speed — Whenever you draw a card, each opponent mills two cards."],
            |d, _| {
                engines(d);
                activated(d, "{2}", true, vec![], vec![draw(1)]);
                max_speed(d, |m| on(m, When::YouDraw, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 2 }]));
            },
        ),
        "Amonkhet Raceway" => s(
            &[ENGINES, "{T}: Add {C}.", "Max speed — {T}: Target creature gains haste until end of turn."],
            |d, _| {
                engines(d);
                colorless(d);
                max_speed(d, |m| {
                    activated(m, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
                });
            },
        ),
        "Avishkar Raceway" => s(
            &[ENGINES, "{T}: Add {C}.", "Max speed — {3}, {T}, Discard a card: Draw a card."],
            |d, _| {
                engines(d);
                colorless(d);
                max_speed(d, |m| {
                    let n = activated(m, "{3}", true, vec![], vec![draw(1)]);
                    m.activated[n].discard_any_card = true;
                });
            },
        ),
        "Burnout Bashtronaut" => s(
            &[
                ENGINES,
                "{2}: This creature gets +1/+0 until end of turn.",
                "Max speed — This creature has double strike.",
            ],
            |d, _| {
                engines(d);
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                max_speed(d, |m| this_gets(m, 0, 0, Keywords::DOUBLE_STRIKE));
            },
        ),
        "Embalmed Ascendant" => s(
            &[
                ENGINES,
                "When this creature enters, create a 2/2 black Zombie creature token.",
                "Max speed — Whenever a creature you control dies, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, t| {
                engines(d);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]);
                max_speed(d, |m| {
                    let drain = vec![
                        Effect::LoseLife { who: Who::EachOpponent, n: 1 },
                        Effect::GainLife { who: Who::You, n: 1 },
                    ];
                    on(m, When::CreatureYouControlDies, vec![], drain);
                });
            },
        ),
        "Endrider Catalyzer" => s(&[ENGINES, "Max speed — {T}: Add {R}{R}."], |d, _| {
            engines(d);
            max_speed(d, |m| {
                m.mana = Some(ManaSource::of(&[Color::Red]));
                m.mana_amount = 2;
            });
        }),
        "Endrider Spikespitter" => s(
            &[
                ENGINES,
                "Max speed — At the beginning of your upkeep, exile the top card of your library. You may play that card this turn.",
            ],
            |d, _| {
                engines(d);
                max_speed(d, |m| {
                    on(m, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                });
            },
        ),
        "Far Fortune, End Boss" => s(
            &[
                ENGINES,
                "Whenever you attack, Far Fortune deals 1 damage to each opponent.",
                "Max speed — If a source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
            ],
            |d, _| {
                engines(d);
                on(d, When::YouAttack, vec![], vec![damage(1, Recipient::EachOpponent)]);
                max_speed(d, |m| m.zones.w3c_n.damage_plus_one = true);
            },
        ),
        "Gas Guzzler" => s(
            &[
                ENGINES,
                "This creature enters tapped.",
                "Max speed — {B}, Sacrifice another creature or Vehicle: Draw a card.",
            ],
            |d, _| {
                engines(d);
                d.enters_tapped = true;
                max_speed(d, |m| {
                    let n = activated(m, "{B}", false, vec![], vec![draw(1)]);
                    let a = &mut m.activated[n];
                    a.sacrifice_artifact_or_creature = true;
                    a.w3cn_creature_or_vehicle = true;
                    a.sacrifice_another = true;
                });
            },
        ),
        "Gastal Raider" => s(
            &[
                ENGINES,
                "When this creature enters, target opponent reveals their hand. You choose an instant or sorcery card from it. That player discards that card.",
                "Max speed — This creature gets +1/+1 and has menace.",
            ],
            |d, _| {
                engines(d);
                on(d, When::Enters, vec![OPPONENT], vec![lane(W3cNEffect::ChooseInstantOrSorceryDiscard { slot: 0 })]);
                max_speed(d, |m| this_gets(m, 1, 1, Keywords::MENACE));
            },
        ),
        "Gastal Thrillseeker" => s(
            &[
                ENGINES,
                "When this creature enters, it deals 1 damage to target opponent and you gain 1 life.",
                "Max speed — This creature has deathtouch and haste.",
            ],
            |d, _| {
                engines(d);
                let hit = vec![damage(1, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::Enters, vec![OPPONENT], hit);
                max_speed(d, |m| this_gets(m, 0, 0, Keywords::DEATHTOUCH.with(Keywords::HASTE)));
            },
        ),
        "Glitch Ghost Surveyor" | "Goblin Surveyor" | "Loxodon Surveyor" => s(&[ENGINES, SURVEYOR], |d, _| {
            engines(d);
            surveyor(d);
        }),
        "Hazoret, Godseeker" => s(
            &[
                ENGINES,
                "{1}, {T}: Target creature with power 2 or less can't be blocked this turn.",
                "Hazoret can't attack or block unless you have max speed.",
            ],
            |d, _| {
                engines(d);
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                activated(d, "{1}", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                d.zones.w3c_n.fights_only_at_max_speed = true;
            },
        ),
        "Hour of Victory" => s(
            &[
                ENGINES,
                "When this enchantment enters, create a 2/2 black Zombie creature token.",
                "Max speed — {1}{B}, Sacrifice this enchantment: Search your library for a card, put it into your hand, then shuffle. Activate only as a sorcery.",
            ],
            |d, t| {
                engines(d);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]);
                max_speed(d, |m| {
                    let n = activated(m, "{1}{B}", false, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                    m.activated[n].sacrifice_self = true;
                    m.activated[n].sorcery = true;
                });
            },
        ),
        "Howlsquad Heavy" => s(
            &[
                ENGINES,
                "Other Goblins you control have haste.",
                "At the beginning of combat on your turn, create a 1/1 red Goblin creature token. That token attacks this combat if able.",
                "Max speed — {T}: Add {R} for each Goblin you control.",
            ],
            |d, t| {
                engines(d);
                static_on(d, Scope::OtherYourSubtype("Goblin"), false, Keywords::HASTE);
                let goblin = lane(W3cNEffect::TokenAttacksThisCombat { def: t.grown("goblin_1_1_red") });
                on(d, When::BeginCombatYourTurn, vec![], vec![goblin]);
                max_speed(d, |m| {
                    m.mana = Some(ManaSource::of(&[Color::Red]));
                    m.mana_per_subtype = Some("Goblin");
                });
            },
        ),
        "Kickoff Celebrations" => s(
            &[
                ENGINES,
                "When this enchantment enters, you may discard a card. If you do, draw two cards.",
                "Max speed — Sacrifice this enchantment: Creatures and Vehicles you control gain haste until end of turn.",
            ],
            |d, _| {
                engines(d);
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDrawN(2)]);
                max_speed(d, |m| {
                    let n = activated(m, "", false, vec![], vec![lane(W3cNEffect::HasteCreaturesAndVehicles)]);
                    m.activated[n].sacrifice_self = true;
                });
            },
        ),
        "Leonin Surveyor" => s(&[ENGINES, "During your turn, this creature has first strike.", SURVEYOR], |d, _| {
            engines(d);
            static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
            surveyor(d);
        }),
        "Lightwheel Enhancements" => s(
            &[
                "Enchant creature or Vehicle",
                ENGINES,
                "Enchanted permanent gets +1/+1 and has vigilance.",
                "Max speed — You may cast this card from your graveyard.",
            ],
            |d, _| {
                engines(d);
                d.aura = true;
                d.spell = Some(Ability::new(vec![RIDE], vec![]));
                d.zones.w3c_n.enchants_creature_or_vehicle = true;
                attached(d, false, 1, 1, Keywords::VIGILANCE);
                max_speed(d, |m| m.zones.w3c_n.cast_from_graveyard = true);
            },
        ),
        "Mendicant Core, Guidelight" => s(
            &[
                "Mendicant Core's power is equal to the number of artifacts you control.",
                ENGINES,
                "Max speed — Whenever you cast an artifact spell, you may pay {1}. If you do, copy it.",
            ],
            |d, _| {
                engines(d);
                // A characteristic-defining ability (CR 604.3): power 0 printed, +1 per artifact.
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::PerArtifactYouControl));
                max_speed(d, |m| {
                    let one = ManaCost::parse("{1}").expect("cost");
                    on(m, When::YouCastArtifact, vec![], vec![Effect::MayPay(one), Effect::CopyExtraSpell]);
                });
            },
        ),
        "Momentum Breaker" => s(
            &[
                ENGINES,
                "When this enchantment enters, each opponent sacrifices a creature or Vehicle of their choice. Each opponent who can't discards a card.",
                "{2}, Sacrifice this enchantment: You gain life equal to your speed.",
            ],
            |d, _| {
                engines(d);
                let edict = vec![
                    lane(W3cNEffect::OpponentsSacrificeCreatureOrVehicle),
                    lane(W3cNEffect::OpponentsWhoCouldntDiscard),
                ];
                on(d, When::Enters, vec![], edict);
                let n = activated(d, "{2}", false, vec![], vec![lane(W3cNEffect::GainLifeBySpeed)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Muraganda Raceway" => s(&[ENGINES, "{T}: Add {C}.", "Max speed — {T}: Add {C}{C}."], |d, _| {
            engines(d);
            colorless(d);
            max_speed(d, |m| {
                m.mana_amount = 2;
                // Its first ability is still there: {T}: Add {C}.
                activated(m, "", true, vec![], vec![Effect::AddColorless(1)]);
            });
        }),
        "Mutant Surveyor" => s(&[ENGINES, "{2}: This creature gets +1/+1 until end of turn.", SURVEYOR], |d, _| {
            engines(d);
            activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            surveyor(d);
        }),
        "Nesting Bot" => s(
            &[
                ENGINES,
                "When this creature dies, create a 1/1 colorless Servo artifact creature token.",
                "Max speed — This creature gets +1/+0.",
            ],
            |d, t| {
                engines(d);
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.servo, n: 1 }]);
                max_speed(d, |m| this_gets(m, 1, 0, Keywords::NONE));
            },
        ),
        "Outpace Oblivion" => s(
            &[
                ENGINES,
                "When this enchantment enters, it deals 5 damage to up to one target creature or planeswalker.",
                "{2}, Sacrifice this enchantment: It deals 2 damage to each player who doesn't have max speed.",
            ],
            |d, _| {
                engines(d);
                let ability = up_to(vec![CREATURE_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0))]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let n = activated(d, "{2}", false, vec![], vec![lane(W3cNEffect::DamageEachPlayerWithoutMaxSpeed(2))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Perilous Snare" => s(
            &[
                ENGINES,
                "When this artifact enters, exile target nonland permanent an opponent controls until this artifact leaves the battlefield.",
                "Max speed — {T}: Put a +1/+1 counter on target creature or Vehicle you control. Activate only as a sorcery.",
            ],
            |d, _| {
                engines(d);
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                max_speed(d, |m| {
                    let n = activated(m, "", true, vec![YOUR_RIDE], vec![Effect::Counters { slot: 0, n: 1 }]);
                    m.activated[n].sorcery = true;
                });
            },
        ),
        "Point the Way" => s(
            &[
                ENGINES,
                "{3}{G}, Sacrifice this enchantment: Search your library for up to X basic land cards, where X is your speed. Put those cards onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                engines(d);
                let n = activated(d, "{3}{G}", false, vec![], vec![lane(W3cNEffect::SearchBasicsBySpeed)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Pride of the Road" => s(
            &[
                ENGINES,
                "Max speed — At the beginning of combat on your turn, target creature or Vehicle you control gains double strike until end of turn.",
            ],
            |d, _| {
                engines(d);
                max_speed(d, |m| {
                    let strike = vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }];
                    on(m, When::BeginCombatYourTurn, vec![YOUR_RIDE], strike);
                });
            },
        ),
        "Racers' Scoreboard" => s(
            &[
                ENGINES,
                "When this artifact enters, draw two cards, then discard a card.",
                "Max speed — Spells you cast cost {1} less to cast.",
            ],
            |d, _| {
                engines(d);
                on(d, When::Enters, vec![], vec![draw(2), discard(1)]);
                max_speed(d, |m| m.mana_ext.spell_discount_all = 1);
            },
        ),
        "Risen Necroregent" => s(
            &[
                ENGINES,
                "Max speed — At the beginning of your end step, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                engines(d);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                max_speed(d, |m| on(m, When::EndStep { your_turn_only: true }, vec![], vec![zombie]));
            },
        ),
        "Samut, the Driving Force" => s(
            &[
                ENGINES,
                "Other creatures you control get +X/+0, where X is your speed.",
                "Noncreature spells you cast cost {X} less to cast, where X is your speed.",
            ],
            |d, _| {
                engines(d);
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::W3cNYourSpeed));
                d.zones.w3c_n.noncreature_less_by_speed = true;
            },
        ),
        "Slick Imitator" => s(
            &[
                ENGINES,
                "Max speed — {1}, Sacrifice this creature: Copy target spell you control. You may choose new targets for the copy.",
            ],
            |d, _| {
                engines(d);
                max_speed(d, |m| {
                    let yours = SPELL.controlled_by(Controller::You);
                    let n = activated(m, "{1}", false, vec![yours], vec![Effect::CopyTargetSpell(0)]);
                    m.activated[n].sacrifice_self = true;
                });
            },
        ),
        "Spikeshell Harrier" => s(
            &["When this creature enters, return target creature or Vehicle an opponent controls to its owner's hand. If that opponent's speed is greater than each other player's speed, reduce that opponent's speed by 1. This effect can't reduce their speed below 1."],
            |d, _| {
                d.zones.w3c_n.card = true;
                on(d, When::Enters, vec![OPP_RIDE], vec![lane(W3cNEffect::BounceAndSlow { slot: 0 })]);
            },
        ),
        "Starting Column" => s(
            &[
                ENGINES,
                "{T}: Add one mana of any color.",
                "Max speed — {T}, Sacrifice this artifact: Draw two cards, then discard a card.",
            ],
            |d, _| {
                engines(d);
                d.mana = Some(ManaSource::of(&Color::ALL));
                max_speed(d, |m| {
                    let n = activated(m, "", true, vec![], vec![draw(2), discard(1)]);
                    m.activated[n].sacrifice_self = true;
                });
            },
        ),
        "Streaking Oilgorger" => s(&[ENGINES, "Max speed — This creature has lifelink."], |d, _| {
            engines(d);
            max_speed(d, |m| this_gets(m, 0, 0, Keywords::LIFELINK));
        }),
        "Swiftwing Assailant" => s(&[ENGINES, "Max speed — This creature gets +0/+1 and has vigilance."], |d, _| {
            engines(d);
            max_speed(d, |m| this_gets(m, 0, 1, Keywords::VIGILANCE));
        }),
        "The Speed Demon" => s(
            &[ENGINES, "At the beginning of your end step, you draw X cards and lose X life, where X is your speed."],
            |d, _| {
                engines(d);
                let e = vec![lane(W3cNEffect::DrawAndLoseLifeBySpeed)];
                on(d, When::EndStep { your_turn_only: true }, vec![], e);
            },
        ),
        "Vnwxt, Verbose Host" => s(
            &[
                ENGINES,
                "You have no maximum hand size.",
                "Max speed — If you would draw a card, draw two cards instead.",
            ],
            |d, _| {
                engines(d);
                d.no_max_hand_size = true;
                max_speed(d, |m| m.zones.w3c_n.draw_two_instead = true);
            },
        ),
        "Walking Sarcophagus" => s(&[ENGINES, "Max speed — This creature gets +1/+2."], |d, _| {
            engines(d);
            max_speed(d, |m| this_gets(m, 1, 2, Keywords::NONE));
        }),
        "Zahur, Glory's Past" => s(
            &[
                ENGINES,
                "Sacrifice another creature: Surveil 1. Activate only once each turn.",
                "Max speed — Whenever a nontoken creature you control dies, create a tapped 2/2 black Zombie creature token.",
            ],
            |d, t| {
                engines(d);
                let n = activated(d, "", false, vec![], vec![Effect::Surveil { n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].once_each_turn = true;
                let zombie = Effect::CreateTokensTapped { def: t.zombie, n: 1 };
                max_speed(d, |m| {
                    on(m, When::AnotherNontokenCreatureYouControlDies, vec![], vec![zombie]);
                    // ... and Zahur itself, unless it's a token copy.
                    on(m, When::Dies, vec![], vec![zombie]);
                    m.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cNSourceNontoken);
                });
            },
        ),
        _ => None,
    };
    out
}

#[rustfmt::skip]
pub const W3_C_N_SCRIPTED: &[&str] = &[
    "Aether Syphon", "Amonkhet Raceway", "Avishkar Raceway", "Burnout Bashtronaut", "Embalmed Ascendant",
    "Endrider Catalyzer", "Endrider Spikespitter", "Far Fortune, End Boss", "Gas Guzzler", "Gastal Raider",
    "Gastal Thrillseeker", "Glitch Ghost Surveyor", "Goblin Surveyor", "Hazoret, Godseeker", "Hour of Victory",
    "Howlsquad Heavy", "Kickoff Celebrations", "Leonin Surveyor", "Lightwheel Enhancements", "Loxodon Surveyor",
    "Mendicant Core, Guidelight", "Momentum Breaker", "Muraganda Raceway", "Mutant Surveyor", "Nesting Bot",
    "Outpace Oblivion", "Perilous Snare", "Point the Way", "Pride of the Road", "Racers' Scoreboard",
    "Risen Necroregent", "Samut, the Driving Force", "Slick Imitator", "Spikeshell Harrier", "Starting Column",
    "Streaking Oilgorger", "Swiftwing Assailant", "The Speed Demon", "Vnwxt, Verbose Host", "Walking Sarcophagus",
    "Zahur, Glory's Past",
];
