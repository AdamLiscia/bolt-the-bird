//! Cards push 5, lane AC: the next most-used Commander cards (pool round 5), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ac.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_g::{Fx, W3cGEffect, W3cGPlus};
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassKind::{Creature, NonFlier, Subtype, Token};
use bolt_core::W4cMassTest::{NoneOf, OneOf};
use bolt_core::W4cMassWho::Everyone;
use bolt_core::{
    LpPaEffect, W3cBCond, W3cBEffect, W3cEWay, W3cFEffect, W3cHCount, W3cHEffect, W3cHKinds, W3cHSet,
    W4cMassEffect, W4cP910Condition,
};

/// Count on resolution, then do it (lane C_A's counts).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "If `cond`, `then`", checked as it resolves (w3_c_b's `when`).
fn when(cond: W3cBCond, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: &[],
    })
}

/// Lane W4cMass's "each permanent that passes `tests`": `acts` on it.
fn mass(tests: &'static [bolt_core::W4cMassTest], acts: &'static [Act]) -> Effect {
    Effect::LaneW4cMass(W4cMassEffect::All {
        who: Everyone,
        tests,
        acts,
    })
}

/// "Modular N" (CR 702.43a), as Arcbound Ravager's.
fn modular(d: &mut CardDef, n: i32) {
    d.lp_pb.w3c_h.on = true;
    d.enters_counters = Some((n, Condition::Always));
    const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
    let machine = Filter {
        artifact_cards: true,
        ..CREATURE
    };
    let share = Effect::LaneW3cH(W3cHEffect::With {
        count: W3cHCount::OnSource(W3cHKinds::PLUS),
        e: &SHARE,
    });
    may(d, When::Dies, vec![machine], vec![share]);
}

/// "Roll a d{sides}" table, as w3_c_g's.
fn table(sides: u32, rows: Vec<(u32, Vec<Effect>)>) -> Effect {
    let rows: Vec<(u32, Fx)> = rows
        .into_iter()
        .map(|(n, v)| (n, Box::leak(v.into_boxed_slice()) as Fx))
        .collect();
    Effect::LaneW3cG(W3cGEffect::RollTable {
        sides,
        plus: W3cGPlus::Nothing,
        rows: Box::leak(rows.into_boxed_slice()),
    })
}

/// "[scope] get +power/+toughness" as a static ability.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness) = (power, toughness);
}

/// "Unearth {cost}", as Perennial Behemoth's.
fn unearth(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![Effect::Unearth]);
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
}

