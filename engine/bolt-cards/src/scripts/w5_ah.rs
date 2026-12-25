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
        // ---- batch 3 ----
        // Paying X life as Toxic Deluge-style Necrologia (pg_b, `pay_x_life`); "each other player" is
        // each opponent.
        "Bond of Agony" => s(
            &["As an additional cost to cast this spell, pay X life.", "Each other player loses X life."],
            |d, _| {
                d.mana_ext.pay_x_life = true;
                spell(d, vec![], vec![run(N::X, Do::LoseLife(W::Opponents))]);
            },
        ),
        "Seahunter" => s(
            &["{3}, {T}: Search your library for a Merfolk permanent card, put it onto the battlefield, then shuffle."],
            |d, _| {
                let merfolk = search(SearchFor::GrPcPermanentSubtype("Merfolk"), SearchTo::Battlefield { tapped: false });
                activated(d, "{3}", true, vec![], vec![merfolk]);
            },
        ),
        // Encore as Angel of Indemnity's (w3_c_f).
        "Kinsbaile Courier" => s(
            &["When this creature enters, put a +1/+1 counter on target creature.", "Encore {2}{W}"],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                renew(d, "{2}{W}", vec![], vec![Effect::LaneW3cF(W3cFEffect::Encore)]);
            },
        ),
        // The graveyard ability as renew's (exile it, sorcery speed).
        "Wither and Bloom" => s(
            &[
                "Target creature gets -3/-3 until end of turn.",
                "{1}{B}, Exile this card from your graveyard: Put a +1/+1 counter on target creature you control. Activate only as a sorcery.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![pump(0, -3, -3)]);
                renew(d, "{1}{B}", vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // Crew as w3_s6's.
        "Untethered Express" => s(
            &["Whenever this Vehicle attacks, put a +1/+1 counter on it.", "Crew 1"],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[i].crew = 1;
            },
        ),
        // "Equip Human" as Excalibur's "Equip legendary creature" (pg_lp_f).
        "D\u{fa}nedain Blade" => s(
            &["Equipped creature gets +2/+1.", "Equip Human {1}", "Equip {3}"],
            |d, _| {
                attached(d, false, 2, 1, Keywords::NONE);
                let human = Filter {
                    subtype: Some("Human"),
                    ..YOUR_CREATURE
                };
                let n = activated(d, "{1}", false, vec![human], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{3}");
            },
        ),
        // As True Ancestry's return (w3_s14) and Hidden Cataract's discover (w3_l11).
        "Walk with the Ancestors" => s(
            &["Return up to one target permanent card from your graveyard to your hand. Discover 4."],
            |d, _| {
                let card = Filter {
                    permanent_cards: true,
                    ..graveyard_cards(false, Controller::You)
                };
                d.spell = Some(up_to(vec![card], vec![Effect::Bounce(0), Effect::Discover(4)]));
            },
        ),
        "Transmogrant's Crown" => s(
            &[
                "Equipped creature gets +2/+0.",
                "Whenever equipped creature dies, draw a card.",
                "Equip {2} or {B}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                on(d, When::EquippedDies, vec![], vec![draw(1)]);
                equip(d, "{2}");
                equip(d, "{B}");
            },
        ),
        // As the core's identical text (scripts.rs).
        "Sage of Days" => s(
            &["When this creature enters, look at the top three cards of your library. You may put one of those cards back on top of your library. Put the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Any,
                    chosen_to: LookTo::Top,
                    rest_to: LookRest::Graveyard,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // The Ring as pg_b's Saga chapter.
        "Ranger's Firebrand" => s(
            &["Ranger's Firebrand deals 2 damage to any target. The Ring tempts you."],
            |d, _| {
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0)), tempts]);
            },
        ),
        // Undergrowth's reduction as Karador's (pg_d1).
        "Molderhulk" => s(
            &[
                "Undergrowth \u{2014} This spell costs {1} less to cast for each creature card in your graveyard.",
                "When this creature enters, return target land card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerCreatureCardInYourGraveyard);
                let land = Filter {
                    land_cards: true,
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::Enters, vec![land], vec![Effect::Reanimate(0)]);
            },
        ),
        // As Blessing of Leeches' regeneration (pg_d3).
        "Regeneration" => s(&["Enchant creature", "{G}: Regenerate enchanted creature."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            activated(d, "{G}", false, vec![], vec![Effect::RegenerateAttached]);
        }),
        "Survive the Night" => s(
            &[
                "Target creature gets +1/+0 and gains indestructible until end of turn.",
                "Investigate.",
            ],
            |d, t| {
                let effects = vec![
                    pump(0, 1, 0),
                    grant(0, Keywords::INDESTRUCTIBLE),
                    Effect::Investigate { def: t.clue, n: 1 },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // "One or both" as Pinecone Strike's (w3_s6).
        "Grim Discovery" => s(
            &[
                "Choose one or both \u{2014}",
                "\u{2022} Return target creature card from your graveyard to your hand.",
                "\u{2022} Return target land card from your graveyard to your hand.",
            ],
            |d, _| {
                let creature = graveyard_cards(true, Controller::You);
                let land = Filter {
                    land_cards: true,
                    ..graveyard_cards(false, Controller::You)
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![creature], vec![Effect::Bounce(0)]),
                        Ability::new(vec![land], vec![Effect::Bounce(0)]),
                        Ability::new(vec![creature, land], vec![Effect::Bounce(0), Effect::Bounce(1)]),
                    ],
                );
            },
        ),
        // A static count reads `W3cAWho::Each` as the controller of the creature it applies to.
        "Death's Approach" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets -X/-X, where X is the number of creature cards in its controller's graveyard.",
            ],
            |d, _| {
                aura_creature(d, -1, -1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(N::Cards(W::Each, What::CREATURE).scale());
            },
        ),
        // As Homesickness's taps and stun counters (w3_s4): one stun counter on each target.
        "Donatello, Rad Scientist" => s(
            &["When Donatello enters, tap up to three target creatures your opponents control. Put a stun counter on each of them."],
            |d, _| {
                let o = OPP_CREATURE;
                let stun = vec![Effect::TapAndStun(0), Effect::TapAndStun(1), Effect::TapAndStun(2)];
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![o, o, o], stun),
                });
            },
        ),
        // The return as Flickerwisp's (pg_c).
        "Turn to Mist" => s(
            &["Exile target creature. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| spell(d, vec![CREATURE], vec![Effect::Flicker(0)]),
        ),
        "Courier Griffin" => s(&["When this creature enters, you gain 2 life."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        // Delve as pg_d3's; the discard as Unnerve's (pre_ra).
        "Tasigur's Cruelty" => s(&["Delve", "Each opponent discards two cards."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 2 }]);
        }),
        "Rain of Revelation" => s(&["Draw three cards, then discard a card."], |d, _| {
            spell(d, vec![], vec![draw(3), discard(1)]);
        }),
        // ---- batch 4 ----
        // As Curator of Mysteries (pre_qb): cycling discards too.
        "Horror of the Broken Lands" => s(
            &["Whenever you cycle or discard another card, this creature gets +2/+1 until end of turn.", "Cycling {B}"],
            |d, _| {
                on(d, When::YouDiscard, vec![], vec![Effect::PumpSelf { power: 2, toughness: 1 }]);
                cycling(d, "{B}");
            },
        ),
        // The right half as Expansion // Explosion's (pg_grow_r10_pa).
        "Collision // Colossus" => s(
            &[
                "Collision deals 6 damage to target creature with flying.",
                "Split: Target creature gets +4/+2 and gains trample until end of turn.",
            ],
            |d, _| {
                let flier = Filter {
                    creature_needs_flying: true,
                    ..CREATURE
                };
                spell(d, vec![flier], vec![damage(6, Recipient::Target(0))]);
                omen(d, Ability::new(vec![CREATURE], vec![pump(0, 4, 2), grant(0, Keywords::TRAMPLE)]));
            },
        ),
        // As Three Tree Mascot's (w2_l3).
        "Shire Scarecrow" => s(&["{1}: Add one mana of any color. Activate only once each turn."], |d, _| {
            devotee(d, &Color::ALL);
        }),
        // Metalcraft as Jor Kadeen's (w2_l4).
        "Vedalken Infiltrator" => s(
            &[
                "This creature can't be blocked.",
                "Metalcraft \u{2014} This creature gets +1/+0 as long as you control three or more artifacts.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.condition = Some(StaticCondition::ControlArtifactsAtLeast(3));
            },
        ),
        // As Tendo Ice Bridge (pg_b), which also has a free {C}; the counter from its own ability.
        "Mirrodin's Core" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Put a charge counter on this land.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    colors: [true; 5],
                });
                d.mana_ext.colored_removes_kind_counter = true;
                activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1)]);
            },
        ),
        // The delayed draw as Arcane Denial's (pg_b): the tapped permanent's controller draws none.
        "Enervate" => s(
            &["Tap target artifact, creature, or land.", "Draw a card at the beginning of the next turn's upkeep."],
            |d, _| {
                let target = Filter {
                    players: false,
                    planeswalkers: false,
                    artifacts: true,
                    lands: true,
                    ..Filter::ANY
                };
                let later = Effect::NextUpkeepDraws {
                    slot: 0,
                    theirs: 0,
                    yours: 1,
                };
                spell(d, vec![target], vec![Effect::Tap(0), later]);
            },
        ),
        // Evolve as pg_d2's; the cost as w3_d12's.
        "Darwin, Adaptive Mutant" => s(
            &["Evolve", "Remove two +1/+1 counters from Darwin: He gains indestructible until end of turn."],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![IT], vec![Effect::Evolve(0)]);
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].remove_plus_counters = 2;
            },
        ),
        "Blisterpod" => s(
            &["Devoid", "When this creature dies, create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 1 }]);
            },
        ),
        "Nature's Chant" => s(&["Destroy target artifact or enchantment."], |d, _| {
            spell(d, vec![ART_ENCH], vec![Effect::Destroy(0)]);
        }),
        "Tarfire" => s(&["Tarfire deals 2 damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
        }),
        "Aarakocra Sneak" => s(&["When this creature enters, you take the initiative."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::TakeInitiative)]);
        }),
        "Oxidda Golem" => s(&["Affinity for Mountains"], |d, _| {
            d.reduction = Some(Reduction::PerYouControl("Mountain"));
        }),
        "Stream of Life" => s(&["Target player gains X life."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![run(N::X, Do::GainLife(W::Slot(0)))]);
        }),
        "Stir the Grave" => s(
            &["Return target creature card with mana value X or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter {
                    mana_value_at_most_x: true,
                    ..graveyard_cards(true, Controller::You)
                };
                spell(d, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Sokka's Sword Training" => s(
            &["Target creature gets +2/+2 until end of turn.", "Create a Clue token."],
            |d, t| {
                let clue = Effect::CreateToken { who: Who::You, def: t.clue, n: 1 };
                spell(d, vec![CREATURE], vec![pump(0, 2, 2), clue]);
            },
        ),
        "Hierophant's Chalice" => s(
            &["When this artifact enters, target opponent loses 1 life and you gain 1 life.", "{T}: Add {C}."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let drain = vec![
                    Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 },
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::Enters, vec![opponent], drain);
                d.mana = Some(ManaSource {
                    colorless: true,
                    colors: [false; 5],
                });
            },
        ),
        "Moonglove Changeling" => s(
            &["Changeling", "{B}: This creature gains deathtouch until end of turn."],
            |d, _| {
                d.changeling = true;
                activated(d, "{B}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::DEATHTOUCH }]);
            },
        ),
        // As Green Sun's Zenith's shuffle (pg_c).
        "Beacon of Destruction" => s(
            &["Beacon of Destruction deals 5 damage to any target. Shuffle Beacon of Destruction into its owner's library."],
            |d, _| {
                spell(d, vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]);
                d.shuffle_on_resolve = true;
            },
        ),
        "Long Goodbye" => s(
            &["This spell can't be countered.", "Destroy target creature or planeswalker with mana value 3 or less."],
            |d, _| {
                d.uncounterable = true;
                let small = Filter {
                    max_mana_value: Some(3),
                    ..CREATURE_OR_PLANESWALKER
                };
                spell(d, vec![small], vec![Effect::Destroy(0)]);
            },
        ),
        "Gather Courage" => s(&["Convoke", "Target creature gets +2/+2 until end of turn."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![CREATURE], vec![pump(0, 2, 2)]);
        }),
        "Horseshoe Crab" => s(&["{U}: Untap this creature."], |d, _| {
            activated(d, "{U}", false, vec![], vec![Effect::UntapSelf]);
        }),
        "Toxin Analysis" => s(
            &["Target creature gains deathtouch and lifelink until end of turn. Investigate."],
            |d, t| {
                let k = Keywords::DEATHTOUCH.with(Keywords::LIFELINK);
                spell(d, vec![CREATURE], vec![grant(0, k), Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        // As Marionette Apprentice's (pg_d1).
        "Accomplished Automaton" => s(&["Fabricate 1"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::Fabricate { n: 1, servo: t.servo }]);
        }),
        "Daredevil's Billy Club" => s(
            &[
                "When this Equipment enters, it deals 2 damage to any target and 1 damage to you.",
                "Equipped creature gets +1/+0 and has menace.",
                "Equip {2}",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter::ANY], vec![damage(2, Recipient::Target(0)), damage(1, Recipient::You)]);
                attached(d, false, 1, 0, Keywords::MENACE);
                equip(d, "{2}");
            },
        ),
        "You're Confronted by Robbers" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Stall for Time \u{2014} Tap up to three target creatures.",
                "\u{2022} Call for Aid \u{2014} Create three 1/1 white Soldier creature tokens.",
            ],
            |d, t| {
                let c = CREATURE;
                let soldiers = Effect::CreateToken { who: Who::You, def: t.grown("soldier_1_1_white"), n: 3 };
                modes(
                    d,
                    vec![
                        up_to(vec![c, c, c], vec![Effect::Tap(0), Effect::Tap(1), Effect::Tap(2)]),
                        Ability::new(vec![], vec![soldiers]),
                    ],
                );
            },
        ),
        // The Adventure half as Monster Manual's (pg_c).
        "Blessed Hippogriff // Tyr's Blessing" => s(
            &[
                "Whenever this creature attacks, target attacking creature without flying gains flying until end of turn.",
                "Omen: Target creature gains indestructible until end of turn.",
            ],
            |d, _| {
                let walker = Filter {
                    attacking: true,
                    creature_without_flying: true,
                    ..CREATURE
                };
                on(d, When::Attacks, vec![walker], vec![grant(0, Keywords::FLYING)]);
                omen(d, Ability::new(vec![CREATURE], vec![grant(0, Keywords::INDESTRUCTIBLE)]));
                d.adventure = true;
            },
        ),
        "Curious Pair // Treats to Share" => s(&["Omen: Create a Food token."], |d, t| {
            omen(d, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]));
            d.adventure = true;
        }),
        // As Collector Ouphe (pg_c).
        "Null Rod" => s(&["Activated abilities of artifacts can't be activated."], |d, _| {
            d.stops_artifact_abilities = true;
        }),
        "Tenth District Legionnaire" => s(
            &["Whenever you cast a spell that targets this creature, put a +1/+1 counter on this creature, then scry 1."],
            |d, _| {
                on(d, When::YouCastSpellTargetingThis, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::Scry { n: 1 }]);
            },
        ),
        "Displacer Beast" => s(
            &[
                "When this creature enters, venture into the dungeon.",
                "Displacement \u{2014} {3}{U}: Return this creature to its owner's hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::Venture)]);
                activated(d, "{3}{U}", false, vec![], vec![Effect::BounceSelf]);
            },
        ),
        // Sieges as Invasion of Theros (pg_d2); the back's ward as Strife Scholar's.
        "Invasion of Karsus // Refraction Elemental" => s(
            &[
                "When this Siege enters, it deals 3 damage to each creature and each planeswalker.",
                "Back: Ward\u{2014}Pay 2 life.",
                "Back: Whenever you cast a spell, this creature deals 2 damage to each opponent.",
            ],
            |d, _| {
                siege_battle(d, 4);
                on(d, When::Enters, vec![], vec![damage(3, Recipient::EachCreatureAndPlaneswalker)]);
                let b = d.back.as_mut().expect("Refraction Elemental");
                b.ward_life = Some(2);
                on(b, When::YouCast, vec![], vec![damage(2, Recipient::EachOpponent)]);
            },
        ),
        "Invasion of Ixalan // Belligerent Regisaur" => s(
            &[
                "When this Siege enters, look at the top five cards of your library. You may reveal a permanent card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Back: Whenever you cast a spell, this creature gains indestructible until end of turn.",
            ],
            |d, _| {
                siege_battle(d, 4);
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::Permanent,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
                let b = d.back.as_mut().expect("Belligerent Regisaur");
                on(b, When::YouCast, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        // The attach trigger as Thornbite Staff's (pg_lp_pa), for creatures you control.
        "Stormrider Rig" => s(
            &[
                "Equipped creature gets +1/+1.",
                "Whenever a creature you control enters, you may attach this Equipment to it.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                may(d, When::AnotherCreatureYouControlEnters, vec![IT], vec![Effect::Attach { slot: 0 }]);
                equip(d, "{2}");
            },
        ),
        // ---- batch 5 ----
        // "An opponent plays a land" as pg_d2's: a land is played only on its player's own turn.
        "Dirtcowl Wurm" => s(
            &["Whenever an opponent plays a land, put a +1/+1 counter on this creature."],
            |d, _| {
                conditional(d, When::PlayerPlaysLand, Condition::NotYourTurn, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // As Panic Spellbomb (w2_l3).
        "Horizon Spellbomb" => s(
            &[
                "{2}, {T}, Sacrifice this artifact: Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "When this artifact is put into a graveyard from the battlefield, you may pay {G}. If you do, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "{2}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].sacrifice_self = true;
                let pay = Effect::MayPay(ManaCost::parse("{G}").expect("a mana cost"));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![pay, draw(1)]);
            },
        ),
        // As Blade Splicer (blc_b): Wing Splicer is no Golem, so "other" changes nothing.
        "Wing Splicer" => s(
            &[
                "When this creature enters, create a 3/3 colorless Phyrexian Golem artifact creature token.",
                "Golem creatures you control have flying.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.golem, n: 1 }]);
                static_on(d, Scope::OtherYourSubtype("Golem"), false, Keywords::FLYING);
            },
        ),
        "Castle" => s(&["Untapped creatures you control get +0/+2."], |d, _| {
            static_on(d, Scope::YourUntappedCreatures, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").toughness = 2;
        }),
        // "A black creature card": no mana value limit in practice (99).
        "Shadow-Rite Priest" => s(
            &[
                "Other Clerics you control get +1/+1.",
                "{3}{B}{B}, {T}, Sacrifice another Cleric: Search your library for a black creature card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                lord(d, "Cleric");
                let what = SearchFor::ColoredCreatureMvAtMost(Color::Black as u8, 99);
                let n = activated(d, "{3}{B}{B}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: false })]);
                d.activated[n].sacrifice_subtype = Some("Cleric");
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Vicious Shadows" => s(
            &["Whenever a creature dies, you may have this enchantment deal damage to target player equal to the number of cards in that player's hand."],
            |d, _| {
                let hit = run(N::Hand(W::Slot(0)), Do::Damage(To::Slot(0)));
                may(d, When::AnotherCreatureDies, vec![Filter::PLAYER], vec![hit]);
            },
        ),
        // The bottom as Reito Lantern-style ToLibrary (w3_l4); "other": not this card.
        "Hoarding Recluse" => s(
            &["When this creature dies, put up to one other target card from a graveyard on the bottom of its owner's library."],
            |d, _| {
                let card = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    graveyard: Some(false),
                    other: true,
                    ..Filter::ANY
                };
                d.triggers.push(Trigger {
                    when: When::Dies,
                    ability: up_to(vec![card], vec![Effect::ToLibrary(0, false)]),
                });
            },
        ),
        // The prevention as Deflecting Palm's (pg_b), with nothing after it.
        "Righteous Aura" => s(
            &["{W}, Pay 2 life: The next time a source of your choice would deal damage to you this turn, prevent that damage."],
            |d, _| {
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![]);
                let n = activated(d, "{W}", false, vec![], vec![Effect::PreventNextFromChosenSource { trigger }]);
                d.activated[n].life = 2;
            },
        ),
        // As Tethermage's Advantage (w3_s2).
        "Arachnoid Adaptation" => s(
            &["Target creature gets +2/+2 and gains reach until end of turn. Untap it."],
            |d, _| spell(d, vec![CREATURE], vec![pump(0, 2, 2), grant(0, Keywords::REACH), Effect::UntapTarget(0)]),
        ),
        // The mill as Codex Shredder's (w2_l5).
        "Duskmantle, House of Shadow" => s(
            &["{T}: Add {C}.", "{U}{B}, {T}: Target player mills a card."],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    colors: [false; 5],
                });
                activated(d, "{U}{B}", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 1 }]);
            },
        ),
        "Runaway Boulder" => s(
            &["When this artifact enters, it deals 6 damage to target creature an opponent controls.", "Cycling {2}"],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![damage(6, Recipient::Target(0))]);
                cycling(d, "{2}");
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
    "Bond of Agony",
    "Seahunter",
    "Kinsbaile Courier",
    "Wither and Bloom",
    "Untethered Express",
    "D\u{fa}nedain Blade",
    "Walk with the Ancestors",
    "Transmogrant's Crown",
    "Sage of Days",
    "Ranger's Firebrand",
    "Molderhulk",
    "Regeneration",
    "Survive the Night",
    "Grim Discovery",
    "Death's Approach",
    "Donatello, Rad Scientist",
    "Turn to Mist",
    "Courier Griffin",
    "Tasigur's Cruelty",
    "Rain of Revelation",
    "Horror of the Broken Lands",
    "Collision // Colossus",
    "Shire Scarecrow",
    "Vedalken Infiltrator",
    "Mirrodin's Core",
    "Enervate",
    "Darwin, Adaptive Mutant",
    "Blisterpod",
    "Nature's Chant",
    "Tarfire",
    "Aarakocra Sneak",
    "Oxidda Golem",
    "Stream of Life",
    "Stir the Grave",
    "Sokka's Sword Training",
    "Hierophant's Chalice",
    "Moonglove Changeling",
    "Beacon of Destruction",
    "Long Goodbye",
    "Gather Courage",
    "Horseshoe Crab",
    "Toxin Analysis",
    "Accomplished Automaton",
    "Daredevil's Billy Club",
    "You're Confronted by Robbers",
    "Blessed Hippogriff // Tyr's Blessing",
    "Curious Pair // Treats to Share",
    "Null Rod",
    "Tenth District Legionnaire",
    "Displacer Beast",
    "Invasion of Karsus // Refraction Elemental",
    "Invasion of Ixalan // Belligerent Regisaur",
    "Stormrider Rig",
    "Dirtcowl Wurm",
    "Horizon Spellbomb",
    "Wing Splicer",
    "Castle",
    "Shadow-Rite Priest",
    "Vicious Shadows",
    "Hoarding Recluse",
    "Righteous Aura",
    "Arachnoid Adaptation",
    "Duskmantle, House of Shadow",
    "Runaway Boulder",
];
