//! Cards push 5, lane W: the next most-used Commander cards (pool round 4), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_w.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_g::{Fx, W3cGEffect as G, W3cGPlus};
use bolt_core::{
    LpClEffect, LpPdEffect, W3cBCond, W3cBEffect, W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassTest,
    W4cMassWho, W4cP910What as P9What, W4cP910When as P9When,
};

/// "It": the creature a trigger is about (w4_c_p910's).
const IT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// Count on resolution, then do it (w3_c_a's).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Creatures you control of the chosen color get +1/+1." (pg_d1's).
fn chosen_color_anthem(d: &mut CardDef, scope: Scope) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

/// Madness {cost}, as lane d1's.
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = ManaCost::parse(cost);
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

/// A d`sides` results table: the lowest total each row covers and what happens (w3_c_g's).
fn table(sides: u32, rows: Vec<(u32, Vec<Effect>)>) -> Effect {
    let rows: Vec<(u32, Fx)> = rows
        .into_iter()
        .map(|(n, v)| (n, &*Box::leak(v.into_boxed_slice())))
        .collect();
    Effect::LaneW3cG(G::RollTable {
        sides,
        plus: W3cGPlus::Nothing,
        rows: Box::leak(rows.into_boxed_slice()),
    })
}

/// The ability's controller creates `n` of `def`.
fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// `n` damage to the controller of the object in `slot` (as it last existed).
fn damage_slot_controller(slot: u8, n: i32) -> Effect {
    run(N::Fixed(n), Do::Damage(To::Players(W::Slot(slot))))
}

/// "If `cond`, `then`", checked as it resolves (w3_c_b's `when`).
fn when(cond: W3cBCond, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: &[],
    })
}

/// "Ninjutsu {cost}" (CR 702.49), as Yuffie.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)],
    );
    d.activated[n].lpcl_ninjutsu = true;
}

