//! Cards push 4, engine lane P5: cards that give bonuses or keywords to a group of permanents
//! (`Scope::W4cP5`, `Effect::LaneW4cP5`; bolt-core game/w4c_p5.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p5.rs.

use super::*;

use bolt_core::{LpBEffect, LpPaEffect, P5Is, P5Static, W4cP5Effect};

/// "[Group] get +P/+T and have [keywords]."
fn group(d: &mut CardDef, who: P5Static, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::W4cP5(who), false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

/// "[Group] get +P/+T and gain [keywords] until end of turn."
fn group_eot(who: &'static [P5Is], power: i32, toughness: i32, keywords: Keywords) -> Effect {
    Effect::LaneW4cP5(W4cP5Effect::GroupEot {
        who,
        power,
        toughness,
        keywords,
    })
}

const COMMANDER_CREATURES: &[P5Is] = &[P5Is::You, P5Is::Creature, P5Is::Commander];
const LEGENDARY_CREATURES: &[P5Is] = &[P5Is::You, P5Is::Creature, P5Is::Legendary];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bastion Protector" => s(
            &["Commander creatures you control get +2/+2 and have indestructible."],
            |d, _| group(d, P5Static::of(COMMANDER_CREATURES), 2, 2, Keywords::INDESTRUCTIBLE),
        ),
        "Bloodsworn Steward" => s(
            &["Commander creatures you control get +2/+2 and have haste."],
            |d, _| group(d, P5Static::of(COMMANDER_CREATURES), 2, 2, Keywords::HASTE),
        ),
        "Guardian Augmenter" => s(
            &["Commander creatures you control get +2/+2.", "Commanders you control have hexproof."],
            |d, _| {
                group(d, P5Static::of(COMMANDER_CREATURES), 2, 2, Keywords::NONE);
                group(d, P5Static::of(&[P5Is::You, P5Is::Commander]), 0, 0, Keywords::HEXPROOF);
            },
        ),
        "Flowering of the White Tree" => s(
            &[
                "Legendary creatures you control get +2/+1 and have ward {1}.",
                "Nonlegendary creatures you control get +1/+1.",
            ],
            |d, _| {
                let legends = P5Static { ward: 1, ..P5Static::of(LEGENDARY_CREATURES) };
                group(d, legends, 2, 1, Keywords::NONE);
                let others = &[P5Is::You, P5Is::Creature, P5Is::Not(&P5Is::Legendary)];
                group(d, P5Static::of(others), 1, 1, Keywords::NONE);
            },
        ),
        "Day of Destiny" => s(&["Legendary creatures you control get +2/+2."], |d, _| {
            group(d, P5Static::of(LEGENDARY_CREATURES), 2, 2, Keywords::NONE);
        }),
        "Always Watching" => s(
            &["Nontoken creatures you control get +1/+1 and have vigilance."],
            |d, _| {
                let nontoken = &[P5Is::You, P5Is::Creature, P5Is::Not(&P5Is::Token)];
                group(d, P5Static::of(nontoken), 1, 1, Keywords::VIGILANCE);
            },
        ),
        "Creakwood Liege" => s(
            &[
                "Other black creatures you control get +1/+1.",
                "Other green creatures you control get +1/+1.",
                "At the beginning of your upkeep, you may create a 1/1 black and green Worm creature token.",
            ],
            |d, t| {
                let black = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::Black)];
                let green = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::Green)];
                group(d, P5Static::of(black), 1, 1, Keywords::NONE);
                group(d, P5Static::of(green), 1, 1, Keywords::NONE);
                let worm = Effect::CreateToken { who: Who::You, def: t.worm_black_green, n: 1 };
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![worm]);
            },
        ),
        "Death Baron" => s(
            &["Skeletons you control and other Zombies you control get +1/+1 and have deathtouch."],
            |d, _| {
                // One static, so a Zombie Skeleton gets it once.
                let who = &[
                    P5Is::You,
                    P5Is::Any(&[
                        P5Is::Subtype("Skeleton"),
                        P5Is::All(&[P5Is::Other, P5Is::Subtype("Zombie")]),
                    ]),
                ];
                group(d, P5Static::of(who), 1, 1, Keywords::DEATHTOUCH);
            },
        ),
        "Spider-Ham, Peter Porker" => s(
            &[
                "When Spider-Ham enters, create a Food token.",
                "Animal May-Ham \u{2014} Other Spiders, Boars, Bats, Bears, Birds, Cats, Dogs, Frogs, Jackals, Lizards, Mice, Otters, Rabbits, Raccoons, Rats, Squirrels, Turtles, and Wolves you control get +1/+1.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let animals = &[
                    P5Is::You,
                    P5Is::Other,
                    P5Is::Any(&[
                        P5Is::Subtype("Spider"),
                        P5Is::Subtype("Boar"),
                        P5Is::Subtype("Bat"),
                        P5Is::Subtype("Bear"),
                        P5Is::Subtype("Bird"),
                        P5Is::Subtype("Cat"),
                        P5Is::Subtype("Dog"),
                        P5Is::Subtype("Frog"),
                        P5Is::Subtype("Jackal"),
                        P5Is::Subtype("Lizard"),
                        P5Is::Subtype("Mouse"),
                        P5Is::Subtype("Otter"),
                        P5Is::Subtype("Rabbit"),
                        P5Is::Subtype("Raccoon"),
                        P5Is::Subtype("Rat"),
                        P5Is::Subtype("Squirrel"),
                        P5Is::Subtype("Turtle"),
                        P5Is::Subtype("Wolf"),
                    ]),
                ];
                group(d, P5Static::of(animals), 1, 1, Keywords::NONE);
            },
        ),
        "Lord of the Accursed" => s(
            &["Other Zombies you control get +1/+1.", "{1}{B}, {T}: All Zombies gain menace until end of turn."],
            |d, _| {
                group(d, P5Static::of(&[P5Is::You, P5Is::Other, P5Is::Subtype("Zombie")]), 1, 1, Keywords::NONE);
                activated(d, "{1}{B}", true, vec![], vec![group_eot(&[P5Is::Subtype("Zombie")], 0, 0, Keywords::MENACE)]);
            },
        ),
        "Tori D'Avenant, Fury Rider" => s(
            &["Whenever Tori D'Avenant attacks, all other attacking creatures you control get +1/+1 until end of turn. Other red attacking creatures you control gain trample until end of turn. Untap each other white attacking creature you control."],
            |d, _| {
                let all = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Attacking];
                let red = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Attacking, P5Is::Color(Color::Red)];
                let white = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Attacking, P5Is::Color(Color::White)];
                on(
                    d,
                    When::Attacks,
                    vec![],
                    vec![
                        group_eot(all, 1, 1, Keywords::NONE),
                        group_eot(red, 0, 0, Keywords::TRAMPLE),
                        Effect::LaneW4cP5(W4cP5Effect::UntapGroup(white)),
                    ],
                );
            },
        ),
        "Steel-Plume Marshal" => s(
            &["Whenever this creature attacks, other attacking creatures you control with flying get +2/+2 until end of turn."],
            |d, _| {
                let fliers = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Attacking, P5Is::Has(Keywords::FLYING)];
                on(d, When::Attacks, vec![], vec![group_eot(fliers, 2, 2, Keywords::NONE)]);
            },
        ),
        "Iron Man, Armored Avenger" => s(
            &[
                "Whenever you draw a card, put a +1/+1 counter on target creature.",
                "Whenever Iron Man attacks, other attacking modified creatures gain flying until end of turn.",
            ],
            |d, _| {
                on(d, When::YouDraw, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let modified = &[P5Is::Other, P5Is::Creature, P5Is::Attacking, P5Is::Modified];
                on(d, When::Attacks, vec![], vec![group_eot(modified, 0, 0, Keywords::FLYING)]);
            },
        ),
        "Dora Milaje Elite" => s(
            &[
                "When this creature enters, if an opponent controls more lands than you, create a tapped Vibranium token.",
                "Sacrifice this creature: Legendary permanents you control gain indestructible until end of turn.",
            ],
            |d, t| {
                let vibranium = Effect::LaneLpPa(LpPaEffect::TokenTapped(t.grown("vibranium")));
                conditional(d, When::Enters, Condition::OpponentControlsMoreLands, vec![], vec![vibranium]);
                let legends = &[P5Is::You, P5Is::Legendary];
                let n = activated(d, "", false, vec![], vec![group_eot(legends, 0, 0, Keywords::INDESTRUCTIBLE)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Job select and the subtype as Paladin's Arms (w3_s11).
        "Dancer's Chakrams" => s(
            &[
                "Job select",
                "Equipped creature gets +2/+2, has lifelink and \"Other commanders you control get +2/+2 and have lifelink,\" and is a Performer in addition to its other types.",
                "Krishna \u{2014} Equip {3}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero))]);
                attached(d, false, 2, 2, Keywords::LIFELINK);
                let others = P5Static {
                    from_host: true,
                    ..P5Static::of(&[P5Is::You, P5Is::Other, P5Is::Commander])
                };
                group(d, others, 2, 2, Keywords::LIFELINK);
                d.lp_b.equipped_subtype = Some("Performer");
                equip(d, "{3}");
            },
        ),
        // Anyone's Goblins; the landwalk by `P5Static::landwalk`.
        "Goblin King" => s(&["Other Goblins get +1/+1 and have mountainwalk."], |d, _| {
            let goblins = P5Static { landwalk: Some("Mountain"), ..P5Static::of(&[P5Is::Other, P5Is::Subtype("Goblin")]) };
            group(d, goblins, 1, 1, Keywords::NONE);
        }),
        "Deathbringer Liege" => s(
            &[
                "Other white creatures you control get +1/+1.",
                "Other black creatures you control get +1/+1.",
                "Whenever you cast a white spell, you may tap target creature.",
                "Whenever you cast a black spell, you may destroy target creature if it's tapped.",
            ],
            |d, _| {
                let white = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::White)];
                let black = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::Black)];
                group(d, P5Static::of(white), 1, 1, Keywords::NONE);
                group(d, P5Static::of(black), 1, 1, Keywords::NONE);
                may(d, When::YouCastColor(Color::White as usize), vec![CREATURE], vec![Effect::Tap(0)]);
                let kill = Effect::LaneW4cP5(W4cP5Effect::DestroyIfTapped(0));
                may(d, When::YouCastColor(Color::Black as usize), vec![CREATURE], vec![kill]);
            },
        ),
        "Feline Sovereign" => s(
            &[
                "Other Cats you control get +1/+1 and have protection from Dogs.",
                "Whenever one or more Cats you control deal combat damage to a player, destroy up to one target artifact or enchantment that player controls.",
            ],
            |d, _| {
                let cats = P5Static {
                    protection_from: Some("Dog"),
                    ..P5Static::of(&[P5Is::You, P5Is::Other, P5Is::Subtype("Cat")])
                };
                group(d, cats, 1, 1, Keywords::NONE);
                let when = When::W4cP5GroupHitsPlayer(&[P5Is::You, P5Is::Subtype("Cat")]);
                let f = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT_OR_ENCHANTMENT };
                on(d, when, vec![f], vec![Effect::Destroy(0)]);
                d.triggers.last_mut().expect("just added").ability.min_targets = Some(0);
            },
        ),
        "Lord of Atlantis" => s(&["Other Merfolk get +1/+1 and have islandwalk."], |d, _| {
            group(d, P5Static::of(&[P5Is::Other, P5Is::Subtype("Merfolk")]), 1, 1, Keywords::ISLANDWALK);
        }),
        "Silkguard" => s(
            &[
                "Put a +1/+1 counter on each of up to X target creatures you control.",
                "Auras, Equipment, and modified creatures you control gain hexproof until end of turn.",
            ],
            |d, _| {
                // "Up to X" as Klauth's Will: twelve optional slots, at most X of them filled.
                const UP_TO: u8 = 12;
                let creature = Filter { up_to_x: true, controller: Controller::You, ..CREATURE };
                let mut effects: Vec<Effect> = (0..UP_TO).map(|slot| Effect::Counters { slot, n: 1 }).collect();
                const MODIFIED: P5Is = P5Is::All(&[P5Is::Creature, P5Is::Modified]);
                let who = &[P5Is::You, P5Is::Any(&[P5Is::Subtype("Aura"), P5Is::Subtype("Equipment"), MODIFIED])];
                effects.push(group_eot(who, 0, 0, Keywords::HEXPROOF));
                spell(d, vec![creature; UP_TO as usize], effects);
                d.spell.as_mut().expect("just set").min_targets = Some(0);
            },
        ),
        "Cavalry Pegasus" => s(
            &["Whenever this creature attacks, each attacking Human gains flying until end of turn."],
            |d, _| {
                let humans = &[P5Is::Creature, P5Is::Attacking, P5Is::Subtype("Human")];
                on(d, When::Attacks, vec![], vec![group_eot(humans, 0, 0, Keywords::FLYING)]);
            },
        ),
        "Lord of the Undead" => s(
            &[
                "Other Zombie creatures get +1/+1.",
                "{1}{B}, {T}: Return target Zombie card from your graveyard to your hand.",
            ],
            |d, _| {
                let zombies = &[P5Is::Other, P5Is::Creature, P5Is::Subtype("Zombie")];
                group(d, P5Static::of(zombies), 1, 1, Keywords::NONE);
                let card = Filter { subtype: Some("Zombie"), ..graveyard_cards(false, Controller::You) };
                activated(d, "{1}{B}", true, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Thraben Watcher" => s(
            &[
                "Other nontoken creatures you control get +1/+1 and have vigilance.",
            ],
            |d, _| {
                let nontoken = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Not(&P5Is::Token)];
                group(d, P5Static::of(nontoken), 1, 1, Keywords::VIGILANCE);
            },
        ),
        "Bad Moon" => s(&["Black creatures get +1/+1."], |d, _| {
            group(d, P5Static::of(&[P5Is::Creature, P5Is::Color(Color::Black)]), 1, 1, Keywords::NONE);
        }),
        _ => None,
    }
}

pub const W4_C_P5_SCRIPTED: &[&str] = &[
    "Bastion Protector",
    "Bloodsworn Steward",
    "Guardian Augmenter",
    "Flowering of the White Tree",
    "Day of Destiny",
    "Always Watching",
    "Creakwood Liege",
    "Death Baron",
    "Spider-Ham, Peter Porker",
    "Lord of the Accursed",
    "Tori D'Avenant, Fury Rider",
    "Steel-Plume Marshal",
    "Iron Man, Armored Avenger",
    "Dora Milaje Elite",
    "Dancer's Chakrams",
    "Goblin King",
    "Feline Sovereign",
    "Lord of Atlantis",
    "Silkguard",
    "Cavalry Pegasus",
    "Lord of the Undead",
    "Thraben Watcher",
    "Bad Moon",
    "Deathbringer Liege",
];
