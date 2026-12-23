//! Cards push 4, core lane type: cards unlocked by this lane's piece: type, color and base
//! power/toughness changes (bolt-core game/w4c_type.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_type.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpPcEffect, W3cHEffect, W3cHFrom, W3cHKinds, W4cBecome, W4cPt, W4cTargetsRule, W4cTypeDoes,
    W4cTypeEffect, W4cTypeOf, W4cTypeStatic, W4cTypeWho, W4C_TYPE_EVERYTHING,
};

/// A color and no other, by WUBRG number.
const fn only(color: usize) -> Option<[bool; 5]> {
    let mut c = [false; 5];
    c[color] = true;
    Some(c)
}

/// "[These] become [how] until end of turn."
fn become_eot(who: W4cTypeWho, how: W4cBecome) -> Effect {
    Effect::LaneW4cType(W4cTypeEffect::Become {
        who,
        how,
        for_good: false,
    })
}

/// "[These] become [how]", with no duration.
fn become_for_good(who: W4cTypeWho, how: W4cBecome) -> Effect {
    Effect::LaneW4cType(W4cTypeEffect::Become {
        who,
        how,
        for_good: true,
    })
}

/// A continuous type-changing effect of this permanent, listed by a static that says nothing itself.
fn continuous(d: &mut CardDef, of: W4cTypeOf, does: W4cTypeDoes) {
    static_on(d, Scope::This, false, Keywords::NONE);
    d.mana_ext.w4c_type.statics.push(W4cTypeStatic {
        of,
        enchantments: 0,
        does,
    });
}

/// The Wisps of Shadowmoor: a color and a keyword until end of turn, and a card.
fn wisps(d: &mut CardDef, color: usize, keywords: Keywords) {
    let how = W4cBecome {
        colors: only(color),
        keywords,
        ..W4cBecome::default()
    };
    spell(
        d,
        vec![CREATURE],
        vec![become_eot(W4cTypeWho::Slot(0), how), draw(1)],
    );
}

/// Flood counters: lane counters3's kind (`W4C_COUNTERS3_FLOOD`), for The Flood of Mars too.
const FLOOD: u8 = 93;

/// "Target land".
const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