/// "Foretell {cost}", as pre_ra's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// "Replicate {cost}", as Pyromatics.
fn replicate(d: &mut CardDef, cost: &str) {
    d.mana_ext.multikicker = ManaCost::parse(cost);
    on(
        d,
        When::YouCastThis,
        vec![],
        vec![Effect::CopySourceSpellPerReplicate],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Lavastep Raider" => s(&["{2}{R}: This creature gets +2/+0 until end of turn."], |d, _| {
            activated(d, "{2}{R}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
        }),
        // The land is the controller's choice (Molten Man's).
        "Goblin Firebug" => s(&["When this creature leaves the battlefield, sacrifice a land."], |d, _| {
            on(d, When::LeavesBattlefield, vec![], vec![Effect::SacrificeLands(1)]);
        }),
        "Raze the Effigy" => s(
            &[
                "Choose one —",
                "• Destroy target artifact.",
                "• Target attacking creature gets +2/+2 until end of turn.",
            ],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![attacker], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]),
                    ],
                );
            },
        ),
        // "You may" as Mind Over Matter's: the target is optional, and it toggles.
        "Twiddle" => s(&["You may tap or untap target artifact, creature, or land."], |d, _| {
            let f = Filter { artifacts: true, lands: true, ..CREATURE };
            d.spell = Some(up_to(vec![f], vec![Effect::TapOrUntap(0)]));
        }),
        // "Reveal" isn't modelled.
        "Deadeye Quartermaster" => s(
            &["When this creature enters, you may search your library for an Equipment or Vehicle card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let find = search(SearchFor::AnySubtype(&["Equipment", "Vehicle"]), SearchTo::Hand);
                may(d, When::Enters, vec![], vec![find]);
            },
        ),
        // The behold-or-pay cost as Thunderherd Migration's.
        "Silvergill Adept" => s(
            &[
                "As an additional cost to cast this spell, reveal a Merfolk card from your hand or pay {3}.",
                "When this creature enters, draw a card.",
            ],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost { generic: 3, ..ManaCost::default() });
                d.mana_ext.behold_subtype = Some("Merfolk");
                d.lp_pd.behold_reveal_only = true;
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "Sunscape Familiar" => s(&["Green spells and blue spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.colored_spell_discount = Some(([false, true, false, false, true], 1));
        }),
        "Hall of Triumph" => s(
            &["As Hall of Triumph enters, choose a color.", "Creatures you control of the chosen color get +1/+1."],
            |d, _| {
                d.choose_color = true;
                chosen_color_anthem(d, Scope::YourCreaturesOfChosenColor);
            },
        ),
        "Pirate's Prize" => s(&["Draw two cards. Create a Treasure token."], |d, t| {
            spell(d, vec![], vec![draw(2), Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        // As Borrowing 100,000 Arrows.
        "Theft of Dreams" => s(&["Draw a card for each tapped creature target opponent controls."], |d, _| {
            let tapped = What { tapped: true, ..What::CREATURE };
            spell(d, vec![OPPONENT], vec![run(N::Permanents(W::Slot(0), tapped), Do::Draw(W::You))]);
        }),
        "Volatile Fjord" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
        }),
        "Restless Reef" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U} or {B}.",
                "{2}{U}{B}: Until end of turn, this land becomes a 4/4 blue and black Shark creature with deathtouch. It's still a land.",
                "Whenever this land attacks, target player mills four cards.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 4,
                    toughness: 4,
                    subtypes: &["Shark"],
                    keywords: Keywords::DEATHTOUCH,
                    colors: Some([false, true, true, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{U}{B}", false, vec![], vec![animate]);
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 4 };
                on(d, When::Attacks, vec![Filter::PLAYER], vec![mill]);
            },
        ),
        "Bloodmad Vampire" => s(
            &["Whenever this creature deals combat damage to a player, put a +1/+1 counter on it.", "Madness {1}{R}"],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
                madness(d, "{1}{R}");
            },
        ),
        // "Reveal" isn't modelled.
        "Merrow Harbinger" => s(
            &["When this creature enters, you may search your library for a Merfolk card, reveal it, then shuffle and put that card on top."],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Merfolk"), SearchTo::Top)]);
            },
        ),
        "Swarming Goblins" => s(
            &[
                "When this creature enters, roll a d20.",
                "1—9 | Create a 1/1 red Goblin creature token.",
                "10—19 | Create two of those tokens.",
                "20 | Create three of those tokens.",
            ],
            |d, t| {
                let g = t.grown("goblin_1_1_red");
                let rows = vec![(1, vec![make(g, 1)]), (10, vec![make(g, 2)]), (20, vec![make(g, 3)])];
                on(d, When::Enters, vec![], vec![table(20, rows)]);
            },
        ),
        "Burn the Accursed" => s(
            &["Burn the Accursed deals 5 damage to target creature and 2 damage to that creature's controller. If that creature would die this turn, exile it instead."],
            |d, _| {
                let effects = vec![Effect::ExileIfDiesThisTurn(0), damage(5, Recipient::Target(0)), damage_slot_controller(0, 2)];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Chandra's Outrage" => s(
            &["Chandra's Outrage deals 4 damage to target creature and 2 damage to that creature's controller."],
            |d, _| spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0)), damage_slot_controller(0, 2)]),
        ),
        // Haste from its oracle keywords.
        "Ash, Party Crasher" => s(
            &["Celebration — Whenever Ash attacks, if two or more nonland permanents entered the battlefield under your control this turn, put a +1/+1 counter on Ash."],
            |d, _| {
                conditional(d, When::Attacks, Condition::W3cFCelebration, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "You See a Guard Approach" => s(
            &[
                "Choose one —",
                "• Distract the Guard — Tap target creature.",
                "• Hide — Target creature you control gains hexproof until end of turn.",
            ],
            |d, _| {
                let hide = Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF };
                modes(d, vec![Ability::new(vec![CREATURE], vec![Effect::Tap(0)]), Ability::new(vec![YOUR_CREATURE], vec![hide])]);
            },
        ),
        "Professor's Warning" => s(
            &[
                "Choose one —",
                "• Put a +1/+1 counter on target creature.",
                "• Target creature gains indestructible until end of turn.",
            ],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                modes(
                    d,
                    vec![Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]), Ability::new(vec![CREATURE], vec![grant])],
                );
            },
        ),
        "Setessan Training" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, draw a card.",
                "Enchanted creature gets +1/+0 and has trample.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![draw(1)]);
                attached(d, false, 1, 0, Keywords::TRAMPLE);
            },
        ),
        "Ajani's Mantra" => s(&["At the beginning of your upkeep, you may gain 1 life."], |d, _| {
            may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        "Bronze Walrus" => s(&["When this creature enters, scry 2.", "{T}: Add one mana of any color."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Opaline Unicorn" => s(&["{T}: Add one mana of any color."], |d, _| d.mana = Some(ManaSource::of(&Color::ALL))),
        // As Kefnet's Monument's skip, on an opponent's creature.
        "Skyline Cascade" => s(
            &[
                "This land enters tapped.",
                "When this land enters, target creature an opponent controls doesn't untap during its controller's next untap step.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::LaneLpPd(LpPdEffect::SkipNextUntap(0))]);
            },
        ),
        // As Wave of Reckoning.
        "Solar Blaze" => s(&["Each creature deals damage to itself equal to its power."], |d, _| {
            let all = W4cMassEffect::All {
                who: W4cMassWho::Everyone,
                tests: &[W4cMassTest::OneOf(&[W4cMassKind::Creature])],
                acts: &[W4cMassAct::DamageItselfByPower],
            };
            spell(d, vec![], vec![Effect::LaneW4cMass(all)]);
        }),
        "Nature's Spiral" => s(&["Return target permanent card from your graveyard to your hand."], |d, _| {
            let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::Bounce(0)]);
        }),
        "Hijack" => s(
            &["Gain control of target artifact or creature until end of turn. Untap it. It gains haste until end of turn."],
            |d, _| {
                let f = Filter { artifacts: true, ..CREATURE };
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                spell(d, vec![f], effects);
            },
        ),
        "Water Wings" => s(
            &["Until end of turn, target creature you control has base power and toughness 4/4 and gains flying and hexproof."],
            |d, _| {
                let effects = vec![
                    Effect::BasePtEot { slot: 0, power: 4, toughness: 4 },
                    Effect::Grant { slot: 0, keywords: Keywords::FLYING.with(Keywords::HEXPROOF) },
                ];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        "The Hunter Maze" => s(&["This land enters tapped.", "{T}: Add {G}.", "{1}{G}, {T}, Sacrifice this land: Draw a card."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green]));
            let n = activated(d, "{1}{G}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        // The rooms as Bottomless Pool's; the lone attacker as Selfless Samurai's.
        "Derelict Attic // Widow's Walk" => s(
            &[
                "When you unlock this door, you draw two cards and you lose 2 life.",
                "Split: Whenever a creature you control attacks alone, it gets +1/+0 and gains deathtouch until end of turn.",
            ],
            |d, _| {
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let unlock = Ability::new(vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
                d.triggers.push(Trigger { when: When::UnlockThisDoor(0), ability: unlock });
                let alone = When::W4cP910(P9When::AttacksAlone { what: P9What::Any, or_this: false });
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH },
                ];
                conditional(d, alone, Condition::LpBDoorUnlocked(1), vec![IT], effects);
            },
        ),
        // Flying from its oracle keywords; the adventure as Curry Favor's.
        "Frolicking Familiar // Blow Off Steam" => s(
            &[
                "Whenever you cast an instant or sorcery spell, this creature gets +1/+1 until end of turn.",
                "Omen: Blow Off Steam deals 1 damage to any target.",
            ],
            |d, _| {
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                omen(d, Ability::new(vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]));
                d.adventure = true;
            },
        ),
        "Azra Smokeshaper" => s(
            &["Ninjutsu {1}{B}", "When this creature enters, target creature you control gains indestructible until end of turn."],
            |d, _| {
                ninjutsu(d, "{1}{B}");
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        // First strike from its oracle keywords; exalted as Sovereigns of Lost Alara's.
        "Sigiled Paladin" => s(&["Exalted"], |d, _| on(d, When::YouAttack, vec![], vec![Effect::Exalted])),
        "Garrison Cat" => s(&["When this creature dies, create a 1/1 white Human Soldier creature token."], |d, t| {
            on(d, When::Dies, vec![], vec![make(t.grown("human_soldier_1_1_white"), 1)]);
        }),
        // As Midnight Angel Armor.
        "Ancestral Blade" => s(
            &[
                "When this Equipment enters, create a 1/1 white Soldier creature token, then attach this Equipment to it.",
                "Equipped creature gets +1/+1.",
                "Equip {1}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("soldier_1_1_white"), 1), Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                equip(d, "{1}");
            },
        ),
        "Sliver Queen" => s(&["{2}: Create a 1/1 colorless Sliver creature token."], |d, t| {
            activated(d, "{2}", false, vec![], vec![make(t.grown("sliver_1_1_colorless"), 1)]);
        }),
        // The Villain watch as The Great Goblin's.
        "Criminal Enterprise" => s(
            &[
                "When this enchantment enters, create a 2/1 black Villain creature token with menace.",
                "Whenever a Villain you control dies, this enchantment deals 1 damage to each opponent and you gain 1 life.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("villain_2_1_black_menace"), 1)]);
                d.lp_pb.another_dies_subtypes = Some(&["Villain"]);
                let effects = vec![damage(1, Recipient::EachOpponent), Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::LpPbAnotherSubtypeDies, vec![], effects);
            },
        ),
        "Illuminate History" => s(
            &["Discard any number of cards, then draw that many cards. Then if there are seven or more cards in your graveyard, create a 3/2 red and white Spirit creature token."],
            |d, t| {
                let spirit = when(W3cBCond::Holds(Condition::Threshold), vec![make(t.grown("spirit_3_2_red_white"), 1)]);
                spell(d, vec![], vec![Effect::DiscardUpToThenDrawThatMany(u8::MAX), spirit]);
            },
        ),
        "Disentomb" => s(&["Return target creature card from your graveyard to your hand."], |d, _| {
            spell(d, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
        }),
        "Disperse" => s(&["Return target nonland permanent to its owner's hand."], |d, _| {
            spell(d, vec![Filter { controller: Controller::Any, ..OPP_NONLAND }], vec![Effect::Bounce(0)]);
        }),
        "Depart the Realm" => s(&["Return target nonland permanent to its owner's hand.", "Foretell {U}"], |d, _| {
            spell(d, vec![Filter { controller: Controller::Any, ..OPP_NONLAND }], vec![Effect::Bounce(0)]);
            foretell(d, "{U}");
        }),
        "Painful Lesson" => s(&["Target player draws two cards and loses 2 life."], |d, _| {
            let who = Who::TargetPlayer(0);
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who, n: 2 }, Effect::LoseLife { who, n: 2 }]);
        }),
        "Overflowing Insight" => s(&["Target player draws seven cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 7 }]);
        }),
        // Defender from its oracle keywords.
        "Wall of Runes" => s(&["When this creature enters, scry 1."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        // Flash and flying from its oracle keywords.
        "Holy Cow" => s(&["When this creature enters, you gain 2 life and scry 1."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::Scry { n: 1 }]);
        }),
        "Prodigal Pyromancer" => s(&["{T}: This creature deals 1 damage to any target."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Spikeshot Elder" => s(&["{1}{R}{R}: This creature deals damage equal to its power to any target."], |d, _| {
            activated(d, "{1}{R}{R}", false, vec![Filter::ANY], vec![run(N::Source(Stat::Power), Do::Damage(To::Slot(0)))]);
        }),
        "Cathartic Adept" => s(&["{T}: Target player mills a card."], |d, _| {
            activated(d, "", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 1 }]);
        }),
        "Rush of Adrenaline" => s(&["Target creature gets +2/+1 and gains trample until end of turn."], |d, _| {
            let effects = vec![Effect::Pump { slot: 0, power: 2, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
            spell(d, vec![CREATURE], effects);
        }),
        "Expanded Anatomy" => s(&["Put two +1/+1 counters on target creature. It gains vigilance until end of turn."], |d, _| {
            let effects = vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
            spell(d, vec![CREATURE], effects);
        }),
        "Family Reunion" => s(
            &[
                "Choose one —",
                "• Creatures you control get +1/+1 until end of turn.",
                "• Creatures you control gain hexproof until end of turn.",
            ],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 1 };
                let hexproof = Effect::GrantAll { who: Who::You, keywords: Keywords::HEXPROOF };
                modes(d, vec![Ability::new(vec![], vec![pump]), Ability::new(vec![], vec![hexproof])]);
            },
        ),
        "Shower of Arrows" => s(&["Destroy target artifact, enchantment, or creature with flying. Scry 1."], |d, _| {
            let f = Filter { creature_needs_flying: true, ..ART_ENCH };
            spell(d, vec![f], vec![Effect::Destroy(0), Effect::Scry { n: 1 }]);
        }),
        // The copies as Pyromatics's.
        "Gigadrowse" => s(&["Replicate {U}", "Tap target permanent."], |d, _| {
            replicate(d, "{U}");
            let f = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, controller: Controller::Any, ..Filter::ANY };
            spell(d, vec![f], vec![Effect::Tap(0)]);
        }),
        "Azorius Charm" => s(
            &[
                "Choose one —",
                "• Creatures you control gain lifelink until end of turn.",
                "• Draw a card.",
                "• Put target attacking or blocking creature on top of its owner's library.",
            ],
            |d, _| {
                let lifelink = Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK };
                let fighting = Filter { in_combat: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![lifelink]),
                        Ability::new(vec![], vec![draw(1)]),
                        Ability::new(vec![fighting], vec![Effect::ToLibrary(0, true)]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W5_W_SCRIPTED: &[&str] = &[
    "Lavastep Raider",
    "Goblin Firebug",
    "Raze the Effigy",
    "Twiddle",
    "Deadeye Quartermaster",
    "Silvergill Adept",
    "Sunscape Familiar",
    "Hall of Triumph",
    "Pirate's Prize",
    "Theft of Dreams",
    "Volatile Fjord",
    "Restless Reef",
    "Bloodmad Vampire",
    "Merrow Harbinger",
    "Swarming Goblins",
    "Burn the Accursed",
    "Chandra's Outrage",
    "Ash, Party Crasher",
    "You See a Guard Approach",
    "Professor's Warning",
    "Setessan Training",
    "Ajani's Mantra",
    "Bronze Walrus",
    "Opaline Unicorn",
    "Skyline Cascade",
    "Solar Blaze",
    "Nature's Spiral",
    "Hijack",
    "Water Wings",
    "The Hunter Maze",
    "Derelict Attic // Widow's Walk",
    "Frolicking Familiar // Blow Off Steam",
    "Azra Smokeshaper",
    "Sigiled Paladin",
    "Garrison Cat",
    "Ancestral Blade",
    "Sliver Queen",
    "Criminal Enterprise",
    "Illuminate History",
    "Disentomb",
    "Disperse",
    "Depart the Realm",
    "Painful Lesson",
    "Overflowing Insight",
    "Wall of Runes",
    "Holy Cow",
    "Prodigal Pyromancer",
    "Spikeshot Elder",
    "Cathartic Adept",
    "Rush of Adrenaline",
    "Expanded Anatomy",
    "Family Reunion",
    "Shower of Arrows",
    "Gigadrowse",
    "Azorius Charm",
];
