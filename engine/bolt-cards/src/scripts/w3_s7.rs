//! Cards push 3, Standard lane S7: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s7.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G13Effect, LpPaEffect, LpPbEffect, LpPdEffect};

/// Station (CR 702.184) as Borg Scout Sphere: the player names the other creature to tap; its
/// power in charge counters, only as a sorcery. An artifact creature at `at`+.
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

/// "Empower Jace N" (as Fatehold Charm).
fn empower_jace(n: u8, t: &Tokens) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace {
        n,
        def: t.grown("jace_empower"),
    }))
}

/// A prepare card's spell half (as Studious First-Year's Rampant Growth), entering prepared.
fn enters_prepared(d: &mut CardDef, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

const YOUR_NONLAND: Filter = Filter {
    controller: Controller::You,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Primary Unimatrix Adjunct" => s(&["Artifact creatures you control have double strike."], |d, _| {
            static_on(d, Scope::YourArtifactCreatures, false, Keywords::DOUBLE_STRIKE);
        }),
        "General Chang, Cold Warrior" => s(
            &["{1}, Sacrifice a creature: Put a +1/+1 counter on each Klingon you control."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::CountersOnYourSubtype("Klingon")]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        // Printed in its 3+ box: as Uthros Research Craft's.
        "D-7 Battle Cruiser" => s(
            &[
                "Station",
                "3+ | At the beginning of combat on your turn, create a 2/1 red Klingon Warrior creature token with haste. Sacrifice it at the beginning of the next end step.",
                "8+ | Flying",
            ],
            |d, t| {
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING); // matters only as a creature
                let fx = vec![token(t.grown("klingon_warrior_2_1_red_haste"), 1), Effect::SacrificeCreatedAtEnd];
                conditional(d, When::BeginCombatYourTurn, Condition::SourceKindCountersAtLeast(3), vec![], fx);
            },
        ),
        "Assembly Specialist" => s(
            &["When this creature enters, create a 1/1 colorless Borg artifact creature token."],
            |d, t| on(d, When::Enters, vec![], vec![token(t.grown("borg_1_1_artifact"), 1)]),
        ),
        "Rutherford, Upgraded Ensign" => s(
            &[
                "When Rutherford enters, look at the top six cards of your library. You may reveal an artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Whenever you cast a Spacecraft spell, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 6,
                    pick: Pick::LpGuArtifact,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
                on(d, When::YouCastSubtype("Spacecraft"), vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Data, New Life" => s(&["Whenever you draw a card, put a +1/+1 counter on Data."], |d, _| {
            on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // The 3rd Rule's draw comes first in the effect list so that "that opponent" is still the
        // permanent's controller; nothing can happen between the two.
        "Rules of Acquisition" => s(
            &[
                "Choose one —",
                "• Follow the 3rd Rule — Gain control of target nonland permanent an opponent controls. That opponent draws three cards.",
                "• Follow the 98th Rule — Target opponent gains control of target nonland permanent you control. If they do, you draw three cards.",
            ],
            |d, _| {
                let take = vec![
                    Effect::Draw { who: Who::ControllerOf(0), n: 3 },
                    Effect::LaneLpPa(LpPaEffect::GainControl(0)),
                ];
                let give = Effect::LaneLpPd(LpPdEffect::GiveControlThenDraw { player: 0, perm: 1, n: 3 });
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                modes(
                    d,
                    vec![
                        Ability::new(vec![OPP_NONLAND], take),
                        Ability::new(vec![opponent, YOUR_NONLAND], vec![give]),
                    ],
                );
            },
        ),
        "Captain Michael Burnham" => s(
            &["Landfall — Whenever a land you control enters, Captain Burnham deals 1 damage to each opponent. If this is the second time this ability has resolved this turn, put a +1/+1 counter on Captain Burnham."],
            |d, _| {
                let fx = vec![
                    damage(1, Recipient::EachOpponent),
                    Effect::StopUnlessNthResolutionThisTurn(2),
                    Effect::CountersSelf { n: 1 },
                ];
                on(d, When::LandYouControlEnters, vec![], fx);
            },
        ),
        "Culber and Stamets, Star-Crossed" => s(
            &[
                "When Culber and Stamets enter, choose one —",
                "• Put a +1/+1 counter on target creature.",
                "• Add two mana of any one color.",
            ],
            |d, _| {
                let m = vec![
                    Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                    Ability::new(vec![], vec![Effect::AddManaOneColor(2)]),
                ];
                on_modal(d, When::Enters, None, m);
            },
        ),
        "Oberth-Class Starship" => s(
            &[
                "When this Spacecraft enters, search your library for a basic Plains card, reveal it, put it into your hand, then shuffle.",
                "Station",
                "6+ | Flying",
            ],
            |d, _| {
                let what = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                on(d, When::Enters, vec![], vec![search(what, SearchTo::Hand)]);
                station(d, 6);
                d.keywords = d.keywords.with(Keywords::FLYING); // matters only as a creature
            },
        ),
        "Cetacean Ops" => s(
            &["Ward {1}", "Whenever you cast a noncreature spell, put a +1/+1 counter on this creature."],
            |d, _| {
                d.ward = ManaCost::parse("{1}");
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Make It So" => s(
            &[
                "Choose one —",
                "• Untap target permanent you control. Target player draws two cards.",
                "• Create a 1/1 red Officer creature token and draw two cards.",
            ],
            |d, t| {
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let untap = vec![Effect::UntapTarget(0), Effect::Draw { who: Who::TargetPlayer(1), n: 2 }];
                modes(
                    d,
                    vec![
                        Ability::new(vec![yours, Filter::PLAYER], untap),
                        Ability::new(vec![], vec![token(t.grown("officer_1_1_red"), 1), draw(2)]),
                    ],
                );
            },
        ),
        "Relentless Drednok" => s(
            &["{2}{B}, Exile this card from your graveyard: You draw a card and lose 1 life."],
            |d, _| {
                let n = activated(d, "{2}{B}", false, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Silicate Surveyor" => s(
            &["When this creature enters, exile the top card of your library. Until the end of your next turn, you may play that card."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::ExileTopToPlayAll(1)]),
        ),
        "Xindi Surveyors" => s(
            &["Landfall — Whenever a land you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Cardassia Prime" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {B}."], |d, _| {
            gain_land(d, Color::White, Color::Black);
        }),
        // The Treasure comes before the destruction in the effect list so that "they" is still the
        // permanent's controller, and an indestructible one still gives it.
        "Vraska, the Cutting Glare" => s(
            &["When Vraska enters, if you control six or more lands, destroy target permanent an opponent controls. They create a Treasure token."],
            |d, t| {
                let theirs = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let treasure = Effect::CreateToken { who: Who::ControllerOf(0), def: t.treasure, n: 1 };
                on_if(d, Condition::ControlLandsAtLeast(6), vec![theirs], vec![treasure, Effect::Destroy(0)]);
            },
        ),
        "Archive Arbiter" => s(
            &[
                "When this creature enters, choose one —",
                "• Destroy target noncreature, nonland permanent.",
                "• You gain 4 life.",
            ],
            |d, _| {
                let noncreature = Filter { controller: Controller::Any, noncreature: true, ..OPP_NONLAND };
                let m = vec![
                    Ability::new(vec![noncreature], vec![Effect::Destroy(0)]),
                    Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]),
                ];
                on_modal(d, When::Enters, None, m);
            },
        ),
        "Academic Ascent" => s(
            &["Target creature gets +2/+2 and gains flying until end of turn.", "Empower Jace 2."],
            |d, t| {
                let fx = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                    empower_jace(2, t),
                ];
                spell(d, vec![CREATURE], fx);
            },
        ),
        "Shatterwing Pegasus" => s(&["{4}{W}: Creatures you control get +1/+1 until end of turn."], |d, _| {
            activated(d, "{4}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        "Protege's Awakening" => s(&["Empower Jace 6.", "Draw a card."], |d, t| {
            spell(d, vec![], vec![empower_jace(6, t), draw(1)]);
        }),
        "Extended Absence" => s(
            &["Exile target creature or planeswalker. Extended Absence deals 1 damage to each opponent and you gain 1 life."],
            |d, _| {
                let fx = vec![
                    Effect::Exile(0),
                    damage(1, Recipient::EachOpponent),
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                spell(d, vec![CREATURE_OR_PLANESWALKER], fx);
            },
        ),
        "Void Extrapolator // Omit Variables" => s(
            &[
                "This creature enters prepared.",
                "Threshold — This creature gets +1/+1 as long as there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                let mill = Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                enters_prepared(d, "Omit Variables", "{U/B}", false, mill);
                threshold(d, 1, 1, Keywords::NONE);
            },
        ),
        "No Admittance" => s(&["No Admittance deals 3 damage to any target.", "Empower Jace 1."], |d, t| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0)), empower_jace(1, t)]);
        }),
        "Emergency Phytomedic // Seed Suture" => s(&["This creature enters prepared."], |d, _| {
            let fx = vec![Effect::Counters { slot: 0, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
            enters_prepared(d, "Seed Suture", "{G/W}", false, Ability::new(vec![CREATURE], fx));
        }),
        "Afterthought Sentry" => s(
            &[
                "{2}: This creature gains flying until end of turn.",
                "Whenever this creature attacks, exile up to one target card from a graveyard.",
            ],
            |d, _| {
                activated(d, "{2}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
                let ability = up_to(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        // It's a Dwarf itself, so "another Dwarf" is two or more.
        "Dáin's Company" => s(
            &[
                "This creature has lifelink as long as you control another Dwarf.",
                "When this creature enters, look at the top four cards of your library. You may reveal a Dwarf or Equipment card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::LIFELINK);
                d.statics.last_mut().expect("just added").condition =
                    Some(StaticCondition::LpPbControlSubtypeAtLeast("Dwarf", 2));
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Dwarf", "Equipment"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Gollum the Abandoned" => s(
            &[
                "Gollum can't block.",
                "When Gollum enters, exile up to one target card from an opponent's graveyard. Each opponent loses 2 life.",
                "{2}, Sacrifice an artifact or creature: Return this card from your graveyard to your hand. Activate only as a sorcery.",
            ],
            |d, _| {
                d.cant_block = true;
                let fx = vec![Effect::Exile(0), Effect::LoseLife { who: Who::EachOpponent, n: 2 }];
                let ability = up_to(vec![graveyard_cards(false, Controller::Opponent)], fx);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let n = activated(d, "{2}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Glóin the Mighty // Easy Pickings" => s(
            &[
                "At the beginning of your first main phase, add {R}{R}.",
                "Omen: Easy Pickings deals 1 damage to each creature your opponents control.",
            ],
            |d, _| {
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]);
                let ping = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
                omen(d, Ability::new(vec![], vec![ping]));
                d.adventure = true;
            },
        ),
        "Ragged Short Spear" => s(
            &[
                "When this Equipment enters, you may discard a card. If you do, draw two cards.",
                "Equipped creature gets +2/+0.",
                "Equip {3}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDrawN(2)]);
                attached(d, false, 2, 0, Keywords::NONE);
                equip(d, "{3}");
            },
        ),
        "Nori, Teller of Tales" => s(
            &["Whenever Nori attacks, target attacking creature gains first strike until end of turn."],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE };
                on(d, When::Attacks, vec![attacker], vec![grant]);
            },
        ),
        "Pym Particles" => s(
            &["Target creature gains vigilance until end of turn and can't be blocked this turn.", "Draw a card."],
            |d, _| {
                let keywords = Keywords::VIGILANCE.with(Keywords::UNBLOCKABLE);
                spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords }, draw(1)]);
            },
        ),
        "Dark Deed" => s(&["Target creature gets -4/-4 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -4, toughness: -4 }]);
        }),
        "Web Up" => s(
            &["When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."],
            |d, _| on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]),
        ),
        "Futurist Forge" => s(
            &["When this artifact enters, draw a card.", "{3}{U}, Sacrifice this artifact: Draw two cards."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let n = activated(d, "{3}{U}", false, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Red Room Recruit" => s(&["When this creature enters, it connives."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ConniveSelf]);
        }),
        "Hire a Crew" => s(
            &["Create a 2/1 black Villain creature token with menace, then creatures you control get +1/+0 until end of turn."],
            |d, t| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                spell(d, vec![], vec![token(t.grown("villain_2_1_black_menace"), 1), pump]);
            },
        ),
        "Super Speed" => s(
            &[
                "Enchant creature",
                "When this Aura enters, enchanted creature gains first strike until end of turn.",
                "Enchanted creature gets +1/+0 and has haste.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::GrantAttached(Keywords::FIRST_STRIKE)]);
                attached(d, false, 1, 0, Keywords::HASTE);
            },
        ),
"L'Rell, Fierce Visionary" => s(&["At the beginning of combat on your turn, create a 2/1 red Klingon Warrior creature token with haste. Sacrifice it at the beginning of the next end step.", "{2}, Sacrifice another creature or artifact: Surveil 1."], |d, t| {
let fx = vec![token(t.grown("klingon_warrior_2_1_red_haste"), 1), Effect::SacrificeCreatedAtEnd];
on(d, When::BeginCombatYourTurn, vec![], fx);
let n = activated(d, "{2}", false, vec![], vec![Effect::Surveil { n: 1 }]);
d.activated[n].sacrifice_artifact_or_creature = true;
d.activated[n].sacrifice_another = true;
}),
        _ => None,
    }
}

