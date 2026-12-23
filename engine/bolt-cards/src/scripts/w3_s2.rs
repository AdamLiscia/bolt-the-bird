//! Cards push 3, Standard lane S2: card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G13Effect, LpOEffect, LpPEffect, LpPaEffect, LpPbEffect, LpPdEffect};

const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};

const PERMANENT: Filter = Filter {
    any_permanent: true,
    ..NOTHING
};

const NONLAND: Filter = Filter {
    nonland_permanents: true,
    ..NOTHING
};

fn opponent() -> Filter {
    Filter::PLAYER.controlled_by(Controller::Opponent)
}

fn pa(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// Prowess (CR 702.108), as wanted_b's.
fn prowess(d: &mut CardDef) {
    let pump = Effect::PumpSelf {
        power: 1,
        toughness: 1,
    };
    on(d, When::YouCastNoncreature, vec![], vec![pump]);
}

/// Prepare (game/prepare.rs), as week_wa's: a sorcery spell half, cast as a copy while prepared.
fn prepare(d: &mut CardDef, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

/// "Choose two —": one mode for each pair, in printed order (CR 700.2), as Incendiary Command's.
/// `part(m, at)` is mode `m` with its targets starting at slot `at`.
fn choose_two(n: usize, part: impl Fn(usize, u8) -> (Vec<Filter>, Vec<Effect>)) -> Vec<Ability> {
    let mut pairs = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            let (mut targets, mut effects) = part(a, 0);
            let (t2, e2) = part(b, targets.len() as u8);
            targets.extend(t2);
            effects.extend(e2);
            pairs.push(Ability::new(targets, effects));
        }
    }
    pairs
}

fn at_least(min: usize, targets: Vec<Filter>, effects: Vec<Effect>) -> Ability {
    let mut a = Ability::new(targets, effects);
    a.min_targets = Some(min);
    a
}

