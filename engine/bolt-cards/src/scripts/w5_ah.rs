//! Cards push 5, lane AH: the next most-used Commander cards (pool round 7), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ah.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    LpPaEffect, S13Effect, W3cFEffect, W4cP3Effect, W4cP3From, W4cP3Pick, W4cP3Then, W4cP3What, W4cP3Who,
    W4cP910What as P9What, W4cP910When as P9When,
};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn pa(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

/// "it": the creature the trigger is about.
const IT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

/// Prowess (CR 702.108), as w3_s2's.
fn prowess(d: &mut CardDef) {
    let pump = Effect::PumpSelf {
        power: 1,
        toughness: 1,
    };
    on(d, When::YouCastNoncreature, vec![], vec![pump]);
}

/// Mentor (CR 702.134), as Tributary Instructor's (week_wa).
fn mentor(d: &mut CardDef) {
    let lesser = Filter {
        attacking: true,
        power_less_than_source: true,
        ..CREATURE
    };
    on(
        d,
        When::Attacks,
        vec![lesser],
        vec![Effect::Counters { slot: 0, n: 1 }],
    );
}

/// "Cycling {cost}" (as pg_d1's).
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "Enchant creature" and the Aura's static (as Lifelink's, w5_s).
fn aura_creature(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, power, toughness, keywords);
}

/// Graft N (CR 702.58a), as Vigean Graftmage's (pg_s13).
fn graft(d: &mut CardDef, n: i32) {
    d.enters_counters = Some((n, Condition::Always));
    for when in [
        When::AnotherCreatureYouControlEnters,
        When::CreatureOpponentControlsEnters,
    ] {
        let move_one = Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0));
        let mut a = Ability::new(vec![IT], vec![move_one]).optional();
        a.condition = Some(Condition::SourceHasCounters);
        d.triggers.push(Trigger { when, ability: a });
    }
}

/// "{cost}: Attach this Equipment to target creature you control." (as Cranial Plating's, pg_d3).
fn attach_for(d: &mut CardDef, cost: &str) {
    activated(
        d,
        cost,
        false,
        vec![YOUR_CREATURE],
        vec![Effect::Attach { slot: 0 }],
    );
}

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

/// "Exploit" (CR 702.110), as w3_c_f's.
fn exploit(d: &mut CardDef) {
    on(
        d,
        When::W3cFExploitEnters,
        vec![],
        vec![Effect::LaneW3cF(W3cFEffect::Exploit)],
    );
}

