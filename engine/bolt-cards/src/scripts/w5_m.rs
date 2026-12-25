//! Cards push 5, lane M: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_m.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::card::LpPbSpend;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{G13Effect, LpHEffect, LpPbEffect, LpVEffect, W3cHCount, W3cHEffect, W3cHSet};

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

/// A manland's "{cost}: This land becomes a P/T [colors] [types] creature [with keywords] until end
/// of turn. It's still a land.", as pg_d3's.
fn manland(
    power: i32,
    toughness: i32,
    subtypes: &'static [&'static str],
    keywords: Keywords,
    colors: Option<[bool; 5]>,
) -> Effect {
    Effect::BecomeCreatureUntilEotWith {
        power,
        toughness,
        subtypes,
        keywords,
        colors,
        artifact: false,
        all_creature_types: false,
    }
}

const WHITE: Option<[bool; 5]> = Some([true, false, false, false, false]);

/// Extort (CR 702.101), as pg_lp_v's: each opponent loses 1 and you gain the total.
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

/// Prowess, as pg_grow_r10_pa's.
fn prowess(d: &mut CardDef) {
    on(
        d,
        When::YouCastNoncreature,
        vec![],
        vec![Effect::PumpSelf {
            power: 1,
            toughness: 1,
        }],
    );
}

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

const SPELL_IS: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    spells: true,
    spell_instant_or_sorcery: true,
    ..Filter::ANY
};

/// Count on resolution, then do it (lane C_A's counting effects).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "[scope] get +power/+toughness for each ...", continuously (as w3_c_a's).
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

/// The second of two creature targets: a different creature (`Filter::lp_pd_pair` relation 2).
const ANOTHER_CREATURE: Filter = Filter {
    lp_pd_pair: 0x02,
    ..CREATURE
};

