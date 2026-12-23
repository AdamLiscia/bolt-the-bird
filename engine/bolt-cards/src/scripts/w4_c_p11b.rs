//! Push 4, engine lane P11b: more cards for the composable target restrictions of `Filter::w4c_p11`
//! (bolt-core game/w4c_p11.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p11b.rs.

use super::*;
use bolt_core::W4cP11Check as C;
use bolt_core::{W3cHEffect, W3cHFrom, W3cHKinds, W4cP11Effect};

/// Any permanent, lands included.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
/// "Card from your graveyard".
const YOUR_CARD: Filter = graveyard_cards(false, Controller::You);

/// `f`, with these restrictions too.
const fn also(f: Filter, checks: &'static [C]) -> Filter {
    Filter { w4c_p11: checks, ..f }
}

const CREATURE_OR_SPACECRAFT: &[C] = &[C::AnyOf(&[C::Creature, C::Subtype("Spacecraft")])];
const TOUGH_CREATURE: Filter = also(CREATURE, &[C::ToughnessAtLeast(4)]);

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// "[cost], Sacrifice this permanent: Return target [card] from your graveyard to the battlefield.
/// Activate only as a sorcery."
fn sacrifice_to_return(d: &mut CardDef, cost: &str, tap: bool, card: Filter) {
    let n = activated(d, cost, tap, vec![card], vec![Effect::Reanimate(0)]);
    d.activated[n].sacrifice_self = true;
    d.activated[n].sorcery = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Damage Control Crew" => s(
            &[
                "When this creature enters, choose one —",
                "• Repair — Return target card with mana value 4 or greater from your graveyard to your hand.",
                "• Impound — Exile target artifact or enchantment.",
            ],
            |d, _| {
                let card = also(YOUR_CARD, &[C::ManaValueAtLeast(4)]);
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![card], vec![Effect::Bounce(0)]),
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]),
                    ],
                );
            },
        ),
        "Deathmark" => s(&["Destroy target green or white creature."], |d, _| {
            let target = also(CREATURE, &[C::AnyOf(&[C::OfColor(4), C::OfColor(0)])]);
            spell(d, vec![target], vec![Effect::Destroy(0)]);
        }),
        "Devout Decree" => s(
            &["Exile target creature or planeswalker that's black or red. Scry 1."],
            |d, _| {
                let target = also(CREATURE_OR_PLANESWALKER, &[C::AnyOf(&[C::OfColor(2), C::OfColor(3)])]);
                spell(d, vec![target], vec![Effect::Exile(0), Effect::Scry { n: 1 }]);
            },
        ),
        "Embrace Oblivion" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Destroy target creature or Spacecraft.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                spell(d, vec![also(PERMANENT, CREATURE_OR_SPACECRAFT)], vec![Effect::Destroy(0)]);
            },
        ),
        "Fateshaper Aspirant" => s(
            &[
                "When this creature enters, choose one —",
                "• Return target legendary card from your graveyard to your hand.",
                "• Put a +1/+1 counter on target creature. It gains vigilance and indestructible until end of turn.",
            ],
            |d, _| {
                let keywords = Keywords::VIGILANCE.with(Keywords::INDESTRUCTIBLE);
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![also(YOUR_CARD, &[C::Legendary])], vec![Effect::Bounce(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, grant(0, keywords)]),
                    ],
                );
            },
        ),
        "Flourishing Grapple" => s(
            &["Target creature or planeswalker an opponent controls that's red or white loses all abilities until end of turn. Target creature you control deals damage equal to its power to that permanent."],
            |d, _| {
                let theirs = also(
                    CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent),
                    &[C::AnyOf(&[C::OfColor(3), C::OfColor(0)])],
                );
                let lose = Effect::LaneW4cP11(W4cP11Effect::LoseAllAbilitiesUntilEndOfTurn { slot: 0 });
                spell(d, vec![theirs, YOUR_CREATURE], vec![lose, Effect::Bite { from: 1, to: 0 }]);
            },
        ),
        "Gallant Strike" => s(
            &["Destroy target creature with toughness 4 or greater.", "Cycling {2}"],
            |d, _| {
                spell(d, vec![TOUGH_CREATURE], vec![Effect::Destroy(0)]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Gravkill" => s(&["Exile target creature or Spacecraft."], |d, _| {
            spell(d, vec![also(PERMANENT, CREATURE_OR_SPACECRAFT)], vec![Effect::Exile(0)]);
        }),
        "Broodheart Engine" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "{2}{B}{G}, {T}, Sacrifice this artifact: Return target creature or Vehicle card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                let card = also(YOUR_CARD, &[C::AnyOf(&[C::Creature, C::Subtype("Vehicle")])]);
                sacrifice_to_return(d, "{2}{B}{G}", true, card);
            },
        ),
        "Coeurl" => s(&["{1}{W}, {T}: Tap target nonenchantment creature."], |d, _| {
            let target = also(CREATURE, &[C::Not(&C::Enchantment)]);
            activated(d, "{1}{W}", true, vec![target], vec![Effect::Tap(0)]);
        }),
        "Item Shopkeep" => s(
            &["Whenever you attack, target attacking equipped creature gains menace until end of turn."],
            |d, _| {
                let target = also(CREATURE, &[C::Attacking, C::Equipped]);
                on(d, When::YouAttack, vec![target], vec![grant(0, Keywords::MENACE)]);
            },
        ),
        "Precise Redaction" => s(&["Counter target white or black spell."], |d, _| {
            let target = also(SPELL, &[C::AnyOf(&[C::OfColor(0), C::OfColor(2)])]);
            spell(d, vec![target], vec![Effect::Counter(0)]);
        }),
        "Radiant Strike" => s(
            &["Destroy target artifact or tapped creature. You gain 3 life."],
            |d, _| {
                let target = also(PERMANENT, &[C::AnyOf(&[C::Artifact, C::AllOf(&[C::Creature, C::Tapped])])]);
                spell(d, vec![target], vec![Effect::Destroy(0), gain(3)]);
            },
        ),
        "Rescue Skiff" => s(
            &[
                "When this Spacecraft enters, return target creature or enchantment card from your graveyard to the battlefield.",
                "Station",
                "10+ | Flying",
            ],
            |d, _| {
                let card = also(YOUR_CARD, &[C::AnyOf(&[C::Creature, C::Enchantment])]);
                let back = Effect::LaneW4cP11(W4cP11Effect::ReturnFromYourGraveyard { slot: 0 });
                on(d, When::Enters, vec![card], vec![back]);
                // Station as Hearthhull's.
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                d.station_creature_at = 10;
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        "Scrounge for Eternity" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Return target creature or Spacecraft card with mana value 5 or less from your graveyard to the battlefield. Then create a Lander token.",
            ],
            |d, t| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                let card = also(
                    YOUR_CARD,
                    &[C::AnyOf(&[C::Creature, C::Subtype("Spacecraft")]), C::ManaValueAtMost(5)],
                );
                let lander = Effect::CreateToken { who: Who::You, def: t.lander, n: 1 };
                spell(d, vec![card], vec![Effect::Reanimate(0), lander]);
            },
        ),
        "Seedship Broodtender" => s(
            &[
                "When this creature enters, mill three cards.",
                "{3}{B}{G}, Sacrifice this creature: Return target creature or Spacecraft card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                sacrifice_to_return(d, "{3}{B}{G}", false, also(YOUR_CARD, CREATURE_OR_SPACECRAFT));
            },
        ),
        "Silver Sable, Mercenary Leader" => s(
            &[
                "When Silver Sable enters, put a +1/+1 counter on another target creature.",
                "Whenever Silver Sable attacks, target modified creature you control gains lifelink until end of turn.",
            ],
            |d, _| {
                let another = Filter { other: true, ..CREATURE };
                on(d, When::Enters, vec![another], vec![Effect::Counters { slot: 0, n: 1 }]);
                // A counter of any kind modifies it (CR 700.9), the kinds `Modified` misses too.
                let modified = also(YOUR_CREATURE, &[C::AnyOf(&[C::Modified, C::HasCounter])]);
                on(d, When::Attacks, vec![modified], vec![grant(0, Keywords::LIFELINK)]);
            },
        ),
        "Spider-Man, To the Rescue" => s(
            &["No One Dies! — When Spider-Man enters, you may tap him. When you do, another target nonattacking creature you control gains indestructible until end of turn."],
            |d, _| {
                // As The Fire Nation Drill: tapped already, he can't be tapped, so no "when you do".
                let mut tap = Ability::new(vec![], vec![Effect::TapSelf, Effect::Reflexive(1)]).optional();
                tap.condition = Some(Condition::SourceUntapped);
                d.triggers.push(Trigger { when: When::Enters, ability: tap });
                let another = Filter { other: true, ..also(YOUR_CREATURE, &[C::Not(&C::Attacking)]) };
                on(d, When::Never, vec![another], vec![grant(0, Keywords::INDESTRUCTIBLE)]);
            },
        ),
        "Surgical Precision" => s(
            &[
                "Choose one —",
                "• Destroy target creature with toughness 4 or greater. You gain 1 life.",
                "• You draw a card and gain 2 life.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![TOUGH_CREATURE], vec![Effect::Destroy(0), gain(1)]),
                        Ability::new(vec![], vec![draw(1), gain(2)]),
                    ],
                );
            },
        ),
        "Unbury" => s(
            &[
                "Choose one —",
                "• Return target creature card from your graveyard to your hand.",
                "• Return two target creature cards that share a creature type from your graveyard to your hand.",
            ],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let kin = also(card, &[C::SharesCreatureType]);
                modes(
                    d,
                    vec![
                        Ability::new(vec![card], vec![Effect::Bounce(0)]),
                        Ability::new(vec![kin; 2], vec![Effect::Bounce(0), Effect::Bounce(1)]),
                    ],
                );
            },
        ),
        "White Widow, Free Agent" => s(
            &[
                "When White Widow enters, choose one —",
                "• Put a +1/+1 counter on each of up to two target creatures.",
                "• Return target artifact or enchantment card from your graveyard to your hand.",
            ],
            |d, _| {
                let card = also(YOUR_CARD, &[C::AnyOf(&[C::Artifact, C::Enchantment])]);
                let grow = |slot| Effect::Counters { slot, n: 1 };
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        up_to(vec![CREATURE; 2], vec![grow(0), grow(1)]),
                        Ability::new(vec![card], vec![Effect::Bounce(0)]),
                    ],
                );
            },
        ),
        "Heartless Act" => s(
            &[
                "Choose one —",
                "• Destroy target creature with no counters on it.",
                "• Remove up to three counters from target creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true; // the counter choice, as Glissa Sunslayer's
                let strip = Effect::LaneW3cH(W3cHEffect::Remove {
                    from: W3cHFrom::Slot(0),
                    kinds: W3cHKinds::Any,
                    n: 3,
                    up_to: true,
                });
                modes(
                    d,
                    vec![
                        Ability::new(vec![also(CREATURE, &[C::Not(&C::HasCounter)])], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![strip]),
                    ],
                );
            },
        ),
        "Rewrite Regrets" => s(
            &[
                "Return target creature or planeswalker card with mana value 6 or less from your graveyard to the battlefield.",
                "Empower Jace 2.",
            ],
            |d, t| {
                let card = also(
                    YOUR_CARD,
                    &[C::AnyOf(&[C::Creature, C::Planeswalker]), C::ManaValueAtMost(6)],
                );
                let empower = bolt_core::G13Effect::EmpowerJace { n: 2, def: t.grown("jace_empower") };
                spell(d, vec![card], vec![Effect::Reanimate(0), Effect::LaneLpPb(bolt_core::LpPbEffect::G13(empower))]);
            },
        ),
        "Tractor Beam" => s(
            &[
                "Enchant creature or Spacecraft",
                "When this Aura enters, tap enchanted permanent.",
                "You control enchanted permanent.",
                "Enchanted permanent doesn't untap during its controller's untap step.",
            ],
            |d, _| {
                // Every Spacecraft is an artifact; the list says which artifacts.
                let host = also(Filter { artifacts: true, ..CREATURE }, CREATURE_OR_SPACECRAFT);
                d.aura = true;
                d.spell = Some(Ability::new(vec![host], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                d.controls_enchanted = true;
                d.enchanted_doesnt_untap = true;
            },
        ),
        "Blade of the Swarm" => s(
            &[
                "When this creature enters, choose one —",
                "• Put two +1/+1 counters on this creature.",
                "• Put target exiled card with warp on the bottom of its owner's library.",
            ],
            |d, _| {
                let nothing = Filter { players: false, creatures: false, planeswalkers: false, ..Filter::ANY };
                let exiled = also(nothing, &[C::OrExiled(&[C::Warp])]);
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![], vec![Effect::CountersSelf { n: 2 }]),
                        Ability::new(vec![exiled], vec![Effect::ToLibrary(0, false)]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W4_C_P11B_SCRIPTED: &[&str] = &[
    "Damage Control Crew",
    "Deathmark",
    "Devout Decree",
    "Embrace Oblivion",
    "Fateshaper Aspirant",
    "Flourishing Grapple",
    "Gallant Strike",
    "Gravkill",
    "Broodheart Engine",
    "Coeurl",
    "Item Shopkeep",
    "Precise Redaction",
    "Radiant Strike",
    "Rescue Skiff",
    "Scrounge for Eternity",
    "Seedship Broodtender",
    "Silver Sable, Mercenary Leader",
    "Spider-Man, To the Rescue",
    "Surgical Precision",
    "Unbury",
    "White Widow, Free Agent",
    "Heartless Act",
    "Rewrite Regrets",
    "Tractor Beam",
    "Blade of the Swarm",
];
