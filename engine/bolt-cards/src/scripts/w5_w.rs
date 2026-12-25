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
    LpClEffect, LpPdEffect, W3cBCond, W3cBEffect, W3cFEffect, W4cMassAct, W4cMassCards, W4cMassEffect,
    W4cMassKind, W4cMassTest, W4cMassWho, W4cP910What as P9What, W4cP910When as P9When,
};
use bolt_core::{W3cHCount, W3cHEffect, W3cHKinds};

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

/// "Put X +1/+1 counters on the target in slot 0, X the +1/+1 counters on this" (modular's share,
/// as w3_c_h's): counted as it last existed.
const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
fn share_counters() -> Effect {
    Effect::LaneW3cH(W3cHEffect::With {
        count: W3cHCount::OnSource(W3cHKinds::PLUS),
        e: &SHARE,
    })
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
        // Trample from its oracle keywords; the landcycling as Ash Barrens's.
        "Shardless Outlander" => s(&["Basic landcycling {2}"], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Thieving Otter" => s(&["Whenever this creature deals damage to an opponent, draw a card."], |d, _| {
            on(d, When::DealsDamageToOpponent, vec![], vec![draw(1)]);
        }),
        // Cascade as Noise Marine's.
        "Forceful Denial" => s(&["Cascade", "Counter target spell."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
        }),
        // Flying from its oracle keywords.
        "Storm Skreelix" => s(
            &[
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "Whenever you cast an instant or sorcery spell, this creature gets +2/+0 until end of turn.",
            ],
            |d, _| {
                d.mana_ext.instant_sorcery_discount = 1;
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
            },
        ),
        // Flying from its oracle keywords.
        "Spyglass Siren" => s(&["When this creature enters, create a Map token."], |d, t| {
            on(d, When::Enters, vec![], vec![make(t.grown("map"), 1)]);
        }),
        // Haste from its oracle keywords.
        "Tyrranax Atrocity" => s(&["Toxic 3"], |d, _| d.toxic = 3),
        // Living weapon as Kaldra Compleat's; +X/+1 as Cranial Plating's +X plus a plain +0/+1.
        "Cranial Ram" => s(
            &["Living weapon", "Equipped creature gets +X/+1, where X is the number of artifacts you control.", "Equip {2}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.germ, 1), Effect::AttachToCreated]);
                attached(d, false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerArtifactYouControl);
                attached(d, false, 0, 1, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        // Deathtouch from its oracle keywords.
        "Poison-Blade Mentor" => s(
            &["Whenever this creature attacks, another target Assassin you control gains deathtouch until end of turn."],
            |d, _| {
                let assassin = Filter { other: true, subtype: Some("Assassin"), ..YOUR_CREATURE };
                on(d, When::Attacks, vec![assassin], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
            },
        ),
        // "Reveal" isn't modelled.
        "You Happen On a Glade" => s(
            &[
                "Choose one —",
                "• Journey On — Search your library for up to two basic land cards, reveal them, put them into your hand, then shuffle.",
                "• Make Camp — Return target permanent card from your graveyard to your hand.",
            ],
            |d, _| {
                let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 2, kicked_n: None };
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                modes(d, vec![Ability::new(vec![], vec![two]), Ability::new(vec![card], vec![Effect::Bounce(0)])]);
            },
        ),
        // As Hidden Volcano.
        "Hidden Necropolis" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "{4}{B}, {T}, Sacrifice this land: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let n = activated(d, "{4}{B}", true, vec![], vec![Effect::Discover(4)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The sacrifice at priority, as Crystal Vein's.
        "Ruins of Trokair" => s(&["This land enters tapped.", "{T}: Add {W}.", "{T}, Sacrifice this land: Add {W}{W}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White]));
            let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::White, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Witch's Cauldron" => s(&["{1}{B}, {T}, Sacrifice a creature: You gain 1 life and draw a card."], |d, _| {
            let n = activated(d, "{1}{B}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)]);
            d.activated[n].sacrifice_creature = true;
        }),
        // The untap as Cloud of Faeries's.
        "Pore Over the Pages" => s(&["Draw three cards, untap up to two lands, then discard a card."], |d, _| {
            spell(d, vec![], vec![draw(3), Effect::UntapLands(2), discard(1)]);
        }),
        // Defender and reach from its oracle keywords.
        "Escarpment Fortress" => s(
            &["Other creatures you control get +1/+0.", "Whenever you attack with two or more creatures, draw a card."],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                on(d, When::YouAttackWithAtLeast(2), vec![], vec![draw(1)]);
            },
        ),
        "Twins of Maurer Estate" => s(&["Madness {2}{B}"], |d, _| madness(d, "{2}{B}")),
        "Revolutionist" => s(
            &["When this creature enters, return target instant or sorcery card from your graveyard to your hand.", "Madness {3}{R}"],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                madness(d, "{3}{R}");
            },
        ),
        // The color is chosen as it resolves, as Mother of Runes's.
        "Sejiri Steppe" => s(
            &[
                "This land enters tapped.",
                "When this land enters, target creature you control gains protection from the color of your choice until end of turn.",
                "{T}: Add {W}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0))]);
            },
        ),
        // Flying from its oracle keywords.
        "Stirge" => s(
            &["This creature can't block.", "Blood Drain — {1}{B}, Pay 1 life, Sacrifice this creature: Draw a card."],
            |d, _| {
                d.cant_block = true;
                let n = activated(d, "{1}{B}", false, vec![], vec![draw(1)]);
                d.activated[n].life = 1;
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Flying from its oracle keywords; the adventure as Curry Favor's.
        "Young Blue Dragon // Sand Augury" => s(&["Omen: Scry 1, then draw a card."], |d, _| {
            omen(d, Ability::new(vec![], vec![Effect::Scry { n: 1 }, draw(1)]));
            d.adventure = true;
        }),
        "Emrakul's Hatcher" => s(
            &["When this creature enters, create three 0/1 colorless Eldrazi Spawn creature tokens. They have \"Sacrifice this token: Add {C}.\""],
            |d, t| on(d, When::Enters, vec![], vec![make(t.eldrazi_spawn, 3)]),
        ),
        // Level counters are its kind counters, as Joraga Treespeaker's.
        "Enclave Cryptologist" => s(
            &["Level up {1}{U}", "LEVEL 1-2", "0/1", "{T}: Draw a card, then discard a card.", "LEVEL 3+", "0/1", "{T}: Draw a card."],
            |d, _| {
                let n = activated(d, "{1}{U}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true;
                d.mana_ext.level_pt = [(1, 0, 1), (3, 0, 1)];
                let n = activated(d, "", true, vec![], vec![draw(1), discard(1)]);
                d.activated[n].min_kind_counters = 1;
                d.activated[n].lp_v.max_kind_counters = 2;
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].min_kind_counters = 3;
            },
        ),
        // Deathtouch from its oracle keywords; disguise as Nervous Gardener's.
        "Arno Dorian" => s(&["Other Assassins you control get +2/+0.", "Disguise {B}{R}"], |d, _| {
            lord(d, "Assassin");
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (2, 0);
            d.morph = ManaCost::parse("{B}{R}");
            d.lp_pc.disguise = true;
        }),
        // Menace from its oracle keywords; freerunning as Overpowering Attack's.
        "Achilles Davenport" => s(&["Freerunning {U}{B}", "Other Assassins you control get +1/+1."], |d, _| {
            d.mana_ext.freerunning = ManaCost::parse("{U}{B}");
            lord(d, "Assassin");
        }),
        // Split second as Krosan Grip's; the sacrifice as Diabolic Edict's.
        "Sudden Edict" => s(&["Split second", "Target player sacrifices a creature of their choice."], |d, _| {
            d.split_second = true;
            spell(d, vec![Filter::PLAYER], vec![Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 }]);
        }),
        // "This creature or another Ally you control": it is an Ally itself (Lantern Scout's).
        "Kor Bladewhirl" => s(
            &["Rally — Whenever this creature or another Ally you control enters, creatures you control gain first strike until end of turn."],
            |d, _| {
                let grant = Effect::GrantAll { who: Who::You, keywords: Keywords::FIRST_STRIKE };
                on(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![grant]);
            },
        ),
        // Vigilance from its oracle keywords; the look as Eclipsed Elf's.
        "Bucky Barnes, Eager Ally" => s(
            &["When Bucky Barnes dies, look at the top four cards of your library. You may reveal an Equipment, Hero, or Soldier card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Equipment", "Hero", "Soldier"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Dies, vec![], vec![look]);
            },
        ),
        // As Redress Fate.
        "Triumphant Reckoning" => s(
            &["Return all artifact, enchantment, and planeswalker cards from your graveyard to the battlefield."],
            |d, _| {
                let kinds = &[W4cMassTest::OneOf(&[W4cMassKind::Artifact, W4cMassKind::Enchantment, W4cMassKind::Planeswalker])];
                let cards = W4cMassCards { all_graveyards: false, tests: kinds, tapped: false, haste: false, black_zombies: false };
                spell(d, vec![], vec![Effect::LaneW4cMass(W4cMassEffect::Reanimate(cards))]);
            },
        ),
        // APNAP as Merciless Executioner's.
        "Abyssal Gatekeeper" => s(&["When this creature dies, each player sacrifices a creature of their choice."], |d, _| {
            let effects = vec![
                Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 1 },
                Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 1 },
            ];
            on(d, When::Dies, vec![], effects);
        }),
        // Shroud (the Aura's own) from its oracle keywords.
        "Diplomatic Immunity" => s(&["Enchant creature", "Enchanted creature has shroud."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 0, 0, Keywords::SHROUD);
        }),
        // Flash and hexproof from its oracle keywords; backup as Bright-Palm's, granting hexproof.
        "Saiba Cryptomancer" => s(&["Backup 1"], |d, _| {
            let backup = Effect::LaneW3cF(W3cFEffect::Backup { slot: 0, n: 1, keywords: Keywords::HEXPROOF });
            on(d, When::Enters, vec![CREATURE], vec![backup]);
        }),
        "Blood Hustler" => s(
            &[
                "Whenever you commit a crime, put a +1/+1 counter on this creature. This ability triggers only once each turn.",
                "{3}{B}: Target opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                activated(d, "{3}{B}", false, vec![OPPONENT], drain);
            },
        ),
        // Trample from its oracle keywords; the trigger as Diligent Excavator's.
        "Surtr, Fiery Jötun" => s(&["Whenever you cast a historic spell, Surtr deals 3 damage to any target."], |d, _| {
            on(d, When::LpPcYouCastHistoric, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
        }),
        // As the Lair in pg_d1.
        "Crosis's Catacombs" => s(
            &["When this land enters, sacrifice it unless you return a non-Lair land you control to its owner's hand.", "{T}: Add {U}, {B}, or {R}."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnNonSubtypeLandOrSacrificeSelf("Lair")]);
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black, Color::Red]));
            },
        ),
        // Lifelink from its oracle keywords; bestow as pg_b's Bestow {1}{G} card.
        "Hopeful Eidolon" => s(&["Bestow {3}{W}", "Enchanted creature gets +1/+1 and has lifelink."], |d, _| {
            d.alt_cost = Some((ManaCost::parse("{3}{W}").expect("cost"), 0));
            d.overload_spell = Some(Ability::new(vec![Filter::CREATURE], vec![]));
            d.mana_ext.bestow = true;
            attached(d, false, 1, 1, Keywords::LIFELINK);
        }),
        // Modular as Arcbound Ravager's (w3_c_h).
        "Arcbound Slith" => s(
            &["Whenever this creature deals combat damage to a player, put a +1/+1 counter on it.", "Modular 1"],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.enters_counters = Some((1, Condition::Always));
                let machine = Filter { artifact_cards: true, ..CREATURE };
                may(d, When::Dies, vec![machine], vec![share_counters()]);
            },
        ),
        "Servant of the Scale" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "When this creature dies, put X +1/+1 counters on target creature you control, where X is the number of +1/+1 counters on this creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.enters_counters = Some((1, Condition::Always));
                on(d, When::Dies, vec![YOUR_CREATURE], vec![share_counters()]);
            },
        ),
        // As Splinterfright.
        "Boneyard Wurm" => s(
            &["Boneyard Wurm's power and toughness are each equal to the number of creature cards in your graveyard."],
            |d, _| {
                const YARD: N = N::Cards(W::You, What::CREATURE);
                d.subsystems.w3c_a.cda = Some((Some(YARD), Some(YARD)));
            },
        ),
        "Seven-Tail Mentor" => s(
            &["When this creature enters or dies, put a +1/+1 counter on target creature or Vehicle you control."],
            |d, _| {
                let f = Filter { artifacts: true, grpc_creature_or_vehicle: true, controller: Controller::You, ..CREATURE };
                for when in [When::Enters, When::Dies] {
                    on(d, when, vec![f], vec![Effect::Counters { slot: 0, n: 1 }]);
                }
            },
        ),
        "Blue Elemental Blast" => s(
            &["Choose one —", "• Counter target red spell.", "• Destroy target red permanent."],
            |d, _| {
                let red_spell = Filter { color: Some(3), ..SPELL };
                let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, controller: Controller::Any, ..Filter::ANY };
                let red_permanent = Filter { color: Some(3), ..any };
                modes(d, vec![Ability::new(vec![red_spell], vec![Effect::Counter(0)]), Ability::new(vec![red_permanent], vec![Effect::Destroy(0)])]);
            },
        ),
        // The batch count as The Ozolith's amount.
        "Woodland Champion" => s(
            &["Whenever one or more tokens you control enter, put that many +1/+1 counters on this creature."],
            |d, _| on(d, When::OneOrMoreTokensYouControlEnter, vec![], vec![Effect::CountersSelfAmount]),
        ),
        // Haste from its oracle keywords; the exile as The Great Goblin's.
        "Clockwork Percussionist" => s(
            &["When this creature dies, exile the top card of your library. You may play it until the end of your next turn."],
            |d, _| {
                let exile = bolt_core::LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None };
                on(d, When::Dies, vec![], vec![Effect::LaneLpPb(exile)]);
            },
        ),
        // Each player's own count, as Incite Rebellion's.
        "Acidic Soil" => s(&["Acidic Soil deals damage to each player equal to the number of lands they control."], |d, _| {
            spell(d, vec![], vec![run(N::Permanents(W::Each, What::LAND), Do::Damage(To::Players(W::Everyone)))]);
        }),
        // Flash from its oracle keywords.
        "Hollowhenge Overlord" => s(
            &["At the beginning of your upkeep, for each creature you control that's a Wolf or a Werewolf, create a 2/2 green Wolf creature token."],
            |d, t| {
                const WOLVES: What = What { subtypes: &["Wolf", "Werewolf"], ..What::CREATURE };
                let make = run(N::Permanents(W::You, WOLVES), Do::Tokens { who: W::You, def: t.wolf_green });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![make]);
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
    "Shardless Outlander",
    "Thieving Otter",
    "Forceful Denial",
    "Storm Skreelix",
    "Spyglass Siren",
    "Tyrranax Atrocity",
    "Cranial Ram",
    "Poison-Blade Mentor",
    "You Happen On a Glade",
    "Hidden Necropolis",
    "Ruins of Trokair",
    "Witch's Cauldron",
    "Pore Over the Pages",
    "Escarpment Fortress",
    "Twins of Maurer Estate",
    "Revolutionist",
    "Sejiri Steppe",
    "Stirge",
    "Young Blue Dragon // Sand Augury",
    "Emrakul's Hatcher",
    "Enclave Cryptologist",
    "Arno Dorian",
    "Achilles Davenport",
    "Sudden Edict",
    "Kor Bladewhirl",
    "Bucky Barnes, Eager Ally",
    "Triumphant Reckoning",
    "Abyssal Gatekeeper",
    "Diplomatic Immunity",
    "Saiba Cryptomancer",
    "Blood Hustler",
    "Surtr, Fiery Jötun",
    "Crosis's Catacombs",
    "Hopeful Eidolon",
    "Arcbound Slith",
    "Servant of the Scale",
    "Boneyard Wurm",
    "Seven-Tail Mentor",
    "Blue Elemental Blast",
    "Woodland Champion",
    "Clockwork Percussionist",
    "Acidic Soil",
    "Hollowhenge Overlord",
];
