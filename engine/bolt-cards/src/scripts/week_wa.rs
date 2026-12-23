//! Cards week 12-20, lane WA: the generated Oloro, Ageless Ascetic deck's (NL 3643) cards that
//! the CMD pool can script with existing engine pieces (card-only, no engine-core changes). Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/week_wa.rs. Keywords (flying, lifelink,
//! deathtouch) come from the oracle.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpOEffect, LpPaEffect, LpPdCheck, LpVEffect};

/// Extort (CR 702.101), as lane V's: "Whenever you cast a spell, you may pay {W/B}. If you do,
/// each opponent loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        // More than two players: each opponent loses 1 and you gain the total (replaces the next
        // two effects, the two-player drain; game/mp_pb.rs).
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

/// Prepare (game/prepare.rs): the spell half, cast as a copy while prepared.
fn prepare(d: &mut CardDef, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

/// "artifacts and/or creatures" (as wanted_core's).
const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

/// Lane O's Vows: "Enchant creature", "Enchanted creature gets +2/+2, has [keyword], and can't
/// attack you or planeswalkers you control."
fn vow(d: &mut CardDef, keyword: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, 2, 2, keyword);
    d.lp_o.enchanted_cant_attack_you = true;
}

/// "This land enters tapped.", "{T}: Add {c}.", "{T}, Sacrifice this land: Add {c}{c}." (the
/// sacrifice ability at priority, as Crystal Vein's).
fn sac_land(d: &mut CardDef, color: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[color]));
    let n = activated(d, "", true, vec![], vec![Effect::AddMana { color, n: 2 }]);
    d.activated[n].sacrifice_self = true;
}

/// "target permanent": any permanent, lands included (as pg_d3.rs).
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// Foretell (CR 702.143), as pg_d1.rs: pay {2} on your turn to exile it from hand (face up here),
/// then cast it on a later turn for its foretell cost.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// "target enchantment" (as pg_grow_r1_pb.rs).
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// The Vivid lands (as pg_grow_r3_pd.rs): enter tapped with two charge counters; `c` costs none.
fn vivid(d: &mut CardDef, c: Color) {
    d.enters_tapped = true;
    d.zones.enters_with_kind_counters = 2;
    d.mana = Some(ManaSource::of(&Color::ALL));
    d.mana_ext.colored_removes_kind_counter = true;
    d.gr_pd.charge_free_color = Some(c as u8);
}

/// An activated ability with "Discard a card" in its cost (as Monster Manual's), untargeted.
fn discard_self(d: &mut CardDef, cost: &str, tap: bool, effects: Vec<Effect>) {
    let n = activated(d, cost, tap, vec![], effects);
    d.activated[n].discard_any_card = true;
}

fn lose_each(n: i32) -> Effect {
    Effect::LoseLife {
        who: Who::EachOpponent,
        n,
    }
}

