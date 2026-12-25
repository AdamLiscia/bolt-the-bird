//! Cards push 5, lane M: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_m.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::LpHEffect;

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
];