const YOUR_ARTIFACTS: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    controller: Controller::You,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bloodthrone Vampire" => s(&["Sacrifice a creature: This creature gets +2/+2 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Catalyst Elemental" => s(&["Sacrifice this creature: Add {R}{R}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Red]));
            d.mana_amount = 2;
            d.sac_for_mana = true;
            d.mana_ext.sac_mana_no_tap = true;
        }),
        "Makindi Stampede // Makindi Mesas" => s(
            &[
                "Creatures you control get +2/+2 until end of turn.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {W}.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 2 }]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Makindi Mesas");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        "Cave of the Frost Dragon" => s(
            &[
                "If you control two or more other lands, this land enters tapped.",
                "{T}: Add {W}.",
                "{4}{W}: This land becomes a 3/4 white Dragon creature with flying until end of turn. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(1);
                d.mana = Some(ManaSource::of(&[Color::White]));
                activated(d, "{4}{W}", false, vec![], vec![manland(3, 4, &["Dragon"], Keywords::FLYING, WHITE)]);
            },
        ),
        "Pariah's Shield" => s(
            &["All damage that would be dealt to you is dealt to equipped creature instead.", "Equip {3}"],
            |d, _| {
                d.zones.damage_to_you_to_enchanted = true;
                equip(d, "{3}");
            },
        ),
        "Thriss, Nantuko Primus" => s(&["{G}, {T}: Target creature gets +5/+5 until end of turn."], |d, _| {
            activated(d, "{G}", true, vec![CREATURE], vec![pump(0, 5, 5)]);
        }),
        "Sparring Mummy" => s(&["When this creature enters, untap target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::UntapTarget(0)]);
        }),
        "Adorned Pouncer" => s(&["Eternalize {3}{W}{W}"], |d, _| {
            renew(d, "{3}{W}{W}", vec![], vec![Effect::EternalizeSelf]);
        }),
        "Vindictive Vampire" => s(
            &["Whenever another creature you control dies, this creature deals 1 damage to each opponent and you gain 1 life."],
            |d, _| {
                let effects = vec![damage(1, Recipient::EachOpponent), Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::AnotherCreatureYouControlDies, vec![], effects);
            },
        ),
        "Basilica Screecher" => s(&["Extort"], |d, _| extort(d)),
        "Monastery Swiftspear" => s(&["Prowess"], |d, _| prowess(d)),
        "Holy Day" => s(&["Prevent all combat damage that would be dealt this turn."], |d, _| {
            spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
        }),
        "Angelsong" | "Lull" => s(&["Prevent all combat damage that would be dealt this turn.", "Cycling {2}"], |d, _| {
            spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
            cycling(d, "{2}");
        }),
        "Great Teacher's Decree" => s(&["Creatures you control get +2/+1 until end of turn.", "Rebound"], |d, _| {
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 1 }, Effect::Rebound]);
        }),
        "Planar Cleansing" => s(&["Destroy all nonland permanents."], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpH(LpHEffect::DestroyAllNonland)]);
        }),
        "Peek" => s(&["Look at target player's hand.", "Draw a card."], |d, _| {
            // Looking at a hand is information only: no rules effect (as Gitaxian Probe's).
            spell(d, vec![Filter::PLAYER], vec![draw(1)]);
        }),
        "Judge's Familiar" => s(
            &["Sacrifice this creature: Counter target instant or sorcery spell unless its controller pays {1}."],
            |d, _| {
                let n = activated(d, "", false, vec![SPELL_IS], vec![Effect::CounterUnlessPays(0, 1, 1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Kindly Customer" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Feather of Flight" => s(
            &["Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature gets +1/+0 and has flying."],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                on(d, When::Enters, vec![], vec![draw(1)]);
                attached(d, false, 1, 0, Keywords::FLYING);
            },
        ),
        "Fishliver Oil" => s(&["Enchant creature", "Enchanted creature has islandwalk."], |d, _| {
            d.aura = true;
            spell(d, vec![CREATURE], vec![]);
            attached(d, false, 0, 0, Keywords::ISLANDWALK);
        }),
        "Archon of Absolution" => s(
            &[
                "Protection from white",
                "Creatures can't attack you or planeswalkers you control unless their controller pays {1} for each of those creatures.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, false, false, false];
                d.attack_tax = 1;
            },
        ),
        "Insolent Neonate" => s(&["Discard a card, Sacrifice this creature: Draw a card."], |d, _| {
            let n = activated(d, "", false, vec![], vec![draw(1)]);
            d.activated[n].discard_any_card = true;
            d.activated[n].sacrifice_self = true;
        }),
        "Sisay's Ring" => s(&["{T}: Add {C}{C}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            d.mana_amount = 2;
        }),
        "Costly Plunder" => s(
            &["As an additional cost to cast this spell, sacrifice an artifact or creature.", "Draw two cards."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Final Vengeance" => s(
            &["As an additional cost to cast this spell, sacrifice a creature or enchantment.", "Exile target creature."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreatureOrEnchantment);
                spell(d, vec![CREATURE], vec![Effect::Exile(0)]);
            },
        ),
        "Shambling Shell" => s(&["Sacrifice this creature: Put a +1/+1 counter on target creature.", "Dredge 3"], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            d.activated[n].sacrifice_self = true;
            d.zones.lpg_dredge = 3;
        }),
        "Spike Weaver" => s(
            &[
                "This creature enters with three +1/+1 counters on it.",
                "{2}, Remove a +1/+1 counter from this creature: Put a +1/+1 counter on target creature.",
                "{1}, Remove a +1/+1 counter from this creature: Prevent all combat damage that would be dealt this turn.",
            ],
            |d, _| {
                d.enters_counters = Some((3, Condition::Always));
                let n = activated(d, "{2}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].remove_plus_counters = 1;
                let n = activated(d, "{1}", false, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Leonin Abunas" => s(&["Artifacts you control have hexproof."], |d, _| {
            static_on(d, Scope::LpGuYourArtifacts, false, Keywords::HEXPROOF);
        }),
        "Street Riot" => s(&["During your turn, creatures you control get +1/+0 and have trample."], |d, _| {
            static_on(d, Scope::YourCreatures, true, Keywords::TRAMPLE);
            d.statics.last_mut().expect("just added").power = 1;
        }),
        "Time of Need" => s(
            &["Search your library for a legendary creature card, reveal it, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::LpPdLegendaryCreature, SearchTo::Hand)]),
        ),
        "Wirewood Herald" => s(
            &["When this creature dies, you may search your library for an Elf card, reveal that card, put it into your hand, then shuffle."],
            |d, _| may(d, When::Dies, vec![], vec![search(SearchFor::Subtype("Elf"), SearchTo::Hand)]),
        ),
        "Reki, the History of Kamigawa" => s(&["Whenever you cast a legendary spell, draw a card."], |d, _| {
            on(d, When::YouCastLegendary, vec![], vec![draw(1)]);
        }),
        "Deduce" => s(&["Draw a card. Investigate."], |d, t| {
            spell(d, vec![], vec![draw(1), Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Shadow Rift" => s(&["Target creature gains shadow until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::SHADOW }, draw(1)]);
        }),
        "Words of Wisdom" => s(&["You draw two cards, then each other player draws a card."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::Draw { who: Who::EachOpponent, n: 1 }]);
        }),
        "Raise the Alarm" => s(&["Create two 1/1 white Soldier creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("soldier_1_1_white"), n: 2 }]);
        }),
        "Call of the Conclave" => s(&["Create a 3/3 green Centaur creature token."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("centaur_3_3_green"), n: 1 }]);
        }),
        "Vinereap Mentor" => s(&["When this creature enters or dies, create a Food token."], |d, t| {
            for when in [When::Enters, When::Dies] {
                on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
            }
        }),
        "Ajani, Adversary of Tyrants" => s(
            &[
                "+1: Put a +1/+1 counter on each of up to two target creatures.",
                "\u{2212}2: Return target creature card with mana value 2 or less from your graveyard to the battlefield.",
                "\u{2212}7: You get an emblem with \"At the beginning of your end step, create three 1/1 white Cat creature tokens with lifelink.\"",
            ],
            |d, t| {
                let two = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                loyalty(d, 1, up_to(vec![CREATURE, ANOTHER_CREATURE], two));
                let card = Filter { max_mana_value: Some(2), ..graveyard_cards(true, Controller::You) };
                loyalty(d, -2, Ability::new(vec![card], vec![Effect::Reanimate(0)]));
                let n = d.triggers.len();
                let cats = Effect::CreateToken { who: Who::You, def: t.grown("cat_1_1_white_lifelink"), n: 3 };
                on(d, When::Never, vec![], vec![cats]);
                let when = When::EndStep { your_turn_only: true };
                loyalty(d, -7, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::Triggered { when, trigger: n })]));
            },
        ),
        "Doombot Harbinger" => s(
            &[
                "When this creature enters, you may mill four cards.",
                "When this creature dies, you may exile this card. When you do, return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 4 }]);
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::Reflexive(2)]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
            },
        ),
        "Vogar, Necropolis Tyrant" => s(
            &[
                "Whenever another creature dies during your turn, put a +1/+1 counter on Vogar.",
                "When Vogar dies, draw a card for each +1/+1 counter on it.",
            ],
            |d, _| {
                conditional(d, When::AnotherCreatureDies, Condition::YourTurn, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::Dies, vec![], vec![run(N::Source(Stat::PlusCounters), Do::Draw(W::You))]);
            },
        ),
        "Twinferno" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} When you cast your next instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy.",
                "\u{2022} Target creature you control gains double strike until end of turn.",
            ],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(0)]),
                        Ability::new(vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]),
                    ],
                );
            },
        ),
        "Dragon's Desire" => s(&["Add {R} for each artifact your opponents control."], |d, _| {
            let red = W3cAEffect::Mana(N::Permanents(W::Opponents, What::ARTIFACT), Mana::Color(3)).effect();
            spell(d, vec![], vec![red]);
        }),
        "Lapis Orb of Dragonkind" => s(
            &["{T}: Add {U}. When you spend this mana to cast a Dragon creature spell, scry 2."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                d.lp_pb.spend_trigger = Some(LpPbSpend::DragonCreatureSpell);
                on(d, When::LpPbManaSpent, vec![], vec![Effect::Scry { n: 2 }]);
            },
        ),
        "Valgavoth's Faithful" => s(
            &["{3}{B}, Sacrifice this creature: Return target creature card from your graveyard to the battlefield. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{3}{B}", false, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Reclaim" => s(&["Put target card from your graveyard on top of your library."], |d, _| {
            spell(d, vec![graveyard_cards(false, Controller::You)], vec![Effect::ToLibrary(0, true)]);
        }),
        "Honor the Fallen" => s(
            &["Exile all creature cards from all graveyards. You gain 1 life for each card exiled this way."],
            |d, _| {
                let exile = W3cAEffect::ExileCards(W::Everyone, What::CREATURE).effect();
                spell(d, vec![], vec![exile, run(N::ThisWay(W::Everyone, What::CREATURE), Do::GainLife(W::You))]);
            },
        ),
        "Lightning-Rig Crew" => s(
            &["{T}: This creature deals 1 damage to each opponent.", "Whenever you cast a Pirate spell, untap this creature."],
            |d, _| {
                activated(d, "", true, vec![], vec![damage(1, Recipient::EachOpponent)]);
                on(d, When::YouCastSubtype("Pirate"), vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Priest of Urabrask" => s(&["When this creature enters, add {R}{R}{R}."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::AddMana { color: Color::Red, n: 3 }]);
        }),
        "Reverent Hoplite" => s(
            &["When this creature enters, create a number of 1/1 white Human Soldier creature tokens equal to your devotion to white."],
            |d, t| {
                let def = t.grown("human_soldier_1_1_white");
                let n = N::Devotion([true, false, false, false, false]);
                on(d, When::Enters, vec![], vec![run(n, Do::Tokens { who: W::You, def })]);
            },
        ),
        "Fuel for the Cause" => s(&["Counter target spell, then proliferate."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::Proliferate]);
        }),
        "Burning Prophet" => s(
            &["Whenever you cast a noncreature spell, this creature gets +1/+0 until end of turn, then scry 1."],
            |d, _| {
                let effects = vec![Effect::PumpSelf { power: 1, toughness: 0 }, Effect::Scry { n: 1 }];
                on(d, When::YouCastNoncreature, vec![], effects);
            },
        ),
        "Vastwood Fortification // Vastwood Thicket" => s(
            &[
                "Put a +1/+1 counter on target creature.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {G}.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Vastwood Thicket");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Green]));
            },
        ),
        "Radiant, Archangel" => s(&["Radiant gets +1/+1 for each other creature on the battlefield with flying."], |d, _| {
            let fliers = What { creature: true, keywords: Some(Keywords::FLYING), other: true, ..What::ANY };
            per(d, Scope::This, 1, 1, N::Permanents(W::Everyone, fliers));
        }),
        "Crawl from the Cellar" => s(
            &[
                "Return target creature card from your graveyard to your hand. Put a +1/+1 counter on up to one target Zombie you control.",
                "Flashback {3}{B}",
            ],
            |d, _| {
                let zombie = Filter { subtype: Some("Zombie"), ..YOUR_CREATURE };
                let mut a = Ability::new(
                    vec![graveyard_cards(true, Controller::You), zombie],
                    vec![Effect::Bounce(0), Effect::Counters { slot: 1, n: 1 }],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
                d.flashback = ManaCost::parse("{3}{B}");
            },
        ),
        "Lethal Protection" => s(
            &["Destroy target creature. Return up to one target creature card from your graveyard to your hand."],
            |d, _| {
                let mut a = Ability::new(
                    vec![CREATURE, graveyard_cards(true, Controller::You)],
                    vec![Effect::Destroy(0), Effect::Bounce(1)],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Essence Capture" => s(
            &["Counter target creature spell. Put a +1/+1 counter on up to one target creature you control."],
            |d, _| {
                let creature_spell = Filter { spell_creature: Some(true), ..SPELL };
                let mut a = Ability::new(
                    vec![creature_spell, YOUR_CREATURE],
                    vec![Effect::Counter(0), Effect::Counters { slot: 1, n: 1 }],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Muster the Departed" => s(
            &[
                "When this enchantment enters, create a 1/1 white Spirit creature token with flying.",
                "Morbid \u{2014} At the beginning of your end step, if a creature died this turn, populate.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
                let when = When::EndStep { your_turn_only: true };
                conditional(d, when, Condition::CreatureDiedThisTurn, vec![], vec![Effect::Populate]);
            },
        ),
        "Bramblewood Paragon" => s(
            &[
                "Each other Warrior creature you control enters with an additional +1/+1 counter on it.",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                d.subtype_enters_with_counter = Some("Warrior");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        "Oliphaunt" => s(
            &[
                "Whenever this creature attacks, another target creature you control gets +2/+0 and gains trample until end of turn.",
                "Mountaincycling {1}",
            ],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let e = vec![pump(0, 2, 0), Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
                on(d, When::Attacks, vec![another], e);
                let n = activated(d, "{1}", false, vec![], vec![search(SearchFor::Subtype("Mountain"), SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Polyraptor" => s(
            &["Enrage \u{2014} Whenever this creature is dealt damage, create a token that's a copy of this creature."],
            |d, _| {
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::DealtDamage, vec![], vec![copy]);
            },
        ),
        "Restless Fortress" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W} or {B}.",
                "{2}{W}{B}: This land becomes a 1/4 white and black Nightmare creature until end of turn. It's still a land.",
                "Whenever this land attacks, defending player loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
                let wb = Some([true, false, true, false, false]);
                activated(d, "{2}{W}{B}", false, vec![], vec![manland(1, 4, &["Nightmare"], Keywords::NONE, wb)]);
                let drain = vec![
                    Effect::LoseLife { who: Who::DefendingPlayer, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                ];
                on(d, When::Attacks, vec![], drain);
            },
        ),
        "Riddle Gate Gargoyle" => s(
            &[
                "When this creature enters, you get {E}{E}{E} .",
                "Whenever you attack, you may pay {E}{E}. When you do, target creature you control gains lifelink until end of turn.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                on(d, When::Enters, vec![], vec![Effect::Energy(3)]);
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(2), then: &[Effect::Reflexive(2)] });
                on(d, When::YouAttack, vec![], vec![pay]);
                let lifelink = Effect::Grant { slot: 0, keywords: Keywords::LIFELINK };
                on(d, When::Never, vec![YOUR_CREATURE], vec![lifelink]); // trigger 2: "when you do"
            },
        ),
        "Tezzeret, Artifice Master" => s(
            &[
                "+1: Create a 1/1 colorless Thopter artifact creature token with flying.",
                "0: Draw a card. If you control three or more artifacts, draw two cards instead.",
                "\u{2212}9: You get an emblem with \"At the beginning of your end step, search your library for a permanent card, put it onto the battlefield, then shuffle.\"",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]));
                let draw_n = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::Size(W3cHSet::Filter(&YOUR_ARTIFACTS)),
                    at_least: 3,
                    then: &[Effect::Draw { who: Who::You, n: 2 }],
                    otherwise: &[Effect::Draw { who: Who::You, n: 1 }],
                });
                loyalty(d, 0, Ability::new(vec![], vec![draw_n]));
                let n = d.triggers.len();
                let fetch = search(SearchFor::Permanent, SearchTo::Battlefield { tapped: false });
                on(d, When::Never, vec![], vec![fetch]);
                let when = When::EndStep { your_turn_only: true };
                loyalty(d, -9, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::Triggered { when, trigger: n })]));
            },
        ),
        // As Molten Slagheap's storage land (X capped at 10, as there), for {W} and/or {U}.
        "Calciform Pools" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{1}, Remove X storage counters from this land: Add X mana in any combination of {W} and/or {U}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                for x in 1..=10usize {
                    let n = activated(d, "{1}", false, vec![], vec![Effect::AddManaEither(Color::White, Color::Blue); x]);
                    d.activated[n].remove_kind_counters = x as i32;
                }
            },
        ),
        "Greta, Sweettooth Scourge" => s(
            &[
                "When Greta enters, create a Food token.",
                "{G}, Sacrifice a Food: Put a +1/+1 counter on target creature. Activate only as a sorcery.",
                "{1}{B}, Sacrifice a Food: You draw a card and you lose 1 life.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let n = activated(d, "{G}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sacrifice_subtype = Some("Food");
                d.activated[n].sorcery = true;
                let n = activated(d, "{1}{B}", false, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
                d.activated[n].sacrifice_subtype = Some("Food");
            },
        ),
        "Deadeye Harpooner" => s(
            &["Revolt \u{2014} When this creature enters, if a permanent left the battlefield under your control this turn, destroy target tapped creature an opponent controls."],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..OPP_CREATURE };
                conditional(d, When::Enters, Condition::W3cFRevolt, vec![tapped], vec![Effect::Destroy(0)]);
            },
        ),
        "Genesis" => s(
            &["At the beginning of your upkeep, if this creature is in your graveyard, you may pay {2}{G}. If you do, return target creature card from your graveyard to your hand."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}{G}").expect("cost"));
                on(d, When::LpAYourUpkeepInGraveyard, vec![graveyard_cards(true, Controller::You)], vec![pay, Effect::Bounce(0)]);
            },
        ),
        "Mortuary" => s(
            &["Whenever a creature is put into your graveyard from the battlefield, put that card on top of your library."],
            |d, _| {
                let it = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                on(d, When::CreatureToYourGraveyardFromBattlefieldIt, vec![it], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        "Glimpse the Core" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Search your library for a basic Forest card, put that card onto the battlefield tapped, then shuffle.",
                "\u{2022} Return target Cave card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                let forest = SearchFor::LandTypes { types: [false, false, false, false, true], basic: true };
                let cave = Filter { subtype: Some("Cave"), ..graveyard_cards(false, Controller::You) };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![search(forest, SearchTo::Battlefield { tapped: true })]),
                        Ability::new(vec![cave], vec![Effect::ReturnTapped(0)]),
                    ],
                );
            },
        ),
        "Tough Cookie" => s(
            &[
                "When this creature enters, create a Food token.",
                "{2}{G}: Until end of turn, target noncreature artifact you control becomes a 4/4 artifact creature.",
                "{2}, {T}, Sacrifice this creature: You gain 3 life.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let mine = Filter { noncreature: true, controller: Controller::You, ..ARTIFACT };
                let animate = Effect::SlotBecomesCreatureUntilEot {
                    slot: 0,
                    power: 4,
                    toughness: 4,
                    subtype: "",
                    keywords: Keywords::NONE,
                };
                activated(d, "{2}{G}", false, vec![mine], vec![animate]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "In the Trenches" => s(
            &[
                "Creatures you control get +1/+1.",
                "{5}{W}: Exile target nonland permanent you don't control until this enchantment leaves the battlefield. Activate only as a sorcery and only once.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                let n = activated(d, "{5}{W}", false, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                d.activated[n].sorcery = true;
                d.activated[n].once = true;
            },
        ),
        "Ratchet Bomb" => s(
            &[
                "{T}: Put a charge counter on this artifact.",
                "{T}, Sacrifice this artifact: Destroy each nonland permanent with mana value equal to the number of charge counters on this artifact.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", true, vec![], vec![Effect::LaneLpPb(LpPbEffect::G13(G13Effect::DestroyMvEqualCounters))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Explore the Underdark" => s(
            &[
                "Search your library for up to two basic land cards and/or Gate cards, put them onto the battlefield tapped, then shuffle.",
                "You take the initiative.",
            ],
            |d, _| {
                let lands = Effect::Search {
                    what: SearchFor::BasicLandOrGate,
                    to: SearchTo::Battlefield { tapped: true },
                    n: 2,
                    kicked_n: None,
                };
                spell(d, vec![], vec![lands, Effect::Subsystem(bolt_core::SubsystemEffect::TakeInitiative)]);
            },
        ),
        "Tolarian Kraken" => s(
            &["Whenever you draw a card, you may pay {1}. When you do, you may tap or untap target creature."],
            |d, _| {
                let one = ManaCost { generic: 1, ..ManaCost::default() };
                on(d, When::YouDraw, vec![], vec![Effect::MayPay(one), Effect::Reflexive(1)]);
                may(d, When::Never, vec![CREATURE], vec![Effect::TapOrUntap(0)]); // trigger 1: "when you do"
            },
        ),
        "Terror of Towashi" => s(
            &["Whenever this creature attacks, you may pay {3}{B}. When you do, return target creature card from your graveyard to the battlefield. It's a Phyrexian in addition to its other types."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{3}{B}").expect("cost"));
                on(d, When::Attacks, vec![], vec![pay, Effect::Reflexive(1)]);
                let back = vec![Effect::Reanimate(0), Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(0, &["Phyrexian"]))];
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], back); // trigger 1: "when you do"
            },
        ),
        // "A creature card" as `Pick::CreaturePowerAtMost(i32::MAX)` (every creature card's power qualifies).
        "Unseal the Necropolis" => s(
            &["Each player mills three cards. Then you return up to two creature cards from your graveyard to your hand."],
            |d, _| {
                let back = Effect::ReturnFromGraveyard { pick: Pick::CreaturePowerAtMost(i32::MAX) };
                let mill = [Effect::Mill { who: Who::You, n: 3 }, Effect::Mill { who: Who::EachOpponent, n: 3 }];
                spell(d, vec![], [mill.to_vec(), vec![back, back]].concat());
            },
        ),
        _ => None,
    }
}

