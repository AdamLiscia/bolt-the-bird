//! Cards push 5, lane PF: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pf.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{MpPbEffect, T8Effect, W3cDAmount, W3cDCount, W3cHCount, W3cHSet};

/// Extort (CR 702.101), as week_wa's: "Whenever you cast a spell, you may pay {W/B}. If you do,
/// each opponent loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        // More than two players: each opponent loses 1 and you gain the total (replaces the next
        // two effects, the two-player drain; game/mp_pb.rs).
        Effect::MpPb(MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

/// Every other creature on the battlefield, anyone's.
const OTHER_CREATURES: Filter = Filter {
    other: true,
    ..CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Each opponent's own land count (`W3cAWho::Each`), taken for each before any damage.
        "Treacherous Terrain" => s(
            &[
                "Treacherous Terrain deals damage to each opponent equal to the number of lands that player controls.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                let lands = N::Permanents(W::Each, What::LAND);
                let hit = W3cAEffect::Run(lands, Do::Damage(To::Players(W::Opponents))).effect();
                spell(d, vec![], vec![hit]);
                // Landcycling as w3_s6's (searches that say "reveal" don't model the reveal).
                let i = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[i].from_hand_discard = true;
            },
        ),
        // Undaunted as w3_c_d's. The two slots are one "two target creatures" word: different
        // creatures (`Game::same_word_slots`, CR 115.3).
        "Curtains' Call" => s(&["Undaunted", "Destroy two target creatures."], |d, _| {
            d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::Opponents, 1));
            spell(d, vec![CREATURE; 2], vec![Effect::Destroy(0), Effect::Destroy(1)]);
        }),
        // An enchantment, so "another nontoken creature dies" is every nontoken creature.
        "Life Insurance" => s(
            &[
                "Extort",
                "Whenever a nontoken creature dies, you lose 1 life and create a Treasure token.",
            ],
            |d, t| {
                extort(d);
                let effects = vec![
                    Effect::LoseLife { who: Who::You, n: 1 },
                    Effect::CreateToken {
                        who: Who::You,
                        def: t.treasure,
                        n: 1,
                    },
                ];
                on(d, When::AnotherNontokenCreatureDies, vec![], effects);
            },
        ),
        // The player names the other creature to tap (`tap_named_permanent`, as Earthcraft's).
        "Selesnya Evangel" => s(
            &["{1}, {T}, Tap an untapped creature you control: Create a 1/1 green Saproling creature token."],
            |d, t| {
                let make = Effect::CreateToken {
                    who: Who::You,
                    def: t.saproling,
                    n: 1,
                };
                let i = activated(d, "{1}", true, vec![], vec![make]);
                d.activated[i].tap_named_permanent = Some(YOUR_CREATURE);
            },
        ),
        "Deathbringer Regent" => s(
            &["When this creature enters, if you cast it from your hand and there are five or more other creatures on the battlefield, destroy all other creatures."],
            |d, _| {
                let five = Condition::W3cHAtLeast(W3cHCount::Size(W3cHSet::Filter(&OTHER_CREATURES)), 5);
                let cond = Condition::Both(Box::new(Condition::CastFromHand), Box::new(five));
                let destroy = W3cAEffect::Destroy(On::Each(W::Everyone, What::CREATURE.other())).effect();
                on_if(d, cond, vec![], vec![destroy]);
            },
        ),
        // Vanishing as w3_l4's. "Another": never the Treefolk's own card (`Filter::other`).
        "Deadwood Treefolk" => s(
            &[
                "Vanishing 3",
                "When this creature enters or leaves the battlefield, return another target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                d.vanishing = 3;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::VanishingTick]);
                let card = Filter {
                    other: true,
                    ..graveyard_cards(true, Controller::You)
                };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                on(d, When::LeavesBattlefield, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // A Saga creature as Summon: Bahamut. III's reflexive trigger as The Ancient One's.
        "Summon: Kujata" => s(
            &[
                "I \u{2014} Lightning \u{2014} This creature deals 3 damage to each of up to two target creatures.",
                "II \u{2014} Ice \u{2014} Up to three target creatures can't block this turn.",
                "III \u{2014} Fire \u{2014} Discard a card, then draw two cards. When you discard a card this way, this creature deals damage equal to that card's mana value to each opponent.",
            ],
            |d, _| {
                let bolts = vec![damage(3, Recipient::Target(0)), damage(3, Recipient::Target(1))];
                chapter(d, 1, up_to(vec![CREATURE; 2], bolts));
                let cant: Vec<Effect> = (0..3)
                    .map(|slot| Effect::Grant {
                        slot,
                        keywords: Keywords::CANT_BLOCK,
                    })
                    .collect();
                chapter(d, 2, up_to(vec![CREATURE; 3], cant));
                let n = d.triggers.len() + 1; // the When::Never trigger, right after chapter III
                let fire = vec![
                    Effect::LaneT8(T8Effect::DiscardOneRemembered),
                    draw(2),
                    Effect::LaneT8(T8Effect::ReflexiveWithDiscardedManaValue(n)),
                ];
                chapter(d, 3, Ability::new(vec![], fire));
                on(d, When::Never, vec![], vec![Effect::DamageEachOpponentAmount]);
            },
        ),
        // Reinforce (CR 702.77): an activated ability from hand, discarding the card as its cost.
        "Hunting Triad" => s(
            &[
                "Create three 1/1 green Elf Warrior creature tokens.",
                "Reinforce 3\u{2014}{3}{G}",
            ],
            |d, t| {
                let make = Effect::CreateToken {
                    who: Who::You,
                    def: t.elf_warrior,
                    n: 3,
                };
                spell(d, vec![], vec![make]);
                let i = activated(d, "{3}{G}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 3 }]);
                d.activated[i].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

pub const W5_PF_SCRIPTED: &[&str] = &[
    "Treacherous Terrain",
    "Curtains' Call",
    "Life Insurance",
    "Selesnya Evangel",
    "Deathbringer Regent",
    "Deadwood Treefolk",
    "Summon: Kujata",
    "Hunting Triad",
];