/// `n` `def` tokens for you.
fn make_token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// Recruit, as Patient Instructor's: the white Human Soldier.
fn recruit(t: &Tokens) -> Effect {
    Effect::GrowPd(bolt_core::GrowPdEffect::Recruit {
        def: t.grown("human_soldier_1_1_white"),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Wesley Crusher, Starfleet Cadet" => s(
            &[
                "When Wesley Crusher enters, choose two —",
                "• Counter target noncreature spell unless its controller pays {2}.",
                "• Return target creature with mana value 2 or less to its owner's hand.",
                "• Target creature can't be blocked this turn.",
                "• Target player draws two cards, then discards two cards.",
            ],
            |d, _| {
                let noncreature = Filter {
                    spell_creature: Some(false),
                    ..SPELL
                };
                let small = Filter {
                    max_mana_value: Some(2),
                    ..CREATURE
                };
                let pairs = choose_two(4, |m, at| match m {
                    0 => (vec![noncreature], vec![Effect::CounterUnlessPays(at, 2, 2)]),
                    1 => (vec![small], vec![Effect::Bounce(at)]),
                    2 => (
                        vec![CREATURE],
                        vec![Effect::Grant {
                            slot: at,
                            keywords: Keywords::UNBLOCKABLE,
                        }],
                    ),
                    _ => {
                        let who = Who::TargetPlayer(at);
                        (vec![Filter::PLAYER], vec![Effect::Draw { who, n: 2 }, Effect::Discard { who, n: 2 }])
                    }
                });
                on_modal(d, When::Enters, None, pairs);
            },
        ),
        "Ni'Var Science Academy" => s(
            &[
                "This land enters tapped unless you control two or more other lands.",
                "When this land enters untapped, choose one —",
                "• Target creature gains flying until end of turn.",
                "• Surveil 1.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let fly = Effect::Grant {
                    slot: 0,
                    keywords: Keywords::FLYING,
                };
                let modes = vec![
                    Ability::new(vec![CREATURE], vec![fly]),
                    Ability::new(vec![], vec![Effect::Surveil { n: 1 }]),
                ];
                on_modal(d, When::EntersUntapped, None, modes);
            },
        ),
        "De-evolve" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets -4/-0, can't block, and is a Salamander.",
                "Threshold — At the beginning of each upkeep, if there are seven or more cards in your graveyard, exile enchanted creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Salamander");
                attached(d, false, -4, 0, Keywords::CANT_BLOCK);
                let exile = Effect::LaneLpO(LpOEffect::ExileEnchanted);
                let upkeep = When::Upkeep { your_turn_only: false };
                conditional(d, upkeep, Condition::Threshold, vec![], vec![exile]);
            },
        ),
        "Jake Sisko, War Correspondent" => s(
            &["Landfall — Whenever a land you control enters, you gain 1 life. If this is the second time this ability has resolved this turn, investigate."],
            |d, t| {
                let effects = vec![
                    Effect::GainLife { who: Who::You, n: 1 },
                    Effect::StopUnlessNthResolutionThisTurn(2),
                    Effect::Investigate { def: t.clue, n: 1 },
                ];
                on(d, When::LandYouControlEnters, vec![], effects);
            },
        ),
        "D'Vana Tendi, Optimistic Ensign" => s(&["{T}: Untap another target permanent.", "{3}: Surveil 1."], |d, _| {
            let another = Filter {
                other: true,
                ..PERMANENT
            };
            activated(d, "", true, vec![another], vec![Effect::UntapTarget(0)]);
            activated(d, "{3}", false, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Spock, Always Your Friend" => s(
            &["When Spock enters, look at the top four cards of your library. You may reveal a noncreature, nonland card from among them and put it into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::NoncreatureNonland,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::LpGuBottomAnyOrder,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Type-2 Phaser" => s(
            &[
                "When this Equipment enters, tap target creature an opponent controls and put a stun counter on it.",
                "Equipped creature gets +3/+0.",
                "Equip {3}",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
                attached(d, false, 3, 0, Keywords::NONE);
                equip(d, "{3}");
            },
        ),
        "Command Decision" => s(
            &["Choose one —", "• Destroy target creature with power 4 or greater.", "• Draw a card."],
            |d, _| {
                let big = Filter {
                    creature_min_power: Some(4),
                    ..CREATURE
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![big], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![draw(1)]),
                    ],
                );
            },
        ),
        "Set Phasers to . . ." => s(
            &[
                "Choose one —",
                "• Stun — Tap target creature and put a stun counter on it.",
                "• Kill — This spell deals 3 damage to target attacking creature.",
            ],
            |d, _| {
                let attacker = Filter {
                    attacking: true,
                    ..CREATURE
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::TapAndStun(0)]),
                        Ability::new(vec![attacker], vec![damage(3, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        "Fugitive Listener" | "Rank Rat" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
            let discard = Effect::Discard {
                who: Who::EachOpponent,
                n: 1,
            };
            on(d, When::Enters, vec![], vec![discard]);
        }),
        "Tal Shiar Operative" => s(
            &[
                "Whenever this creature attacks, choose one —",
                "• Target creature you control gains deathtouch until end of turn.",
                "• Surveil 1.",
            ],
            |d, _| {
                let touch = Effect::Grant {
                    slot: 0,
                    keywords: Keywords::DEATHTOUCH,
                };
                let modes = vec![
                    Ability::new(vec![YOUR_CREATURE], vec![touch]),
                    Ability::new(vec![], vec![Effect::Surveil { n: 1 }]),
                ];
                on_modal(d, When::Attacks, None, modes);
            },
        ),
        "Perils of the Past" => s(
            &[
                "Choose one —",
                "• Use the Relic — Target creature gets +3/+2 until end of turn.",
                "• Destroy the Relic — Destroy target artifact.",
            ],
            |d, _| {
                let pump = Effect::Pump {
                    slot: 0,
                    power: 3,
                    toughness: 2,
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![pump]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Moopsy" => s(&["{2}: This creature gains reach until end of turn."], |d, _| {
            let reach = Effect::GrantSelf {
                keywords: Keywords::REACH,
            };
            activated(d, "{2}", false, vec![], vec![reach]);
        }),
        "Tea, Earl Grey, Hot" => s(
            &[
                "When this artifact enters, draw a card.",
                "{2}, {T}, Sacrifice this artifact: Choose one —",
                "• This artifact deals 2 damage to target opponent.",
                "• You gain 3 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                // The mode is chosen as it's activated (CR 700.2): one ability per mode, as Cankerbloom's.
                for (targets, effect) in [
                    (vec![opponent()], damage(2, Recipient::Target(0))),
                    (vec![], Effect::GainLife { who: Who::You, n: 3 }),
                ] {
                    let n = activated(d, "{2}", true, targets, vec![effect]);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        "Qo'noS" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {B} or {R}."], |d, _| {
            gain_land(d, Color::Black, Color::Red)
        }),
        "Diviner of Victory // Unwind History" => s(
            &[
                "This creature enters prepared.",
                "Whenever you scry or surveil, this creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                let small = Filter {
                    max_mana_value: Some(3),
                    ..OPP_CREATURE
                };
                let unwind = Ability::new(vec![small], vec![Effect::Bounce(0), Effect::Surveil { n: 1 }]);
                prepare(d, "Unwind History", "{1}{U}", unwind);
                d.prepare.enters_prepared = true;
                let pump = Effect::PumpSelf {
                    power: 1,
                    toughness: 1,
                };
                on(d, When::YouScryOrSurveil, vec![], vec![pump]);
            },
        ),
        "Mind Meanderer" => s(
            &[
                "This creature has vigilance as long as you control a Jace planeswalker.",
                "When this creature enters, it fights up to one target creature an opponent controls.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::VIGILANCE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::LpPbControlSubtype("Jace"));
                let ability = up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]);
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability,
                });
            },
        ),
        "Twisted Fates" => s(
            &["Destroy target nonland permanent. Put a +1/+1 counter on each creature target player controls."],
            |d, _| {
                let counters = Effect::CountersAll {
                    who: Who::TargetPlayer(1),
                    n: 1,
                };
                spell(d, vec![NONLAND, Filter::PLAYER], vec![Effect::Destroy(0), counters]);
            },
        ),
        "Ruric Thar, Biomagus" => s(
            &[
                "Prowess, prowess",
                "Whenever Ruric Thar becomes the target of a spell or ability an opponent controls, draw a card.",
            ],
            |d, _| {
                prowess(d);
                prowess(d);
                on(d, When::LpWBecomesTargetOfOpponent, vec![], vec![draw(1)]);
            },
        ),
        "Yoshimaru, Scrappy Stray" => s(
            &[
                "When Yoshimaru enters, another target creature you control fights up to one target creature an opponent controls.",
                "{6}: Put a +1/+1 counter on target nonlegendary creature.",
            ],
            |d, _| {
                let another = Filter {
                    other: true,
                    ..YOUR_CREATURE
                };
                let ability = at_least(1, vec![another, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability,
                });
                let plain = Filter {
                    nonlegendary: true,
                    ..CREATURE
                };
                activated(d, "{6}", false, vec![plain], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Cryotheory Adept" => s(
            &[
                "Prowess",
                "{3}{U}, Exile this card from your graveyard: Tap target creature and put a stun counter on it. Activate only as a sorcery.",
            ],
            |d, _| {
                prowess(d);
                renew(d, "{3}{U}", vec![CREATURE], vec![Effect::TapAndStun(0)]);
            },
        ),
        "Blazing Crescendo" => s(
            &[
                "Target creature gets +3/+1 until end of turn.",
                "Exile the top card of your library. Until the end of your next turn, you may play that card.",
            ],
            |d, _| {
                let pump = Effect::Pump {
                    slot: 0,
                    power: 3,
                    toughness: 1,
                };
                let exile = LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None };
                spell(d, vec![CREATURE], vec![pump, Effect::LaneLpPb(exile)]);
            },
        ),
        "Tethermage's Advantage" => s(
            &["Target creature gets +2/+2 and gains reach until end of turn. Untap it."],
            |d, _| {
                let effects = vec![
                    Effect::Pump {
                        slot: 0,
                        power: 2,
                        toughness: 2,
                    },
                    Effect::Grant {
                        slot: 0,
                        keywords: Keywords::REACH,
                    },
                    Effect::UntapTarget(0),
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Medic's Kitesail" => s(
            &[
                "Equipped creature gets +1/+0 and has flying and \"Whenever this creature attacks, you gain 1 life.\"",
                "Equip {2}",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs4.creature_has_triggers = true;
                attached(d, false, 1, 0, Keywords::FLYING);
                on(d, When::EquippedAttacks, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                equip(d, "{2}");
            },
        ),
        "Bejeweled Warg" => s(
            &[
                "Whenever this creature deals combat damage to a player, choose one —",
                "• Put a +1/+1 counter on target Wolf you control.",
                "• Create a Treasure token.",
            ],
            |d, t| {
                let wolf = Filter {
                    subtype: Some("Wolf"),
                    controller: Controller::You,
                    ..PERMANENT
                };
                let treasure = Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 1,
                };
                let modes = vec![
                    Ability::new(vec![wolf], vec![Effect::Counters { slot: 0, n: 1 }]),
                    Ability::new(vec![], vec![treasure]),
                ];
                on_modal(d, When::DealsCombatDamageToPlayer, None, modes);
            },
        ),
        "Desolation Prowler" => s(
            &["Pay 2 life: This creature gets +2/+2 until end of turn. Activate only once each turn."],
            |d, _| {
                let pump = Effect::PumpSelf {
                    power: 2,
                    toughness: 2,
                };
                let n = activated(d, "", false, vec![], vec![pump]);
                d.activated[n].life = 2;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Nasty Little Rabbit" => s(
            &["Ferocious — At the beginning of combat on your turn, if you control a creature with power 4 or greater, put a +1/+1 counter on this creature."],
            |d, _| {
                let four = Condition::ControlPowerAtLeast(4);
                conditional(d, When::BeginCombatYourTurn, four, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Dwarven Shortsword" => s(
            &[
                "When this Equipment enters, create a 2/2 red Dwarf creature token, then attach this Equipment to it.",
                "Equipped creature gets +1/+2.",
                "Equip {2}",
            ],
            |d, t| {
                let dwarf = Effect::CreateToken {
                    who: Who::You,
                    def: t.dwarf_red,
                    n: 1,
                };
                on(d, When::Enters, vec![], vec![dwarf, Effect::AttachToCreated]);
                attached(d, false, 1, 2, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        "Gollum, Silent Slinker // Meager Meal" => s(
            &["Omen: Put a +1/+1 counter on up to one target creature. Target player gains 2 life."],
            |d, _| {
                // The optional target comes last, so it can be left out.
                let gain = Effect::GainLife {
                    who: Who::TargetPlayer(0),
                    n: 2,
                };
                let effects = vec![Effect::Counters { slot: 1, n: 1 }, gain];
                omen(d, at_least(1, vec![Filter::PLAYER, CREATURE], effects));
                d.adventure = true;
            },
        ),
        "Well-Worn Spatula" => s(
            &["When this Equipment enters, you gain 2 life.", "Equipped creature gets +1/+1.", "Equip {1}"],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                attached(d, false, 1, 1, Keywords::NONE);
                equip(d, "{1}");
            },
        ),
        "Captain America's Shield" => s(
            &[
                "Equipped creature gets +0/+8 and has vigilance.",
                "Whenever equipped creature attacks, tap target creature defending player controls.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 0, 8, Keywords::VIGILANCE);
                let theirs = Filter {
                    lppa_about_controls: true,
                    ..CREATURE
                };
                on(d, When::EquippedAttacks, vec![theirs], vec![Effect::Tap(0)]);
                equip(d, "{2}");
            },
        ),
        "Madame Masque" => s(
            &[
                "When Madame Masque enters, she connives.",
                "Whenever you draw your second card each turn, create a 2/1 black Villain creature token with menace.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::ConniveSelf]);
                let villain = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("villain_2_1_black_menace"),
                    n: 1,
                };
                on(d, When::YouDrawSecond, vec![], vec![villain]);
            },
        ),
        "Death to Our Enemies" => s(
            &[
                "Whenever you cast a noncreature spell, create a tapped Treasure token and put a plan counter on this enchantment.",
                "When the fourth plan counter is put on this enchantment, sacrifice it. When you do, it deals 7 damage divided as you choose among one or two targets.",
            ],
            |d, t| {
                let treasure = pa(LpPaEffect::TokenTapped(t.treasure));
                on(d, When::YouCastNoncreature, vec![], vec![treasure, Effect::KindCounterSelf(1)]);
                on(d, When::KindCountersReachOnThis(4), vec![], vec![Effect::SacrificeSource, Effect::Reflexive(2)]);
                let mut seven = at_least(1, vec![Filter::ANY; 2], vec![Effect::DividedDamage]);
                seven.divide = 7;
                d.triggers.push(Trigger {
                    when: When::Never,
                    ability: seven,
                });
            },
        ),
        "Hulkling, Burgeoning Bruiser" => s(
            &["Whenever another creature you control enters, if it has greater power or toughness than Hulkling, put a +1/+1 counter on Hulkling."],
            |d, _| {
                let that = Filter {
                    triggering: true,
                    ..CREATURE
                };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
            },
        ),
        "Tigra, Feline Fury" => s(&["Whenever you gain life, put a +1/+1 counter on Tigra."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Thor Odinson" => s(&["Flying, vigilance, prowess, prowess"], |d, _| {
            d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
            prowess(d);
            prowess(d);
        }),
        // Exalted (CR 702.83), as pg_d1's.
        "Agents of S.H.I.E.L.D." => s(
            &["Whenever a creature you control attacks alone, that creature gets +1/+1 until end of turn."],
            |d, _| on(d, When::YouAttack, vec![], vec![Effect::Exalted]),
        ),
        "Atlantean Cavalry" => s(
            &["Whenever you draw your second card each turn, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Restorative Technique" => s(
            &["Target player gains 2 life, then searches their library for a basic land card, puts it onto the battlefield tapped, then shuffles. Put a +1/+1 counter on up to one target creature."],
            |d, _| {
                let effects = vec![
                    Effect::GainLife {
                        who: Who::TargetPlayer(0),
                        n: 2,
                    },
                    Effect::SlotPlayerSearches {
                        slot: 0,
                        what: SearchFor::BasicLand,
                        to: SearchTo::Battlefield { tapped: true },
                    },
                    Effect::Counters { slot: 1, n: 1 },
                ];
                d.spell = Some(at_least(1, vec![Filter::PLAYER, CREATURE], effects));
            },
        ),
        "H.E.R.B.I.E. Scout Unit" => s(
            &["When this creature enters, draw a card, then you may put a land card from your hand onto the battlefield tapped."],
            |d, _| on(d, When::Enters, vec![], vec![draw(1), Effect::MayPutLandFromHandTapped]),
        ),
        "The Dawning Archaic" => s(
            &[
                "This spell costs {1} less to cast for each instant and sorcery card in your graveyard.",
                "Whenever The Dawning Archaic attacks, you may cast target instant or sorcery card from your graveyard without paying its mana cost. If that spell would be put into your graveyard, exile it instead.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerInstantSorceryInGraveyard);
                let card = Filter {
                    instant_or_sorcery: true,
                    ..graveyard_cards(false, Controller::You)
                };
                let cast = Effect::LaneLpP(LpPEffect::MayCastSlotFreeExiledAfter(0));
                on(d, When::Attacks, vec![card], vec![cast]);
            },
        ),
        "Germination Practicum" => s(&["Put two +1/+1 counters on each creature you control.", "Paradigm"], |d, _| {
            spell(d, vec![], vec![Effect::CountersAll { who: Who::You, n: 2 }]);
            d.paradigm = true;
        }),
        "Daydream" => s(
            &[
                "Exile target creature you control, then return that card to the battlefield under its owner's control with a +1/+1 counter on it.",
                "Flashback {2}{W}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::LaneLpPd(LpPdEffect::BlinkToOwnerWithCounter(0))]);
                d.flashback = ManaCost::parse("{2}{W}");
            },
        ),
        "Spiritcall Enthusiast // Scrollboost" => s(
            &["Whenever one or more tokens you control enter, this creature becomes prepared."],
            |d, _| {
                let pump = |slot| Effect::Pump {
                    slot,
                    power: 2,
                    toughness: 2,
                };
                let boost = at_least(1, vec![CREATURE; 2], vec![pump(0), pump(1)]);
                prepare(d, "Scrollboost", "{1}{W}", boost);
                on(d, When::OneOrMoreTokensYouControlEnter, vec![], vec![pa(LpPaEffect::BecomePrepared)]);
            },
        ),
        "Proctor's Gaze" => s(
            &["Return up to one target nonland permanent to its owner's hand. Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                d.spell = Some(up_to(vec![NONLAND], vec![Effect::Bounce(0), land]));
            },
        ),
        "Interjection" => s(
            &["Target creature gets +2/+2 and gains first strike until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::Pump {
                        slot: 0,
                        power: 2,
                        toughness: 2,
                    },
                    Effect::Grant {
                        slot: 0,
                        keywords: Keywords::FIRST_STRIKE,
                    },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Adventurous Eater // Have a Bite" => s(&["This creature enters prepared."], |d, _| {
            let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
            prepare(d, "Have a Bite", "{B}", Ability::new(vec![CREATURE], effects));
            d.prepare.enters_prepared = true;
        }),
        "Sneering Shadewriter" => s(
            &["When this creature enters, each opponent loses 2 life and you gain 2 life."],
            |d, _| {
                let lose = Effect::LoseLife {
                    who: Who::EachOpponent,
                    n: 2,
                };
                on(d, When::Enters, vec![], vec![lose, Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Glorious Decay" => s(
            &[
                "Choose one —",
                "• Destroy target artifact.",
                "• Glorious Decay deals 4 damage to target creature with flying.",
                "• Exile target card from a graveyard. Draw a card.",
            ],
            |d, _| {
                let flier = Filter {
                    creature_needs_flying: true,
                    ..CREATURE
                };
                let card = graveyard_cards(false, Controller::Any);
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![flier], vec![damage(4, Recipient::Target(0))]),
                        Ability::new(vec![card], vec![Effect::Exile(0), draw(1)]),
                    ],
                );
            },
        ),
        "Pursue the Past" => s(
            &["You gain 2 life. You may discard a card. If you do, draw two cards.", "Flashback {2}{R}{W}"],
            |d, _| {
                spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::MayDiscardToDrawN(2)]);
                d.flashback = ManaCost::parse("{2}{R}{W}");
            },
        ),
        "Agent Bishop, Man in Black" => s(
            &["At the beginning of combat on your turn, put a +1/+1 counter on each of up to two target creatures."],
            |d, _| {
                let counters = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                d.triggers.push(Trigger {
                    when: When::BeginCombatYourTurn,
                    ability: up_to(vec![CREATURE; 2], counters),
                });
            },
        ),
        "Metalhead" => s(
            &[
                "When Metalhead enters, return up to one other target artifact or creature to its owner's hand.",
                "{R}, Sacrifice another artifact: Put a +1/+1 counter on Metalhead. He gains menace and haste until end of turn.",
            ],
            |d, _| {
                let other = Filter {
                    creatures: true,
                    artifacts: true,
                    other: true,
                    ..NOTHING
                };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![other], vec![Effect::Bounce(0)]),
                });
                let grant = Effect::GrantSelf {
                    keywords: Keywords::MENACE.with(Keywords::HASTE),
                };
                let n = activated(d, "{R}", false, vec![], vec![Effect::CountersSelf { n: 1 }, grant]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Grounded for Life" => s(
            &["This spell costs {3} less to cast if it targets a tapped creature.", "Destroy target creature."],
            |d, _| {
                d.reduction = Some(Reduction::IfTargetsTapped(3));
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
            },
        ),
        "Donatello, Turtle Techie" => s(
            &["When Donatello enters, if you control an artifact, draw a card."],
            |d, _| on_if(d, Condition::ControlArtifactsAtLeast(1), vec![], vec![draw(1)]),
        ),
        "Bot Bashing Time" => s(
            &["Bot Bashing Time deals 6 damage to target creature. If that creature would die this turn, exile it instead."],
            |d, _| {
                let effects = vec![damage(6, Recipient::Target(0)), Effect::ExileIfDiesThisTurn(0)];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Rock Soldiers" => s(
            &["When this creature enters, destroy up to one target noncreature artifact."],
            |d, _| {
                let artifact = Filter {
                    noncreature: true,
                    ..ARTIFACT
                };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![artifact], vec![Effect::Destroy(0)]),
                });
            },
        ),
        // It's an artifact itself, so "another artifact" is two in all.
        "Mouser Mark III" => s(&["This creature can't attack unless you control another artifact."], |d, _| {
            d.attacks_only_with_artifacts = 2;
        }),
        "Champions of the Shoal" => s(
            &[
                "As an additional cost to cast this spell, behold a Merfolk and exile it.",
                "Whenever this creature enters or becomes tapped, tap up to one target creature and put a stun counter on it.",
                "When this creature leaves the battlefield, return the exiled card to its owner's hand.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaBeholdAndExile("Merfolk"));
                for when in [When::Enters, When::BecomesTapped] {
                    let ability = up_to(vec![CREATURE], vec![Effect::TapAndStun(0)]);
                    d.triggers.push(Trigger { when, ability });
                }
                on(d, When::LeavesBattlefield, vec![], vec![pa(LpPaEffect::ReturnBeheldCardToHand)]);
            },
        ),
        "Brigid's Command" => s(
            &[
                "Choose two —",
                "• Create a token that's a copy of target Kithkin you control.",
                "• Target player creates a 1/1 green and white Kithkin creature token.",
                "• Target creature you control gets +3/+3 until end of turn.",
                "• Target creature you control fights target creature an opponent controls.",
            ],
            |d, t| {
                let kithkin = Filter {
                    subtype: Some("Kithkin"),
                    controller: Controller::You,
                    ..PERMANENT
                };
                // Any creature you control, but not the same filter as the pump's: two "target"
                // words may name one creature (CR 115.3), and equal filters count as one word.
                let fighter = Filter {
                    creature_min_power: Some(-1000),
                    ..YOUR_CREATURE
                };
                let def = t.kithkin;
                let pairs = choose_two(4, |m, at| match m {
                    0 => (
                        vec![kithkin],
                        vec![Effect::CopyToken {
                            slot: Some(at),
                            haste_and_sacrifice: false,
                            extra_subtype: None,
                        }],
                    ),
                    1 => {
                        let who = Who::TargetPlayer(at);
                        (vec![Filter::PLAYER], vec![Effect::CreateToken { who, def, n: 1 }])
                    }
                    2 => (
                        vec![YOUR_CREATURE],
                        vec![Effect::Pump {
                            slot: at,
                            power: 3,
                            toughness: 3,
                        }],
                    ),
                    _ => (vec![fighter, OPP_CREATURE], vec![Effect::FightBetween { a: at, b: at + 1 }]),
                });
                modes(d, pairs);
            },
        ),
        "Sygg's Command" => s(
            &[
                "Choose two —",
                "• Create a token that's a copy of target Merfolk you control.",
                "• Creatures target player controls gain lifelink until end of turn.",
                "• Target player draws a card.",
                "• Tap target creature. Put a stun counter on it.",
            ],
            |d, _| {
                let merfolk = Filter {
                    subtype: Some("Merfolk"),
                    controller: Controller::You,
                    ..PERMANENT
                };
                let pairs = choose_two(4, |m, at| match m {
                    0 => (
                        vec![merfolk],
                        vec![Effect::CopyToken {
                            slot: Some(at),
                            haste_and_sacrifice: false,
                            extra_subtype: None,
                        }],
                    ),
                    1 => (
                        vec![Filter::PLAYER],
                        vec![Effect::GrantAll {
                            who: Who::TargetPlayer(at),
                            keywords: Keywords::LIFELINK,
                        }],
                    ),
                    2 => {
                        let who = Who::TargetPlayer(at);
                        (vec![Filter::PLAYER], vec![Effect::Draw { who, n: 1 }])
                    }
                    _ => (vec![CREATURE], vec![Effect::TapAndStun(at)]),
                });
                modes(d, pairs);
            },
        ),
        "Pestered Wellguard" => s(
            &["Whenever this creature becomes tapped, create a 1/1 blue and black Faerie creature token with flying."],
            |d, t| {
                let faerie = Effect::CreateToken {
                    who: Who::You,
                    def: t.faerie_ub,
                    n: 1,
                };
                on(d, When::BecomesTapped, vec![], vec![faerie]);
            },
        ),
        // ---- Token sweep Y3 ----
        "Way of the Healer" => s(
            &[
                "When Way of the Healer enters, empower Jace 5.",
                "Planeswalkers you control have \"[−2]: Create a 2/2 colorless Wizard Soldier creature token named Cadet. Surveil 1.\"",
            ],
            |d, t| {
                let def = t.grown("jace_empower");
                let empower = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n: 5, def }));
                on(d, When::Enters, vec![], vec![empower]);
                let effects = vec![make_token(t.grown("cadet"), 1), Effect::Surveil { n: 1 }];
                d.your_planeswalkers_have_loyalty = vec![(-2, Ability::new(vec![], effects))];
            },
        ),
        "Konstrari Improviser // Soul Tether" => s(&["This creature enters prepared."], |d, t| {
            let wood = make_token(t.grown("heartwood"), 1);
            prepare(d, "Soul Tether", "{2}{R/G}", Ability::new(vec![], vec![wood]));
            d.prepare.enters_prepared = true;
        }),
        "The Mountain-king's Return" => s(
            &[
                "I — Recruit.",
                "II — Return target creature card with mana value 3 or less from your graveyard to the battlefield.",
                "III — Put a +1/+1 counter on up to one target creature.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![recruit(t)]));
                let small = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                chapter(d, 2, Ability::new(vec![small], vec![Effect::Reanimate(0)]));
                chapter(d, 3, up_to(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]));
            },
        ),
        "Okoye, Dora Milaje Leader" => s(
            &[
                "When Okoye enters, create two 1/1 white Soldier creature tokens.",
                "Attacking creature tokens you control have first strike.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make_token(t.grown("soldier_1_1_white"), 2)]);
                static_on(d, Scope::YourAttackingTokens, false, Keywords::FIRST_STRIKE);
            },
        ),
        "S.H.I.E.L.D. Deployment Drone" => s(
            &["When this creature enters, create a 1/1 white Soldier creature token."],
            |d, t| on(d, When::Enters, vec![], vec![make_token(t.grown("soldier_1_1_white"), 1)]),
        ),
        "Ravenous Robots" => s(
            &[
                "Whenever you cast an artifact spell, create a 1/1 colorless Robot artifact creature token.",
                "{R}, {T}: Creature tokens you control gain haste until end of turn.",
            ],
            |d, t| {
                on(d, When::YouCastArtifact, vec![], vec![make_token(t.grown("robot_1_1_artifact"), 1)]);
                let haste = Effect::GrowPc(bolt_core::GrowPcEffect::GrantCreatureTokensEot(Keywords::HASTE));
                activated(d, "{R}", true, vec![], vec![haste]);
            },
        ),
        // The trigger's amount is the +1/+1 counters the creature had as it left (as The Ozolith's).
        "Strife Scholar // Awaken the Ages" => s(&["Ward—Pay 2 life.", "This creature enters prepared."], |d, t| {
d.ward_life = Some(2);
let spirits = make_token(t.grown("spirit_2_2_red_white"), 2);
prepare(d, "Awaken the Ages", "{5}{R}", Ability::new(vec![], vec![spirits]));
d.prepare.enters_prepared = true;
}),
        "Mole Man, Moloid Master" => s(
&["You may play lands from your graveyard.", "Landfall — Whenever a land you control enters, create a 1/1 green Minion creature token named Moloid with \"Whenever this token attacks, you may mill a card.\""],
|d, t| {
d.lands_from_graveyard = true;
on(d, When::LandYouControlEnters, vec![], vec![make_token(t.grown("moloid"), 1)]);
},
),
        "Falcon, Winged Wonder" => s(
&["Avian Telepathy — When Falcon enters, create Redwing, a legendary 1/1 blue Bird Scout creature token with flying and \"Whenever Redwing attacks, surveil 1.\""],
|d, t| on(d, When::Enters, vec![], vec![make_token(t.grown("redwing"), 1)]),
),
        _ => None,
    }
}

