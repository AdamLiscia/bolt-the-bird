//! Cards push 5, lane PF: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pf.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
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

/// Green permanents you control.
const YOUR_GREEN_PERMANENTS: Filter = Filter {
    any_permanent: true,
    controller: Controller::You,
    color: Some(4),
    ..Filter::ANY
};

/// Black permanents you control.
const YOUR_BLACK_PERMANENTS: Filter = Filter {
    color: Some(2),
    ..YOUR_GREEN_PERMANENTS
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
        // Round 2.
        // The player names each creature (`tap_named_permanent`, `tap_named_count`, as Sigil
        // Tracer's); the Shepherd itself may be one of them.
        "Nullmage Shepherd" => s(
            &["Tap four untapped creatures you control: Destroy target artifact or enchantment."],
            |d, _| {
                let i = activated(d, "", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[i].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[i].tap_named_count = 4;
                d.activated[i].tap_named_includes_source = true;
            },
        ),
        // As Nullmage Shepherd's cost (it's a Zombie too); the reanimation as Virtue of Persistence's.
        "Gravespawn Sovereign" => s(
            &["Tap five untapped Zombies you control: Put target creature card from a graveyard onto the battlefield under your control."],
            |d, _| {
                let i = activated(d, "", false, vec![graveyard_cards(true, Controller::Any)], vec![Effect::Reanimate(0)]);
                d.activated[i].tap_named_permanent = Some(Filter {
                    subtype: Some("Zombie"),
                    ..YOUR_CREATURE
                });
                d.activated[i].tap_named_count = 5;
                d.activated[i].tap_named_includes_source = true;
            },
        ),
        // A Forest: {T}: Add {G} (CR 305.6), as blc_b's typed duals.
        "Sapseep Forest" => s(
            &[
                "This land enters tapped.",
                "{G}, {T}: You gain 1 life. Activate only if you control two or more green permanents.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let i = activated(d, "{G}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let two = W3cHCount::Size(W3cHSet::Filter(&YOUR_GREEN_PERMANENTS));
                d.activated[i].lpa_only_if = Some(Condition::W3cHAtLeast(two, 2));
            },
        ),
        // Awaken cast as a kicker of the difference, as Scatter to the Winds (pg_c): {5}{W}{W}{W}
        // is {3}{W}{W} plus {2}{W}. The land is awakened after the creatures are destroyed.
        "Planar Outburst" => s(&["Destroy all nonland creatures.", "Awaken 4\u{2014}{5}{W}{W}{W}"], |d, _| {
            let nonland = What {
                creature: true,
                nonland: true,
                ..What::ANY
            };
            let destroy = W3cAEffect::Destroy(On::Each(W::Everyone, nonland)).effect();
            spell(d, vec![], vec![destroy]);
            d.kicker = ManaCost::parse("{2}{W}");
            let land = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                lands: true,
                controller: Controller::You,
                ..Filter::ANY
            };
            d.kicked_spell = Some(Ability::new(vec![land], vec![destroy, Effect::Awaken { slot: 0, n: 4 }]));
        }),
        // Round 3.
        // As Sapseep Forest.
        "Leechridden Swamp" => s(
            &[
                "This land enters tapped.",
                "{B}, {T}: Each opponent loses 1 life. Activate only if you control two or more black permanents.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let drain = Effect::LoseLife {
                    who: Who::EachOpponent,
                    n: 1,
                };
                let i = activated(d, "{B}", true, vec![], vec![drain]);
                let two = W3cHCount::Size(W3cHSet::Filter(&YOUR_BLACK_PERMANENTS));
                d.activated[i].lpa_only_if = Some(Condition::W3cHAtLeast(two, 2));
            },
        ),
        // The discard as Yawgmoth's (`discard_any_card`, the player names the card); the tap cost
        // as Nullmage Shepherd's, the Cryptbreaker itself a Zombie that may be tapped.
        "Cryptbreaker" => s(
            &[
                "{1}{B}, {T}, Discard a card: Create a 2/2 black Zombie creature token.",
                "Tap three untapped Zombies you control: You draw a card and lose 1 life.",
            ],
            |d, t| {
                let zombie = Effect::CreateToken {
                    who: Who::You,
                    def: t.zombie,
                    n: 1,
                };
                let i = activated(d, "{1}{B}", true, vec![], vec![zombie]);
                d.activated[i].discard_any_card = true;
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                let i = activated(d, "", false, vec![], vec![draw(1), lose]);
                d.activated[i].tap_named_permanent = Some(Filter {
                    subtype: Some("Zombie"),
                    ..YOUR_CREATURE
                });
                d.activated[i].tap_named_count = 3;
                d.activated[i].tap_named_includes_source = true;
            },
        ),
        // "That player": the caster the trigger is about (`W3cAWho::About`).
        "Gleeful Arsonist" => s(
            &["Whenever an opponent casts a noncreature spell, this creature deals damage equal to its power to that player."],
            |d, _| {
                let hit = W3cAEffect::Run(N::Source(Stat::Power), Do::Damage(To::Players(W::About))).effect();
                on(d, When::OpponentCastsNoncreature, vec![], vec![hit]);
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
    "Nullmage Shepherd",
    "Gravespawn Sovereign",
    "Sapseep Forest",
    "Planar Outburst",
    "Leechridden Swamp",
    "Cryptbreaker",
    "Gleeful Arsonist",
];