/// "Put a [kind] counter on [the target in this slot]", a named kind (game/w4c_counters2.rs).
fn put_named(slot: u8, kind: u8) -> Effect {
    Effect::LaneW3cH(W3cHEffect::Put {
        on: W3cHFrom::Slot(slot),
        kind: W3cHKinds::One(kind),
        n: 1,
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "becomes ... until end of turn" ----
        "Aphotic Wisps" => s(
            &["Target creature becomes black and gains fear until end of turn.", "Draw a card."],
            |d, _| wisps(d, 2, Keywords::FEAR),
        ),
        "Crimson Wisps" => s(
            &["Target creature becomes red and gains haste until end of turn.", "Draw a card."],
            |d, _| wisps(d, 3, Keywords::HASTE),
        ),
        "Galion, Elvenking's Butler" => s(
            &["Whenever Galion attacks, choose up to one other target creature you control. Its base power and toughness become equal to Galion's power and toughness until end of turn."],
            |d, _| {
                let how = W4cBecome { base_pt: Some(W4cPt::Source), ..W4cBecome::default() };
                let other = Filter { other: true, ..YOUR_CREATURE };
                d.triggers.push(Trigger {
                    when: When::Attacks,
                    ability: up_to(vec![other], vec![become_eot(W4cTypeWho::Slot(0), how)]),
                });
            },
        ),
        "Tangletrove Kelp" => s(
            &[
                "Ward {2}",
                "At the beginning of each combat, other Clues you control become 6/6 Plant creatures in addition to their other types until end of turn.",
                "{2}, Sacrifice this creature: Draw a card.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let how = W4cBecome {
                    creature: true,
                    subtypes: &["Plant"],
                    base_pt: Some(W4cPt::Fixed(6, 6)),
                    ..W4cBecome::default()
                };
                on(d, When::BeginCombatEachTurn, vec![], vec![become_eot(W4cTypeWho::OtherYours("Clue"), how)]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Amoeboid Changeling" => s(
            &[
                "Changeling",
                "{T}: Target creature gains all creature types until end of turn.",
                "{T}: Target creature loses all creature types until end of turn.",
            ],
            |d, _| {
                d.changeling = true;
                let all = W4cBecome { all_creature_types: true, ..W4cBecome::default() };
                let none = W4cBecome { no_creature_types: true, ..W4cBecome::default() };
                for how in [all, none] {
                    activated(d, "", true, vec![CREATURE], vec![become_eot(W4cTypeWho::Slot(0), how)]);
                }
            },
        ),
        "Cactus Preserve" => s(
            &[
                "This land enters tapped.",
                "{T}: Add one mana of any type that a land you control could produce.",
                "{3}: Until end of turn, this land becomes an X/X green Plant creature with reach, where X is the greatest mana value among your commanders. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana_own_land_colors = true;
                let how = W4cBecome {
                    creature: true,
                    subtypes: &["Plant"],
                    colors: only(4),
                    base_pt: Some(W4cPt::GreatestCommanderManaValue),
                    keywords: Keywords::REACH,
                    ..W4cBecome::default()
                };
                activated(d, "{3}", false, vec![], vec![become_eot(W4cTypeWho::Source, how)]);
            },
        ),
        "Polymorphist's Jest" => s(
            &["Until end of turn, each creature target player controls loses all abilities and becomes a blue Frog with base power and toughness 1/1."],
            |d, _| {
                let how = W4cBecome {
                    lose_abilities: true,
                    only_creature_type: Some("Frog"),
                    colors: only(1),
                    base_pt: Some(W4cPt::Fixed(1, 1)),
                    ..W4cBecome::default()
                };
                spell(d, vec![Filter::PLAYER], vec![become_eot(W4cTypeWho::CreaturesOfPlayer(0), how)]);
            },
        ),
        // ---- "becomes ..." with no duration ----
        "Beorn's Hospitality" => s(
            &[
                "Landfall — Whenever a land you control enters, put a +1/+1 counter on target creature you control.",
                "{5}{G}{G}: This enchantment becomes a Bear creature in addition to its other types and gains \"This creature's power and toughness are each equal to the number of lands you control.\"",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let how = W4cBecome {
                    creature: true,
                    subtypes: &["Bear"],
                    base_pt: Some(W4cPt::LandsYouControl),
                    ..W4cBecome::default()
                };
                activated(d, "{5}{G}{G}", false, vec![], vec![become_for_good(W4cTypeWho::Source, how)]);
            },
        ),
        "Tatyova, Steward of Tides" => s(
            &[
                "Land creatures you control have flying.",
                "Whenever a land you control enters, if you control seven or more lands, up to one target land you control becomes a 3/3 Elemental creature with haste. It's still a land.",
            ],
            |d, _| {
                static_on(d, Scope::YourLandCreatures, false, Keywords::FLYING);
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let how = W4cBecome {
                    creature: true,
                    subtypes: &["Elemental"],
                    base_pt: Some(W4cPt::Fixed(3, 3)),
                    keywords: Keywords::HASTE,
                    ..W4cBecome::default()
                };
                let mut a = up_to(vec![land], vec![become_for_good(W4cTypeWho::Slot(0), how)]);
                a.condition = Some(Condition::ControlLandsAtLeast(7));
                d.triggers.push(Trigger { when: When::LandYouControlEnters, ability: a });
            },
        ),
        "Liliana, Death's Majesty" => s(
            &[
                "+1: Create a 2/2 black Zombie creature token. Mill two cards.",
                "−3: Return target creature card from your graveyard to the battlefield. That creature is a black Zombie in addition to its other colors and types.",
                "−7: Destroy all non-Zombie creatures.",
            ],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                loyalty(d, 1, Ability::new(vec![], vec![zombie, Effect::Mill { who: Who::You, n: 2 }]));
                let how = W4cBecome {
                    subtypes: &["Zombie"],
                    add_colors: [false, false, true, false, false],
                    ..W4cBecome::default()
                };
                let back = Effect::LaneW4cType(W4cTypeEffect::ReturnAs { slot: 0, how });
                loyalty(d, -3, Ability::new(vec![graveyard_cards(true, Controller::You)], vec![back]));
                loyalty(d, -7, Ability::new(vec![], vec![Effect::DestroyAllCreaturesExceptSubtype("Zombie")]));
            },
        ),
        "Rise from the Grave" => s(
            &["Put target creature card from a graveyard onto the battlefield under your control. That creature is a black Zombie in addition to its other colors and types."],
            |d, _| {
                let how = W4cBecome {
                    subtypes: &["Zombie"],
                    add_colors: [false, false, true, false, false],
                    ..W4cBecome::default()
                };
                let back = Effect::LaneW4cType(W4cTypeEffect::ReturnAs { slot: 0, how });
                spell(d, vec![graveyard_cards(true, Controller::Any)], vec![back]);
            },
        ),
        // ---- continuous effects ----
        "Colossus Hammer" => s(&["Equipped creature gets +10/+10 and loses flying.", "Equip {8}"], |d, _| {
            attached(d, false, 10, 10, Keywords::NONE);
            continuous(d, W4cTypeOf::Attached, W4cTypeDoes::LoseKeywords(Keywords::FLYING));
            equip(d, "{8}");
        }),
        "Kudo, King Among Bears" => s(
            &["Other creatures have base power and toughness 2/2 and are Bears in addition to their other types."],
            |d, _| {
                let how = W4cBecome {
                    subtypes: &["Bear"],
                    base_pt: Some(W4cPt::Fixed(2, 2)),
                    ..W4cBecome::default()
                };
                continuous(d, W4cTypeOf::OtherCreatures, W4cTypeDoes::Become(how));
            },
        ),
        "Harbinger of the Seas" => s(&["Nonbasic lands are Islands."], |d, _| {
            continuous(d, W4cTypeOf::NonbasicLands, W4cTypeDoes::BasicLand("Island"));
        }),
        "Arixmethes, Slumbering Isle" => s(
            &[
                "Arixmethes enters tapped with five slumber counters on it.",
                "As long as Arixmethes has a slumber counter on it, it's a land.",
                "Whenever you cast a spell, you may remove a slumber counter from Arixmethes.",
                "{T}: Add {G}{U}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.zones.enters_with_kind_counters = 5;
                continuous(d, W4cTypeOf::This, W4cTypeDoes::SlumberingLand);
                may(d, When::YouCast, vec![], vec![Effect::LaneLpPc(LpPcEffect::RemoveKindCounterSelf)]);
                d.paid_mana = Some((
                    ManaCost::default(),
                    [ManaSource::of(&[Color::Green]), ManaSource::of(&[Color::Blue])],
                ));
            },
        ),
        "Starfield of Nyx" => s(
            &[
                "At the beginning of your upkeep, you may return target enchantment card from your graveyard to the battlefield.",
                "As long as you control five or more enchantments, each other non-Aura enchantment you control is a creature in addition to its other types and has base power and base toughness each equal to its mana value.",
            ],
            |d, _| {
                let card = Filter { lppb_enchantment_cards: true, ..graveyard_cards(false, Controller::You) };
                let back = Effect::LaneW4cType(W4cTypeEffect::ReturnEnchantment(0));
                may(d, When::Upkeep { your_turn_only: true }, vec![card], vec![back]);
                let how = W4cBecome {
                    creature: true,
                    base_pt: Some(W4cPt::ManaValue),
                    ..W4cBecome::default()
                };
                continuous(d, W4cTypeOf::OtherYourNonAuraEnchantments, W4cTypeDoes::Become(how));
                if let Some(s) = d.mana_ext.w4c_type.statics.last_mut() {
                    s.enchantments = 5;
                }
            },
        ),
        "Minimus Containment" => s(
            &[
                "Enchant nonland permanent",
                "Enchanted permanent is a Treasure artifact with \"{T}, Sacrifice this artifact: Add one mana of any color,\" and it loses all other abilities.",
            ],
            |d, _| {
                d.aura = true;
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                d.spell = Some(Ability::new(vec![nonland], vec![]));
                continuous(d, W4cTypeOf::Attached, W4cTypeDoes::Treasure);
            },
        ),
        "Encroaching Mycosynth" => s(
            &["Nonland permanents you control are artifacts in addition to their other types. The same is true for permanent spells you control and nonland permanent cards you own that aren't on the battlefield."],
            |d, _| {
                let how = W4cBecome { artifact: true, ..W4cBecome::default() };
                continuous(d, W4cTypeOf::YourNonlandsAnywhere, W4cTypeDoes::Become(how));
            },
        ),
        "Arcane Adaptation" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "Creatures you control are the chosen type in addition to their other types. The same is true for creature spells you control and creature cards you own that aren't on the battlefield.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                continuous(d, W4cTypeOf::YourCreaturesAnywhere, W4cTypeDoes::ChosenCreatureType);
            },
        ),
        "Omo, Queen of Vesuva" => s(
            &[
                "Whenever Omo enters or attacks, put an everything counter on each of up to one target land and up to one target creature.",
                "Each land with an everything counter on it is every land type in addition to its other types.",
                "Each nonland creature with an everything counter on it is every creature type.",
            ],
            |d, _| {
                d.lp_pb.w4c_counters2.on = true;
                // Either target may be chosen without the other.
                let rule = W4cTargetsRule { skippable: true, ..W4cTargetsRule::NONE };
                let land = Filter { w4c: rule, ..LAND };
                for when in [When::Enters, When::Attacks] {
                    let effects = vec![put_named(0, W4C_TYPE_EVERYTHING), put_named(1, W4C_TYPE_EVERYTHING)];
                    d.triggers.push(Trigger { when, ability: up_to(vec![land, CREATURE], effects) });
                }
                continuous(d, W4cTypeOf::LandsWithCounter(W4C_TYPE_EVERYTHING), W4cTypeDoes::EveryLandType);
                continuous(
                    d,
                    W4cTypeOf::NonlandCreaturesWithCounter(W4C_TYPE_EVERYTHING),
                    W4cTypeDoes::EveryCreatureType,
                );
            },
        ),
        "Xolatoyac, the Smiling Flood" => s(
            &[
                "Whenever Xolatoyac enters or attacks, put a flood counter on target land. That land is an Island in addition to its other types for as long as it has a flood counter on it.",
                "At the beginning of your end step, untap each permanent you control with a counter on it.",
            ],
            |d, _| {
                d.lp_pb.w4c_counters2.on = true;
                let island = W4cBecome { subtypes: &["Island"], while_counter: FLOOD, ..W4cBecome::default() };
                for when in [When::Enters, When::Attacks] {
                    let effects = vec![put_named(0, FLOOD), become_for_good(W4cTypeWho::Slot(0), island)];
                    on(d, when, vec![LAND], effects);
                }
                let untap = Effect::LaneW4cType(W4cTypeEffect::UntapYoursWithCounters);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![untap]);
            },
        ),
        "Afterlife from the Loam" => s(
            &["Delve", "For each player, choose up to one target creature card in that player's graveyard. Put those cards onto the battlefield under your control. They're Zombies in addition to their other types."],
            |d, _| {
                d.mana_ext.delve = true;
                let zombies = W4cBecome { subtypes: &["Zombie"], ..W4cBecome::default() };
                let card = per_player(graveyard_cards(true, Controller::Any), bolt_core::LpPdSlot::EachUpTo);
                d.spell = Some(up_to(card, vec![Effect::LaneW4cType(W4cTypeEffect::ReturnAllAs(zombies))]));
            },
        ),
        _ => None,
    }
}

pub const W4_C_TYPE_SCRIPTED: &[&str] = &[
    "Aphotic Wisps",
    "Crimson Wisps",
    "Galion, Elvenking's Butler",
    "Tangletrove Kelp",
    "Amoeboid Changeling",
    "Cactus Preserve",
    "Polymorphist's Jest",
    "Beorn's Hospitality",
    "Tatyova, Steward of Tides",
    "Liliana, Death's Majesty",
    "Colossus Hammer",
    "Kudo, King Among Bears",
    "Harbinger of the Seas",
    "Arixmethes, Slumbering Isle",
    "Starfield of Nyx",
    "Minimus Containment",
    "Encroaching Mycosynth",
    "Arcane Adaptation",
    "Rise from the Grave",
    "Omo, Queen of Vesuva",
    "Xolatoyac, the Smiling Flood",
    "Afterlife from the Loam",
];
