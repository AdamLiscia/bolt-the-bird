//! pool-grow round 5 (pb, all of grow_rounds.json[4].out_of_pool): cards grown into the CMD pool past
//! its tokens (assets/CMD_oracle_ext.json). Engine pieces in game/grow5.rs (`G5Effect`); tests in
//! tests/pg_grow_r5_pb.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::{G5Effect, LpPbEffect};

fn g5(e: G5Effect) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G5(e))
}

const CREATURE_OR_PLANESWALKER: Filter = Filter {
    players: false,
    ..Filter::ANY
};
const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};
const ARTIFACT_OR_ENCHANTMENT_: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    enchantments: true,
    ..Filter::ANY
};

fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Alrund's Epiphany" => s(
            &[
                "Create two 1/1 blue Bird creature tokens with flying. Take an extra turn after this one. Exile Alrund's Epiphany.",
                "Foretell {4}{U}{U}",
            ],
            |d, t| {
                let birds = Effect::CreateToken {
                    who: Who::You,
                    def: t.bird,
                    n: 2,
                };
                spell(d, vec![], vec![birds, Effect::ExtraTurn, Effect::ExileSourceSpell]);
                foretell(d, "{4}{U}{U}");
            },
        ),
        "Capture of Jingzhou" => s(&["Take an extra turn after this one."], |d, _| {
            spell(d, vec![], vec![Effect::ExtraTurn])
        }),
        "City of Traitors" => s(&["When you play another land, sacrifice this land.", "{T}: Add {C}{C}."], |d, _| {
            // Trigger 0, put on the stack by `Game::g5_land_played` (game/grow5.rs).
            on(d, When::Never, vec![], vec![Effect::SacrificeSource]);
            d.lp_pb.g5_on_other_land_played = Some(0);
            d.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            d.mana_amount = 2;
        }),
        "Emergence Zone" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: You may cast spells this turn as though they had flash."],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                let n = activated(d, "{1}", true, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::FlashThisTurn)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Erode" => s(
            &["Destroy target creature or planeswalker. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::DestroyControllerMayFetchBasicTapped(0)]),
        ),
        "Kiora, Behemoth Beckoner" => s(
            &["Whenever a creature you control with power 4 or greater enters, draw a card.", "\u{2212}1: Untap target permanent."],
            |d, _| {
                on(d, When::YourCreatureEntersWithPowerAtLeast(4), vec![], vec![draw(1)]);
                loyalty(d, -1, Ability::new(vec![PERMANENT], vec![Effect::UntapTarget(0)]));
            },
        ),
        "Klauth's Will" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "\u{2022} Breathe Flame \u{2014} Klauth's Will deals X damage to each creature without flying.",
                "\u{2022} Smash Relics \u{2014} Destroy up to X target artifacts and/or enchantments.",
            ],
            |d, _| {
                // "Up to X targets" as Kozilek's Command: twelve optional slots, at most X chosen.
                const UP_TO: u8 = 12;
                let relic = Filter {
                    up_to_x: true,
                    ..ARTIFACT_OR_ENCHANTMENT_
                };
                let flame = Effect::DamageX {
                    to: Recipient::EachCreature { without_flying: true },
                };
                let smash = || -> Ability {
                    let mut a = Ability::new(vec![relic; UP_TO as usize], (0..UP_TO).map(Effect::Destroy).collect());
                    a.min_targets = Some(0);
                    a
                };
                let mut both = smash();
                both.effects.insert(0, flame);
                d.modes = vec![Ability::new(vec![], vec![flame]), smash(), both];
                d.last_mode_needs_commander = true;
            },
        ),
        "Lay Down Arms" => s(
            &["Exile target creature with mana value less than or equal to the number of Plains you control. Its controller gains 3 life."],
            |d, _| {
                let creature = Filter {
                    g5_mv_at_most_plains: true,
                    ..CREATURE
                };
                let gain = Effect::GainLife {
                    who: Who::ControllerOf(0),
                    n: 3,
                };
                spell(d, vec![creature], vec![Effect::Exile(0), gain]);
            },
        ),
        "Merchant Scroll" => s(
            &["Search your library for a blue instant card, reveal that card, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::G5BlueInstant, SearchTo::Hand)]),
        ),
        "Nexus of Fate" => s(
            &[
                "Take an extra turn after this one.",
                "If Nexus of Fate would be put into a graveyard from anywhere, reveal Nexus of Fate and shuffle it into its owner's library instead.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::ExtraTurn]);
                d.shuffle_instead_of_graveyard = true; // CR 614.1a
            },
        ),
        "Orim's Chant" => s(
            &["Kicker {W}", "Target player can't cast spells this turn. If this spell was kicked, creatures can't attack this turn."],
            |d, _| {
                d.kicker = ManaCost::parse("{W}");
                spell(d, vec![Filter::PLAYER], vec![g5(G5Effect::CantCastKickedNoAttacks(0))]);
            },
        ),
        "Primevals' Glorious Rebirth" => s(
            &["Return all legendary permanent cards from your graveyard to the battlefield."],
            // A legendary sorcery (CR 205.4e) needs a legendary creature or planeswalker to cast.
            |d, _| spell(d, vec![], vec![g5(G5Effect::ReturnLegendaryPermanents)]),
        ),
        "Resculpt" => s(
            &["Exile target artifact or creature. Its controller creates a 4/4 blue and red Elemental creature token."],
            |d, t| {
                let token = Effect::CreateToken {
                    who: Who::ControllerOf(0),
                    def: t.grown("elemental_4_4_blue_red"),
                    n: 1,
                };
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![Effect::Exile(0), token]);
            },
        ),
        "Sarkhan, Dragonsoul" => s(
            &[
                "+2: Sarkhan deals 1 damage to each opponent and each creature your opponents control.",
                "\u{2212}3: Sarkhan deals 4 damage to target player or planeswalker.",
                "\u{2212}9: Search your library for any number of Dragon creature cards, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                let ping = Effect::DamageEachOpponentAndTheirs {
                    amount: 1,
                    player: true,
                    planeswalkers: false,
                };
                loyalty(d, 2, Ability::new(vec![], vec![ping]));
                loyalty(d, -3, Ability::new(vec![PLAYER_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0))]));
                loyalty(d, -9, Ability::new(vec![], vec![g5(G5Effect::SubtypeCreaturesToBattlefield("Dragon"))]));
            },
        ),
        "Sarkhan Unbroken" => s(
            &[
                "+1: Draw a card, then add one mana of any color.",
                "\u{2212}2: Create a 4/4 red Dragon creature token with flying.",
                "\u{2212}8: Search your library for any number of Dragon creature cards, put them onto the battlefield, then shuffle.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![draw(1), Effect::AddManaAnyColor]));
                let dragon = Effect::CreateToken {
                    who: Who::You,
                    def: t.dragon,
                    n: 1,
                };
                loyalty(d, -2, Ability::new(vec![], vec![dragon]));
                loyalty(d, -8, Ability::new(vec![], vec![g5(G5Effect::SubtypeCreaturesToBattlefield("Dragon"))]));
            },
        ),
        "Serenity" => s(
            &["At the beginning of your upkeep, destroy all artifacts and enchantments. They can't be regenerated."],
            |d, _| {
                let all = g5(G5Effect::DestroyArtifactsEnchantmentsNoRegen);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![all]);
            },
        ),
        "Stubborn Denial" => s(
            &[
                "Counter target noncreature spell unless its controller pays {1}.",
                "Ferocious \u{2014} If you control a creature with power 4 or greater, counter that spell instead.",
            ],
            |d, _| {
                let noncreature = Filter {
                    spell_creature: Some(false),
                    ..SPELL
                };
                spell(d, vec![noncreature], vec![g5(G5Effect::StubbornDenial(0))]);
            },
        ),
        "Temporal Trespass" => s(&["Delve", "Take an extra turn after this one. Exile Temporal Trespass."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![], vec![Effect::ExtraTurn, Effect::ExileSourceSpell]);
        }),
        "Timeless Lotus" => s(&["Timeless Lotus enters tapped.", "{T}: Add {W}{U}{B}{R}{G}."], |d, _| {
            d.enters_tapped = true;
            let wubrg = Color::ALL.into_iter().map(|color| Effect::AddMana { color, n: 1 }).collect();
            activated(d, "", true, vec![], wubrg);
        }),
        "Up the Beanstalk" => s(
            &["When this enchantment enters and whenever you cast a spell with mana value 5 or greater, draw a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                on(d, When::LpPbYouCastMvAtLeast(5), vec![], vec![draw(1)]);
            },
        ),
        _ => None,
    }
}

/// The cards scripted here.
pub const PG_GROW_R5_PB_SCRIPTED: &[&str] = &[
    "Alrund's Epiphany",
    "Capture of Jingzhou",
    "City of Traitors",
    "Emergence Zone",
    "Erode",
    "Kiora, Behemoth Beckoner",
    "Klauth's Will",
    "Lay Down Arms",
    "Merchant Scroll",
    "Nexus of Fate",
    "Orim's Chant",
    "Primevals' Glorious Rebirth",
    "Resculpt",
    "Sarkhan, Dragonsoul",
    "Sarkhan Unbroken",
    "Serenity",
    "Stubborn Denial",
    "Temporal Trespass",
    "Timeless Lotus",
    "Up the Beanstalk",
];