/// "Ninjutsu {cost}", as w4_c_zonecast2's.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let ninja = Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu);
    let n = activated(d, cost, false, vec![], vec![ninja]);
    d.activated[n].lpcl_ninjutsu = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Read at cleanup (`Game::max_hand`), as Jin-Gitaxias, Core Augur's.
        "Locust Miser" => s(&["Each opponent's maximum hand size is reduced by two."], |d, _| {
            d.opponents_max_hand_minus = 2;
        }),
        "Vraska's Contempt" => s(&["Exile target creature or planeswalker. You gain 2 life."], |d, _| {
            let gain = Effect::GainLife { who: Who::You, n: 2 };
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Exile(0), gain]);
        }),
        "Library Larcenist" => s(&["Whenever this creature attacks, draw a card."], |d, _| {
            on(d, When::Attacks, vec![], vec![draw(1)]);
        }),
        // As Dig Site Inventory.
        "Homestead Courage" => s(
            &[
                "Put a +1/+1 counter on target creature you control. It gains vigilance until end of turn.",
                "Flashback {W}",
            ],
            |d, _| {
                let e = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                spell(d, vec![YOUR_CREATURE], e);
                d.flashback = ManaCost::parse("{W}");
            },
        ),
        "Tremor" => s(&["Tremor deals 1 damage to each creature without flying."], |d, _| {
            spell(d, vec![], vec![damage(1, Recipient::EachCreature { without_flying: true })]);
        }),
        "Unhallowed Phalanx" => s(&["This creature enters tapped."], |d, _| d.enters_tapped = true),
        // "Reveal it" isn't modelled (no hidden-information effect in the engine).
        "Myr Kinsmith" => s(
            &["When this creature enters, you may search your library for a Myr card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Myr"), SearchTo::Hand)]),
        ),
        // As Call to Mind.
        "Relearn" => s(&["Return target instant or sorcery card from your graveyard to your hand."], |d, _| {
            let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::Bounce(0)]);
        }),
        "Strangle" => s(&["Strangle deals 3 damage to target creature or planeswalker."], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(3, Recipient::Target(0))])
        }),
        "Thundering Rebuke" => s(&["Thundering Rebuke deals 4 damage to target creature or planeswalker."], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0))])
        }),
        "Angel's Mercy" => s(&["You gain 7 life."], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 7 }]);
        }),
        "Succumb to Temptation" => s(&["You draw two cards and you lose 2 life."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
        }),
        "Brotherhood Patriarch" => s(&["When this creature dies, each opponent loses 2 life and you gain 2 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::EachOpponent, n: 2 };
            on(d, When::Dies, vec![], vec![lose, Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        "Thorn of the Black Rose" => s(&["When this creature enters, you become the monarch."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
        }),
        "Galadhrim Guide" => s(&["When this creature enters, scry 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        // As Environmental Scientist ("reveal it" isn't modelled).
        "Skittering Surveyor" => s(
            &["When this creature enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
        ),
        "Death Ward" => s(&["Regenerate target creature."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Regenerate(0)]);
        }),
        "Rend Flesh" => s(&["Destroy target non-Spirit creature."], |d, _| {
            spell(d, vec![Filter { not_subtype: Some("Spirit"), ..CREATURE }], vec![Effect::Destroy(0)]);
        }),
        "Stern Dismissal" => s(&["Return target creature or enchantment an opponent controls to its owner's hand."], |d, _| {
            let f = Filter { enchantments: true, ..OPP_CREATURE };
            spell(d, vec![f], vec![Effect::Bounce(0)]);
        }),
        "Nylea's Forerunner" => s(&["Other creatures you control have trample."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
        }),
        // Cycling as Migration Path's.
        "Forsake the Worldly" => s(&["Exile target artifact or enchantment.", "Cycling {2}"], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Frenzied Rage" => s(&["Enchant creature", "Enchanted creature gets +2/+1 and has menace."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 1, Keywords::MENACE);
        }),
        "Prodigious Growth" => s(&["Enchant creature", "Enchanted creature gets +7/+7 and has trample."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 7, 7, Keywords::TRAMPLE);
        }),
        // ---- Batch 2 ----
        "Birthing Boughs" => s(&["{4}, {T}: Create a 2/2 colorless Shapeshifter creature token with changeling."], |d, t| {
            let token = Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_2, n: 1 };
            activated(d, "{4}", true, vec![], vec![token]);
        }),
        // Channel as Elvish Aberration's landcycling; "reveal it" isn't modelled.
        "Sunblade Samurai" => s(
            &["Channel — {2}, Discard this card: Search your library for a basic Plains card, reveal it, put it into your hand, then shuffle. You gain 2 life."],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                let e = vec![search(plains, SearchTo::Hand), Effect::GainLife { who: Who::You, n: 2 }];
                let n = activated(d, "{2}", false, vec![], e);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // Magecraft as Storm-Kiln Artist's; the doubling as Voracious Hydra's.
        "Dragonsguard Elite" => s(
            &[
                "Magecraft — Whenever you cast or copy an instant or sorcery spell, put a +1/+1 counter on this creature.",
                "{4}{G}{G}: Double the number of +1/+1 counters on this creature.",
            ],
            |d, _| {
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![Effect::CountersSelf { n: 1 }]);
                activated(d, "{4}{G}{G}", false, vec![], vec![Effect::DoubleCountersSelf]);
            },
        ),
        // The sacrifice is the player's pick, as Bontu the Glorified's.
        "Vermin Gorger" => s(&["{T}, Sacrifice another creature: Each opponent loses 2 life and you gain 2 life."], |d, _| {
            let e = vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
            let n = activated(d, "", true, vec![], e);
            d.activated[n].sacrifice_other_creature = true;
        }),
        "Squelching Leeches" => s(
            &["Squelching Leeches's power and toughness are each equal to the number of Swamps you control."],
            |d, _| {
                const SWAMPS: N = N::Permanents(W::You, What { land: true, ..What::sub(&["Swamp"]) });
                d.subsystems.w3c_a.cda = Some((Some(SWAMPS), Some(SWAMPS)));
            },
        ),
        // "Reveal it" isn't modelled.
        "Citanul Flute" => s(
            &["{X}, {T}: Search your library for a creature card with mana value X or less, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                activated(d, "{X}", true, vec![], vec![search(SearchFor::CreatureMvAtMostX, SearchTo::Hand)]);
            },
        ),
        // The total-power condition as Ruthless Instincts' (W4cP910), checked as it triggers and resolves.
        "Owlbear Shepherd" => s(
            &["At the beginning of your end step, if creatures you control have total power 8 or greater, draw a card."],
            |d, _| {
                let mut a = Ability::new(vec![], vec![draw(1)]);
                a.condition = Some(Condition::W4cP910(W4cP910Condition::YourTotalPowerAtLeast(8)));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability: a });
            },
        ),
        "Twisted Spider-Clone" => s(
            &["When this creature enters, put a +1/+1 counter on each creature you control with a +1/+1 counter on it."],
            |d, _| {
                let grown = What { plus_counter: true, ..What::CREATURE };
                on(d, When::Enters, vec![], vec![run(N::Fixed(1), Do::Counters(On::Each(W::You, grown)))]);
            },
        ),
        "Maximize Altitude" => s(&["Target creature gets +1/+1 and gains flying until end of turn.", "Jump-start"], |d, _| {
            let e = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::FLYING }];
            spell(d, vec![CREATURE], e);
            d.zones.w3c_e.ways = vec![W3cEWay::JUMP_START];
        }),
        // Two separate "up to one target"s as Dissection Practice's: one mode per choice of which to use.
        // An artifact creature may be both targets (CR 115.3).
        "Explosive Entry" => s(
            &["Destroy up to one target artifact. Put a +1/+1 counter on up to one target creature."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                        Ability::new(vec![ARTIFACT, CREATURE], vec![Effect::Destroy(0), Effect::Counters { slot: 1, n: 1 }]),
                    ],
                );
            },
        ),
        "Scrapwork Mutt" => s(
            &["When this creature enters, you may discard a card. If you do, draw a card.", "Unearth {1}{R}"],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDraw]);
                unearth(d, "{1}{R}");
            },
        ),
        "Simian Simulacrum" => s(
            &["When this creature enters, put two +1/+1 counters on target creature you control.", "Unearth {2}{G}{G}"],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                unearth(d, "{2}{G}{G}");
            },
        ),
        // t.spirit is the white 1/1 flier (Kykar's).
        "Drogskol Cavalry" => s(
            &[
                "Whenever another Spirit you control enters, you gain 2 life.",
                "{3}{W}: Create a 1/1 white Spirit creature token with flying.",
            ],
            |d, t| {
                on(d, When::AnotherYouControlEntersWithSubtype("Spirit"), vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                activated(d, "{3}{W}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
            },
        ),
        // "Other creatures": the others you control and every creature your opponents control.
        "Kaervek, the Spiteful" => s(&["Other creatures get -1/-1."], |d, _| {
            anthem(d, Scope::OtherYourCreatures, -1, -1);
            anthem(d, Scope::OpponentsCreatures, -1, -1);
        }),
        "Beyeen Veil // Beyeen Coast" => s(
            &[
                "Creatures your opponents control get -2/-0 until end of turn.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {U}.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: 0 }]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Beyeen Coast");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Coalhauler Swine" => s(&["Whenever this creature is dealt damage, it deals that much damage to each player."], |d, _| {
            on(d, When::DealtDamage, vec![], vec![run(N::Amount, Do::Damage(To::Players(W::Everyone)))]);
        }),
        "Needletooth Raptor" => s(
            &["Enrage — Whenever this creature is dealt damage, it deals 5 damage to target creature an opponent controls."],
            |d, _| on(d, When::DealtDamage, vec![OPP_CREATURE], vec![damage(5, Recipient::Target(0))]),
        ),
        "Justice Strike" => s(&["Target creature deals damage to itself equal to its power."], |d, _| {
            spell(d, vec![CREATURE], vec![run(N::Slot(0, Stat::Power), Do::DamageBy(On::Slot(0), To::Slot(0)))]);
        }),
        "Taigam's Scheming" => s(&["Surveil 5."], |d, _| spell(d, vec![], vec![Effect::Surveil { n: 5 }])),
        // As One with the Multiverse's (revealing the top card is information only).
        "Magus of the Future" => s(
            &["Play with the top card of your library revealed.", "You may play lands and cast spells from the top of your library."],
            |d, _| {
                d.lands_from_top = true;
                d.top_spells_min_mana_value = Some(0);
            },
        ),
        "Dokuchi Shadow-Walker" => s(&["Ninjutsu {3}{B}"], |d, _| ninjutsu(d, "{3}{B}")),
        // Disturb as Katilda's.
        "Lantern Bearer // Lanterns' Lift" => s(
            &[
                "Disturb {2}{U}",
                "Back: Enchant creature",
                "Back: Enchanted creature gets +1/+1 and has flying.",
                "Back: If Lanterns' Lift would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                d.lp_dk.disturb = ManaCost::parse("{2}{U}");
                let b = d.back.as_mut().expect("Lanterns' Lift");
                b.aura = true;
                b.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(b, false, 1, 1, Keywords::FLYING);
                b.lp_dk.exile_instead_of_graveyard = true;
            },
        ),
        // The division as Verdurous Gearhulk's, with the "may".
        "Jugan, the Rising Star" => s(
            &["When Jugan dies, you may distribute five +1/+1 counters among any number of target creatures."],
            |d, _| {
                let mut five = up_to(vec![CREATURE; 5], vec![Effect::DividedCounters]).optional();
                five.divide = 5;
                d.triggers.push(Trigger { when: When::Dies, ability: five });
            },
        ),
        "Insufferable Balladeer" => s(
            &["Vicious Mockery — When this creature enters, target creature an opponent controls can't block this turn. Goad it."],
            |d, _| {
                let e = vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }, Effect::Goad(0)];
                on(d, When::Enters, vec![OPP_CREATURE], e);
            },
        ),
        "Agent of the Fates" => s(
            &["Heroic — Whenever you cast a spell that targets this creature, each opponent sacrifices a creature of their choice."],
            |d, _| {
                on(d, When::YouCastSpellTargetingThis, vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        // Presence of Gond's granted ability, Minion's Return's return.
        "Shade's Form" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"{B}: This creature gets +1/+1 until end of turn.\"",
                "When enchanted creature dies, return that card to the battlefield under your control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let n = activated(d, "{B}", false, vec![], vec![Effect::PumpAttached { power: 1, toughness: 1 }]);
                d.activated[n].granted_to_attached = true;
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraUnderYourControl)]);
            },
        ),
        "Elvish Dreadlord" => s(
            &["When this creature dies, non-Elf creatures get -3/-3 until end of turn.", "Encore {5}{B}{B}"],
            |d, _| {
                let shrink = W4cMassEffect::All {
                    who: Everyone,
                    tests: &[OneOf(&[Creature]), NoneOf(&[Subtype("Elf")])],
                    acts: &[Act::Pump(-3, -3)],
                };
                on(d, When::Dies, vec![], vec![Effect::LaneW4cMass(shrink)]);
                renew(d, "{5}{B}{B}", vec![], vec![Effect::LaneW3cF(W3cFEffect::Encore)]);
            },
        ),
        // ---- Batch 3 ----
        // The intervening "if" as a count of your other Wolves and Werewolves (changelings included).
        "Packsong Pup" => s(
            &[
                "At the beginning of combat on your turn, if you control another Wolf or Werewolf, put a +1/+1 counter on this creature.",
                "When this creature dies, you gain life equal to its power.",
            ],
            |d, _| {
                const PACK: Filter = Filter { other: true, subtypes_any: &["Wolf", "Werewolf"], ..YOUR_CREATURE };
                let mut a = Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]);
                a.condition = Some(Condition::W3cHAtLeast(W3cHCount::Size(W3cHSet::Filter(&PACK)), 1));
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: a });
                // Its last-known power (CR 608.2h).
                on(d, When::Dies, vec![], vec![run(N::Source(Stat::Power), Do::GainLife(W::You))]);
            },
        ),
        "Chilling Trap" => s(&["Target creature gets -4/-0 until end of turn. If you control a Wizard, draw a card."], |d, _| {
            let wizard = when(W3cBCond::Holds(Condition::ControlSubtypeAtLeast("Wizard", 1)), vec![draw(1)]);
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -4, toughness: 0 }, wizard]);
        }),
        // Spectacle as Light Up the Stage's.
        "Spawn of Mayhem" => s(
            &[
                "Spectacle {1}{B}{B}",
                "At the beginning of your upkeep, this creature deals 1 damage to each player. Then if you have 10 or less life, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{1}{B}{B}").expect("cost"), 0));
                d.mana_ext.spectacle = true;
                let low = W3cBCond::Not(Box::leak(Box::new(W3cBCond::Holds(Condition::LifeAtLeast(11)))));
                let grow = when(low, vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![damage(1, Recipient::EachPlayer), grow]);
            },
        ),
        "Chandra's Pyreling" => s(
            &["Whenever a source you control deals noncombat damage to an opponent, this creature gets +1/+0 and gains double strike until end of turn."],
            |d, _| {
                let e = vec![Effect::PumpSelf { power: 1, toughness: 0 }, Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE }];
                on(d, When::YourSourceDealsNoncombatDamageToOpponent, vec![], e);
            },
        ),
        "Arcbound Shikari" => s(
            &["When this creature enters, put a +1/+1 counter on each other artifact creature you control.", "Modular 2"],
            |d, _| {
                let others = What { artifact_creature: true, other: true, ..What::ANY };
                on(d, When::Enters, vec![], vec![run(N::Fixed(1), Do::Counters(On::Each(W::You, others)))]);
                modular(d, 2);
            },
        ),
        "Cartouche of Ambition" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, you may put a -1/-1 counter on target creature.",
                "Enchanted creature gets +1/+1 and has lifelink.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                may(d, When::Enters, vec![CREATURE], vec![Effect::MinusCounter(0)]);
                attached(d, false, 1, 1, Keywords::LIFELINK);
            },
        ),
        "Bloodline Culling" => s(
            &[
                "Choose one —",
                "• Target creature gets -5/-5 until end of turn.",
                "• Creature tokens get -2/-2 until end of turn.",
            ],
            |d, _| {
                let tokens = mass(&[OneOf(&[Creature]), OneOf(&[Token])], &[Act::Pump(-2, -2)]);
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: -5, toughness: -5 }]),
                        Ability::new(vec![], vec![tokens]),
                    ],
                );
            },
        ),
        "Spread the Sickness" => s(&["Destroy target creature, then proliferate."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::Proliferate]);
        }),
        // Its last-known information deals the damage (CR 113.7a).
        "Cinder Elemental" => s(&["{X}{R}, {T}, Sacrifice this creature: It deals X damage to any target."], |d, _| {
            let n = activated(d, "{X}{R}", true, vec![Filter::ANY], vec![run(N::X, Do::Damage(To::Slot(0)))]);
            d.activated[n].sacrifice_self = true;
        }),
        // Living weapon as Kaldra Compleat's.
        "Mandibular Kite" => s(
            &["Living weapon", "Equipped creature gets +1/+1 and has flying.", "Equip {3}{W}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::FLYING);
                equip(d, "{3}{W}");
            },
        ),
        // The granted trigger, carried by the enchantment while threshold holds.
        "Hunting Grounds" => s(
            &["Threshold — As long as there are seven or more cards in your graveyard, this enchantment has \"Whenever an opponent casts a spell, you may put a creature card from your hand onto the battlefield.\""],
            |d, _| conditional(d, When::OpponentCasts, Condition::Threshold, vec![], vec![Effect::MayPutCreatureFromHand]),
        ),
        "Deluge" => s(&["Tap all creatures without flying."], |d, _| {
            spell(d, vec![], vec![mass(&[OneOf(&[Creature]), OneOf(&[NonFlier])], &[Act::Tap])]);
        }),
        // ---- Batch 4 ----
        "Soul Read" => s(
            &["Choose one —", "• Counter target spell unless its controller pays {4}.", "• Draw two cards."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 4, 4)]),
                        Ability::new(vec![], vec![draw(2)]),
                    ],
                );
            },
        ),
        // As Buried Ruin's.
        "Salvage Scout" => s(
            &["{W}, Sacrifice this creature: Return target artifact card from your graveyard to your hand."],
            |d, _| {
                let artifact_card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{W}", false, vec![artifact_card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Stensia Bloodhall's.
        "Goblin Fireslinger" => s(&["{T}: This creature deals 1 damage to target player or planeswalker."], |d, _| {
            let player_or_pw = Filter { creatures: false, ..Filter::ANY };
            activated(d, "", true, vec![player_or_pw], vec![damage(1, Recipient::Target(0))]);
        }),
        "Sugar Rush" => s(&["Target creature gets +3/+0 until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 0 }, draw(1)]);
        }),
        "Darksteel Pendant" => s(&["{1}, {T}: Scry 1."], |d, _| {
            activated(d, "{1}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        // As Slobad's cost, with Afterthought Sentry's effect.
        "Thermal Navigator" => s(&["Sacrifice an artifact: This creature gains flying until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
            d.activated[n].sacrifice_artifact = true;
        }),
        "Study" => s(&["This land enters tapped.", "{T}: Add {W} or {U}.", "{4}, {T}: Investigate."], |d, t| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
            activated(d, "{4}", true, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        // Vivid lands' charge counters, with no free colour.
        "Sphere of the Suns" => s(
            &[
                "This artifact enters tapped and with three charge counters on it.",
                "{T}, Remove a charge counter from this artifact: Add one mana of any color.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.zones.enters_with_kind_counters = 3;
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.colored_removes_kind_counter = true;
            },
        ),
        "Rishadan Port" => s(&["{T}: Add {C}.", "{1}, {T}: Tap target land."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            activated(d, "{1}", true, vec![land], vec![Effect::Tap(0)]);
        }),
        // As Voyaging Satyr.
        "Blossom Dryad" => s(&["{T}: Untap target land."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            activated(d, "", true, vec![land], vec![Effect::UntapTarget(0)]);
        }),
        "Madame Hydra, Reanimated" => s(
            &[
                "Madame Hydra gets +1/+1 for each creature card in your graveyard.",
                "Whenever Madame Hydra enters or attacks, mill two cards.",
            ],
            |d, _| {
                d.pt_per_graveyard_creature = true;
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
            },
        ),
        // As Seal of Primordium.
        "Sylvok Replica" => s(&["{G}, Sacrifice this creature: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "{G}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Mikaeus, the Lunarch.
        "Big Bertha" => s(
            &["Big Bertha enters with X +1/+1 counters on her.", "{1}{G}, {T}: Put a +1/+1 counter on Big Bertha."],
            |d, _| {
                d.enters_with_x_counters = true;
                activated(d, "{1}{G}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Join the Dance" => s(&["Create two 1/1 white Human creature tokens.", "Flashback {3}{G}{W}"], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.human, n: 2 }]);
            d.flashback = ManaCost::parse("{3}{G}{W}");
        }),
        // ---- Batch 5 ----
        "Ruin Rat" => s(&["When this creature dies, exile target card from an opponent's graveyard."], |d, _| {
            on(d, When::Dies, vec![graveyard_cards(false, Controller::Opponent)], vec![Effect::Exile(0)]);
        }),
        // Escape as Ox of Agonas.
        "Phoenix of Ash" => s(
            &[
                "{2}{R}: This creature gets +2/+0 until end of turn.",
                "Escape—{2}{R}{R}, Exile three other cards from your graveyard.",
                "This creature escapes with a +1/+1 counter on it.",
            ],
            |d, _| {
                activated(d, "{2}{R}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
                d.mana_ext.escape = Some((ManaCost::parse("{2}{R}{R}").expect("cost"), 3, 1));
            },
        ),
        "The Immortal Weapons" => s(
            &[
                "When The Immortal Weapons enter, return target instant or sorcery card from your graveyard to your hand.",
                "Whenever you cast a noncreature spell, target creature gets +2/+0 and gains menace until end of turn.",
            ],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                let menace = Effect::Grant { slot: 0, keywords: Keywords::MENACE };
                on(d, When::YouCastNoncreature, vec![CREATURE], vec![pump, menace]);
            },
        ),
        // As Lantern Scout.
        "Resolute Blademaster" => s(
            &["Rally — Whenever this creature or another Ally you control enters, creatures you control gain double strike until end of turn."],
            |d, _| {
                let all = Effect::GrantAll { who: Who::You, keywords: Keywords::DOUBLE_STRIKE };
                on(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![all]);
            },
        ),
        "Minotaur, Roxxon CEO" => s(
            &["Whenever Minotaur, Roxxon CEO or another nontoken creature dies, you create a 2/1 black Villain creature token with menace."],
            |d, t| {
                let villain = Effect::CreateToken { who: Who::You, def: t.grown("villain_2_1_black_menace"), n: 1 };
                on(d, When::Dies, vec![], vec![villain]);
                on(d, When::AnotherNontokenCreatureDies, vec![], vec![villain]);
            },
        ),
        "Molten Monstrosity" => s(
            &["This spell costs {X} less to cast, where X is the greatest power among creatures you control."],
            |d, _| d.reduction = Some(Reduction::GreatestPowerAmongYourCreatures),
        ),
        // As Barrenton Medic's shield.
        "Bandage" => s(&["Prevent the next 1 damage that would be dealt to any target this turn.", "Draw a card."], |d, _| {
            let shield = Effect::GrowPd(bolt_core::GrowPdEffect::PreventNextToAnyTarget { slot: 0, n: 1 });
            spell(d, vec![Filter::ANY], vec![shield, draw(1)]);
        }),
        "Rush of Blood" => s(&["Target creature gets +X/+0 until end of turn, where X is its power."], |d, _| {
            let pump = run(N::Slot(0, Stat::Power), Do::Pump { on: On::Slot(0), power: 1, toughness: 0 });
            spell(d, vec![CREATURE], vec![pump]);
        }),
        // An intervening "if": checked as it triggers and as it resolves.
        "Tidecaller Mentor" => s(
            &["Threshold — When this creature enters, if there are seven or more cards in your graveyard, return up to one target nonland permanent to its owner's hand."],
            |d, _| {
                let nonland = Filter { players: false, creatures: false, planeswalkers: false, nonland_permanents: true, ..Filter::ANY };
                let mut ability = up_to(vec![nonland], vec![Effect::Bounce(0)]);
                ability.condition = Some(Condition::Threshold);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        // As Gandalf, Spark Starter's, on a sorcery.
        "Arc Lightning" => s(&["Arc Lightning deals 3 damage divided as you choose among one, two, or three targets."], |d, _| {
            let mut a = Ability::new(vec![Filter::ANY; 3], vec![Effect::DividedDamage]);
            a.min_targets = Some(1);
            a.divide = 3;
            d.spell = Some(a);
        }),
        "Perilous Myr" => s(&["When this creature dies, it deals 2 damage to any target."], |d, _| {
            on(d, When::Dies, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
        }),
        // As Auriok Champion's protection (WUBRG order).
        "Oversoul of Dusk" => s(&["Protection from blue, from black, and from red"], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [false, true, true, true, false];
        }),
        "Haazda Marshal" => s(
            &["Whenever this creature and at least two other creatures attack, create a 1/1 white Soldier creature token with lifelink."],
            |d, t| on(d, When::W3cFBattalion, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier_lifelink, n: 1 }]),
        ),
        // The delayed trigger as Scarblade's Malice's.
        "Felonious Rage" => s(
            &["Target creature you control gets +2/+0 and gains haste until end of turn. When that creature dies this turn, create a 2/2 white and blue Detective creature token."],
            |d, t| {
                let n = d.triggers.len();
                spell(
                    d,
                    vec![YOUR_CREATURE],
                    vec![
                        Effect::Pump { slot: 0, power: 2, toughness: 0 },
                        Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                        Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: n },
                    ],
                );
                let detective = Effect::CreateToken { who: Who::You, def: t.grown("detective_2_2_white_blue"), n: 1 };
                on(d, When::Never, vec![], vec![detective]);
            },
        ),
        // As Looter il-Kor.
        "Thieving Magpie" => s(&["Whenever this creature deals damage to an opponent, draw a card."], |d, _| {
            on(d, When::DealsDamageToOpponent, vec![], vec![draw(1)]);
        }),
        // "Reveal" isn't modelled; the take is optional, the rest go to the bottom in your order.
        "Adventurous Impulse" => s(
            &["Look at the top three cards of your library. You may reveal a creature or land card from among them and put it into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::CreatureOrLand, chosen_to: LookTo::Hand, rest_to: LookRest::LpGuBottomAnyOrder };
                spell(d, vec![], vec![look]);
            },
        ),
        // Oil counters as Sawblade Scamp's kind counters.
        "Rustvine Cultivator" => s(
            &["{T}: Put an oil counter on this creature.", "{T}, Remove an oil counter from this creature: Untap target land."],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1)]);
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                let n = activated(d, "", true, vec![land], vec![Effect::UntapTarget(0)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        // As Academy Ruins, paid with a +1/+1 counter (w3_c_h's remove cost).
        "Arcbound Reclaimer" => s(
            &["Remove a +1/+1 counter from this creature: Put target artifact card from your graveyard on top of your library.", "Modular 2"],
            |d, _| {
                modular(d, 2);
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "", false, vec![card], vec![Effect::ToLibrary(0, true)]);
                d.activated[n].w3c_h.remove = Some((W3cHKinds::PLUS, 1));
            },
        ),
        "Agent of Erebos" => s(
            &["Constellation — Whenever this creature or another enchantment you control enters, exile target player's graveyard."],
            |d, _| on(d, When::EnchantmentYouControlEnters, vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]),
        ),
        // Madness as Call to the Netherworld's.
        "Just the Wind" => s(&["Return target creature to its owner's hand.", "Madness {U}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Bounce(0)]);
            d.mana_ext.madness = ManaCost::parse("{U}");
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        // As Ascendant Dustspeaker's "another target creature you control".
        "Foggy Nelson, On Retainer" => s(
            &["When Foggy Nelson enters, put a +1/+1 counter on another target creature you control. It gains hexproof until end of turn."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let hexproof = Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF };
                on(d, When::Enters, vec![another], vec![Effect::Counters { slot: 0, n: 1 }, hexproof]);
            },
        ),
        // ---- Batch 6 ----
        "Thundersteel Colossus" => s(&["Crew 2"], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 2;
        }),
        // Devoid as Unfathomable Truths'.
        "Hope-Ender Coatl" => s(
            &["Devoid", "When you cast this spell, counter target spell an opponent controls unless they pay {1}."],
            |d, _| {
                d.colors = [false; 5];
                let theirs = Filter { controller: Controller::Opponent, ..SPELL };
                on(d, When::CastThisSpell, vec![theirs], vec![Effect::CounterUnlessPays(0, 1, 1)]);
            },
        ),
        "Ferocification" => s(
            &[
                "At the beginning of combat on your turn, choose one —",
                "• Target creature you control gets +2/+0 until end of turn.",
                "• Target creature you control gains menace and haste until end of turn.",
            ],
            |d, _| {
                let modes = vec![
                    Ability::new(vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]),
                    Ability::new(vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::MENACE.with(Keywords::HASTE) }]),
                ];
                on_modal(d, When::BeginCombatYourTurn, None, modes);
            },
        ),
        // As Case of the Ransacked Lab.
        "Case of the Crimson Pulse" => s(
            &[
                "When this Case enters, discard a card, then draw two cards.",
                "To solve — You have no cards in hand.",
                "Solved — At the beginning of your upkeep, discard your hand, then draw two cards.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![discard(1), draw(2)]);
                let to_solve = Condition::Both(Box::new(Condition::CaseUnsolved), Box::new(Condition::HandSizeExactly(0)));
                conditional(d, When::EndStep { your_turn_only: true }, to_solve, vec![], vec![Effect::SolveCase]);
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::CaseSolved, vec![], vec![Effect::YouDiscardHand, draw(2)]);
            },
        ),
        // A d20 table as w3_c_g's.
        "Contact Other Plane" => s(
            &["Roll a d20.", "1—9 | Draw two cards.", "10—19 | Scry 2, then draw two cards.", "20 | Scry 3, then draw three cards."],
            |d, _| {
                let rows = vec![
                    (1, vec![draw(2)]),
                    (10, vec![Effect::Scry { n: 2 }, draw(2)]),
                    (20, vec![Effect::Scry { n: 3 }, draw(3)]),
                ];
                spell(d, vec![], vec![table(20, rows)]);
            },
        ),
        // Lane F's subtype discount, once per spell (a Treefolk Shaman costs {1} less, not {2}).
        "Bosk Banneret" => s(&["Treefolk spells and Shaman spells you cast cost {1} less to cast."], |d, _| {
            d.lp_f.spell_discount_subtypes = &["Treefolk", "Shaman"];
        }),
        _ => None,
    }
}

