//! Cards push 5, lane meta3: the Standard and Modern meta cards core lane meta3's pieces unlock
//! (bolt-core game/w5c_meta3.rs): two-color target filters, Duress's discard, No More Lies,
//! Quantum Riddler's draw, and several small statics and effects.
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_meta3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    W3cEEffect, W3cEN, W3cEPlay, W3cEUntil, W3cEWho, W4cP3Effect, W4cP3From, W4cP3Pick, W4cP3Then, W4cP3What,
    W4cP3Who, W5cMeta3Effect, W5cMeta3Only,
};

const W: u8 = 1;
const U: u8 = 2;
const B: u8 = 4;
const R: u8 = 8;
const G: u8 = 16;

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn lane(e: W5cMeta3Effect) -> Effect {
    Effect::LaneW5cMeta3(e)
}

/// `f`, only of at least one of the colors in `mask` (WUBRG bits).
const fn colored(f: Filter, mask: u8) -> Filter {
    Filter {
        w5c_meta3: W5cMeta3Only::Colors(mask),
        ..f
    }
}

/// "Each opponent sacrifices a[n] `what` of their choice."
fn each_opponent_sacrifices(what: W4cP3What) -> Effect {
    Effect::LaneW4cP3(W4cP3Effect::Pick(W4cP3Pick {
        who: W4cP3Who::Opponents,
        by_you: false,
        from: W4cP3From::Controls(what),
        may: false,
        distinct: false,
        then: W4cP3Then::Sacrifice,
    }))
}