fn drain(n: i32) -> [Effect; 2] {
    [
        Effect::LoseLife {
            who: Who::EachOpponent,
            n,
        },
        Effect::GainLife { who: Who::You, n },
    ]
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Griffin Aerie's "if you gained 3 or more life this turn".
        "Indulging Patrician" => s(
            &["At the beginning of your end step, if you gained 3 or more life this turn, each opponent loses 3 life."],
            |d, _| {
                let lose = Effect::LoseLife {
                    who: Who::EachOpponent,
                    n: 3,
                };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                conditional(d, When::EndStep { your_turn_only: true }, gained, vec![], vec![lose]);
            },
        ),
        "Shroudstomper" => s(
            &["Whenever this creature enters or attacks, each opponent loses 2 life. You gain 2 life and draw a card."],
            |d, _| {
                let [lose, gain] = drain(2);
                let effects = vec![lose, gain, draw(1)];
                on(d, When::Enters, vec![], effects.clone());
                on(d, When::Attacks, vec![], effects);
            },
        ),
        // As Mentor of the Meek's "you may pay {2}. If you do, draw a card."
        "Markov Purifier" => s(
            &["At the beginning of your end step, if you gained life this turn, you may pay {2}. If you do, draw a card."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                let when = When::EndStep { your_turn_only: true };
                conditional(d, when, Condition::YouGainedLifeThisTurn, vec![], vec![pay, draw(1)]);
            },
        ),
        // The crime trigger as lane PA's "you may return this creature to its owner's hand".
        "Intimidation Campaign" => s(
            &[
                "When this enchantment enters, each opponent loses 1 life, you gain 1 life, and you draw a card.",
                "Whenever you commit a crime, you may return this enchantment to its owner's hand.",
            ],
            |d, _| {
                let [lose, gain] = drain(1);
                on(d, When::Enters, vec![], vec![lose, gain, draw(1)]);
                may(d, When::YouCommitCrime, vec![], vec![Effect::BounceSelf]);
            },
        ),
        // Extort as Tithe Drinker's; the investigate as Griffin Aerie's condition on each end step.
        "Syndicate Heavy" => s(
            &[
                "Extort",
                "At the beginning of each end step, if you gained 4 or more life this turn, investigate.",
            ],
            |d, t| {
                extort(d);
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(4);
                conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![clue]);
            },
        ),
        "Leech Collector // Bloodletting" => s(
            &["Whenever you gain life for the first time each turn, this creature becomes prepared."],
            |d, _| {
                let lose = Effect::LoseLife {
                    who: Who::EachOpponent,
                    n: 2,
                };
                prepare(d, "Bloodletting", "{B}", Ability::new(vec![], vec![lose]));
                let first = When::YouGainLifeFirstTime { your_turn_only: false };
                on(d, first, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
            },
        ),
        // "Your second main phase" as Ninja Pizza's; Sign in Blood as lane d1's.
        "Scheming Silvertongue // Sign in Blood" => s(
            &["At the beginning of your second main phase, if you gained 2 or more life this turn, this creature becomes prepared."],
            |d, _| {
                let sign = vec![
                    Effect::Draw {
                        who: Who::TargetPlayer(0),
                        n: 2,
                    },
                    Effect::LoseLife {
                        who: Who::TargetPlayer(0),
                        n: 2,
                    },
                ];
                prepare(d, "Sign in Blood", "{B}{B}", Ability::new(vec![Filter::PLAYER], sign));
                let gained = Condition::LpALifeGainedThisTurnAtLeast(2);
                let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                conditional(d, When::PostcombatMainYourTurn, gained, vec![], prepared);
            },
        ),
        // "Pay that much life" as G'raha Tia's (the trigger's amount), then draw that many.
        "Niv-Mizzet, Ghost Counsel" => s(
            &[
                "Whenever you gain life, you may pay that much life. If you do, draw that many cards.",
                "{T}: Each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::MayPayLifeAmount, Effect::DrawAmount]);
                activated(d, "", true, vec![], drain(1).to_vec());
            },
        ),
        // ---- Batch 2: Belbe (NL 1085), Chain Lightning (NL 1316), Tor Wauki (NL 182) ----
        "Pulse Tracker" | "Vicious Conquistador" => s(&["Whenever this creature attacks, each opponent loses 1 life."], |d, _| {
            on(d, When::Attacks, vec![], vec![lose_each(1)]);
        }),
        // Dash as lane d1's: the dash cost as the alternative cost.
        "Mardu Shadowspear" => s(
            &["Whenever this creature attacks, each opponent loses 1 life.", "Dash {1}{B}"],
            |d, _| {
                on(d, When::Attacks, vec![], vec![lose_each(1)]);
                d.alt_cost = Some((ManaCost::parse("{1}{B}").expect("cost"), 0));
                d.mana_ext.dash = true;
            },
        ),
        "Night Market Lookout" => s(
            &["Whenever this creature becomes tapped, each opponent loses 1 life and you gain 1 life."],
            |d, _| on(d, When::BecomesTapped, vec![], drain(1).to_vec()),
        ),
        // Ravenous Squirrel's "Sacrifice an artifact or creature" cost.
        "Dreg Recycler" => s(
            &["{T}, Sacrifice an artifact or creature: Each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let n = activated(d, "", true, vec![], drain(1).to_vec());
                d.activated[n].sacrifice_artifact_or_creature = true;
            },
        ),
        "Lampad of Death's Vigil" => s(
            &["{1}, Sacrifice a creature: Each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], drain(1).to_vec());
                d.activated[n].sacrifice_creature = true;
            },
        ),
        // As Grand Arbiter Augustin IV's tax, and an end-step drain.
        "God-Pharaoh's Statue" => s(
            &[
                "Spells your opponents cast cost {2} more to cast.",
                "At the beginning of your end step, each opponent loses 1 life.",
            ],
            |d, _| {
                d.gr_pd.opponents_spells_cost_more = 2;
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![lose_each(1)]);
            },
        ),
        // Lieutenant as Loyal Drake's.
        "Loyal Subordinate" => s(
            &["Lieutenant \u{2014} At the beginning of combat on your turn, if you control your commander, each opponent loses 3 life."],
            |d, _| conditional(d, When::BeginCombatYourTurn, Condition::ControlCommander, vec![], vec![lose_each(3)]),
        ),
        "Staff of Nin" => s(
            &["At the beginning of your upkeep, draw a card.", "{T}: This artifact deals 1 damage to any target."],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![draw(1)]);
                activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        // Annihilator as Pathrazer of Ulamog's; "attacks each combat if able" as Toski's.
        "Ulamog's Crusher" => s(&["Annihilator 2", "This creature attacks each combat if able."], |d, _| {
            d.mp_pc.role = bolt_core::MpPcRole::ThatPlayer; // multiplayer: game/mp_pc.rs
            on(d, When::Attacks, vec![], vec![Effect::SacrificePermanents { who: Who::EachOpponent, n: 2 }]);
            d.must_attack = true;
        }),
        // Living weapon as Kaldra Compleat's.
        "Drossclaw" => s(
            &[
                "Living weapon",
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature attacks, each opponent loses 1 life.",
                "Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![lose_each(1)]);
                equip(d, "{2}");
            },
        ),
        "Bladebrand" => s(&["Target creature gains deathtouch until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }, draw(1)]);
        }),
        "Expedite" => s(&["Target creature gains haste until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }, draw(1)]);
        }),
        // Sower of Chaos's "can't block this turn".
        "Renegade Tactics" => s(&["Target creature can't block this turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }, draw(1)]);
        }),
        // Overrun's trample half.
        "Crash Through" => s(&["Creatures you control gain trample until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE }, draw(1)]);
        }),
        // Heartfire Immolator's grant, on any creature.
        "Offer Immortality" => s(&["Target creature gains deathtouch and indestructible until end of turn."], |d, _| {
            let k = Keywords::DEATHTOUCH.with(Keywords::INDESTRUCTIBLE);
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: k }]);
        }),
        // Up to three targets as pg_d3's; the free cast as Rishkar's Expertise's window.
        "Baral's Expertise" => s(
            &[
                "Return up to three target artifacts and/or creatures to their owners' hands.",
                "You may cast a spell with mana value 4 or less from your hand without paying its mana cost.",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs18.leaves_at_once = true;
                let f = ARTIFACT_OR_CREATURE;
                let effects = vec![
                    Effect::Bounce(0),
                    Effect::Bounce(1),
                    Effect::Bounce(2),
                    Effect::MayCastFromHandFree { max_mv: 4 },
                ];
                d.spell = Some(up_to(vec![f, f, f], effects));
            },
        ),
        // Ral, Storm Conduit's delayed copy (trigger 0 copies the spell in `extra`), with flashback.
        "Galvanic Iteration" => s(
            &[
                "When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy.",
                "Flashback {1}{U}{R}",
            ],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                spell(d, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(0)]);
                d.flashback = ManaCost::parse("{1}{U}{R}");
            },
        ),
        // As Lavaspur Boots.
        "Winged Boots" => s(
            &["Equipped creature has flying and ward {4}.", "Equip {1}"],
            |d, _| {
                attached(d, false, 0, 0, Keywords::FLYING);
                d.enchanted_ward = ManaCost::parse("{4}");
                equip(d, "{1}");
            },
        ),
        // "Target creature that was dealt damage this turn" as Unsparing Boltcaster's filter (tdm_c).
        "Mirrodin Avenged" | "You Are Already Dead" => s(
            &["Destroy target creature that was dealt damage this turn.", "Draw a card."],
            |d, _| {
                let hurt = Filter {
                    was_dealt_damage: true,
                    ..CREATURE
                };
                spell(d, vec![hurt], vec![Effect::Destroy(0), draw(1)]);
            },
        ),
        // Oil counters as its kind counters (`Object::kind_counters`, as lane pd's oil).
        "Sawblade Scamp" => s(
            &[
                "Whenever you cast a noncreature spell, put an oil counter on this creature.",
                "{T}, Remove an oil counter from this creature: It deals 1 damage to each opponent.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", true, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        // ---- Batch 3: Eerie Augments (NL 451), Rakcity (NL 466) ----
        // As Lofty Dreams.
        "Angelic Gift" => s(
            &["Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature has flying."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![draw(1)]);
                attached(d, false, 0, 0, Keywords::FLYING);
            },
        ),
        // Curse of Opulence's recipe; its token effect takes any token (here the 2/2 black Zombie).
        "Curse of Disturbance" => s(
            &[
                "Enchant player",
                "Whenever enchanted player is attacked, create a 2/2 black Zombie creature token. Each opponent attacking that player does the same.",
            ],
            |d, t| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let zombie = Effect::LaneLpO(LpOEffect::GoldForYouAndAttackingOpponent { def: t.zombie });
                on(d, When::LpOEnchantedPlayerAttacked, vec![], vec![zombie]);
            },
        ),
        // Necrogen Communion's return, on any creature.
        "Minion's Return" => s(
            &[
                "Enchant creature",
                "When enchanted creature dies, return that card to the battlefield under your control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraUnderYourControl)]);
            },
        ),
        // Lane O's Vows.
        "Vow of Malice" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2, has intimidate, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, Keywords::INTIMIDATE),
        ),
        "Vow of Torment" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2, has menace, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, Keywords::MENACE),
        ),
        // As Squirrel Nest's granted ability, with Griselbrand's life cost.
        "Underworld Connections" => s(
            &["Enchant land", "Enchanted land has \"{T}, Pay 1 life: Draw a card.\""],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
                d.activated[n].life = 1;
            },
        ),
        // Angelic Destiny's return to hand; Great Unclean One's Plaguebearer (a grown token).
        "Nurgle's Rot" => s(
            &[
                "Enchant creature an opponent controls",
                "When enchanted creature dies, return this card to its owner's hand and you create a 1/3 black Demon creature token named Plaguebearer of Nurgle.",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![OPP_CREATURE], vec![]));
                let controller = Filter { triggering: true, ..Filter::ANY };
                let plaguebearer = Effect::CreateToken { who: Who::You, def: t.grown("plaguebearer_of_nurgle"), n: 1 };
                on(d, When::EnchantedCreatureDies, vec![controller], vec![Effect::ReturnSelfToHand, plaguebearer]);
            },
        ),
        // Crystal Vein's sacrifice ability, at priority (the automatic payer taps it for one).
        "Dwarven Ruins" => s(
            &["This land enters tapped.", "{T}: Add {R}.", "{T}, Sacrifice this land: Add {R}{R}."],
            |d, _| sac_land(d, Color::Red),
        ),
        "Ebon Stronghold" => s(
            &["This land enters tapped.", "{T}: Add {B}.", "{T}, Sacrifice this land: Add {B}{B}."],
            |d, _| sac_land(d, Color::Black),
        ),
        // As Big Score (blc_b).
        "Pirate's Pillage" => s(
            &[
                "As an additional cost to cast this spell, discard a card.",
                "Draw two cards and create two Treasure tokens.",
            ],
            |d, t| {
                d.extra_cost = Some(ExtraCost::Discard);
                spell(d, vec![], vec![draw(2), Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 }]);
            },
        ),
        // Wild Ride's pump, with flashback.
        "Reckless Charge" => s(
            &["Target creature gets +3/+0 and gains haste until end of turn.", "Flashback {2}{R}"],
            |d, _| {
                let effects = vec![Effect::Pump { slot: 0, power: 3, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::HASTE }];
                spell(d, vec![CREATURE], effects);
                d.flashback = ManaCost::parse("{2}{R}");
            },
        ),
        // As Roamer's Routine.
        "Reverberate" => s(
            &["Copy target instant or sorcery spell. You may choose new targets for the copy."],
            |d, _| {
                let spell_is = Filter { spell_instant_or_sorcery: true, ..SPELL };
                spell(d, vec![spell_is], vec![Effect::CopyTargetSpell(0)]);
            },
        ),
        // As lane d1's Spectacle impulse, plus Treasures.
        "Inspired Tinkering" => s(
            &[
                "Exile the top three cards of your library. Until the end of your next turn, you may play those cards.",
                "Create three Treasure tokens.",
            ],
            |d, t| {
                spell(d, vec![], vec![Effect::ExileTopToPlayAll(3), Effect::CreateToken { who: Who::You, def: t.treasure, n: 3 }]);
            },
        ),
        "Wall of Blood" => s(&["Pay 1 life: This creature gets +1/+1 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            d.activated[n].life = 1;
        }),
        "Patriar's Seal" => s(
            &["{T}: Add one mana of any color.", "{1}, {T}: Untap target legendary creature you control."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let legendary = Filter { legendary_only: true, ..YOUR_CREATURE };
                activated(d, "{1}", true, vec![legendary], vec![Effect::UntapTarget(0)]);
            },
        ),
        // Siege-Gang Commander's "Sacrifice a Goblin" (itself included), at priority as Crystal Vein's.
        "Skirk Prospector" => s(&["Sacrifice a Goblin: Add {R}."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }]);
            d.activated[n].sacrifice_subtype = Some("Goblin");
        }),
        // Buyback as Fanning the Flames'.
        "Searing Touch" => s(&["Buyback {4}", "Searing Touch deals 1 damage to any target."], |d, _| {
            d.kicker = ManaCost::parse("{4}");
            d.zones.buyback_mana = true;
            spell(d, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        // Spire of Industry's life-cost colored mana; Scavenger Grounds' "Sacrifice a Desert".
        "Ramunap Ruins" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add {R}.",
                "{2}{R}{R}, {T}, Sacrifice a Desert: This land deals 2 damage to each opponent.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::Red]) });
                d.mana_ext.colored_life_cost = true;
                let n = activated(d, "{2}{R}{R}", true, vec![], vec![damage(2, Recipient::EachOpponent)]);
                d.activated[n].sacrifice_subtype = Some("Desert");
            },
        ),
        "Ifnir Deadlands" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add {B}.",
                "{2}{B}{B}, {T}, Sacrifice a Desert: Put two -1/-1 counters on target creature an opponent controls. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::Black]) });
                d.mana_ext.colored_life_cost = true;
                let two = Effect::LaneLpPa(LpPaEffect::MinusCounters { slot: 0, n: 2 });
                let n = activated(d, "{2}{B}{B}", true, vec![OPP_CREATURE], vec![two]);
                d.activated[n].sacrifice_subtype = Some("Desert");
                d.activated[n].sorcery = true;
            },
        ),
        // Cycling with a life cost (lane b's cycling, Griselbrand's life). Swampwalk from the oracle.
        "Street Wraith" => s(&["Cycling\u{2014}Pay 2 life."], |d, _| {
            let n = activated(d, "", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].life = 2;
        }),
        // Aftermath as Dusk // Dawn's (blc_b); Fame as Wild Ride.
        "Claim // Fame" => s(
            &[
                "Return target creature card with mana value 2 or less from your graveyard to the battlefield.",
                "Split: Aftermath",
                "Split: Target creature gets +2/+0 and gains haste until end of turn.",
            ],
            |d, _| {
                let card = Filter { max_mana_value: Some(2), ..graveyard_cards(true, Controller::You) };
                spell(d, vec![card], vec![Effect::Reanimate(0)]);
                let fame = vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::HASTE }];
                omen(d, Ability::new(vec![CREATURE], fame));
                d.aftermath = true;
            },
        ),
        // ---- Batch 4: Explorers of the Deep (NL 1337), Cavalry Charge (NL 1338) ----
        // As Corpsejack Menace.
        "Branching Evolution" => s(
            &["If one or more +1/+1 counters would be put on a creature you control, twice that many +1/+1 counters are put on that creature instead."],
            |d, _| d.doubles_plus_counters_on_your_creatures = true,
        ),
        "Merfolk Mistbinder" => s(&["Other Merfolk you control get +1/+1."], |d, _| lord(d, "Merfolk")),
        // The tap ability as Sower of Chaos's grant ("can't be blocked this turn").
        "Merfolk Sovereign" => s(
            &["Other Merfolk creatures you control get +1/+1.", "{T}: Target Merfolk creature can't be blocked this turn."],
            |d, _| {
                lord(d, "Merfolk");
                let merfolk = Filter { subtype: Some("Merfolk"), ..CREATURE };
                activated(d, "", true, vec![merfolk], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Master of the Pearl Trident" => s(
            &["Other Merfolk creatures you control get +1/+1 and have islandwalk."],
            |d, _| {
                lord(d, "Merfolk");
                d.statics.last_mut().expect("the Merfolk static").keywords = Keywords::ISLANDWALK;
            },
        ),
        // Pestermite's tap-or-untap.
        "Merrow Reejerey" => s(
            &["Other Merfolk creatures you control get +1/+1.", "Whenever you cast a Merfolk spell, you may tap or untap target permanent."],
            |d, _| {
                lord(d, "Merfolk");
                may(d, When::YouCastSubtype("Merfolk"), vec![PERMANENT], vec![Effect::TapOrUntap(0)]);
            },
        ),
        "Knight Exemplar" => s(
            &["Other Knight creatures you control get +1/+1 and have indestructible."],
            |d, _| {
                lord(d, "Knight");
                d.statics.last_mut().expect("the Knight static").keywords = Keywords::INDESTRUCTIBLE;
            },
        ),
        "Corpse Knight" => s(&["Whenever another creature you control enters, each opponent loses 1 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![lose_each(1)]);
        }),
        "Worthy Knight" => s(&["Whenever you cast a Knight spell, create a 1/1 white Human creature token."], |d, t| {
            on(d, When::YouCastSubtype("Knight"), vec![], vec![Effect::CreateToken { who: Who::You, def: t.human, n: 1 }]);
        }),
        // As Skyclave Pick-Axe.
        "Maul of the Skyclaves" => s(
            &[
                "When this Equipment enters, attach it to target creature you control.",
                "Equipped creature gets +2/+2 and has flying and first strike.",
                "Equip {2}{W}{W}",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 2, 2, Keywords::FLYING.with(Keywords::FIRST_STRIKE));
                equip(d, "{2}{W}{W}");
            },
        ),
        // As Thriving Heath.
        "Thriving Moor" => s(
            &["This land enters tapped. As it enters, choose a color other than black.", "{T}: Add {B} or one mana of the chosen color."],
            |d, _| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.thriving_color = Some(Color::Black);
            },
        ),
        // Psychosis Crawler's P/T.
        "Tishana, Voice of Thunder" => s(
            &[
                "Tishana's power and toughness are each equal to the number of cards in your hand.",
                "You have no maximum hand size.",
                "When Tishana enters, draw a card for each creature you control.",
            ],
            |d, _| {
                d.pt_hand_size = true;
                d.no_max_hand_size = true;
                on(d, When::Enters, vec![], vec![Effect::DrawPerCreatureYouControl]);
            },
        ),
        // Lane P's per-creature "Whenever a [subtype] you control deals combat damage to a player".
        "Seafloor Oracle" => s(&["Whenever a Merfolk you control deals combat damage to a player, draw a card."], |d, _| {
            on(d, When::LpPYourSubtypeDealsCombatDamageToPlayer("Merfolk"), vec![], vec![draw(1)]);
        }),
        "Surgespanner" => s(
            &["Whenever this creature becomes tapped, you may pay {1}{U}. If you do, return target permanent to its owner's hand."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{1}{U}").expect("cost"));
                on(d, When::BecomesTapped, vec![PERMANENT], vec![pay, Effect::Bounce(0)]);
            },
        ),
        // Battle cry as Ria Ivor's; Adeline's tapped-and-attacking tokens.
        "Hero of Bladehold" => s(
            &["Battle cry", "Whenever this creature attacks, create two 1/1 white Soldier creature tokens that are tapped and attacking."],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BattleCry)]);
                on(d, When::Attacks, vec![], vec![Effect::CreateTokensTappedAndAttacking { def: t.soldier, n: 2 }]);
            },
        ),
        // "Draw that many": the combat damage as the trigger's amount (as Old Gnawbone's).
        "Cold-Eyed Selkie" => s(
            &["Whenever this creature deals combat damage to a player, you may draw that many cards."],
            |d, _| may(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::DrawAmount]),
        ),
        // Adventures (CR 715) as Cruel Somnophage's omen half.
        "Foulmire Knight // Profane Insight" => s(&["Omen: You draw a card and you lose 1 life."], |d, _| {
            omen(d, Ability::new(vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]));
            d.adventure = true;
        }),
        // As Gravedigger's cousin in scripts.rs (can't block; a creature card back to hand).
        "Order of Midnight // Alter Fate" => s(
            &["This creature can't block.", "Omen: Return target creature card from your graveyard to your hand."],
            |d, _| {
                d.cant_block = true;
                omen(d, Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]));
                d.adventure = true;
            },
        ),
        // As Resculpt, with Alrund's Epiphany's Bird and foretell.
        "Ravenform" => s(
            &[
                "Exile target artifact or creature. Its controller creates a 1/1 blue Bird creature token with flying.",
                "Foretell {U}",
            ],
            |d, t| {
                let bird = Effect::CreateToken { who: Who::ControllerOf(0), def: t.grown("bird_1_1_blue_flying"), n: 1 };
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![Effect::Exile(0), bird]);
                foretell(d, "{U}");
            },
        ),
        "Deeproot Elite" => s(
            &["Whenever another Merfolk you control enters, put a +1/+1 counter on target Merfolk you control."],
            |d, _| {
                let merfolk = Filter { subtype: Some("Merfolk"), ..YOUR_CREATURE };
                on(d, When::AnotherYouControlEntersWithSubtype("Merfolk"), vec![merfolk], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Merfolk Skydiver" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature you control.",
                "{3}{G}{U}: Proliferate.",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                activated(d, "{3}{G}{U}", false, vec![], vec![Effect::Proliferate]);
            },
        ),
        // Adapt as Scurry Oak's; the counters trigger as Herd Baloth's.
        "Benthic Biomancer" => s(
            &[
                "{1}{U}: Adapt 1.",
                "Whenever one or more +1/+1 counters are put on this creature, draw a card, then discard a card.",
            ],
            |d, _| {
                activated(d, "{1}{U}", false, vec![], vec![Effect::AdaptSelf(1)]);
                on(d, When::PlusCountersPutOnThis, vec![], vec![draw(1), Effect::Discard { who: Who::You, n: 1 }]);
            },
        ),
        // Jirina's subtype grant.
        "Valiant Knight" => s(
            &["Other Knights you control get +1/+1.", "{3}{W}{W}: Knights you control gain double strike until end of turn."],
            |d, _| {
                lord(d, "Knight");
                let grant = Effect::GrantSubtypeYouControlEot { sub: "Knight", keywords: Keywords::DOUBLE_STRIKE };
                activated(d, "{3}{W}{W}", false, vec![], vec![grant]);
            },
        ),
        // Stensia Masquerade's per-creature trigger, with the counter on that creature.
        "Exsanguinator Cavalry" => s(
            &["Whenever a Knight you control deals combat damage to a player, put a +1/+1 counter on that creature and create a Blood token."],
            |d, t| {
                let when = When::LpVYourSubtypeDealsCombatDamageToPlayerIt("Knight");
                let blood = Effect::CreateToken { who: Who::You, def: t.blood, n: 1 };
                on(d, when, vec![], vec![Effect::LaneLpV(LpVEffect::CounterOnExtra), blood]);
            },
        ),
        "Wintermoor Commander" => s(
            &[
                "Wintermoor Commander's toughness is equal to the number of Knights you control.",
                "Whenever this creature attacks, another target Knight you control gains indestructible until end of turn.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (0, 1, Some(Scale::PerYouControlSubtype("Knight")));
                let knight = Filter { subtype: Some("Knight"), other: true, ..YOUR_CREATURE };
                on(d, When::Attacks, vec![knight], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        // Mentor as Danny Pink's; the death trigger as Marchesa's.
        "Tributary Instructor" => s(
            &["Mentor", "Whenever a creature you control with a +1/+1 counter on it dies, draw a card."],
            |d, _| {
                let lesser = Filter { attacking: true, power_less_than_source: true, ..CREATURE };
                on(d, When::Attacks, vec![lesser], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.lp_pa.counter_creature_dies_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        // ---- Batch 5: Bedecked Brokers (NL 1339), Doom Prevails (NL 1334) ----
        // Modes as Abrade; Dispel's instant check; Jade-Cast Sentinel's bottom of the library.
        "Bant Charm" => s(
            &[
                "Choose one —",
                "• Destroy target artifact.",
                "• Put target creature on the bottom of its owner's library.",
                "• Counter target instant spell.",
            ],
            |d, _| {
                let instant = Filter { lp_pd_check: LpPdCheck::InstantSpell, ..SPELL };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::ToLibrary(0, false)]),
                        Ability::new(vec![instant], vec![Effect::Counter(0)]),
                    ],
                )
            },
        ),
        // The bite as Burnwillow Clearing's, after the +1/+0.
        "Brokers Charm" => s(
            &[
                "Choose one —",
                "• Target creature you control gets +1/+0 until end of turn. It deals damage equal to its power to target creature or planeswalker an opponent controls.",
                "• Destroy target enchantment.",
                "• Draw two cards.",
            ],
            |d, _| {
                let theirs = Filter { players: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                let bite = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Bite { from: 0, to: 1 }];
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE, theirs], bite),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![draw(2)]),
                    ],
                )
            },
        ),
        "Jenara, Asura of War" => s(&["{1}{W}: Put a +1/+1 counter on Jenara."], |d, _| {
            activated(d, "{1}{W}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // As Escape to the Wilds' extra land.
        "Urban Evolution" => s(&["Draw three cards. You may play an additional land this turn."], |d, _| {
            spell(d, vec![], vec![draw(3), Effect::ExtraLandThisTurn]);
        }),
        "Vivid Meadow" => s(
            &[
                "This land enters tapped with two charge counters on it.",
                "{T}: Add {W}.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| vivid(d, Color::White),
        ),
        "Roalesk, Apex Hybrid" => s(
            &[
                "When Roalesk enters, put two +1/+1 counters on another target creature you control.",
                "When Roalesk dies, proliferate, then proliferate again.",
            ],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::Enters, vec![other], vec![Effect::Counters { slot: 0, n: 2 }]);
                on(d, When::Dies, vec![], vec![Effect::Proliferate, Effect::Proliferate]);
            },
        ),
        // Keyword counters as Renew's flying counter.
        "Avenging Huntbonder" => s(
            &["Whenever this creature attacks, put a double strike counter on another target attacking creature."],
            |d, _| {
                let other = Filter { attacking: true, other: true, ..CREATURE };
                on(d, When::Attacks, vec![other], vec![Effect::KeywordCounter { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
            },
        ),
        // Dethrone as Scourge of the Throne's; Questing Beast's evasion.
        "Park Heights Maverick" => s(
            &[
                "Dethrone",
                "This creature can't be blocked by creatures with power 2 or less.",
                "Whenever this creature deals combat damage to a player or dies, proliferate.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::StopUnlessOpponentHasMostLife, Effect::CountersSelf { n: 1 }]);
                d.not_blocked_by_power_at_most = Some(2);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Proliferate]);
                on(d, When::Dies, vec![], vec![Effect::Proliferate]);
            },
        ),
        // Mayhem as Chameleon, Master of Disguise's.
        "Abomination, World Ravager" => s(&["Mayhem {4}{R}"], |d, _| {
            d.lp_pb.mayhem = ManaCost::parse("{4}{R}");
        }),
        "The Squadron Sinister" => s(
            &["Other Villains you control get +2/+2 and have flying and haste.", "Mayhem {3}{U}{R}"],
            |d, _| {
                lord(d, "Villain");
                let st = d.statics.last_mut().expect("the Villain static");
                (st.power, st.toughness, st.keywords) = (2, 2, Keywords::FLYING.with(Keywords::HASTE));
                d.lp_pb.mayhem = ManaCost::parse("{3}{U}{R}");
            },
        ),
        // Connive as Ledger Shredder's.
        "Kang, Temporal Tyrant" => s(
            &[
                "Whenever Kang attacks, he connives.",
                "Whenever you draw your second card each turn, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::ConniveSelf]);
                let drain = vec![lose_each(1), Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::YouDrawSecond, vec![], drain);
            },
        ),
        "Prowler, Clawed Thief" => s(&["Whenever another Villain you control enters, Prowler connives."], |d, _| {
            on(d, When::AnotherYouControlEntersWithSubtype("Villain"), vec![], vec![Effect::ConniveSelf]);
        }),
        // Stonybrook Banneret's subtype discount.
        "Tombstone, Career Criminal" => s(
            &[
                "When Tombstone enters, return target Villain card from your graveyard to your hand.",
                "Villain spells you cast cost {1} less to cast.",
            ],
            |d, _| {
                let villain = Filter { subtype: Some("Villain"), ..graveyard_cards(true, Controller::You) };
                on(d, When::Enters, vec![villain], vec![Effect::Bounce(0)]);
                d.lp_f.spell_discount_subtypes = &["Villain"];
            },
        ),
        // ---- Batch 6: Hashaton (NL 496) ----
        // "Discard a card" costs as Monster Manual's.
        "Olivia's Dragoon" => s(&["Discard a card: This creature gains flying until end of turn."], |d, _| {
            discard_self(d, "", false, vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
        }),
        "Patrol Hound" => s(&["Discard a card: This creature gains first strike until end of turn."], |d, _| {
            discard_self(d, "", false, vec![Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE }]);
        }),
        "Tireless Tribe" => s(&["Discard a card: This creature gets +0/+4 until end of turn."], |d, _| {
            discard_self(d, "", false, vec![Effect::PumpSelf { power: 0, toughness: 4 }]);
        }),
        "Cabal Initiate" => s(
            &[
                "Discard a card: This creature gains lifelink until end of turn.",
                "Threshold — This creature gets +1/+2 as long as there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                discard_self(d, "", false, vec![Effect::GrantSelf { keywords: Keywords::LIFELINK }]);
                threshold(d, 1, 2, Keywords::NONE);
            },
        ),
        "Seasoned Hallowblade" => s(
            &["Discard a card: Tap this creature. It gains indestructible until end of turn."],
            |d, _| {
                discard_self(d, "", false, vec![Effect::TapSelf, Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        "Mental Discipline" => s(&["{1}{U}, Discard a card: Draw a card."], |d, _| {
            discard_self(d, "{1}{U}", false, vec![draw(1)]);
        }),
        "Compulsion" => s(
            &["{1}{U}, Discard a card: Draw a card.", "{1}{U}, Sacrifice this enchantment: Draw a card."],
            |d, _| {
                discard_self(d, "{1}{U}", false, vec![draw(1)]);
                let n = activated(d, "{1}{U}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Faithful Mending" => s(
            &["You gain 2 life, draw two cards, then discard two cards.", "Flashback {1}{W}{U}"],
            |d, _| {
                let effects = vec![Effect::GainLife { who: Who::You, n: 2 }, draw(2), Effect::Discard { who: Who::You, n: 2 }];
                spell(d, vec![], effects);
                d.flashback = ManaCost::parse("{1}{W}{U}");
            },
        ),
        "The Underworld Cookbook" => s(
            &[
                "{T}, Discard a card: Create a Food token.",
                "{4}, {T}, Sacrifice this artifact: Return target creature card from your graveyard to your hand.",
            ],
            |d, t| {
                discard_self(d, "", true, vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let n = activated(d, "{4}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Avacyn, Angel of Hope.
        "The Walls of Ba Sing Se" => s(&["Other permanents you control have indestructible."], |d, _| {
            static_on(d, Scope::OtherYourPermanents, false, Keywords::INDESTRUCTIBLE)
        }),
        _ => None,
    }
}

/// Parked (need engine pieces): Commissar Severina Raine, Defiling Daemogoth, Essence Pulse,
/// Glass-Cast Heart, Grave Venerations, Kaito, Dancing Shadow, Ob Nixilis of the Black Oath, Relic
/// Vial, Restless Bloodseeker, Sigarda's Splendor, Sorin, Grim Nemesis, South Wind Avatar, Unholy
/// Annex // Ritual Chamber (see tests/week_wa.rs).
pub const WEEK_WA_SCRIPTED: &[&str] = &[
    "Indulging Patrician",
    "Shroudstomper",
    "Markov Purifier",
    "Intimidation Campaign",
    "Syndicate Heavy",
    "Leech Collector // Bloodletting",
    "Scheming Silvertongue // Sign in Blood",
    "Niv-Mizzet, Ghost Counsel",
    // Batch 2: Belbe (NL 1085), Chain Lightning (NL 1316), Tor Wauki (NL 182).
    "Pulse Tracker",
    "Vicious Conquistador",
    "Mardu Shadowspear",
    "Night Market Lookout",
    "Dreg Recycler",
    "Lampad of Death's Vigil",
    "God-Pharaoh's Statue",
    "Loyal Subordinate",
    "Staff of Nin",
    "Ulamog's Crusher",
    "Drossclaw",
    "Bladebrand",
    "Expedite",
    "Renegade Tactics",
    "Crash Through",
    "Offer Immortality",
    "Baral's Expertise",
    "Galvanic Iteration",
    "Winged Boots",
    "Mirrodin Avenged",
    "You Are Already Dead",
    "Sawblade Scamp",
    // Batch 3: Eerie Augments (NL 451), Rakcity (NL 466).
    "Angelic Gift",
    "Curse of Disturbance",
    "Minion's Return",
    "Vow of Malice",
    "Vow of Torment",
    "Underworld Connections",
    "Nurgle's Rot",
    "Dwarven Ruins",
    "Ebon Stronghold",
    "Pirate's Pillage",
    "Reckless Charge",
    "Reverberate",
    "Inspired Tinkering",
    "Wall of Blood",
    "Patriar's Seal",
    "Skirk Prospector",
    "Searing Touch",
    "Ramunap Ruins",
    "Ifnir Deadlands",
    "Street Wraith",
    "Claim // Fame",
    // Batch 4: Explorers of the Deep (NL 1337), Cavalry Charge (NL 1338).
    "Branching Evolution",
    "Merfolk Mistbinder",
    "Merfolk Sovereign",
    "Master of the Pearl Trident",
    "Merrow Reejerey",
    "Knight Exemplar",
    "Corpse Knight",
    "Worthy Knight",
    "Maul of the Skyclaves",
    "Thriving Moor",
    "Tishana, Voice of Thunder",
    "Seafloor Oracle",
    "Surgespanner",
    "Hero of Bladehold",
    "Cold-Eyed Selkie",
    "Foulmire Knight // Profane Insight",
    "Order of Midnight // Alter Fate",
    "Ravenform",
    "Deeproot Elite",
    "Merfolk Skydiver",
    "Benthic Biomancer",
    "Valiant Knight",
    "Exsanguinator Cavalry",
    "Wintermoor Commander",
    "Tributary Instructor",
    // Batch 5: Bedecked Brokers (NL 1339), Doom Prevails (NL 1334).
    "Bant Charm",
    "Brokers Charm",
    "Jenara, Asura of War",
    "Urban Evolution",
    "Vivid Meadow",
    "Roalesk, Apex Hybrid",
    "Avenging Huntbonder",
    "Park Heights Maverick",
    "Abomination, World Ravager",
    "The Squadron Sinister",
    "Kang, Temporal Tyrant",
    "Prowler, Clawed Thief",
    "Tombstone, Career Criminal",
    // Batch 6: Hashaton (NL 496).
    "Olivia's Dragoon",
    "Patrol Hound",
    "Tireless Tribe",
    "Cabal Initiate",
    "Seasoned Hallowblade",
    "Mental Discipline",
    "Compulsion",
    "Faithful Mending",
    "The Underworld Cookbook",
    "The Walls of Ba Sing Se",
];