pub const W5_AC_SCRIPTED: &[&str] = &[
    "Locust Miser",
    "Vraska's Contempt",
    "Library Larcenist",
    "Homestead Courage",
    "Tremor",
    "Unhallowed Phalanx",
    "Myr Kinsmith",
    "Relearn",
    "Strangle",
    "Thundering Rebuke",
    "Angel's Mercy",
    "Succumb to Temptation",
    "Brotherhood Patriarch",
    "Thorn of the Black Rose",
    "Galadhrim Guide",
    "Skittering Surveyor",
    "Death Ward",
    "Rend Flesh",
    "Stern Dismissal",
    "Nylea's Forerunner",
    "Forsake the Worldly",
    "Frenzied Rage",
    "Prodigious Growth",
    "Birthing Boughs",
    "Sunblade Samurai",
    "Dragonsguard Elite",
    "Vermin Gorger",
    "Squelching Leeches",
    "Citanul Flute",
    "Owlbear Shepherd",
    "Twisted Spider-Clone",
    "Maximize Altitude",
    "Explosive Entry",
    "Scrapwork Mutt",
    "Simian Simulacrum",
    "Drogskol Cavalry",
    "Kaervek, the Spiteful",
    "Beyeen Veil // Beyeen Coast",
    "Coalhauler Swine",
    "Needletooth Raptor",
    "Justice Strike",
    "Taigam's Scheming",
    "Magus of the Future",
    "Dokuchi Shadow-Walker",
    "Lantern Bearer // Lanterns' Lift",
    "Jugan, the Rising Star",
    "Insufferable Balladeer",
    "Agent of the Fates",
    "Shade's Form",
    "Elvish Dreadlord",
    "Packsong Pup",
    "Chilling Trap",
    "Spawn of Mayhem",
    "Chandra's Pyreling",
    "Arcbound Shikari",
    "Cartouche of Ambition",
    "Bloodline Culling",
    "Spread the Sickness",
    "Cinder Elemental",
    "Mandibular Kite",
    "Hunting Grounds",
    "Deluge",
    "Soul Read",
    "Salvage Scout",
    "Goblin Fireslinger",
    "Sugar Rush",
    "Darksteel Pendant",
    "Thermal Navigator",
    "Study",
    "Sphere of the Suns",
    "Rishadan Port",
    "Blossom Dryad",
    "Madame Hydra, Reanimated",
    "Sylvok Replica",
    "Big Bertha",
    "Join the Dance",
    "Ruin Rat",
    "Phoenix of Ash",
    "The Immortal Weapons",
    "Resolute Blademaster",
    "Minotaur, Roxxon CEO",
    "Molten Monstrosity",
    "Bandage",
    "Rush of Blood",
    "Tidecaller Mentor",
    "Arc Lightning",
    "Perilous Myr",
    "Oversoul of Dusk",
    "Haazda Marshal",
    "Felonious Rage",
    "Thieving Magpie",
    "Adventurous Impulse",
    "Rustvine Cultivator",
    "Arcbound Reclaimer",
    "Agent of Erebos",
    "Just the Wind",
    "Foggy Nelson, On Retainer",
    "Thundersteel Colossus",
    "Hope-Ender Coatl",
    "Ferocification",
    "Case of the Crimson Pulse",
    "Contact Other Plane",
    "Bosk Banneret",
];
