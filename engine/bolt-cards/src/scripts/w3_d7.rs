//! Cards push 3, desktop lane D7: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d7.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpBEffect, LpPbEffect, LpPdSlot, LpUEffect, StaticCondition};

/// "Unearth {cost}" (as Perennial Behemoth, pg_b).
fn unearth(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![Effect::Unearth]);
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
}

/// "Crew N" (as The Regalia, pg_grow_r2_pc).
fn crew(d: &mut CardDef, power: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[n].crew = power;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Lorescale Coatl" => s(&["Whenever you draw a card, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Underworld Coinsmith" => s(
            &[
                "Constellation — Whenever this creature or another enchantment you control enters, you gain 1 life.",
                "{W}{B}, Pay 1 life: Each opponent loses 1 life.",
            ],
            |d, _| {
                on(d, When::EnchantmentYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let drain = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
                let n = activated(d, "{W}{B}", false, vec![], vec![drain]);
                d.activated[n].life = 1;
            },
        ),
        "Evolution Charm" => s(
            &[
                "Choose one —",
                "• Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "• Return target creature card from your graveyard to your hand.",
                "• Target creature gains flying until end of turn.",
            ],
            |d, _| {
                let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
                        Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]),
                        Ability::new(vec![CREATURE], vec![fly]),
                    ],
                );
            },
        ),
        "Krosan Warchief" => s(
            &["Beast spells you cast cost {1} less to cast.", "{1}{G}: Regenerate target Beast."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Beast", 1));
                let beast = Filter { subtype: Some("Beast"), ..CREATURE };
                activated(d, "{1}{G}", false, vec![beast], vec![Effect::Regenerate(0)]);
            },
        ),
        // Undying is a keyword (`Keywords::UNDYING`), read from the card's text.
        "Evernight Shade" => s(&["{B}: This creature gets +1/+1 until end of turn."], |d, _| {
            activated(d, "{B}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        "Super Mutant Scavenger" => s(
            &["When this creature enters or dies, return up to one target Aura or Equipment card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { subtypes_any: &["Aura", "Equipment"], ..graveyard_cards(false, Controller::You) };
                for when in [When::Enters, When::Dies] {
                    let ability = up_to(vec![card], vec![Effect::Bounce(0)]);
                    d.triggers.push(Trigger { when, ability });
                }
            },
        ),
        "Tri-Sentinel, Act of Vengeance" => s(
            &[
                "When Tri-Sentinel enters, for each opponent, Tri-Sentinel deals 3 damage to up to one target creature that player controls.",
                "Unearth {7}",
            ],
            |d, _| {
                let hits = per_slot(OPP_CREATURE, |k| damage(3, Recipient::Target(k)));
                let ability = up_to(per_player(OPP_CREATURE, LpPdSlot::EachUpTo), hits);
                d.triggers.push(Trigger { when: When::Enters, ability });
                unearth(d, "{7}");
            },
        ),
        "Elemental Masterpiece" => s(
            &["Create two 4/4 blue and red Elemental creature tokens.", "{U/R}{U/R}, Discard this card: Create a Treasure token."],
            |d, t| {
                let def = t.grown("elemental_4_4_blue_red");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let n = activated(d, "{U/R}{U/R}", false, vec![], vec![treasure]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // As Horizon Canopy (pg_grow_r6_pc).
        "Silent Clearing" => s(
            &["{T}, Pay 1 life: Add {W} or {B}.", "{1}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::AddManaEither(Color::White, Color::Black)]);
                d.activated[n].life = 1;
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Raksha Golden Cub" => s(
            &["As long as Raksha Golden Cub is equipped, Cat creatures you control get +2/+2 and have double strike."],
            |d, _| {
                // Raksha is a Cat: itself and the other Cats, each while it's equipped.
                for scope in [Scope::This, Scope::OtherYourSubtype("Cat")] {
                    static_on(d, scope, false, Keywords::DOUBLE_STRIKE);
                    let st = d.statics.last_mut().expect("just added");
                    (st.power, st.toughness) = (2, 2);
                    st.condition = Some(StaticCondition::LpFSourceEquipped);
                }
            },
        ),
        "Roil Cartographer" => s(
            &["Landfall — Whenever a land you control enters, you get {E} .", "{T}, Pay six {E}: Draw three cards."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::Energy(1)]);
                let n = activated(d, "", true, vec![], vec![draw(3)]);
                d.activated[n].lppa_energy = 6;
            },
        ),
        "Azure Mage" => s(&["{3}{U}: Draw a card."], |d, _| {
            activated(d, "{3}{U}", false, vec![], vec![draw(1)]);
        }),
        "Sphinx of Magosi" => s(&["{2}{U}: Draw a card, then put a +1/+1 counter on this creature."], |d, _| {
            activated(d, "{2}{U}", false, vec![], vec![draw(1), Effect::CountersSelf { n: 1 }]);
        }),
        // As Turbulent Fen (pg_grow_r6_pc).
        "Turbulent Steppe" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            d.gr_pc.enters_tapped_unless_opponents_lands = 8;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
        }),
        // As Iron Maiden (pg_lp_pb).
        "Viseling" => s(
            &["At the beginning of each opponent's upkeep, this creature deals X damage to that player, where X is the number of cards in their hand minus 4."],
            |d, _| {
                let hurt = vec![Effect::LaneLpPb(LpPbEffect::DamageActivePlayerHandMinusFour)];
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::NotYourTurn, vec![], hurt);
            },
        ),
        "Medusa, Inhuman Queen" => s(&["Whenever a player casts a noncreature spell, put a +1/+1 counter on Medusa."], |d, _| {
            for when in [When::YouCastNoncreature, When::OpponentCastsNoncreature] {
                on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
            }
        }),
        "Kill! Maim! Burn!" => s(
            &[
                "Choose one or more —",
                "• Destroy target artifact.",
                "• Destroy target creature.",
                "• Kill! Maim! Burn! deals 3 damage to target player.",
            ],
            |d, _| {
                // Every nonempty set of the three, as Casualties of War (blc_b). Bit i: mode i.
                let kinds = [ARTIFACT, CREATURE, Filter::PLAYER];
                let sets = (1u32..8).map(|m| {
                    let chosen: Vec<usize> = (0..3).filter(|i| m & (1 << i) != 0).collect();
                    let slot = |(k, &i): (usize, &usize)| match i {
                        2 => damage(3, Recipient::Target(k as u8)),
                        _ => Effect::Destroy(k as u8),
                    };
                    let effects = chosen.iter().enumerate().map(slot).collect();
                    Ability::new(chosen.iter().map(|&i| kinds[i]).collect(), effects)
                });
                modes(d, sets.collect());
            },
        ),
        // The base power and toughness as Super State (pg_d3).
        "Almost Perfect" => s(
            &["Enchant creature", "Enchanted creature has base power and toughness 9/10 and has indestructible."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::INDESTRUCTIBLE);
                d.statics.last_mut().expect("just added").base_pt = Some((9, 10));
            },
        ),
        "Enigma Thief" => s(
            &[
                "Prowl {3}{U}",
                "When this creature enters, for each opponent, return up to one target nonland permanent that player controls to its owner's hand.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{3}{U}").expect("cost"), 0));
                d.mana_ext.prowl = true;
                let ability = up_to(per_player(OPP_NONLAND, LpPdSlot::EachUpTo), per_slot(OPP_NONLAND, Effect::Bounce));
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Arjun, the Shifting Flame" => s(
            &["Whenever you cast a spell, put the cards in your hand on the bottom of your library in any order, then draw that many cards."],
            |d, _| on(d, When::YouCast, vec![], vec![Effect::HandToBottomDrawThatMany(Who::You)]),
        ),
        "Lita, Little Orphan Amphibian" => s(
            &[
                "Alliance — Whenever another creature you control enters, choose one that hasn't been chosen this turn.",
                "• Put a +1/+1 counter on Lita.",
                "• Create a Food token.",
                "• Scry 1.",
            ],
            |d, t| {
                let modes = vec![
                    Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
                    Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]),
                    Ability::new(vec![], vec![Effect::Scry { n: 1 }]),
                ];
                on_modal(d, When::AnotherCreatureYouControlEnters, None, modes);
                d.modes_once_each_turn = true;
            },
        ),
        "N'Yami-Class Mother Ship" => s(
            &[
                "Whenever this Vehicle deals combat damage to a player, look at the top card of your library. If it's a permanent card, you may put it onto the battlefield. If you don't put it onto the battlefield, put it into your hand.",
                "Crew 3",
            ],
            |d, _| {
                let look = Effect::TopCardsOntoBattlefield { n: 1, up_to: 1, noncreature_nonland: false, max_mv: None, rest_to_hand: true };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![look]);
                crew(d, 3);
            },
        ),
        // Putting the five back in any order and then taking the top one is the same choice as
        // taking one and ordering the rest.
        "Diabolic Vision" => s(
            &["Look at the top five cards of your library. Put one of them into your hand and the rest on top of your library in any order."],
            |d, _| spell(d, vec![], vec![Effect::LookTopReorder(5), Effect::LaneLpU(LpUEffect::TopCardToHand)]),
        ),
        "Junktown" => s(
            &["{T}: Add {C}.", "{4}{R}, {T}, Sacrifice this land: Create three Junk tokens."],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let junk = Effect::CreateToken { who: Who::You, def: t.grown("junk"), n: 3 };
                let n = activated(d, "{4}{R}", true, vec![], vec![junk]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // IV: one target slot per opponent, as Tri-Sentinel's.
        "In the Darkness Bind Them" => s(
            &[
                "I, II, III \u{2014} Create a 3/3 black Wraith creature token with menace. The Ring tempts you.",
                "IV \u{2014} For each opponent, gain control of up to one target creature that player controls until end of turn. Untap those creatures. They gain haste until end of turn. The Ring tempts you.",
            ],
            |d, t| {
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                for n in 1..=3 {
                    let wraith = Effect::CreateToken { who: Who::You, def: t.grown("wraith_3_3_black_menace"), n: 1 };
                    chapter(d, n, Ability::new(vec![], vec![wraith, tempts]));
                }
                let mut effects = per_slot(OPP_CREATURE, Effect::GainControlUntilEot);
                effects.extend(per_slot(OPP_CREATURE, Effect::UntapTarget));
                effects.extend(per_slot(OPP_CREATURE, |slot| Effect::Grant { slot, keywords: Keywords::HASTE }));
                effects.push(tempts);
                chapter(d, 4, up_to(per_player(OPP_CREATURE, LpPdSlot::EachUpTo), effects));
            },
        ),
        "Jedit Ojanen of Efrava" => s(
            &[
                "Whenever Jedit Ojanen attacks or blocks, create a 2/2 green Cat Warrior creature token with forestwalk.",
            ],
            |d, t| {
                let cat = Effect::CreateToken { who: Who::You, def: t.grown("cat_warrior_2_2_green_forestwalk"), n: 1 };
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![], vec![cat]);
                }
            },
        ),
        _ => None,
    }
}

pub const W3_D7_SCRIPTED: &[&str] = &[
    "Lorescale Coatl",
    "Underworld Coinsmith",
    "Evolution Charm",
    "Krosan Warchief",
    "Evernight Shade",
    "Super Mutant Scavenger",
    "Tri-Sentinel, Act of Vengeance",
    "Elemental Masterpiece",
    "Silent Clearing",
    "Raksha Golden Cub",
    "Roil Cartographer",
    "Azure Mage",
    "Sphinx of Magosi",
    "Turbulent Steppe",
    "Viseling",
    "Medusa, Inhuman Queen",
    "Kill! Maim! Burn!",
    "Almost Perfect",
    "Enigma Thief",
    "Arjun, the Shifting Flame",
    "Lita, Little Orphan Amphibian",
    "N'Yami-Class Mother Ship",
    "Diabolic Vision",
    "Junktown",
    "In the Darkness Bind Them",
    "Jedit Ojanen of Efrava",
];