/// A static on `scope` giving `power`/`toughness` and `keywords`.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- two-color target filters ----
        "Deathmark" => s(&["Destroy target green or white creature."], |d, _| {
            spell(d, vec![colored(CREATURE, G | W)], vec![Effect::Destroy(0)]);
        }),
        "Celestial Purge" => s(&["Exile target black or red permanent."], |d, _| {
            let permanent = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                any_permanent: true,
                ..Filter::ANY
            };
            spell(d, vec![colored(permanent, B | R)], vec![Effect::Exile(0)]);
        }),
        "Terminal Criticism" => s(
            &["Destroy target creature or planeswalker that's blue or red. You gain 1 life."],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                spell(d, vec![colored(CREATURE_OR_PLANESWALKER, U | R)], vec![Effect::Destroy(0), gain]);
            },
        ),
        "Precise Redaction" => s(&["Counter target white or black spell."], |d, _| {
            spell(d, vec![colored(SPELL, W | B)], vec![Effect::Counter(0)]);
        }),
        "Essence Burn" => s(
            &["Essence Burn deals 5 damage to target black or green creature or planeswalker. If that permanent would die this turn, exile it instead."],
            |d, _| {
                let exile = lane(W5cMeta3Effect::ExileIfDiesThisTurn(0));
                spell(d, vec![colored(CREATURE_OR_PLANESWALKER, B | G)], vec![damage(5, Recipient::Target(0)), exile]);
            },
        ),
        "Get Out" => s(
            &[
                "Choose one —",
                "• Counter target creature or enchantment spell.",
                "• Return one or two target creatures and/or enchantments you own to your hand.",
            ],
            |d, _| {
                let spell = Filter { w5c_meta3: W5cMeta3Only::CreatureOrEnchantmentSpell, ..SPELL };
                // Two of one filter: one "target" word, two different permanents.
                let own = Filter {
                    players: false,
                    planeswalkers: false,
                    enchantments: true,
                    owned_by_you: true,
                    ..Filter::ANY
                };
                let mut bounce = Ability::new(vec![own, own], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                bounce.min_targets = Some(1);
                modes(d, vec![Ability::new(vec![spell], vec![Effect::Counter(0)]), bounce]);
            },
        ),
        // ---- discard, counter, draw ----
        "Duress" => s(
            &["Target opponent reveals their hand. You choose a noncreature, nonland card from it. That player discards that card."],
            |d, _| spell(d, vec![OPPONENT], vec![lane(W5cMeta3Effect::ChooseDiscardNoncreatureNonland(0))]),
        ),
        "No More Lies" => s(
            &["Counter target spell unless its controller pays {3}. If that spell is countered this way, exile it instead of putting it into its owner's graveyard."],
            |d, _| spell(d, vec![SPELL], vec![lane(W5cMeta3Effect::CounterUnlessPaysExile { slot: 0, n: 3 })]),
        ),
        "Quantum Riddler" => s(
            &[
                "When this creature enters, draw a card.",
                "As long as you have one or fewer cards in hand, if you would draw one or more cards, you draw that many cards plus one instead.",
                "Warp {1}{U}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                d.lp_pb.w5c_meta3.draw_plus_one = true;
                d.warp = ManaCost::parse("{1}{U}");
            },
        ),
        // ---- mass destruction, combat ----
        "Split Up" => s(
            &["Choose one —", "• Destroy all tapped creatures.", "• Destroy all untapped creatures."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![lane(W5cMeta3Effect::DestroyAllCreaturesTapped(true))]),
                        Ability::new(vec![], vec![lane(W5cMeta3Effect::DestroyAllCreaturesTapped(false))]),
                    ],
                );
            },
        ),
        "Endbringer" => s(
            &[
                "Untap this creature during each other player's untap step.",
                "{T}: This creature deals 1 damage to any target.",
                "{C}, {T}: Target creature can't attack or block this turn.",
                "{C}{C}, {T}: Draw a card.",
            ],
            |d, _| {
                d.gr_pc.untaps_self_on_others_untap = true;
                activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                activated(d, "{C}", true, vec![CREATURE], vec![lane(W5cMeta3Effect::CantAttackOrBlockThisTurn(0))]);
                activated(d, "{C}{C}", true, vec![], vec![draw(1)]);
            },
        ),
        "Brazen Borrower // Petty Theft" => s(
            &[
                "This creature can block only creatures with flying.",
                "Omen: Return target nonland permanent an opponent controls to its owner's hand.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta3.blocks_only_fliers = true;
                omen(d, Ability::new(vec![OPP_NONLAND], vec![Effect::Bounce(0)]));
                d.adventure = true;
            },
        ),
        "The Wondrous Wasp" => s(
            &["Wasp's Sting — When The Wondrous Wasp enters, tap up to one target creature. It loses all abilities for as long as The Wondrous Wasp remains on the battlefield."],
            |d, _| {
                let effects = vec![Effect::Tap(0), lane(W5cMeta3Effect::LosesAbilitiesWhileSource(0))];
                let mut a = Ability::new(vec![CREATURE], effects);
                a.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        // ---- statics ----
        "Lord of Atlantis" => s(
            &["Other Merfolk get +1/+1 and have islandwalk."],
            |d, _| anthem(d, Scope::W5cMeta3OtherSubtypeCreatures("Merfolk"), 1, 1, Keywords::ISLANDWALK),
        ),
        "Illness in the Ranks" => s(&["Creature tokens get -1/-1."], |d, _| {
            anthem(d, Scope::W5cMeta3CreatureTokens, -1, -1, Keywords::NONE);
        }),
        "Plague Engineer" => s(
            &[
                "As this creature enters, choose a creature type.",
                "Creatures of the chosen type your opponents control get -1/-1.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.lp_pb.w5c_meta3.choose_any_seen_type = true;
                anthem(d, Scope::W5cMeta3OpponentsCreaturesOfChosenType, -1, -1, Keywords::NONE);
            },
        ),
        "Sphinx of the Final Word" => s(
            &["This spell can't be countered.", "Instant and sorcery spells you control can't be countered."],
            |d, _| {
                d.uncounterable = true;
                d.lp_pb.w5c_meta3.your_instants_sorceries_uncounterable = true;
            },
        ),
        "Choke" => s(&["Islands don't untap during their controllers' untap steps."], |d, _| {
            d.lp_pb.w5c_meta3.choke = true;
        }),
        "Pick Your Poison" => s(
            &[
                "Choose one —",
                "• Each opponent sacrifices an artifact of their choice.",
                "• Each opponent sacrifices an enchantment of their choice.",
                "• Each opponent sacrifices a creature with flying of their choice.",
            ],
            |d, _| {
                let modes_of = [W4cP3What::Artifact, W4cP3What::Enchantment, W4cP3What::W5cCreatureWithFlying];
                modes(d, modes_of.map(|w| Ability::new(vec![], vec![each_opponent_sacrifices(w)])).to_vec());
            },
        ),
        "Eidolon of the Great Revel" => s(
            &["Whenever a player casts a spell with mana value 3 or less, this creature deals 2 damage to that player."],
            |d, _| on(d, When::W5cMeta3AnyPlayerCastsMvAtMost(3), vec![], vec![lane(W5cMeta3Effect::DamageThatPlayer(2))]),
        ),
        // ---- look, cast triggers ----
        "Ancient Stirrings" => s(
            &["Look at the top five cards of your library. You may reveal a colorless card from among them and put it into your hand. Then put the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::W5cMeta3Colorless,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::LpGuBottomAnyOrder,
                };
                spell(d, vec![], vec![look]);
            },
        ),
        "Questing Druid // Seek the Beast" => s(
            &[
                "Whenever you cast a spell that's white, blue, black, or red, put a +1/+1 counter on this creature.",
                "Omen: Exile the top two cards of your library. Until your next end step, you may play those cards.",
            ],
            |d, _| {
                on(d, When::W5cMeta3YouCastColors(W | U | B | R), vec![], vec![Effect::CountersSelf { n: 1 }]);
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(2),
                    play: Some(W3cEPlay::play(W3cEUntil::YourNextEndStep)),
                    link: false,
                    face_down: false,
                });
                omen(d, Ability::new(vec![], vec![exile]));
                d.adventure = true;
            },
        ),
        _ => None,
    }
}

pub const W5_META3_SCRIPTED: &[&str] = &[
    "Deathmark",
    "Celestial Purge",
    "Terminal Criticism",
    "Precise Redaction",
    "Essence Burn",
    "Get Out",
    "Duress",
    "No More Lies",
    "Quantum Riddler",
    "Split Up",
    "Endbringer",
    "Brazen Borrower // Petty Theft",
    "Lord of Atlantis",
    "Illness in the Ranks",
    "Plague Engineer",
    "Sphinx of the Final Word",
    "Choke",
    "Ancient Stirrings",
    "Questing Druid // Seek the Beast",
    "Pick Your Poison",
    "The Wondrous Wasp",
    "Eidolon of the Great Revel",
];