pub const W3_S7_SCRIPTED: &[&str] = &[
    "Primary Unimatrix Adjunct",
    "General Chang, Cold Warrior",
    "D-7 Battle Cruiser",
    "Assembly Specialist",
    "Rutherford, Upgraded Ensign",
    "Data, New Life",
    "Rules of Acquisition",
    "Captain Michael Burnham",
    "Culber and Stamets, Star-Crossed",
    "Oberth-Class Starship",
    "Cetacean Ops",
    "Make It So",
    "Relentless Drednok",
    "Silicate Surveyor",
    "Xindi Surveyors",
    "Cardassia Prime",
    "Vraska, the Cutting Glare",
    "Archive Arbiter",
    "Academic Ascent",
    "Shatterwing Pegasus",
    "Protege's Awakening",
    "Extended Absence",
    "Void Extrapolator // Omit Variables",
    "No Admittance",
    "Emergency Phytomedic // Seed Suture",
    "Afterthought Sentry",
    "Dáin's Company",
    "Gollum the Abandoned",
    "Glóin the Mighty // Easy Pickings",
    "Ragged Short Spear",
    "Nori, Teller of Tales",
    "Pym Particles",
    "Dark Deed",
    "Web Up",
    "Futurist Forge",
    "Red Room Recruit",
    "Hire a Crew",
    "Super Speed",
    "L'Rell, Fierce Visionary",
];
