//! Cards push 5, lane AI: the next most-used Commander cards (pool round 7), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ai.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};

/// Count on resolution, then do it (lane C_A's counts).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "If `cond`, `then`, otherwise `otherwise`", checked as it resolves (w3_c_b's `when`).
fn branch(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "`who` may `act`. If they do, `then`." (w3_c_b's `may`).
fn may_do(who: W3cBWho, act: W3cBAct, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who,
        act,
        then: then.leak(),
        otherwise: &[],
    })
}

const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const LAND: Filter = Filter {
    lands: true,
    ..NOTHING
};

/// "[scope] get +power/+toughness [and have keywords]" as a static ability.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness) = (power, toughness);
}

/// "Enchant creature" plus a static on the enchanted creature.
fn aura(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, power, toughness, keywords);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Batch 1 ----
        "Dogged Pursuit" => s(&["At the beginning of your end step, each opponent loses 1 life and you gain 1 life."], |d, _| {
            let e = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
            on(d, When::EndStep { your_turn_only: true }, vec![], e);
        }),
        "Lucky Offering" => s(&["Destroy target artifact with mana value 3 or less. You gain 3 life."], |d, _| {
            let small = Filter { max_mana_value: Some(3), ..ARTIFACT };
            spell(d, vec![small], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        // Lane C_A's exile records the last-known controller, so `W::Slot(0)` gives the Angel to the
        // player who controlled it (not its owner, whom the move to exile makes its controller).
        "Angelic Ascension" => s(
            &["Exile target creature or planeswalker. Its controller creates a 4/4 white Angel creature token with flying."],
            |d, t| {
                let exile = W3cAEffect::Exile(On::Slot(0)).effect();
                let angel = run(N::Fixed(1), Do::Tokens { who: W::Slot(0), def: t.angel_4 });
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![exile, angel]);
            },
        ),
        "Drain the Well" => s(&["Destroy target land. You gain 2 life."], |d, _| {
            spell(d, vec![LAND], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        // The player-or-planeswalker target as Boros Charm's; the draw as Chromatic Star's.
        "Implement of Combustion" => s(
            &[
                "{R}, Sacrifice this artifact: It deals 1 damage to target player or planeswalker.",
                "When this artifact is put into a graveyard from the battlefield, draw a card.",
            ],
            |d, _| {
                let player_or_pw = Filter { creatures: false, ..Filter::ANY };
                let n = activated(d, "{R}", false, vec![player_or_pw], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        "Woodborn Behemoth" => s(&["As long as you control eight or more lands, this creature gets +4/+4 and has trample."], |d, _| {
            anthem(d, Scope::This, 4, 4, Keywords::TRAMPLE);
            d.statics.last_mut().expect("just added").condition = Some(StaticCondition::ControlLandsAtLeast(8));
        }),
        // As Perfected Theory's base P/T.
        "Gigantomancer" => s(&["{1}: Target creature you control has base power and toughness 7/7 until end of turn."], |d, _| {
            activated(d, "{1}", false, vec![YOUR_CREATURE], vec![Effect::BasePtEot { slot: 0, power: 7, toughness: 7 }]);
        }),
        // X is its power as it last existed (`N::Source` reads last-known information).
        "Raffine's Silencer" => s(
            &[
                "When this creature enters, it connives.",
                "When this creature dies, target creature an opponent controls gets -X/-X until end of turn, where X is this creature's power.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ConniveSelf]);
                let shrink = run(N::Source(Stat::Power), Do::Pump { on: On::Slot(0), power: -1, toughness: -1 });
                on(d, When::Dies, vec![OPP_CREATURE], vec![shrink]);
            },
        ),
        // Revolt's condition (w3_c_f); the Adventure flickers "under its owner's control" as w3_s3's.
        "Pegasus Guardian // Rescue the Foal" => s(
            &[
                "At the beginning of your end step, if a permanent you controlled left the battlefield this turn, create a 1/1 white Pegasus creature token with flying.",
                "Omen: Exile target creature you control, then return that card to the battlefield under its owner's control.",
            ],
            |d, t| {
                let pegasus = Effect::CreateToken { who: Who::You, def: t.grown("pegasus_1_1_white_flying"), n: 1 };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![pegasus]);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cFRevolt);
                omen(d, Ability::new(vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0)]));
                d.adventure = true;
            },
        ),
        "Searing Wind" => s(&["Searing Wind deals 10 damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(10, Recipient::Target(0))]);
        }),
        // The trample as Kodama of the West Tree's.
        "Temperamental Oozewagg" => s(&["{2}{G}: Adapt 2.", "Modified creatures you control have trample."], |d, _| {
            activated(d, "{2}{G}", false, vec![], vec![Effect::AdaptSelf(2)]);
            static_on(d, Scope::LpHModifiedYourCreatures, false, Keywords::TRAMPLE);
        }),
        // The count as Barret Wallace's; the power check as it resolves, after the pump.
        "Jor Kadeen, First Goldwarden" => s(
            &["Whenever Jor Kadeen attacks, it gets +X/+X until end of turn, where X is the number of equipped creatures you control. Then if Jor Kadeen's power is 4 or greater, draw a card."],
            |d, _| {
                let equipped = N::Permanents(W::You, What { equipped: true, ..What::CREATURE });
                let pump = run(equipped, Do::Pump { on: On::Source, power: 1, toughness: 1 });
                let big = W3cBCond::Holds(Condition::W3cHAtLeast(bolt_core::W3cHCount::SourcePower, 4));
                on(d, When::Attacks, vec![], vec![pump, branch(big, vec![draw(1)], vec![])]);
            },
        ),
        // For Mirrodin! as Kemba's Banner (t.rebel is the red 2/2 Rebel).
        "Barbed Batterfist" => s(&["For Mirrodin!", "Equipped creature gets +1/-1.", "Equip {1}"], |d, t| {
            let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
            on(d, When::Enters, vec![], vec![rebel, Effect::AttachToCreated]);
            attached(d, false, 1, -1, Keywords::NONE);
            equip(d, "{1}");
        }),
        "Fretwork Colony" => s(
            &["This creature can't block.", "At the beginning of your upkeep, put a +1/+1 counter on this creature and you lose 1 life."],
            |d, _| {
                d.cant_block = true;
                let e = vec![Effect::CountersSelf { n: 1 }, Effect::LoseLife { who: Who::You, n: 1 }];
                on(d, When::Upkeep { your_turn_only: true }, vec![], e);
            },
        ),
        // ---- Batch 2 ----
        "Scurrid Colony" => s(&["This creature gets +2/+2 as long as you control eight or more lands."], |d, _| {
            anthem(d, Scope::This, 2, 2, Keywords::NONE);
            d.statics.last_mut().expect("just added").condition = Some(StaticCondition::ControlLandsAtLeast(8));
        }),
        "Plundering Pirate" => s(&["When this creature enters, create a Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        // Descend 4 as w3_c_c's `PermanentCardsInYourGraveyard`; the target as Dundoolin Weaver's.
        "Coati Scavenger" => s(
            &["Descend 4 \u{2014} When this creature enters, if there are four or more permanent cards in your graveyard, return target permanent card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let descend = Condition::W3cC(bolt_core::effect::W3cIf::PermanentCardsInYourGraveyard(4));
                conditional(d, When::Enters, descend, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Cyclops of Eternal Fury" => s(&["Creatures you control have haste."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
        }),
        "Willow-Wind" => s(&["When this creature enters, scry 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        "Mwonvuli Acid-Moss" => s(
            &["Destroy target land. Search your library for a Forest card, put that card onto the battlefield tapped, then shuffle."],
            |d, _| {
                let forest = SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false };
                spell(d, vec![LAND], vec![Effect::Destroy(0), search(forest, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        // The nonbasic land as Wasteland's; morph as w3_d3's.
        "Dwarven Blastminer" => s(&["{2}{R}, {T}: Destroy target nonbasic land.", "Morph {R}"], |d, _| {
            let nonbasic = Filter { lands: true, nonbasic: true, ..NOTHING };
            activated(d, "{2}{R}", true, vec![nonbasic], vec![Effect::Destroy(0)]);
            d.morph = ManaCost::parse("{R}");
        }),
        "Kiora's Dambreaker" => s(&["When this creature enters, proliferate."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Proliferate]);
        }),
        "Demonic Lore" => s(
            &["When this enchantment enters, draw three cards.", "At the beginning of your end step, you lose 2 life for each card in your hand."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(3)]);
                let two_each = N::Times(2, &N::Hand(W::You));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![run(two_each, Do::LoseLife(W::You))]);
            },
        ),
        // As Change of Fortune, behind the "may".
        "Astonishing Spider-Man" => s(
            &["Whenever Astonishing Spider-Man attacks, you may discard your hand. If you do, draw a card for each card you've discarded this turn."],
            |d, _| may(d, When::Attacks, vec![], vec![Effect::YouDiscardHand, Effect::DrawPerCardYouDiscardedThisTurn]),
        ),
        "Valakut Invoker" => s(&["{8}: This creature deals 3 damage to any target."], |d, _| {
            activated(d, "{8}", false, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
        }),
        // `OtherYourSubtype` reads `has_subtype`, so changelings count.
        "Kobold Overlord" => s(&["Other Kobold creatures you control have first strike."], |d, _| {
            static_on(d, Scope::OtherYourSubtype("Kobold"), false, Keywords::FIRST_STRIKE);
        }),
        "Outlaw Medic" => s(&["When this creature dies, draw a card."], |d, _| {
            on(d, When::Dies, vec![], vec![draw(1)]);
        }),
        // Dredge as Dakmor Salvage's.
        "Moldervine Cloak" => s(&["Enchant creature", "Enchanted creature gets +3/+3.", "Dredge 2"], |d, _| {
            aura(d, 3, 3, Keywords::NONE);
            d.zones.lpg_dredge = 2;
        }),
        // ---- Batch 3 ----
        "Warleader's Helix" => s(&["Warleader's Helix deals 4 damage to any target and you gain 4 life."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(4, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 4 }]);
        }),
        // One target word: the two slots can't repeat a creature. The kicked check reads the spell's
        // `kicked` (Game::condition_holds).
        "Stall for Time" => s(
            &[
                "Kicker {1}{U}",
                "Tap up to two target creatures. If this spell was kicked, put a stun counter on each of those creatures.",
                "Draw a card.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{U}");
                let kicked = W3cBCond::Holds(Condition::Kicked);
                let e = vec![
                    branch(kicked, vec![Effect::TapAndStun(0), Effect::TapAndStun(1)], vec![Effect::Tap(0), Effect::Tap(1)]),
                    draw(1),
                ];
                d.spell = Some(up_to(vec![CREATURE; 2], e));
            },
        ),
        "Infiltrate" => s(&["Target creature can't be blocked this turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
        }),
        // As pre_pa's "is dealt damage, you gain that much life".
        "Wall of Hope" => s(&["Whenever this creature is dealt damage, you gain that much life."], |d, _| {
            on(d, When::DealtDamage, vec![], vec![Effect::GainLifeAmount]);
        }),
        // As pg_s13's cycle-trigger keyword counter.
        "Avian Oddity" => s(&["Cycling {2}{U}", "When you cycle this card, put a flying counter on target creature you control."], |d, _| {
            let n = activated(d, "{2}{U}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            on(d, When::YouCycleThis, vec![YOUR_CREATURE], vec![Effect::KeywordCounter { slot: 0, keywords: Keywords::FLYING }]);
        }),
        // "Another creature": w4_c_p910's YouSacrifice trigger looks back, so its own sacrifice
        // triggers it too, and the counter goes nowhere (it's off the battlefield), as live Lightless
        // Evangel. Cap: if it comes back before that trigger resolves (Kaya's Ghostform), the new
        // object gets the counter. The sacrificed creature is the player's pick.
        "Body Dropper" => s(
            &[
                "Whenever you sacrifice another creature, put a +1/+1 counter on this creature.",
                "{B}{R}, Sacrifice another creature: This creature gains menace until end of turn.",
            ],
            |d, _| {
                let when = When::W4cP910(bolt_core::W4cP910When::YouSacrifice { creature: true, subtypes: &[], once_each_turn: false });
                on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "{B}{R}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::MENACE }]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Reaper of the Wilds" => s(
            &[
                "Whenever another creature dies, scry 1.",
                "{B}: This creature gains deathtouch until end of turn.",
                "{1}{G}: This creature gains hexproof until end of turn.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::Scry { n: 1 }]);
                activated(d, "{B}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::DEATHTOUCH }]);
                activated(d, "{1}{G}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::HEXPROOF }]);
            },
        ),
        // As Champion of Wits, discarding that many. Cap (Champion of Wits'): "that many" is its power
        // read again for the discard, not the number of cards drawn, so a power change in between
        // (or drawing from a short library) makes the counts differ.
        "Horrid Shadowspinner" => s(
            &["Whenever this creature attacks, you may draw cards equal to its power. If you do, discard that many cards."],
            |d, _| {
                let e = vec![Effect::DrawSourcePower, run(N::Source(Stat::Power), Do::Discard(W::You))];
                may(d, When::Attacks, vec![], e);
            },
        ),
        // As Falcon's Wing Harness; the granted attack trigger as the Equipment's own
        // "whenever equipped creature attacks". Cap (live White Mage's Staff, Bear Umbra): the
        // Equipment's controller gains the life, so if the equipped creature is stolen the wrong
        // player gains it.
        "Infinity Formula" => s(
            &[
                "When this Equipment enters, attach it to target creature you control.",
                "Equipped creature gets +1/+2 and has \"Whenever this creature attacks, you gain 2 life.\"",
                "Equip {2}",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 1, 2, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                equip(d, "{2}");
            },
        ),
        "Reach for the Sky" => s(
            &["Enchant creature", "Enchanted creature gets +3/+2 and has reach.", "When this Aura is put into a graveyard from the battlefield, draw a card."],
            |d, _| {
                aura(d, 3, 2, Keywords::REACH);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        "Niblis of the Urn" => s(&["Whenever this creature attacks, you may tap target creature."], |d, _| {
            may(d, When::Attacks, vec![CREATURE], vec![Effect::Tap(0)]);
        }),
        // As w3_s10's kicked enter trigger, returning to hand.
        "Phyrexian Missionary" => s(
            &["Kicker {1}{B}", "When this creature enters, if it was kicked, return target creature card from your graveyard to your hand."],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{B}");
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::Kicked);
            },
        ),
        "Silverstrike" => s(&["Destroy target attacking creature. You gain 3 life."], |d, _| {
            let attacking = Filter { attacking: true, ..CREATURE };
            spell(d, vec![attacking], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        "Infernal Contract" => s(&["Draw four cards. You lose half your life, rounded up."], |d, _| {
            let half = N::HalfUp(&N::LifeTotal(W::You));
            spell(d, vec![], vec![draw(4), run(half, Do::LoseLife(W::You))]);
        }),
        // Cap: "Myr creatures" as Deranged Hermit's scope, by printed creature types (changelings
        // miss). t.myr is the 1/1 colorless Myr artifact creature.
        "Myr Matrix" => s(&["Myr creatures get +1/+1.", "{5}: Create a 1/1 colorless Myr artifact creature token."], |d, t| {
            anthem(d, Scope::LpJSubtypeCreatures("Myr"), 1, 1, Keywords::NONE);
            activated(d, "{5}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.myr, n: 1 }]);
        }),
        "River Sneak" => s(
            &["This creature can't be blocked.", "Whenever another Merfolk you control enters, this creature gets +1/+1 until end of turn."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                on(d, When::AnotherYouControlEntersWithSubtype("Merfolk"), vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        // ---- Batch 4 ----
        // Battalion as Frontline Medic's (w3_c_f); the pump to your attackers as lane B's.
        "General Thunderbolt Ross" => s(
            &["Battalion \u{2014} Whenever General Thunderbolt Ross and at least two other creatures attack, attacking creatures get +1/+0 until end of turn."],
            |d, _| {
                let pump = Effect::LaneLpB(bolt_core::LpBEffect::PumpAttackers { power: 1, toughness: 0 });
                on(d, When::W3cFBattalion, vec![], vec![pump]);
            },
        ),
        // Exploit as Legion Loyalist's (w3_c_f); t.zombie is the black 2/2.
        "Rakshasa Gravecaller" => s(
            &["Exploit", "When this creature exploits a creature, create two 2/2 black Zombie creature tokens."],
            |d, t| {
                on(d, When::W3cFExploitEnters, vec![], vec![Effect::LaneW3cF(bolt_core::W3cFEffect::Exploit)]);
                on(d, When::W3cFExploits, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 2 }]);
            },
        ),
        "Sapphire Drake" => s(&["Each creature you control with a +1/+1 counter on it has flying."], |d, _| {
            static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::FLYING);
        }),
        "Ravine Raider" => s(&["{1}{B}: This creature gets +1/+1 until end of turn."], |d, _| {
            activated(d, "{1}{B}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        "Trollbred Guardian" => s(&["{2}{G}: Adapt 2.", "Each creature you control with a +1/+1 counter on it has trample."], |d, _| {
            activated(d, "{2}{G}", false, vec![], vec![Effect::AdaptSelf(2)]);
            static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
        }),
        // The damaged filter as Mirrodin Avenged's.
        "Rooftop Assassin" => s(
            &["When this creature enters, destroy target creature an opponent controls that was dealt damage this turn."],
            |d, _| {
                let hurt = Filter { was_dealt_damage: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![hurt], vec![Effect::Destroy(0)]);
            },
        ),
        "Dark Banishing" => s(&["Destroy target nonblack creature. It can't be regenerated."], |d, _| {
            let nonblack = Filter { not_color: Some(Color::Black as u8), ..CREATURE };
            spell(d, vec![nonblack], vec![Effect::DestroyNoRegen(0)]);
        }),
        // Retrace as Decaying Time Loop's.
        "Flame Jab" => s(&["Flame Jab deals 1 damage to any target.", "Retrace"], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            d.mana_ext.retrace = true;
        }),
        // The pick as Render Speechless's; the tapped Powerstone as lane T's.
        "Gix's Caress" => s(
            &[
                "Target opponent reveals their hand. You choose a nonland card from it. That player discards that card.",
                "Create a tapped Powerstone token.",
            ],
            |d, t| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let stone = run(N::Fixed(1), Do::TokensTapped { def: t.powerstone });
                spell(d, vec![opponent], vec![Effect::ChooseDiscard { slot: 0 }, stone]);
            },
        ),
        "Deeproot Champion" => s(&["Whenever you cast a noncreature spell, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // The named search as Tempest Hawk's.
        "Elvish Clancaller" => s(
            &[
                "Other Elves you control get +1/+1.",
                "{4}{G}{G}, {T}: Search your library for a card named Elvish Clancaller, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                lord(d, "Elf");
                let find = search(SearchFor::Named(&["Elvish Clancaller"]), SearchTo::Battlefield { tapped: false });
                activated(d, "{4}{G}{G}", true, vec![], vec![find]);
            },
        ),
        // Menace twice on a Ninja Rogue is still menace once: two grants are exact.
        "Kaito's Pursuit" => s(
            &["Target player discards two cards. Ninjas and Rogues you control gain menace until end of turn."],
            |d, _| {
                let e = vec![
                    Effect::Discard { who: Who::TargetPlayer(0), n: 2 },
                    Effect::GrantSubtypeYouControlEot { sub: "Ninja", keywords: Keywords::MENACE },
                    Effect::GrantSubtypeYouControlEot { sub: "Rogue", keywords: Keywords::MENACE },
                ];
                spell(d, vec![Filter::PLAYER], e);
            },
        ),
        "Looming Spires" => s(
            &["This land enters tapped.", "When this land enters, target creature gets +1/+1 and gains first strike until end of turn.", "{T}: Add {R}."],
            |d, _| {
                d.enters_tapped = true;
                let e = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }];
                on(d, When::Enters, vec![CREATURE], e);
                d.mana = Some(ManaSource::of(&[Color::Red]));
            },
        ),
        "Alexi's Cloak" => s(&["Enchant creature", "Enchanted creature has shroud."], |d, _| {
            aura(d, 0, 0, Keywords::SHROUD);
        }),
        "Jewel Thief" => s(&["When this creature enters, create a Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        // "When you do" as Cavalier of Night / Skyfisher Spider: the may, then a reflexive trigger
        // whose target is chosen only after the 2 damage is dealt; declining does neither.
        "Elektra, Femme Fatale" => s(
            &["When Elektra enters, you may have her deal 2 damage to you. When you do, she deals 4 damage to target creature."],
            |d, _| {
                let hurt = may_do(W3cBWho::You, W3cBAct::Choose, vec![damage(2, Recipient::You), Effect::Reflexive(1)]);
                on(d, When::Enters, vec![], vec![hurt]);
                on(d, When::Never, vec![CREATURE], vec![damage(4, Recipient::Target(0))]); // trigger 1: "when you do"
            },
        ),
        // Venture as Dungeon Map's.
        "Bar the Gate" => s(
            &["Counter target creature or planeswalker spell. Venture into the dungeon."],
            |d, _| {
                let spell_f = Filter { creatures: true, planeswalkers: true, spells: true, ..NOTHING };
                spell(d, vec![spell_f], vec![Effect::Counter(0), Effect::Subsystem(bolt_core::SubsystemEffect::Venture)]);
            },
        ),
        // Buyback as Searing Touch's.
        "Lab Rats" => s(&["Buyback {4}", "Create a 1/1 black Rat creature token."], |d, t| {
            d.kicker = ManaCost::parse("{4}");
            d.zones.buyback_mana = true;
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.rat, n: 1 }]);
        }),
        // As pre_pb's power damage to target opponent.
        "Sif's Spearmaster" => s(&["{T}: This creature deals damage equal to its power to target opponent."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            activated(d, "", true, vec![opponent], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::DamageSourcePowerAnyTarget(0))]);
        }),
        "Soulknife Spy" => s(&["Whenever this creature deals combat damage to a player, draw a card."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
        }),
        "Wanderer's Strike" => s(&["Exile target creature, then proliferate."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Exile(0), Effect::Proliferate]);
        }),
        "Goblin Artillery" => s(&["{T}: This creature deals 2 damage to any target and 3 damage to you."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(2, Recipient::Target(0)), damage(3, Recipient::You)]);
        }),
        "Sanitation Automaton" => s(&["When this creature enters, surveil 1."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        // The discard cost as Tormenting Voice's.
        "Quarrel's End" => s(
            &["As an additional cost to cast this spell, discard a card.", "Draw two cards and create a 1/1 white Human Soldier creature token."],
            |d, t| {
                d.extra_cost = Some(ExtraCost::Discard);
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 1 };
                spell(d, vec![], vec![draw(2), soldier]);
            },
        ),
        // The land-return cost as Electric Revelation's.
        "Soratami Rainshaper" => s(
            &["{3}, Return a land you control to its owner's hand: Target creature you control gains shroud until end of turn."],
            |d, _| {
                let n = activated(d, "{3}", false, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::SHROUD }]);
                d.activated[n].return_land = true;
            },
        ),
        "Sheltering Word" => s(
            &["Target creature you control gains hexproof until end of turn. You gain life equal to that creature's toughness."],
            |d, _| {
                let e = vec![Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }, Effect::GainLifeSlotToughness(0)];
                spell(d, vec![YOUR_CREATURE], e);
            },
        ),
        "Woodland Changeling" => s(&["Changeling"], |d, _| d.changeling = true),
        "Goblin Balloon Brigade" => s(&["{R}: This creature gains flying until end of turn."], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
        }),
        "Adaptive Sporesinger" => s(
            &[
                "When this creature enters, choose one \u{2014}",
                "\u{2022} Target creature gets +2/+2 and gains vigilance until end of turn.",
                "\u{2022} Proliferate.",
            ],
            |d, _| {
                let pump = vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                on_modal(d, When::Enters, None, vec![Ability::new(vec![CREATURE], pump), Ability::new(vec![], vec![Effect::Proliferate])]);
            },
        ),
        // One target word: the two slots can't repeat a creature.
        "Sparkmage's Gambit" => s(
            &["Sparkmage's Gambit deals 1 damage to each of up to two target creatures. Those creatures can't block this turn."],
            |d, _| {
                let e = vec![
                    damage(1, Recipient::Target(0)),
                    damage(1, Recipient::Target(1)),
                    Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK },
                    Effect::Grant { slot: 1, keywords: Keywords::CANT_BLOCK },
                ];
                d.spell = Some(up_to(vec![CREATURE; 2], e));
            },
        ),
        // Bushido: two triggers for two different events (it can't both block and become blocked).
        "Silverstorm Samurai" => s(&["Bushido 1"], |d, _| {
            on(d, When::Blocks, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            on(d, When::BecomesBlocked, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        // Itself, or another Ally: two triggers for two different events. "If you do" covers the
        // counter (both under the "may").
        "Turntimber Ranger" => s(
            &["Whenever this creature or another Ally you control enters, you may create a 2/2 green Wolf creature token. If you do, put a +1/+1 counter on this creature."],
            |d, t| {
                let e = vec![Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 }, Effect::CountersSelf { n: 1 }];
                may(d, When::Enters, vec![], e.clone());
                may(d, When::AnotherYouControlEntersWithSubtype("Ally"), vec![], e);
            },
        ),
        "Spitting Earth" => s(&["Spitting Earth deals damage to target creature equal to the number of Mountains you control."], |d, _| {
            let mountains = N::Permanents(W::You, What { land: true, subtypes: &["Mountain"], ..What::ANY });
            spell(d, vec![CREATURE], vec![run(mountains, Do::Damage(To::Slot(0)))]);
        }),
        // t.grown("merfolk_1_1_blue_hexproof") is the 1/1 blue Merfolk with hexproof.
        "Aquatic Incursion" => s(
            &[
                "When this enchantment enters, create two 1/1 blue Merfolk creature tokens with hexproof.",
                "{3}{U}: Target Merfolk can't be blocked this turn.",
            ],
            |d, t| {
                let merfolk = Effect::CreateToken { who: Who::You, def: t.grown("merfolk_1_1_blue_hexproof"), n: 2 };
                on(d, When::Enters, vec![], vec![merfolk]);
                let target = Filter { subtype: Some("Merfolk"), ..CREATURE };
                activated(d, "{3}{U}", false, vec![target], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // Descend 4 as Coati Scavenger's.
        "Malamet Veteran" => s(
            &["Descend 4 \u{2014} Whenever this creature attacks, if there are four or more permanent cards in your graveyard, put a +1/+1 counter on target creature."],
            |d, _| {
                let descend = Condition::W3cC(bolt_core::effect::W3cIf::PermanentCardsInYourGraveyard(4));
                conditional(d, When::Attacks, descend, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Sultai Banner" => s(&["{T}: Add {B}, {G}, or {U}.", "{B}{G}{U}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Green, Color::Blue]));
            let n = activated(d, "{B}{G}{U}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Lorthos's freeze; one target word: the two slots can't repeat a creature.
        "Frostveil Ambush" => s(
            &["Tap up to two target creatures. Those creatures don't untap during their controller's next untap step.", "Cycling {1}"],
            |d, _| {
                d.spell = Some(up_to(vec![CREATURE; 2], vec![Effect::TapFreeze(0), Effect::TapFreeze(1)]));
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // As Spellskite's change, behind the "may".
        "Mizzium Meddler" => s(&["When this creature enters, you may change a target of target spell or ability to this creature."], |d, _| {
            let target = Filter { abilities: true, ..SPELL };
            may(d, When::Enters, vec![target], vec![Effect::ChangeATargetToSource(0)]);
        }),
        // Prowess as w3_s2's.
        "Lotus Path Djinn" | "Jeskai Windscout" => s(&["Prowess"], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        "Flight" => s(&["Enchant creature", "Enchanted creature has flying."], |d, _| {
            aura(d, 0, 0, Keywords::FLYING);
        }),
        "Psychic Membrane" => s(&["Whenever this creature blocks, you may draw a card."], |d, _| {
            may(d, When::Blocks, vec![], vec![draw(1)]);
        }),
        // Two different events, as lane PA's green spell / Forest pair.
        "Staff of the Wild Magus" => s(&["Whenever you cast a green spell or a Forest you control enters, you gain 1 life."], |d, _| {
            on(d, When::YouCastColor(4), vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            on(d, When::LpPaForestYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        // As Gandalf's divided damage.
        "Mogg Mob" => s(&["Sacrifice this creature: It deals 3 damage divided as you choose among one, two, or three targets."], |d, _| {
            let n = activated(d, "", false, vec![Filter::ANY; 3], vec![Effect::DividedDamage]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].ability.min_targets = Some(1);
            d.activated[n].ability.divide = 3;
        }),
        // The tapped creatures are the player's picks, as pre_sa's tap cost (the source may be one).
        "Siege Zombie" => s(&["Tap three untapped creatures you control: Each opponent loses 1 life."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            d.activated[n].tap_named_count = 3;
            d.activated[n].tap_named_includes_source = true;
        }),
        // ---- Batch 5 ----
        // Charge counters as Wishclaw Talisman's kind counters.
        "Tumble Magnet" => s(
            &["This artifact enters with three charge counters on it.", "{T}, Remove a charge counter from this artifact: Tap target artifact or creature."],
            |d, _| {
                d.zones.enters_with_kind_counters = 3;
                let n = activated(d, "", true, vec![Filter { artifacts: true, ..CREATURE }], vec![Effect::Tap(0)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        // As Thunder Totem (the Keyrunes).
        "Golgari Keyrune" => s(
            &["{T}: Add {B} or {G}.", "{B}{G}: This artifact becomes a 2/2 black and green Insect artifact creature with deathtouch until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &["Insect"],
                    keywords: Keywords::DEATHTOUCH,
                    colors: Some([false, false, true, false, true]),
                    artifact: true,
                    all_creature_types: false,
                };
                activated(d, "{B}{G}", false, vec![], vec![animate]);
            },
        ),
        // One "Spirit or Arcane" cast trigger (lane C's YouCast with two subtypes, as Double Down's
        // outlaws), so a Spirit Arcane spell triggers it once. The land as Arboreal Grazer's.
        "Loam Dweller" => s(
            &["Whenever you cast a Spirit or Arcane spell, you may put a land card from your hand onto the battlefield tapped."],
            |d, _| {
                const SPIRIT_OR_ARCANE: W3cCast = W3cCast { subtypes: &["Spirit", "Arcane"], ..W3cCast::of(W3cKind::Any) };
                on(d, When::W3cC(W3cWhen::YouCast(SPIRIT_OR_ARCANE)), vec![], vec![Effect::MayPutLandFromHandTapped]);
            },
        ),
        _ => None,
    }
}

pub const W5_AI_SCRIPTED: &[&str] = &[
    "Dogged Pursuit",
    "Lucky Offering",
    "Angelic Ascension",
    "Drain the Well",
    "Implement of Combustion",
    "Woodborn Behemoth",
    "Gigantomancer",
    "Raffine's Silencer",
    "Pegasus Guardian // Rescue the Foal",
    "Searing Wind",
    "Temperamental Oozewagg",
    "Jor Kadeen, First Goldwarden",
    "Barbed Batterfist",
    "Fretwork Colony",
    "Scurrid Colony",
    "Plundering Pirate",
    "Coati Scavenger",
    "Cyclops of Eternal Fury",
    "Willow-Wind",
    "Mwonvuli Acid-Moss",
    "Dwarven Blastminer",
    "Kiora's Dambreaker",
    "Demonic Lore",
    "Astonishing Spider-Man",
    "Valakut Invoker",
    "Kobold Overlord",
    "Outlaw Medic",
    "Moldervine Cloak",
    "Warleader's Helix",
    "Stall for Time",
    "Infiltrate",
    "Wall of Hope",
    "Avian Oddity",
    "Body Dropper",
    "Reaper of the Wilds",
    "Horrid Shadowspinner",
    "Infinity Formula",
    "Reach for the Sky",
    "Niblis of the Urn",
    "Phyrexian Missionary",
    "Silverstrike",
    "Infernal Contract",
    "Myr Matrix",
    "River Sneak",
    "General Thunderbolt Ross",
    "Rakshasa Gravecaller",
    "Sapphire Drake",
    "Ravine Raider",
    "Trollbred Guardian",
    "Rooftop Assassin",
    "Dark Banishing",
    "Flame Jab",
    "Gix's Caress",
    "Deeproot Champion",
    "Elvish Clancaller",
    "Kaito's Pursuit",
    "Looming Spires",
    "Alexi's Cloak",
    "Jewel Thief",
    "Elektra, Femme Fatale",
    "Bar the Gate",
    "Lab Rats",
    "Sif's Spearmaster",
    "Soulknife Spy",
    "Wanderer's Strike",
    "Goblin Artillery",
    "Sanitation Automaton",
    "Quarrel's End",
    "Soratami Rainshaper",
    "Sheltering Word",
    "Woodland Changeling",
    "Goblin Balloon Brigade",
    "Adaptive Sporesinger",
    "Sparkmage's Gambit",
    "Silverstorm Samurai",
    "Turntimber Ranger",
    "Spitting Earth",
    "Aquatic Incursion",
    "Malamet Veteran",
    "Sultai Banner",
    "Frostveil Ambush",
    "Mizzium Meddler",
    "Lotus Path Djinn",
    "Jeskai Windscout",
    "Flight",
    "Psychic Membrane",
    "Staff of the Wild Magus",
    "Mogg Mob",
    "Siege Zombie",
    "Tumble Magnet",
    "Golgari Keyrune",
    "Loam Dweller",
];