/// "{cost}: Return this card from your graveyard to your hand." (as Crown of Skemfar's, pre_ra).
fn regrowth_self(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![Effect::ReturnSelfToHand]);
    d.activated[n].from_graveyard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        "Stormchaser Mage" => s(&["Prowess"], |d, _| prowess(d)),
        "Light of the Legion" => s(
            &[
                "Mentor",
                "When this creature dies, put a +1/+1 counter on each white creature you control.",
            ],
            |d, _| {
                mentor(d);
                let white = What {
                    creature: true,
                    color: Some(Color::White as u8),
                    ..What::ANY
                };
                on(d, When::Dies, vec![], vec![run(N::Fixed(1), Do::Counters(On::Each(W::You, white)))]);
            },
        ),
        "Neurok Stealthsuit" => s(
            &[
                "Equipped creature has shroud.",
                "{U}{U}: Attach this Equipment to target creature you control.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::SHROUD);
                attach_for(d, "{U}{U}");
                equip(d, "{1}");
            },
        ),
        "Sparring Collar" => s(
            &[
                "Equipped creature has first strike.",
                "{R}{R}: Attach this Equipment to target creature you control.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::FIRST_STRIKE);
                attach_for(d, "{R}{R}");
                equip(d, "{1}");
            },
        ),
        // The Treasure sacrifice as Professional Face-Breaker's (pg_c).
        "Heroes for Hire" => s(
            &[
                "When this enchantment enters, create three Treasure tokens.",
                "Sacrifice a Treasure: Exile the top card of your library. You may play it this turn.",
            ],
            |d, t| {
                let three = Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 3,
                };
                on(d, When::Enters, vec![], vec![three]);
                let n = activated(d, "", false, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
            },
        ),
        "Greater Sandwurm" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "Cycling {2}",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                cycling(d, "{2}");
            },
        ),
        "Messenger's Speed" => s(
            &["Enchant creature", "Enchanted creature has trample and haste."],
            |d, _| aura_creature(d, 0, 0, Keywords::TRAMPLE.with(Keywords::HASTE)),
        ),
        // "This creature or another creature you control enters" as Aetherstorm Roc's (w3_c_h).
        "Kapsho Kitefins" => s(
            &["Whenever this creature or another creature you control enters, tap target creature an opponent controls."],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
                on(d, When::AnotherCreatureYouControlEnters, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        // The lone attacker as Selfless Samurai's (w4_c_p910).
        "Rafiq of the Many" => s(
            &[
                "Exalted",
                "Whenever a creature you control attacks alone, it gains double strike until end of turn.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
                let alone = When::W4cP910(P9When::AttacksAlone {
                    what: P9What::Any,
                    or_this: false,
                });
                on(d, alone, vec![IT], vec![grant(0, Keywords::DOUBLE_STRIKE)]);
            },
        ),
        "Paleoloth" => s(
            &["Whenever another creature you control with power 5 or greater enters, you may return target creature card from your graveyard to your hand."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                may(d, When::AnotherCreatureYouControlEntersWithPowerAtLeast(5), vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // As Juri's death trigger (pg_grow_r1_pa): its power as it resolves, last known if it's gone.
        "Spikeshot Goblin" => s(
            &["{R}, {T}: This creature deals damage equal to its power to any target."],
            |d, _| {
                activated(d, "{R}", true, vec![Filter::ANY], vec![pa(LpPaEffect::DamageSourcePowerAnyTarget(0))]);
            },
        ),
        // The control as Sower of Temptation's (pg_p3_wizards).
        "Cytoplast Manipulator" => s(
            &[
                "Graft 2",
                "{U}, {T}: Gain control of target creature with a +1/+1 counter on it for as long as this creature remains on the battlefield.",
            ],
            |d, _| {
                graft(d, 2);
                let with_counter = Filter {
                    plus_counter: true,
                    ..CREATURE
                };
                let control = pa(LpPaEffect::GainControlWhileSourceOnBattlefield(0));
                activated(d, "{U}", true, vec![with_counter], vec![control]);
            },
        ),
        // ---- batch 2 ----
        // The attach trigger as Thornbite Staff's (pg_lp_pa).
        "Obsidian Battle-Axe" => s(
            &[
                "Equipped creature gets +2/+1 and has haste.",
                "Whenever a Warrior creature enters, you may attach this Equipment to it.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 2, 1, Keywords::HASTE);
                let warrior = Filter {
                    triggering: true,
                    controller: Controller::Any,
                    subtype: Some("Warrior"),
                    ..CREATURE
                };
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    may(d, when, vec![warrior], vec![Effect::Attach { slot: 0 }]);
                }
                equip(d, "{3}");
            },
        ),
        "Herald of Dromoka" => s(&["Other Warrior creatures you control have vigilance."], |d, _| {
            static_on(d, Scope::OtherYourSubtype("Warrior"), false, Keywords::VIGILANCE);
        }),
        "Goldnight Redeemer" => s(
            &["When this creature enters, you gain 2 life for each other creature you control."],
            |d, _| {
                const OTHERS: N = N::Permanents(W::You, What::CREATURE.other());
                on(d, When::Enters, vec![], vec![run(N::Times(2, &OTHERS), Do::GainLife(W::You))]);
            },
        ),
        // Explore as Jenny's (w4_c_small).
        "River Herald Guide" => s(&["When this creature enters, it explores."], |d, _| {
            d.lp_pb.w4c_small.on = true;
            on(d, When::Enters, vec![], vec![Effect::LaneW4cSmall(bolt_core::W4cSmallEffect::SourceExplores)]);
        }),
        // The copy as Giant Adephage's (w2_l4).
        "Myr Propagator" => s(&["{3}, {T}: Create a token that's a copy of this creature."], |d, _| {
            let copy = Effect::CopyToken {
                slot: None,
                haste_and_sacrifice: false,
                extra_subtype: None,
            };
            activated(d, "{3}", true, vec![], vec![copy]);
        }),
        "Servo Exhibition" => s(&["Create two 1/1 colorless Servo artifact creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.servo, n: 2 }]);
        }),
        "Silverback Shaman" => s(&["When this creature dies, draw a card."], |d, _| {
            on(d, When::Dies, vec![], vec![draw(1)]);
        }),
        // Exploit as w3_c_f's; the borrow as Threaten's.
        "Infernal Captor" => s(
            &[
                "Exploit",
                "When this creature exploits a creature, gain control of target artifact or creature until end of turn. Untap that permanent. It gains haste until end of turn.",
            ],
            |d, _| {
                exploit(d);
                let borrow = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    grant(0, Keywords::HASTE),
                ];
                on(d, When::W3cFExploits, vec![ARTIFACT_OR_CREATURE], borrow);
            },
        ),
        "Talons of Wildwood" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 and has trample.",
                "{2}{G}: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                aura_creature(d, 1, 1, Keywords::TRAMPLE);
                regrowth_self(d, "{2}{G}");
            },
        ),
        "Invoke the Winds" => s(&["Gain control of target artifact or creature. Untap it."], |d, _| {
            spell(d, vec![ARTIFACT_OR_CREATURE], vec![pa(LpPaEffect::GainControl(0)), Effect::UntapTarget(0)]);
        }),
        "Colossus, Steel Stalwart" => s(
            &[
                "During your turn, Colossus has indestructible.",
                "Other Mutants you control get +1/+1.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::INDESTRUCTIBLE);
                lord(d, "Mutant");
            },
        ),
        // As Angelic Renewal's trigger (pg_d2), with Veinwitch Coven's "may pay" (pg_d2).
        "Sigil of the New Dawn" => s(
            &["Whenever a creature is put into your graveyard from the battlefield, you may pay {1}{W}. If you do, return that card to your hand."],
            |d, _| {
                let it = Filter {
                    triggering: true,
                    ..graveyard_cards(true, Controller::Any)
                };
                let pay = Effect::MayPay(ManaCost::parse("{1}{W}").expect("a mana cost"));
                on(d, When::CreatureToYourGraveyardFromBattlefieldIt, vec![it], vec![pay, Effect::Bounce(0)]);
            },
        ),
        // As Basilica Screecher-style drains (week_wb): the attacker's controller is the active player.
        "Blood Reckoning" => s(
            &["Whenever a creature attacks you or a planeswalker you control, that creature's controller loses 1 life."],
            |d, _| {
                on(d, When::LpNCreatureAttacksYou, vec![], vec![Effect::LoseLife { who: Who::ActivePlayer, n: 1 }]);
            },
        ),
        "Malakir Cullblade" => s(
            &["Whenever a creature an opponent controls dies, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::OpponentCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        // The exile as w4_c_p3's (the player picks the card).
        "Merrow Bonegnawer" => s(
            &[
                "{T}: Target player exiles a card from their graveyard.",
                "Whenever you cast a black spell, you may untap this creature.",
            ],
            |d, _| {
                let choose = W4cP3Pick {
                    who: W4cP3Who::Slot(0),
                    by_you: false,
                    from: W4cP3From::TheirGraveyard(W4cP3What::Any),
                    may: false,
                    distinct: false,
                    then: W4cP3Then::Exile,
                };
                activated(d, "", true, vec![Filter::PLAYER], vec![Effect::LaneW4cP3(W4cP3Effect::Pick(choose))]);
                may(d, When::YouCastColor(Color::Black as usize), vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Iroh, Firebending Instructor" => s(
            &["Whenever Iroh attacks, attacking creatures get +1/+1 until end of turn."],
            |d, _| {
                let attackers = What {
                    creature: true,
                    attacking: true,
                    ..What::ANY
                };
                let pump = Do::Pump {
                    on: On::Each(W::Everyone, attackers),
                    power: 1,
                    toughness: 1,
                };
                on(d, When::Attacks, vec![], vec![run(N::Fixed(1), pump)]);
            },
        ),
        // "Defending player" is the player it attacks (W3cAWho::About).
        "Ghost-Spider, Gwen Stacy" => s(
            &["Whenever Ghost-Spider attacks, she deals X damage to defending player, where X is the number of attacking creatures."],
            |d, _| {
                let attackers = What {
                    creature: true,
                    attacking: true,
                    ..What::ANY
                };
                let x = N::Permanents(W::Everyone, attackers);
                on(d, When::Attacks, vec![], vec![run(x, Do::Damage(To::Players(W::About)))]);
            },
        ),
        // The same two sacrifices as Barter in Blood (pre_rb), APNAP.
        "Abyssal Gorestalker" => s(
            &["When this creature enters, each player sacrifices two creatures of their choice."],
            |d, _| {
                let effects = vec![
                    Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 2 },
                    Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 2 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        // The lone attacker as Selfless Samurai's (w4_c_p910); "defending player" as Aetherstorm Roc's
        // (mp_that_player: the player the lone attacker attacks).
        "Strategic Intervention" => s(
            &["Whenever a creature you control attacks alone, it gets +1/+1 until end of turn. Tap up to one target creature defending player controls."],
            |d, _| {
                let alone = When::W4cP910(P9When::AttacksAlone {
                    what: P9What::Any,
                    or_this: false,
                });
                let theirs = Filter {
                    mp_that_player: true,
                    ..OPP_CREATURE
                };
                let mut a = Ability::new(vec![IT, theirs], vec![pump(0, 1, 1), Effect::Tap(1)]);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: alone, ability: a });
            },
        ),
        _ => None,
    }
}

pub const W5_AH_SCRIPTED: &[&str] = &[
    "Stormchaser Mage",
    "Light of the Legion",
    "Neurok Stealthsuit",
    "Sparring Collar",
    "Heroes for Hire",
    "Greater Sandwurm",
    "Messenger's Speed",
    "Kapsho Kitefins",
    "Rafiq of the Many",
    "Paleoloth",
    "Spikeshot Goblin",
    "Cytoplast Manipulator",
    "Obsidian Battle-Axe",
    "Herald of Dromoka",
    "Goldnight Redeemer",
    "River Herald Guide",
    "Myr Propagator",
    "Servo Exhibition",
    "Silverback Shaman",
    "Infernal Captor",
    "Talons of Wildwood",
    "Invoke the Winds",
    "Colossus, Steel Stalwart",
    "Sigil of the New Dawn",
    "Blood Reckoning",
    "Malakir Cullblade",
    "Merrow Bonegnawer",
    "Iroh, Firebending Instructor",
    "Ghost-Spider, Gwen Stacy",
    "Abyssal Gorestalker",
    "Strategic Intervention",
];