pub const W5_M_SCRIPTED: &[&str] = &[
    "Bloodthrone Vampire",
    "Catalyst Elemental",
    "Makindi Stampede // Makindi Mesas",
    "Cave of the Frost Dragon",
    "Pariah's Shield",
    "Thriss, Nantuko Primus",
    "Sparring Mummy",
    "Adorned Pouncer",
    "Vindictive Vampire",
    "Basilica Screecher",
    "Monastery Swiftspear",
    "Holy Day",
    "Angelsong",
    "Lull",
    "Great Teacher's Decree",
    "Planar Cleansing",
    "Peek",
    "Judge's Familiar",
    "Kindly Customer",
    "Feather of Flight",
    "Fishliver Oil",
    "Archon of Absolution",
    "Insolent Neonate",
    "Sisay's Ring",
    "Costly Plunder",
    "Final Vengeance",
    "Shambling Shell",
    "Spike Weaver",
    "Leonin Abunas",
    "Street Riot",
    "Time of Need",
    "Wirewood Herald",
    "Reki, the History of Kamigawa",
    "Deduce",
    "Shadow Rift",
    "Words of Wisdom",
    "Raise the Alarm",
    "Call of the Conclave",
    "Vinereap Mentor",
    "Ajani, Adversary of Tyrants",
    "Doombot Harbinger",
    "Vogar, Necropolis Tyrant",
    "Twinferno",
    "Dragon's Desire",
    "Lapis Orb of Dragonkind",
    "Valgavoth's Faithful",
    "Reclaim",
    "Honor the Fallen",
    "Lightning-Rig Crew",
    "Priest of Urabrask",
    "Reverent Hoplite",
    "Fuel for the Cause",
    "Burning Prophet",
    "Vastwood Fortification // Vastwood Thicket",
    "Radiant, Archangel",
    "Crawl from the Cellar",
    "Lethal Protection",
    "Essence Capture",
    "Muster the Departed",
    "Bramblewood Paragon",
    "Oliphaunt",
    "Polyraptor",
    "Restless Fortress",
    "Riddle Gate Gargoyle",
    "Tezzeret, Artifice Master",
    "Calciform Pools",
    "Greta, Sweettooth Scourge",
    "Deadeye Harpooner",
    "Genesis",
    "Mortuary",
    "Glimpse the Core",
    "Tough Cookie",
    "In the Trenches",
    "Ratchet Bomb",
    "Explore the Underdark",
    "Tolarian Kraken",
    "Terror of Towashi",
    "Unseal the Necropolis",
];
