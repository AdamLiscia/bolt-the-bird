//! Cards push 5, lane V: the next most-used Commander cards (pool round 3), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_v.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{LpPaEffect, LpPdEffect, LpUEffect, W3cBCond, W3cBEffect, W3cIf};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
};
use bolt_core::game::w3c_a::{W3cAWhat as What, W3cAWho as W};
use bolt_core::game::w3c_g::W3cGWhen;
use bolt_core::{LpPdCheck, ProtectionSpares, W4cP910What, W4cP910When};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Target ... another target": the pair only differs (as Ral Zarek's, w3_c_g).
const FIRST_OF_TWO: u8 = 0x16;
const SECOND_OF_TWO: u8 = 0x06;

/// "Unearth {cost}" (as Perennial Behemoth, pg_b).
fn unearth(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![Effect::Unearth]);
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
}

/// "Creatures ... get +P/+T" (as w3_l7's anthem).
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

/// "That creature": the trigger's creature (as w4_c_p910's).
const IT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "Two or more other creatures": three or more creatures with this one (as w3_s11's).
        "Platoon Dispenser" => s(
            &[
                "At the beginning of your end step, if you control two or more other creatures, draw a card.",
                "{3}{W}: Create a 1/1 colorless Soldier artifact creature token.",
                "Unearth {2}{W}{W}",
            ],
            |d, t| {
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::LpJControlCreaturesAtLeast(3), vec![], vec![draw(1)]);
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier_artifact, n: 1 };
                activated(d, "{3}{W}", false, vec![], vec![soldier]);
                unearth(d, "{2}{W}{W}");
            },
        ),
        // The life loss reads the controller before the bounce moves the card (as Inevitable Defeat).
        "Vapor Snag" => s(&["Return target creature to its owner's hand. Its controller loses 1 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::ControllerOf(0), n: 1 };
            spell(d, vec![CREATURE], vec![lose, Effect::Bounce(0)]);
        }),
        "Hurricane" => s(&["Hurricane deals X damage to each creature with flying and each player."], |d, _| {
            spell(d, vec![], vec![Effect::DamageX { to: Recipient::FliersAndEachPlayer }]);
        }),
        "Pressure Point" => s(&["Tap target creature.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Tap(0), draw(1)]);
        }),
        "Knights of Dol Amroth" => s(
            &["Whenever you draw your second card each turn, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Sunbeam Spellbomb" => s(
            &["{W}, Sacrifice this artifact: You gain 5 life.", "{1}, Sacrifice this artifact: Draw a card."],
            |d, _| {
                let n = activated(d, "{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Fall of the Hammer (w3_c_a), the second a creature, planeswalker or battle (Shatter the Source).
        "Cosmic Hunger" => s(
            &["Target creature you control deals damage equal to its power to another target creature, planeswalker, or battle."],
            |d, _| {
                let first = Filter { lp_pd_pair: FIRST_OF_TWO, ..YOUR_CREATURE };
                let second = Filter {
                    lp_pd_pair: SECOND_OF_TWO,
                    lp_pd_check: LpPdCheck::OrBattle,
                    ..CREATURE_OR_PLANESWALKER
                };
                spell(d, vec![first, second], vec![run(N::It(Stat::Power), Do::DamageBy(On::Slot(0), To::Slot(1)))]);
            },
        ),
        "Go Forth" => s(
            &[
                "Choose one —",
                "• Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "• Target creature gets +2/+2 until end of turn.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]),
                    ],
                )
            },
        ),
        // "Target Wolf or Werewolf": any permanent with either type (as Ezekiel Sims's Spider).
        "Howling Moon" => s(
            &[
                "At the beginning of combat on your turn, target Wolf or Werewolf you control gets +2/+2 until end of turn.",
                "Whenever an opponent casts their second spell each turn, create a 2/2 green Wolf creature token.",
            ],
            |d, t| {
                let wolf = Filter { creatures: false, any_permanent: true, subtypes_any: &["Wolf", "Werewolf"], ..YOUR_CREATURE };
                on(d, When::BeginCombatYourTurn, vec![wolf], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
                let token = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                on(d, When::OpponentCastsSecondSpell, vec![], vec![token]);
            },
        ),
        // Two mana of any colours as Thornvault Forager's; the draw as Chromatic Star's.
        "Terrarion" => s(
            &[
                "This artifact enters tapped.",
                "{2}, {T}, Sacrifice this artifact: Add two mana in any combination of colors.",
                "When this artifact is put into a graveyard from the battlefield, draw a card.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "{2}", true, vec![], vec![Effect::AddManaAnyColor, Effect::AddManaAnyColor]);
                d.activated[n].sacrifice_self = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        "Dune Mover" => s(
            &[
                "Toxic 1",
                "When this creature enters, you may search your library for a basic land card, reveal it, then shuffle and put that card on top.",
            ],
            |d, _| {
                d.toxic = 1;
                may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Top)]);
            },
        ),
        // "Soldier creatures you control": this Soldier and the others (as Megantic Sliver's lord).
        "Daru Warchief" => s(
            &["Soldier spells you cast cost {1} less to cast.", "Soldier creatures you control get +1/+2."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Soldier", 1));
                anthem(d, Scope::This, 1, 2);
                anthem(d, Scope::OtherYourSubtype("Soldier"), 1, 2);
            },
        ),
        // ---- Batch 2 ----
        "Aang, Air Nomad" => s(&["Other creatures you control have vigilance."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::VIGILANCE);
        }),
        // Plant Beans as Urban Evolution's extra land (Beorn's Till and Tend, w3_l8).
        "Beanstalk Wurm // Plant Beans" => s(&["Omen: You may play an additional land this turn."], |d, _| {
            omen(d, Ability::new(vec![], vec![Effect::ExtraLandThisTurn]));
            d.adventure = true;
        }),
        // Replicate as Pyromatics'; the counter as Quench's.
        "Lose Focus" => s(&["Replicate {U}", "Counter target spell unless its controller pays {2}."], |d, _| {
            d.mana_ext.multikicker = ManaCost::parse("{U}");
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellPerReplicate]);
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 2)]);
        }),
        // As Boros Cluestone (pg_p3_rocks).
        "Gruul Cluestone" => s(&["{T}: Add {R} or {G}.", "{R}{G}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
            let n = activated(d, "{R}{G}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Reality Ripple" => s(&["Target artifact, creature, or land phases out."], |d, _| {
            let target = Filter { lands: true, artifacts: true, ..CREATURE };
            spell(d, vec![target], vec![Effect::PhaseOutSlot(0)]);
        }),
        "Howl of the Night Pack" => s(&["Create a 2/2 green Wolf creature token for each Forest you control."], |d, t| {
            let forests = N::Permanents(W::You, What::sub(&["Forest"]));
            spell(d, vec![], vec![run(forests, Do::Tokens { who: W::You, def: t.wolf_green })]);
        }),
        "Airborne Aid" => s(&["Draw a card for each Bird on the battlefield."], |d, _| {
            let birds = N::Permanents(W::Everyone, What { creature: true, ..What::sub(&["Bird"]) });
            spell(d, vec![], vec![run(birds, Do::Draw(W::You))]);
        }),
        "Chorus of Might" => s(
            &["Until end of turn, target creature gets +1/+1 for each creature you control and gains trample."],
            |d, _| {
                let pump = Effect::PumpPerCreatures { slot: 0, attacking: false };
                spell(d, vec![CREATURE], vec![pump, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
            },
        ),
        // As Armored Ascension (pg_lp_s): the scale multiplies only the bonus, first strike stays.
        "Claws of Valakut" => s(
            &["Enchant creature", "Enchanted creature gets +1/+0 for each Mountain you control and has first strike."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 0, Keywords::FIRST_STRIKE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerYouControlSubtype("Mountain"));
            },
        ),
        // As Glare of Subdual (pg_lp_j), lands too.
        "Opposition" => s(&["Tap an untapped creature you control: Tap target artifact, creature, or land."], |d, _| {
            let target = Filter { lands: true, artifacts: true, ..CREATURE };
            let n = activated(d, "", false, vec![target], vec![Effect::Tap(0)]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
        }),
        "Stinging Cave Crawler" => s(
            &["Descend 4 — Whenever this creature attacks, if there are four or more permanent cards in your graveyard, you draw a card and you lose 1 life."],
            |d, _| {
                let descend = Condition::W3cC(W3cIf::PermanentCardsInYourGraveyard(4));
                conditional(d, When::Attacks, descend, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        // "Up to one": the last mode is choosing none (as Hullbreaker Horror).
        "Dreamshackle Geist" => s(
            &[
                "At the beginning of combat on your turn, choose up to one —",
                "• Tap target creature.",
                "• Target creature doesn't untap during its controller's next untap step.",
            ],
            |d, _| {
                let skip = Effect::LaneLpPd(LpPdEffect::SkipNextUntap(0));
                on_modal(
                    d,
                    When::BeginCombatYourTurn,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Tap(0)]),
                        Ability::new(vec![CREATURE], vec![skip]),
                        Ability::new(vec![], vec![]),
                    ],
                );
            },
        ),
        // ---- Batch 3 ----
        // As Illvoi Operative, with "can't be blocked this turn" on itself.
        "Razzle-Dazzler" => s(
            &["Whenever you cast your second spell each turn, put a +1/+1 counter on this creature. It can't be blocked this turn."],
            |d, _| {
                let unblockable = Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE };
                on(d, When::YouCastSecondSpell, vec![], vec![Effect::CountersSelf { n: 1 }, unblockable]);
            },
        ),
        // The hand counted as it resolves (the spell has left it); the wheel as Tolarian Winds'.
        "Fateful Showdown" => s(
            &["Fateful Showdown deals damage to any target equal to the number of cards in your hand. Discard all the cards in your hand, then draw that many cards."],
            |d, _| {
                let wheel = Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false });
                spell(d, vec![Filter::ANY], vec![run(N::Hand(W::You), Do::Damage(To::Slot(0))), wheel]);
            },
        ),
        // Madness as Dark Withering's (w3_d2).
        "Kitchen Imp" => s(&["Madness {B}"], |d, _| {
            d.mana_ext.madness = Some(ManaCost::parse("{B}").expect("cost"));
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        // As Sevinne's (w3_c_c).
        "Cho-Manno, Revolutionary" => s(&["Prevent all damage that would be dealt to Cho-Manno."], |d, _| {
            d.gr_pd.prevent_all_damage_to_self = true;
        }),
        // The extra die as Barbarian Class's; "Choose a Background" is deck construction (pg_b).
        "Wyll, Blade of Frontiers" => s(
            &[
                "If you would roll one or more dice, instead roll that many dice plus one and ignore the lowest roll.",
                "Whenever you roll one or more dice, put a +1/+1 counter on Wyll.",
                "Choose a Background",
            ],
            |d, _| {
                d.lp_pb.w3c_g.extra_die = true;
                on(d, When::W3cG(W3cGWhen::YouRollDice), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Brazen Dwarf" => s(&["Whenever you roll one or more dice, this creature deals 1 damage to each opponent."], |d, _| {
            on(d, When::W3cG(W3cGWhen::YouRollDice), vec![], vec![damage(1, Recipient::EachOpponent)]);
        }),
        // As Ior Ruin Expedition (pre_qa): quest counters are its own kind.
        "Sunspring Expedition" => s(
            &[
                "Landfall — Whenever a land you control enters, you may put a quest counter on this enchantment.",
                "Remove three quest counters from this enchantment and sacrifice it: You gain 8 life.",
            ],
            |d, _| {
                may(d, When::LandYouControlEnters, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::GainLife { who: Who::You, n: 8 }]);
                d.activated[n].remove_kind_counters = 3;
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Dream Stalker (pg_d3).
        "Emancipation Angel" => s(&["When this creature enters, return a permanent you control to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ReturnPermanentYouControl { nonland: false }]);
        }),
        "Kor Skyfisher" => s(&["When this creature enters, return a permanent you control to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ReturnPermanentYouControl { nonland: false }]);
        }),
        // Mentor as Tributary Instructor's (week_wa); the damage as Brash Taunter's, at any player.
        "Truefire Captain" => s(
            &["Mentor", "Whenever this creature is dealt damage, it deals that much damage to target player."],
            |d, _| {
                let lesser = Filter { attacking: true, power_less_than_source: true, ..CREATURE };
                on(d, When::Attacks, vec![lesser], vec![Effect::Counters { slot: 0, n: 1 }]);
                on(d, When::DealtDamage, vec![Filter::PLAYER], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        "Brute Strength" => s(&["Target creature gets +3/+1 and gains trample until end of turn."], |d, _| {
            let pump = Effect::Pump { slot: 0, power: 3, toughness: 1 };
            spell(d, vec![CREATURE], vec![pump, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
        }),
        // You first, then each opponent (as Mindwrack Harpy).
        "Eye Collector" => s(
            &["Whenever this creature deals combat damage to a player, each player mills a card."],
            |d, _| {
                let mills = vec![Effect::Mill { who: Who::You, n: 1 }, Effect::Mill { who: Who::EachOpponent, n: 1 }];
                on(d, When::DealsCombatDamageToPlayer, vec![], mills);
            },
        ),
        // ---- Batch 4 ----
        // Ward as Maha's; swampcycling as Twisted Abomination's.
        "Spectral Snatcher" => s(&["Ward—Discard a card.", "Swampcycling {2}"], |d, _| {
            d.ward_discard = true;
            let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::Subtype("Swamp"), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        // As Lush Oasis (pg_grow_r13_pb).
        "Lonely Arroyo" => s(
            &[
                "This land enters tapped.",
                "When this land enters, it deals 1 damage to target opponent.",
                "{T}: Add {W} or {U}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
            },
        ),
        // Freerunning as Overpowering Attack's (pg_b).
        "Merciless Harlequin" => s(
            &["Freerunning {1}{B}", "When this creature enters, you draw a card and you lose 1 life."],
            |d, _| {
                d.mana_ext.freerunning = ManaCost::parse("{1}{B}");
                on(d, When::Enters, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Skybridge Towers" => s(
            &["This land enters tapped.", "{T}: Add {W} or {U}.", "{2}{W}{U}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
                let n = activated(d, "{2}{W}{U}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Necrogoyf's upkeep trigger (w2_l6).
        "Necrogen Mists" => s(&["At the beginning of each player's upkeep, that player discards a card."], |d, _| {
            on(d, When::Upkeep { your_turn_only: false }, vec![], vec![Effect::Discard { who: Who::ActivePlayer, n: 1 }]);
        }),
        "Hoard Robber" => s(
            &["Whenever this creature deals combat damage to a player, create a Treasure token."],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]),
        ),
        // As Ghost Quarter's (pg_d1), then the draw.
        "Geomancer's Gambit" => s(
            &[
                "Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield, then shuffle.",
                "Draw a card.",
            ],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                spell(d, vec![land], vec![Effect::DestroyControllerMayFetchBasic(0), draw(1)]);
            },
        ),
        "Striped Bears" => s(&["When this creature enters, draw a card."], |d, _| on(d, When::Enters, vec![], vec![draw(1)])),
        "Pond Prophet" => s(&["When this creature enters, draw a card."], |d, _| on(d, When::Enters, vec![], vec![draw(1)])),
        "Piggy Bank" => s(&["When this creature dies, create a Treasure token."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }])
        }),
        "Healer of the Pride" => s(&["Whenever another creature you control enters, you gain 2 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        // As Loyal Warhound (blc_b), with its ability word.
        "Scouting Hawk" => s(
            &["Keen Sight — When this creature enters, if an opponent controls more lands than you, search your library for a basic Plains card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                let fetch = search(plains, SearchTo::Battlefield { tapped: true });
                conditional(d, When::Enters, Condition::OpponentControlsMoreLands, vec![], vec![fetch]);
            },
        ),
        // As Thraximundar's second trigger (w3_d4): the Beetle sacrificed itself is gone either way.
        "Mortician Beetle" => s(&["Whenever a player sacrifices a creature, you may put a +1/+1 counter on this creature."], |d, _| {
            d.gr_pc.round7_state = true;
            may(d, When::GrPcPlayerSacrificesAnotherCreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // The artifact named as Reshape's cost (`CastWith`); X unused.
        "Kuldotha Rebirth" => s(
            &["As an additional cost to cast this spell, sacrifice an artifact.", "Create three 1/1 red Goblin creature tokens."],
            |d, t| {
                d.extra_cost = Some(ExtraCost::LpPaSacrificeArtifactX);
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 3 }]);
            },
        ),
        // ---- Batch 5 ----
        "Bar the Door" => s(&["Creatures you control get +0/+4 until end of turn."], |d, _| {
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 0, toughness: 4 }]);
        }),
        // As Curious Altisaur (wanted_d), once for each Assassin that connects.
        "Ezio, Blade of Vengeance" => s(&["Whenever an Assassin you control deals combat damage to a player, draw a card."], |d, _| {
            let when = When::YourCreatureOfSubtypesDealsCombatDamageToPlayer(&["Assassin"]);
            on(d, when, vec![], vec![draw(1)]);
        }),
        // As Starry-Eyed Skyrider's (tdm_c).
        "Flesh Burrower" => s(
            &["Whenever this creature attacks, another target creature you control gains deathtouch until end of turn."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::Attacks, vec![other], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
            },
        ),
        // Exalted as Sovereigns of Lost Alara's; the lone attacker as Selfless Samurai's (w4_c_p910).
        "Battlegrace Angel" => s(
            &["Exalted", "Whenever a creature you control attacks alone, it gains lifelink until end of turn."],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
                let alone = When::W4cP910(W4cP910When::AttacksAlone { what: W4cP910What::Any, or_this: false });
                on(d, alone, vec![IT], vec![Effect::Grant { slot: 0, keywords: Keywords::LIFELINK }]);
            },
        ),
        "Angelic Benediction" => s(
            &["Exalted", "Whenever a creature you control attacks alone, you may tap target creature."],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
                let alone = When::W4cP910(W4cP910When::AttacksAlone { what: W4cP910What::Any, or_this: false });
                may(d, alone, vec![CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        // "One or both": a mode for each nonempty set (as Avengers Disassembled, w3_s3).
        "Deafening Clarion" => s(
            &[
                "Choose one or both —",
                "• Deafening Clarion deals 3 damage to each creature.",
                "• Creatures you control gain lifelink until end of turn.",
            ],
            |d, _| {
                let sweep = || damage(3, Recipient::EachCreature { without_flying: false });
                let lifelink = || Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![sweep()]),
                        Ability::new(vec![], vec![lifelink()]),
                        Ability::new(vec![], vec![sweep(), lifelink()]),
                    ],
                );
            },
        ),
        "Vandalize" => s(
            &["Choose one or both —", "• Destroy target artifact.", "• Destroy target land."],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![land], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ARTIFACT, land], vec![Effect::Destroy(0), Effect::Destroy(1)]),
                    ],
                );
            },
        ),
        // The discount as Goblin Warchief's; an artifact, so every Spirit creature is another permanent.
        "Long-Forgotten Gohei" => s(
            &["Arcane spells you cast cost {1} less to cast.", "Spirit creatures you control get +1/+1."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Arcane", 1));
                anthem(d, Scope::OtherYourSubtype("Spirit"), 1, 1);
            },
        ),
        // As Jin-Gitaxias's.
        "Gnat Miser" => s(&["Each opponent's maximum hand size is reduced by one."], |d, _| {
            d.opponents_max_hand_minus = 1;
        }),
        // The Soldiers as Okoye's; the fog as Spore Frog's, paid with a Soldier.
        "Knight-Captain of Eos" => s(
            &[
                "When this creature enters, create two 1/1 white Soldier creature tokens.",
                "{W}, Sacrifice a Soldier: Prevent all combat damage that would be dealt this turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier, n: 2 }]);
                let n = activated(d, "{W}", false, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
                d.activated[n].sacrifice_subtype = Some("Soldier");
            },
        ),
        "You Come to a River" => s(
            &[
                "Choose one —",
                "• Fight the Current — Return target nonland permanent to its owner's hand.",
                "• Find a Crossing — Target creature gets +1/+0 until end of turn and can't be blocked this turn.",
            ],
            |d, _| {
                let nonland = Filter { players: false, creatures: false, planeswalkers: false, nonland_permanents: true, ..Filter::ANY };
                let cross = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }];
                modes(d, vec![Ability::new(vec![nonland], vec![Effect::Bounce(0)]), Ability::new(vec![CREATURE], cross)]);
            },
        ),
        // As Badgermole (w3_s11); the vigilance as Embodiment of Insight's.
        "Earthbending Student" => s(
            &["When this creature enters, earthbend 2.", "Land creatures you control have vigilance."],
            |d, _| {
                let your_land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
                on(d, When::Enters, vec![your_land], vec![Effect::LaneLpPa(LpPaEffect::Earthbend { slot: 0, n: 2 })]);
                d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraTapped)]);
                static_on(d, Scope::YourLandCreatures, false, Keywords::VIGILANCE);
            },
        ),
        // ---- Batch 6 ----
        // As Coordinated Maneuver's count (tdm_b); the Mites as Basilica Shepherd's.
        "Charge of the Mites" => s(
            &[
                "Choose one —",
                "• Charge of the Mites deals damage equal to the number of creatures you control to target creature or planeswalker.",
                "• Create two 1/1 colorless Phyrexian Mite artifact creature tokens with toxic 1 and \"This token can't block.\"",
            ],
            |d, t| {
                let mites = Effect::CreateToken { who: Who::You, def: t.phyrexian_mite, n: 2 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::DamagePerCreatures(0)]),
                        Ability::new(vec![], vec![mites]),
                    ],
                )
            },
        ),
        // The anthem as Phantom General's; Hare Raising as Chorus of Might's count.
        "Pollen-Shield Hare // Hare Raising" => s(
            &[
                "Creature tokens you control get +1/+1.",
                "Omen: Target creature you control gains vigilance and gets +X/+X until end of turn, where X is the number of creatures you control.",
            ],
            |d, _| {
                anthem(d, Scope::YourCreatureTokens, 1, 1);
                let raise = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE },
                    Effect::PumpPerCreatures { slot: 0, attacking: false },
                ];
                omen(d, Ability::new(vec![YOUR_CREATURE], raise));
                d.adventure = true;
            },
        ),
        // As pg_lp_e's chosen-colour wards (Cho-Manno's Blessing), with the draw.
        "Pentarch Ward" => s(
            &[
                "Enchant creature",
                "As this Aura enters, choose a color.",
                "When this Aura enters, draw a card.",
                "Enchanted creature has protection from the chosen color. This effect doesn't remove this Aura.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.choose_color = true;
                d.zones.enchanted_protection_from_chosen_color = Some(ProtectionSpares::ThisAura);
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        // With no target chosen the Rat still comes (as Mutant Chain Reaction, w5_t).
        "Rat Out" => s(
            &["Up to one target creature gets -1/-1 until end of turn. You create a 1/1 black Rat creature token with \"This token can't block.\""],
            |d, t| {
                let rat = Effect::CreateToken { who: Who::You, def: t.grown("rat_1_1_black_cant_block"), n: 1 };
                d.spell = Some(up_to(vec![CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }, rat]));
            },
        ),
        // The life as Underworld Coinsmith's (w3_d7).
        "Treasure Dredger" => s(&["{1}, {T}, Pay 1 life: Create a Treasure token."], |d, t| {
            let n = activated(d, "{1}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            d.activated[n].life = 1;
        }),
        // A Room as Bottomless Pool // Locker Room (w3_d10).
        "Glassworks // Shattered Yard" => s(
            &[
                "When you unlock this door, this Room deals 4 damage to target creature an opponent controls.",
                "Split: At the beginning of your end step, this Room deals 1 damage to each opponent.",
            ],
            |d, _| {
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let four = Ability::new(vec![OPP_CREATURE], vec![damage(4, Recipient::Target(0))]);
                d.triggers.push(Trigger { when: When::UnlockThisDoor(0), ability: four });
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::LpBDoorUnlocked(1), vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Chakra Meditation" => s(
            &[
                "When this enchantment enters, return up to one target instant or sorcery card from your graveyard to your hand.",
                "Whenever you cast an instant or sorcery spell, draw a card. Then discard a card unless there are three or more Lesson cards in your graveyard.",
            ],
            |d, _| {
                let spell_card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![spell_card], vec![Effect::Bounce(0)]) });
                let lessons = W3cBCond::GraveyardSubtypeAtLeast { sub: "Lesson", n: 3 };
                let unless = Effect::LaneW3cB(W3cBEffect::If { cond: Box::leak(Box::new(lessons)), then: &[], otherwise: vec![discard(1)].leak() });
                on(d, When::YouCastInstantOrSorcery, vec![], vec![draw(1), unless]);
            },
        ),
        // "Target opponent or planeswalker" as two modes (as Scuttling Doom Engine, w3_d3); the amount
        // as Brash Taunter's.
        "Mogg Maniac" => s(
            &["Whenever this creature is dealt damage, it deals that much damage to target opponent or planeswalker."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let walker = Filter { players: false, creatures: false, ..Filter::ANY };
                let hit = |f| Ability::new(vec![f], vec![Effect::DamageAmountToAny(0)]);
                on_modal(d, When::DealtDamage, None, vec![hit(opponent), hit(walker)]);
            },
        ),
        "Gluttonous Guest" => s(
            &["When this creature enters, create a Blood token.", "Whenever you sacrifice a Blood token, you gain 1 life."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.blood, n: 1 }]);
                let blood = W4cP910When::YouSacrifice { creature: false, subtypes: &["Blood"], once_each_turn: false };
                on(d, When::W4cP910(blood), vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        // ---- Batch 7 ----
        "Recover" => s(&["Return target creature card from your graveyard to your hand.", "Draw a card."], |d, _| {
            spell(d, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0), draw(1)]);
        }),
        // The cost as Eaten Alive's.
        "Spark Harvest" => s(
            &["As an additional cost to cast this spell, sacrifice a creature or pay {3}{B}.", "Destroy target creature or planeswalker."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreatureOrPay(ManaCost::parse("{3}{B}").expect("cost")));
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]);
            },
        ),
        // As Grid Monitor (pg_lp_pd).
        "Steel Golem" => s(&["You can't cast creature spells."], |d, _| d.lp_pd.cant_cast_creature_spells = true),
        // The threaten as Involuntary Employment's.
        "Bloody Betrayal" => s(
            &["Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn. Create a Blood token."],
            |d, t| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                    Effect::CreateToken { who: Who::You, def: t.blood, n: 1 },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Traitorous Blood" => s(
            &["Gain control of target creature until end of turn. Untap it. It gains trample and haste until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE.with(Keywords::HASTE) },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // The mana as Culber and Stamets's.
        "Traitorous Greed" => s(
            &["Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn. Add two mana of any one color."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                    Effect::AddManaOneColor(2),
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // The payment as Myrsmith's.
        "Goblinslide" => s(
            &["Whenever you cast a noncreature spell, you may pay {1}. If you do, create a 1/1 red Goblin creature token with haste."],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let goblin = Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red_haste"), n: 1 };
                on(d, When::YouCastNoncreature, vec![], vec![pay, goblin]);
            },
        ),
        // You first, then each opponent (as Mindwrack Harpy's mill).
        "Stronghold Rats" => s(
            &["Whenever this creature deals combat damage to a player, each player discards a card."],
            |d, _| {
                let discards = vec![Effect::Discard { who: Who::You, n: 1 }, Effect::Discard { who: Who::EachOpponent, n: 1 }];
                on(d, When::DealsCombatDamageToPlayer, vec![], discards);
            },
        ),
        "Drowned Secrets" => s(&["Whenever you cast a blue spell, target player mills two cards."], |d, _| {
            on(d, When::YouCastColor(Color::Blue as usize), vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
        }),
        // Bloodrush as Rubblehulk's (w3_c_a).
        "Wasteland Viper" => s(
            &["Bloodrush — {G}, Discard this card: Target attacking creature gets +1/+2 and gains deathtouch until end of turn."],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                let effects = vec![Effect::Pump { slot: 0, power: 1, toughness: 2 }, Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }];
                let n = activated(d, "{G}", false, vec![attacker], effects);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // Once each turn as Mindful Biomancer's; madness as Call to the Netherworld's.
        "Blazing Rootwalla" => s(
            &["{R}: This creature gets +2/+0 until end of turn. Activate only once each turn.", "Madness {0}"],
            |d, _| {
                let n = activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
                d.activated[n].once_each_turn = true;
                d.mana_ext.madness = Some(ManaCost::parse("{0}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        // As Angel of Indemnity (w3_c_f); foretell as w3_l14's.
        "Shepherd of the Cosmos" => s(
            &[
                "When this creature enters, return target permanent card with mana value 2 or less from your graveyard to the battlefield.",
                "Foretell {3}{W}",
            ],
            |d, _| {
                let card = Filter { permanent_cards: true, max_mana_value: Some(2), ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Reanimate(0)]);
                d.mana_ext.foretell = ManaCost::parse("{3}{W}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Jace's Erasure" => s(&["Whenever you draw a card, you may have target player mill a card."], |d, _| {
            may(d, When::YouDraw, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 1 }]);
        }),
        // "That creature": the card it became (as pg_d2's dies-"it" triggers).
        "Venom, Eddie Brock" => s(
            &["Whenever another creature dies, put a +1/+1 counter on Venom. If that creature was a Villain, draw a card."],
            |d, _| {
                let it = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                let villain = W3cBCond::SlotHasSubtype { slot: 0, sub: "Villain" };
                let draw_if = Effect::LaneW3cB(W3cBEffect::If { cond: Box::leak(Box::new(villain)), then: vec![draw(1)].leak(), otherwise: &[] });
                on(d, When::AnotherCreatureDiesIt, vec![it], vec![Effect::CountersSelf { n: 1 }, draw_if]);
            },
        ),
        // ---- Batch 8 ----
        // As Fallowsage's tap trigger (w3_d10), and Ghostly Pilferer's untap trigger.
        "Tui and La, Moon and Ocean" => s(
            &["Whenever Tui and La become tapped, draw a card.", "Whenever Tui and La become untapped, put a +1/+1 counter on them."],
            |d, _| {
                on(d, When::BecomesTapped, vec![], vec![draw(1)]);
                on(d, When::BecomesUntapped, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // As Moonsilver Spear (w2_l3), with Basilica Shepherd's Mite.
        "Infested Fleshcutter" => s(
            &[
                "Equipped creature gets +2/+0.",
                "Whenever equipped creature attacks, create a 1/1 colorless Phyrexian Mite artifact creature token with toxic 1 and \"This token can't block.\"",
                "Equip {2}{W}",
            ],
            |d, t| {
                attached(d, false, 2, 0, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.phyrexian_mite, n: 1 }]);
                equip(d, "{2}{W}");
            },
        ),
        // "One or two target creatures" as Predictive Preparations (w3_s6); the stun as Constrictor Sage's.
        "Succumb to the Cold" => s(
            &["Tap one or two target creatures an opponent controls. Put a stun counter on each of them."],
            |d, _| {
                let mut a = Ability::new(vec![OPP_CREATURE; 2], vec![Effect::TapAndStun(0), Effect::TapAndStun(1)]);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        // The blink as Airbender Ascension's (pg_p3_misc).
        "Oji, the Exquisite Blade" => s(
            &[
                "When Oji enters, you gain 2 life and scry 2.",
                "Whenever you cast your second spell each turn, exile up to one target creature you control, then return it to the battlefield under its owner's control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::Scry { n: 2 }]);
                d.triggers.push(Trigger { when: When::YouCastSecondSpell, ability: up_to(vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0)]) });
            },
        ),
        // Bestow as Springheart Nantuko's (pg_b); the control as Control Magic's.
        "Hypnotic Siren" => s(
            &["Bestow {5}{U}{U}", "You control enchanted creature.", "Enchanted creature gets +1/+1 and has flying."],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{5}{U}{U}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![Filter::CREATURE], vec![]));
                d.mana_ext.bestow = true;
                attached(d, false, 1, 1, Keywords::FLYING);
                d.controls_enchanted = true;
            },
        ),
        // The pump as Bladewing the Risen's (pg_lp_u); the sacrifice as a subtype cost.
        "Nemata, Grove Guardian" => s(
            &["{2}{G}: Create a 1/1 green Saproling creature token.", "Sacrifice a Saproling: Saproling creatures get +1/+1 until end of turn."],
            |d, t| {
                activated(d, "{2}{G}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
                let pump = LpUEffect::PumpAllSubtypeEot { sub: "Saproling", power: 1, toughness: 1 };
                let n = activated(d, "", false, vec![], vec![Effect::LaneLpU(pump)]);
                d.activated[n].sacrifice_subtype = Some("Saproling");
            },
        ),
        // "Up to three target creatures": one target word, so three distinct creatures (CR 115.3).
        "Jace, Ingenious Mind-Mage" => s(
            &["+1: Draw a card.", "+1: Untap all creatures you control.", "\u{2212}9: Gain control of up to three target creatures."],
            |d, _| {
                loyalty(d, 1, Ability::new(vec![], vec![draw(1)]));
                loyalty(d, 1, Ability::new(vec![], vec![Effect::UntapCreaturesYouControl]));
                let take = (0..3).map(|k| Effect::LaneLpPa(LpPaEffect::GainControl(k))).collect();
                loyalty(d, -9, up_to(vec![CREATURE; 3], take));
            },
        ),
        _ => None,
    }
}

pub const W5_V_SCRIPTED: &[&str] = &[
    "Platoon Dispenser",
    "Vapor Snag",
    "Hurricane",
    "Pressure Point",
    "Knights of Dol Amroth",
    "Sunbeam Spellbomb",
    "Cosmic Hunger",
    "Go Forth",
    "Howling Moon",
    "Terrarion",
    "Dune Mover",
    "Daru Warchief",
    "Aang, Air Nomad",
    "Beanstalk Wurm // Plant Beans",
    "Lose Focus",
    "Gruul Cluestone",
    "Reality Ripple",
    "Howl of the Night Pack",
    "Airborne Aid",
    "Chorus of Might",
    "Claws of Valakut",
    "Opposition",
    "Stinging Cave Crawler",
    "Dreamshackle Geist",
    "Razzle-Dazzler",
    "Fateful Showdown",
    "Kitchen Imp",
    "Cho-Manno, Revolutionary",
    "Wyll, Blade of Frontiers",
    "Brazen Dwarf",
    "Sunspring Expedition",
    "Emancipation Angel",
    "Kor Skyfisher",
    "Truefire Captain",
    "Brute Strength",
    "Eye Collector",
    "Spectral Snatcher",
    "Lonely Arroyo",
    "Merciless Harlequin",
    "Skybridge Towers",
    "Necrogen Mists",
    "Hoard Robber",
    "Geomancer's Gambit",
    "Striped Bears",
    "Pond Prophet",
    "Piggy Bank",
    "Healer of the Pride",
    "Scouting Hawk",
    "Mortician Beetle",
    "Kuldotha Rebirth",
    "Bar the Door",
    "Ezio, Blade of Vengeance",
    "Flesh Burrower",
    "Battlegrace Angel",
    "Angelic Benediction",
    "Deafening Clarion",
    "Vandalize",
    "Long-Forgotten Gohei",
    "Gnat Miser",
    "Knight-Captain of Eos",
    "You Come to a River",
    "Earthbending Student",
    "Charge of the Mites",
    "Pollen-Shield Hare // Hare Raising",
    "Pentarch Ward",
    "Rat Out",
    "Treasure Dredger",
    "Glassworks // Shattered Yard",
    "Chakra Meditation",
    "Mogg Maniac",
    "Gluttonous Guest",
    "Recover",
    "Spark Harvest",
    "Steel Golem",
    "Bloody Betrayal",
    "Traitorous Blood",
    "Traitorous Greed",
    "Goblinslide",
    "Stronghold Rats",
    "Drowned Secrets",
    "Wasteland Viper",
    "Blazing Rootwalla",
    "Shepherd of the Cosmos",
    "Jace's Erasure",
    "Venom, Eddie Brock",
    "Tui and La, Moon and Ocean",
    "Infested Fleshcutter",
    "Succumb to the Cold",
    "Oji, the Exquisite Blade",
    "Hypnotic Siren",
    "Nemata, Grove Guardian",
    "Jace, Ingenious Mind-Mage",
];
