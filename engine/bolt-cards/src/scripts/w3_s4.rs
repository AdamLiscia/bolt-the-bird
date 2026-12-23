//! Cards push 3, Standard lane S4: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s4.rs.
#![allow(unused_imports)]

use super::*;

use bolt_core::{G13Effect, G9Effect, LpPaEffect, LpPbEffect};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// Station (CR 702.184), as the Spacecraft in trc_ta.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn empower_jace(n: u8, t: &Tokens) -> Effect {
    let def = t.grown("jace_empower");
    Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n, def }))
}

/// "This creature enters prepared." (game/prepare.rs), with its spell half.
fn prepared(d: &mut CardDef, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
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
        // Modes as Henrika Domnathi's.
        "Kobayashi Maru Scenario" => s(
            &[
                "At the beginning of your upkeep, choose one that hasn't been chosen —",
                "• Hail — Return up to one target creature an opponent controls with mana value 3 or less to its owner's hand.",
                "• Sensors — Draw two cards.",
                "• Transport — Create two 1/1 red Officer creature tokens.",
                "• Abandon Ship — You lose the game.",
            ],
            |d, t| {
                let small = Filter { max_mana_value: Some(3), ..OPP_CREATURE };
                let modes = vec![
                    up_to(vec![small], vec![Effect::Bounce(0)]),
                    Ability::new(vec![], vec![draw(2)]),
                    Ability::new(vec![], vec![token(t.grown("officer_1_1_red"), 2)]),
                    Ability::new(vec![], vec![Effect::LaneLpPd(bolt_core::LpPdEffect::YouLoseTheGame)]),
                ];
                on_modal(d, When::Upkeep { your_turn_only: true }, None, modes);
                d.modes_once_ever = true;
            },
        ),
        "Collation Trimatrix" => s(
            &["Tap three untapped artifact creatures you control: You draw a card and lose 1 life."],
            |d, _| {
                let artifact_creature = Filter { artifact_cards: true, ..YOUR_CREATURE };
                let n = activated(d, "", false, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
                d.activated[n].tap_named_permanent = Some(artifact_creature);
                d.activated[n].tap_named_count = 3;
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        // The copy has haste of its own.
        "Tasha Yar, Out of Time" => s(
            &[
                "When Tasha Yar dies, exile the top card of your library. Until the end of your next turn, you may play that card.",
                "{2}{R}, Exile this card from your graveyard: Create a token that's a copy of this card. Sacrifice it at the beginning of the next end step. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Dies, vec![], vec![Effect::ExileTopChooseOneToPlay { n: 1, this_turn: false }]);
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: true, extra_subtype: None };
                renew(d, "{2}{R}", vec![], vec![copy]);
            },
        ),
        "Genesis Device" => s(
            &[
                "When Genesis Device enters, search your library for a basic land card or Planet card, put it onto the battlefield tapped, then shuffle.",
                "{3}{G}{G}, {T}, Sacrifice Genesis Device: Sacrifice any number of lands you control, then search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::LpPaBasicLandOr("Planet"), SearchTo::Battlefield { tapped: true })]);
                let n = activated(d, "{3}{G}{G}", true, vec![], vec![Effect::Scapeshift]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Year of Hell" => s(
            &["I, II, III — Each player draws a card. This Saga deals 2 damage to each player."],
            |d, _| {
                let draws = [Who::ActivePlayer, Who::NonActivePlayers].map(|who| Effect::Draw { who, n: 1 });
                for n in 1..=3 {
                    let mut effects = draws.to_vec();
                    effects.push(damage(2, Recipient::EachPlayer));
                    chapter(d, n, Ability::new(vec![], effects));
                }
            },
        ),
        "Quark's Bar" => s(
            &[
                "This land enters tapped unless you control two or more other lands.",
                "When this land enters untapped, choose one —",
                "• This land deals 1 damage to each opponent.",
                "• Surveil 1.",
                "{T}: Add {R}.",
            ],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let modes = vec![
                    Ability::new(vec![], vec![damage(1, Recipient::EachOpponent)]),
                    Ability::new(vec![], vec![Effect::Surveil { n: 1 }]),
                ];
                on_modal(d, When::EntersUntapped, None, modes);
            },
        ),
        "U.S.S. Excelsior, Cutting Edge" => s(
            &["When U.S.S. Excelsior enters, destroy target tapped creature an opponent controls.", "Station", "8+ | Flying"],
            |d, _| {
                on(d, When::Enters, vec![Filter { tapped_only: true, ..OPP_CREATURE }], vec![Effect::Destroy(0)]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING); // matters only as a creature
            },
        ),
        "Highly Illogical" => s(
            &["Kicker {1}{U}", "Counter target spell with mana value 2 or less. If this spell was kicked, instead counter target spell."],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{U}");
                spell(d, vec![Filter { max_mana_value: Some(2), ..SPELL }], vec![Effect::Counter(0)]);
                d.kicked_spell = Some(Ability::new(vec![SPELL], vec![Effect::Counter(0)]));
            },
        ),
        "Hive Mind Coprocessor" => s(
            &["Artifact creatures you control have \"Whenever this creature deals combat damage to a player, you may pay 1 life. If you do, draw a card.\""],
            |d, _| on(d, When::YourArtifactCreatureDealsCombatDamageToPlayer, vec![], vec![Effect::MayPayLife(1), draw(1)]),
        ),
        "Neelix, Moral Support" => s(
            &["When Neelix enters, create a Food token.", "Whenever you gain life, put a +1/+1 counter on Neelix."],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.food, 1)]);
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Hemmer, Fixing What Is Broken" => s(
            &["During your turn, Spacecraft you control have hexproof.", "Whenever Hemmer becomes tapped, draw a card, then discard a card."],
            |d, _| {
                static_on(d, Scope::OtherYourSubtypePermanents("Spacecraft"), true, Keywords::HEXPROOF);
                on(d, When::BecomesTapped, vec![], vec![draw(1), discard(1)]);
            },
        ),
        "Vash, Freelance Archaeologist" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "Whenever a card leaves your graveyard, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                on(d, When::CardsLeaveYourGraveyard, vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]);
            },
        ),
        "Emergency Medical Hologram" => s(
            &["When this creature enters, put a +1/+1 counter on target creature. You gain 1 life."],
            |d, _| on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }]),
        ),
        "Shuttle Ace" => s(
            &["During your turn, this creature has flying.", "Whenever this creature becomes tapped, you gain 2 life."],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FLYING);
                on(d, When::BecomesTapped, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Suurok-Class Science Vessel" => s(
            &["When this Spacecraft enters, draw a card.", "Station", "5+ | Flying"],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                station(d, 5);
                d.keywords = d.keywords.with(Keywords::FLYING); // matters only as a creature
            },
        ),
        "He's Dead, Jim" => s(&["Destroy target creature. Surveil 1."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::Surveil { n: 1 }]);
        }),
        "Planetary Patrol" => s(
            &["Landfall — Whenever a land you control enters, this creature gets +1/+1 until end of turn."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]),
        ),
        "Warp Core" => s(
            &[
                "When this artifact enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "{1}, {T}: Put two charge counters on target Spacecraft. Activate only as a sorcery.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                let craft = Filter { subtype: Some("Spacecraft"), ..PERMANENT };
                let charge = Effect::LaneLpPb(LpPbEffect::G9(G9Effect::KindCountersOn(0, 2)));
                let n = activated(d, "{1}", true, vec![craft], vec![charge]);
                d.activated[n].sorcery = true;
            },
        ),
        "Unexplored Territory" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                colorless(d);
                let n = activated(d, "{1}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Vraska's Final Mercy" => s(
            &["Choose one —", "• You lose 2 life. Destroy target creature or planeswalker.", "• You lose 2 life. Empower Jace 6."],
            |d, t| {
                let lose = Effect::LoseLife { who: Who::You, n: 2 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![lose, Effect::Destroy(0)]),
                        Ability::new(vec![], vec![lose, empower_jace(6, t)]),
                    ],
                );
            },
        ),
        "Your Fate Ends Here" => s(&["Destroy target creature or planeswalker with mana value 3 or greater. Surveil 1."], |d, _| {
            let big = Filter { min_mana_value: Some(3), ..CREATURE_OR_PLANESWALKER };
            spell(d, vec![big], vec![Effect::Destroy(0), Effect::Surveil { n: 1 }]);
        }),
        "Bloombrute" => s(
            &[
                "Whenever you gain life, draw a card. This ability triggers only once each turn.",
                "{4}{G}{W}: Target creature gains trample and lifelink until end of turn.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]);
                let keywords = Keywords::TRAMPLE.with(Keywords::LIFELINK);
                activated(d, "{4}{G}{W}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords }]);
            },
        ),
        "Primal Witchstalker" => s(
            &["When this creature enters, mill four cards. When you do, return target land card from your graveyard to the battlefield tapped."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 4 }, Effect::Reflexive(1)]);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Never, vec![land], vec![Effect::ReturnTapped(0)]);
            },
        ),
        "Yoshimaru, Beloved Companion" => s(
            &[
                "If one or more +1/+1 counters would be put on a creature you control, that many plus one +1/+1 counters are put on it instead.",
                "{6}: Put a +1/+1 counter on target legendary creature.",
            ],
            |d, _| {
                d.counters_plus_one = true;
                activated(d, "{6}", false, vec![Filter { legendary_only: true, ..CREATURE }], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Massacre Girl, Most Wanted" => s(
            &[
                "Whenever another creature or planeswalker you control dies, Massacre Girl deals 1 damage to target opponent and you gain 1 life.",
                "Whenever an opponent is dealt noncombat damage, put a +1/+1 counter on Massacre Girl.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                for when in [When::AnotherCreatureYouControlDies, When::PlaneswalkerYouControlDies] {
                    on(d, when, vec![opponent], vec![damage(1, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 1 }]);
                }
                on(d, When::OpponentDealtNoncombatDamage, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // Gallia has haste herself, so "each other" is every one of them.
        "Gallia, the Merrymaker" => s(
            &[
                "Each other creature you control with a +1/+1 counter on it has haste.",
                "{1}{R}, {T}: Put a +1/+1 counter on target creature that entered this turn.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::HASTE);
                let new = Filter { entered_this_turn: true, ..CREATURE };
                activated(d, "{1}{R}", true, vec![new], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Way of the Pyromancer" => s(
            &["When Way of the Pyromancer enters, empower Jace 2.", "Planeswalkers you control have \"[+1]: Add {R}.\""],
            |d, t| {
                on(d, When::Enters, vec![], vec![empower_jace(2, t)]);
                d.your_planeswalkers_have_loyalty = vec![(1, Ability::new(vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }]))];
            },
        ),
        "Unsummon" => s(&["Return target creature to its owner's hand."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Bounce(0)]);
        }),
        "Eardrum Rattler" => s(
            &["{1}, {T}: Another target creature you control with power 2 or less can't be blocked this turn."],
            |d, _| {
                let small = Filter { creature_max_power: Some(2), other: true, ..YOUR_CREATURE };
                activated(d, "{1}", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Wrecking Gecko" => s(&["Ward {2}", "{6}{G}{G}: This creature gets +4/+4 and gains trample until end of turn."], |d, _| {
            d.ward = ManaCost::parse("{2}");
            let grow = vec![Effect::PumpSelf { power: 4, toughness: 4 }, Effect::GrantSelf { keywords: Keywords::TRAMPLE }];
            activated(d, "{6}{G}{G}", false, vec![], grow);
        }),
        "Room of Refuge" => s(
            &[
                "This land enters tapped. As it enters, choose a color.",
                "{T}: Add one mana of the chosen color.",
                "{5}, {T}, Sacrifice this land: Put two +1/+1 counters on target creature. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_of_chosen_color = true;
                let n = activated(d, "{5}", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Bofur, Reliable Guardian // Concerted Care" => s(
            &["Omen: Target artifact or creature you control gains hexproof and indestructible until end of turn."],
            |d, _| {
                let yours = Filter { artifacts: true, ..YOUR_CREATURE };
                let keywords = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                omen(d, Ability::new(vec![yours], vec![Effect::Grant { slot: 0, keywords }]));
                d.adventure = true;
            },
        ),
        "Burn, Burn, Tree and Fern" => s(
            &[
                "I — This Saga deals 6 damage to target creature an opponent controls.",
                "II — Destroy target artifact an opponent controls.",
                "III, IV — Add {R}.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![OPP_CREATURE], vec![damage(6, Recipient::Target(0))]));
                chapter(d, 2, Ability::new(vec![ARTIFACT.controlled_by(Controller::Opponent)], vec![Effect::Destroy(0)]));
                for n in [3, 4] {
                    chapter(d, n, Ability::new(vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }]));
                }
            },
        ),
        "Troll Negotiations" => s(
            &["Put two +1/+1 counters on target creature you control. Then it fights target creature an opponent controls."],
            |d, _| {
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Counters { slot: 0, n: 2 }, Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        "Iron Hills Stalwart" => s(
            &["When this creature enters, attach target Equipment you control to up to one target creature you control."],
            |d, _| {
                let equipment = Filter { subtype: Some("Equipment"), ..ARTIFACT.controlled_by(Controller::You) };
                let attach = Effect::LaneLpS(bolt_core::LpSEffect::AttachSlotTo { what: 0, to: 1 });
                let mut a = Ability::new(vec![equipment, YOUR_CREATURE], vec![attach]);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        // The condition as Courageous Goblin's.
        "Wargling" => s(
            &["Ferocious — Whenever this creature attacks while you control a creature with power 4 or greater, until end of turn, this creature gets +1/+0 and creatures you control gain trample."],
            |d, _| {
                let effects = vec![
                    Effect::PumpSelf { power: 1, toughness: 0 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE },
                ];
                conditional(d, When::Attacks, Condition::ControlPowerAtLeast(4), vec![], effects);
            },
        ),
        "Iron Hills" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R} or {W}.",
                "{2}{R}{W}, {T}, Sacrifice this land: Put two +1/+1 counters on target Dwarf you control. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
                let dwarf = Filter { subtype: Some("Dwarf"), ..YOUR_CREATURE };
                let n = activated(d, "{2}{R}{W}", true, vec![dwarf], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Modes as Monument to Endurance's.
        "The Vision" => s(
            &[
                "Whenever you cast a noncreature spell, choose one that hasn't been chosen this turn —",
                "• Solar Beam — The Vision gains double strike until end of turn.",
                "• Density Control — The Vision gains indestructible until end of turn.",
                "• Technopathy — Draw a card.",
            ],
            |d, _| {
                let modes = vec![
                    Ability::new(vec![], vec![Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE }]),
                    Ability::new(vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]),
                    Ability::new(vec![], vec![draw(1)]),
                ];
                on_modal(d, When::YouCastNoncreature, None, modes);
                d.modes_once_each_turn = true;
            },
        ),
        "Quake, Agent of S.H.I.E.L.D." => s(
            &["Seismic Takedown — Whenever you cast a noncreature spell, tap target creature or land."],
            |d, _| on(d, When::YouCastNoncreature, vec![Filter { lands: true, ..CREATURE }], vec![Effect::Tap(0)]),
        ),
        "Wiccan, Rising Magician" => s(
            &["Whenever you cast a noncreature spell, exile another target nonland, nontoken permanent. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let another = Filter { controller: Controller::Any, other: true, nontoken: true, ..OPP_NONLAND };
                on(d, When::YouCastNoncreature, vec![another], vec![Effect::Flicker(0)]);
            },
        ),
        "Kingpin's Enforcers" => s(&["{2}{B}, Sacrifice an artifact or creature: Draw a card."], |d, _| {
            let n = activated(d, "{2}{B}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_artifact_or_creature = true;
        }),
        "Machinesmith Automaton" => s(
            &["Whenever another artifact you control enters, put a +1/+1 counter on this creature."],
            |d, _| {
                let another = Filter { triggering: true, other: true, ..ARTIFACT };
                on(d, When::ArtifactYouControlEnters, vec![another], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Vibranium Energy Daggers" => s(&["Equipped creature gets +2/+2.", "Equip {3}"], |d, _| {
            attached(d, false, 2, 2, Keywords::NONE);
            equip(d, "{3}");
        }),
        // Prepare (game/prepare.rs): Ancestral Recall, {U}, cast as a copy while prepared.
        "Emeritus of Ideation // Ancestral Recall" => s(
            &[
                "Flying, ward {2}",
                "This creature enters prepared.",
                "Whenever this creature attacks, you may exile eight cards from your graveyard. If you do, this creature becomes prepared.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                let three = Effect::Draw { who: Who::TargetPlayer(0), n: 3 };
                prepared(d, "Ancestral Recall", "{U}", true, Ability::new(vec![Filter::PLAYER], vec![three]));
                let exile = Effect::MayExileFromGraveyard { n: 8, creature_only: false };
                on(d, When::Attacks, vec![], vec![exile, Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
            },
        ),
        "Summoned Dromedary" => s(
            &["{1}{W}: Return this card from your graveyard to your hand. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{1}{W}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Homesickness" => s(
            &["Target player draws two cards. Tap up to two target creatures. Put a stun counter on each of them."],
            |d, _| {
                let draws = Effect::Draw { who: Who::TargetPlayer(0), n: 2 };
                let mut a = Ability::new(
                    vec![Filter::PLAYER, CREATURE, CREATURE],
                    vec![draws, Effect::TapAndStun(1), Effect::TapAndStun(2)],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Ajani's Response" => s(
            &["This spell costs {3} less to cast if it targets a tapped creature.", "Destroy target creature."],
            |d, _| {
                d.reduction = Some(Reduction::IfTargetsTapped(3));
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
            },
        ),
        // The draw goes before the conditional stun counter: nobody can act in between.
        "Rapier Wit" => s(&["Tap target creature. If it's your turn, put a stun counter on it.", "Draw a card."], |d, _| {
            let effects = vec![Effect::Tap(0), draw(1), Effect::StopUnlessCondition, Effect::TapAndStun(0)];
            let mut a = Ability::new(vec![CREATURE], effects);
            a.condition = Some(Condition::YourTurn);
            d.spell = Some(a);
        }),
        // As Emeritus of Ideation, with Raise Dead, {B}.
        "Cheerful Osteomancer // Raise Dead" => s(&["This creature enters prepared."], |d, _| {
            let card = graveyard_cards(true, Controller::You);
            prepared(d, "Raise Dead", "{B}", false, Ability::new(vec![card], vec![Effect::Bounce(0)]));
        }),
        "Tome Blast" => s(&["Tome Blast deals 2 damage to any target.", "Flashback {4}{R}"], |d, _| {
            d.flashback = ManaCost::parse("{4}{R}");
            spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
        }),
        "Mindful Biomancer" => s(
            &["When this creature enters, you gain 1 life.", "{2}{G}: This creature gets +2/+2 until end of turn. Activate only once each turn."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let n = activated(d, "{2}{G}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                d.activated[n].once_each_turn = true;
            },
        ),
        "Fractal Mascot" => s(
            &["When this creature enters, tap target creature an opponent controls. Put a stun counter on it."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]),
        ),
        "Spirit Mascot" => s(
            &["Whenever one or more cards leave your graveyard, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::CardsLeaveYourGraveyard, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Kitsune's Technique" => s(&["Sneak {1}{U}", "Target opponent mills half their library, rounded up."], |d, _| {
            d.lp_pb.sneak = ManaCost::parse("{1}{U}");
            let mill = bolt_core::LpNEffect::MillHalfLibrary { who: Who::TargetPlayer(0), round_up: true };
            spell(d, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![Effect::LaneLpN(mill)]);
        }),
        // Charge counters are its own kind (`Object::kind_counters`), as Lux Cannon's.
        "Weather Maker" => s(
            &[
                "Landfall — Whenever a land you control enters, put a charge counter on this artifact.",
                "{T}: Add one mana of any color.",
                "{T}, Remove two charge counters from this artifact: Add {C}{C}.",
                "{T}, Remove three charge counters from this artifact: It deals 3 damage to any target.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::KindCounterSelf(1)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "", true, vec![], vec![Effect::AddColorless(2)]);
                d.activated[n].remove_kind_counters = 2;
                let n = activated(d, "", true, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
                d.activated[n].remove_kind_counters = 3;
            },
        ),
        "Henchbots" => s(
            &["When this creature enters, exile target tapped creature an opponent controls until this creature leaves the battlefield."],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![tapped], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "High-Flying Ace" => s(
            &["{3}{W}: Target creature without flying gains flying until end of turn. Activate only as a sorcery."],
            |d, _| {
                let grounded = Filter { creature_without_flying: true, ..CREATURE };
                let n = activated(d, "{3}{W}", false, vec![grounded], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Punk Frogs" => s(&["Ward {3}"], |d, _| d.ward = ManaCost::parse("{3}")),
        "Rimekin Recluse" => s(&["When this creature enters, return up to one other target creature to its owner's hand."], |d, _| {
            let other = Filter { other: true, ..CREATURE };
            d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Bounce(0)]) });
        }),
        // ---- Token sweep Y3 ----
        "Artificial Anomaly" => s(
            &[
                "{T}: Add {C}.",
                "{3}{B}, {T}, Sacrifice this land: Each opponent loses 2 life and you gain 2 life. Create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\"",
            ],
            |d, t| {
                colorless(d);
                let effects = vec![
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                    Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 },
                ];
                let n = activated(d, "{3}{B}", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Saurian Explorer" => s(
            &[
                "Landfall — Whenever a land you control enters, this creature gets +2/+2 until end of turn.",
                "{6}: Create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\" Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                let planet = Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 };
                let n = activated(d, "{6}", false, vec![], vec![planet]);
                d.activated[n].sorcery = true;
            },
        ),
        "Hexhaven Battalion" => s(
            &[
                "Create three 2/2 colorless Wizard Soldier creature tokens named Cadet. Empower Jace 2.",
                "Basic landcycling {2}",
            ],
            |d, t| {
                spell(d, vec![], vec![token(t.grown("cadet"), 3), empower_jace(2, t)]);
                let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            },
        ),
        "Bestial Incursion" => s(
            &["Create a 4/4 green Beast creature token with trample.", "Flashback {5}{G}"],
            |d, t| {
                d.flashback = ManaCost::parse("{5}{G}");
                spell(d, vec![], vec![token(t.grown("beast_4_4_green_trample"), 1)]);
            },
        ),
        "Lake-town Lookout" => s(&["When this creature dies, recruit."], |d, t| {
            on(d, When::Dies, vec![], vec![recruit(t)]);
        }),
        // Its replacement as Hardened Scales'.
        "Michelangelo, Weirdness to 11" => s(
            &[
                "When Michelangelo enters, create a Mutagen token.",
                "If one or more +1/+1 counters would be put on a creature you control, that many plus one +1/+1 counters are put on it instead.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("mutagen"), 1)]);
                d.counters_plus_one = true;
            },
        ),
        // Its ability as Sage of Fables'.
        "Ray Fillet, Man Ray" => s(
            &[
                "When Ray Fillet enters, create a Mutagen token.",
                "{2}, Remove a +1/+1 counter from a creature you control: Draw a card.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("mutagen"), 1)]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].lpq_remove_plus_counter_from_yours = true;
            },
        ),
        "Mouser Attack!" => s(
            &[
                "Choose one —",
                "• Create a 1/1 colorless Robot artifact creature token.",
                "• Target creature gets +3/+0 and gains first strike until end of turn.",
            ],
            |d, t| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 3, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE },
                ];
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![token(t.grown("robot_1_1_artifact"), 1)]),
                        Ability::new(vec![CREATURE], effects),
                    ],
                );
            },
        ),
        "Zoo Escapees" => s(&["When this creature leaves the battlefield, create a Mutagen token."], |d, t| {
            on(d, When::LeavesBattlefield, vec![], vec![token(t.grown("mutagen"), 1)]);
        }),
        "Sela, Tal Shiar Paradox" => s(
&["Whenever Sela attacks, exile up to one target card from a graveyard.", "Whenever one or more cards leave your graveyard, create a tapped 2/2 black Romulan creature token."],
|d, t| {
let ability = up_to(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
d.triggers.push(Trigger { when: When::Attacks, ability });
let romulan = Effect::LaneLpPa(LpPaEffect::TokenTapped(t.grown("romulan_2_2_black")));
on(d, When::CardsLeaveYourGraveyard, vec![], vec![romulan]);
},
),
        "Cleveland Booker, Empath" => s(
&["Landfall — Whenever a land you control enters, create a 2/2 red and green Worm creature token with \"This token can't block.\"", "{8}: Creatures you control get +2/+0 until end of turn."],
|d, t| {
let worm = token(t.grown("worm_2_2_red_green_cant_block"), 1);
on(d, When::LandYouControlEnters, vec![], vec![worm]);
activated(d, "{8}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 0 }]);
},
),
        _ => None,
    }
}

pub const W3_S4_SCRIPTED: &[&str] = &[
    "Kobayashi Maru Scenario",
    "Collation Trimatrix",
    "Tasha Yar, Out of Time",
    "Genesis Device",
    "Year of Hell",
    "Quark's Bar",
    "U.S.S. Excelsior, Cutting Edge",
    "Highly Illogical",
    "Hive Mind Coprocessor",
    "Neelix, Moral Support",
    "Hemmer, Fixing What Is Broken",
    "Vash, Freelance Archaeologist",
    "Emergency Medical Hologram",
    "Shuttle Ace",
    "Suurok-Class Science Vessel",
    "He's Dead, Jim",
    "Planetary Patrol",
    "Warp Core",
    "Unexplored Territory",
    "Vraska's Final Mercy",
    "Your Fate Ends Here",
    "Bloombrute",
    "Primal Witchstalker",
    "Yoshimaru, Beloved Companion",
    "Massacre Girl, Most Wanted",
    "Gallia, the Merrymaker",
    "Way of the Pyromancer",
    "Unsummon",
    "Eardrum Rattler",
    "Wrecking Gecko",
    "Room of Refuge",
    "Bofur, Reliable Guardian // Concerted Care",
    "Burn, Burn, Tree and Fern",
    "Troll Negotiations",
    "Iron Hills Stalwart",
    "Wargling",
    "Iron Hills",
    "The Vision",
    "Quake, Agent of S.H.I.E.L.D.",
    "Wiccan, Rising Magician",
    "Kingpin's Enforcers",
    "Machinesmith Automaton",
    "Vibranium Energy Daggers",
    "Emeritus of Ideation // Ancestral Recall",
    "Summoned Dromedary",
    "Homesickness",
    "Ajani's Response",
    "Rapier Wit",
    "Cheerful Osteomancer // Raise Dead",
    "Tome Blast",
    "Mindful Biomancer",
    "Fractal Mascot",
    "Spirit Mascot",
    "Kitsune's Technique",
    "Weather Maker",
    "Henchbots",
    "High-Flying Ace",
    "Punk Frogs",
    "Rimekin Recluse",
    "Artificial Anomaly",
    "Saurian Explorer",
    "Hexhaven Battalion",
    "Bestial Incursion",
    "Lake-town Lookout",
    "Michelangelo, Weirdness to 11",
    "Ray Fillet, Man Ray",
    "Mouser Attack!",
    "Zoo Escapees",
    "Sela, Tal Shiar Paradox",
    "Cleveland Booker, Empath",
];