/// The cards scripted here.
pub const W3_S2_SCRIPTED: &[&str] = &[
    "Wesley Crusher, Starfleet Cadet",
    "Ni'Var Science Academy",
    "De-evolve",
    "Jake Sisko, War Correspondent",
    "D'Vana Tendi, Optimistic Ensign",
    "Spock, Always Your Friend",
    "Type-2 Phaser",
    "Command Decision",
    "Set Phasers to . . .",
    "Fugitive Listener",
    "Rank Rat",
    "Tal Shiar Operative",
    "Perils of the Past",
    "Moopsy",
    "Tea, Earl Grey, Hot",
    "Qo'noS",
    "Diviner of Victory // Unwind History",
    "Mind Meanderer",
    "Twisted Fates",
    "Ruric Thar, Biomagus",
    "Yoshimaru, Scrappy Stray",
    "Cryotheory Adept",
    "Blazing Crescendo",
    "Tethermage's Advantage",
    "Medic's Kitesail",
    "Bejeweled Warg",
    "Desolation Prowler",
    "Nasty Little Rabbit",
    "Dwarven Shortsword",
    "Gollum, Silent Slinker // Meager Meal",
    "Well-Worn Spatula",
    "Captain America's Shield",
    "Madame Masque",
    "Death to Our Enemies",
    "Hulkling, Burgeoning Bruiser",
    "Tigra, Feline Fury",
    "Thor Odinson",
    "Agents of S.H.I.E.L.D.",
    "Atlantean Cavalry",
    "Restorative Technique",
    "H.E.R.B.I.E. Scout Unit",
    "The Dawning Archaic",
    "Germination Practicum",
    "Daydream",
    "Spiritcall Enthusiast // Scrollboost",
    "Proctor's Gaze",
    "Interjection",
    "Adventurous Eater // Have a Bite",
    "Sneering Shadewriter",
    "Glorious Decay",
    "Pursue the Past",
    "Agent Bishop, Man in Black",
    "Metalhead",
    "Grounded for Life",
    "Donatello, Turtle Techie",
    "Bot Bashing Time",
    "Rock Soldiers",
    "Mouser Mark III",
    "Champions of the Shoal",
    "Brigid's Command",
    "Sygg's Command",
    "Pestered Wellguard",
    "Way of the Healer",
    "Konstrari Improviser // Soul Tether",
    "The Mountain-king's Return",
    "Okoye, Dora Milaje Leader",
    "S.H.I.E.L.D. Deployment Drone",
    "Ravenous Robots",
    "Strife Scholar // Awaken the Ages",
    "Mole Man, Moloid Master",
    "Falcon, Winged Wonder",
];
