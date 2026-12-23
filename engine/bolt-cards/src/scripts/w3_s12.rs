//! Cards push 3, Standard lane S12: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s12.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Pyrrhic Strike's optional blight: the last mode is the spell with its additional cost paid.
        "Requiting Hex" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Destroy target creature with mana value 2 or less. If this spell's additional cost was paid, you gain 2 life.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                let small = Filter { max_mana_value: Some(2), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![small], vec![Effect::Destroy(0)]),
                        Ability::new(vec![small], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 2 }]),
                    ],
                );
            },
        ),
        "Sizzling Changeling" => s(
            &[
                "Changeling",
                "When this creature dies, exile the top card of your library. Until the end of your next turn, you may play that card.",
            ],
            |d, _| {
                d.changeling = true;
                on(d, When::Dies, vec![], vec![pb(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None })]);
            },
        ),
        // As Eclipsed Elf.
        "Eclipsed Kithkin" => s(
            &["When this creature enters, look at the top four cards of your library. You may reveal a Kithkin, Forest, or Plains card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Kithkin", "Forest", "Plains"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Silvergill Peddler" => s(&["Whenever this creature becomes tapped, draw a card, then discard a card."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![draw(1), discard(1)]);
        }),
        "Boggart Prankster" => s(
            &["Whenever you attack, target attacking Goblin you control gets +1/+0 until end of turn."],
            |d, _| {
                let goblin = Filter { attacking: true, subtype: Some("Goblin"), ..YOUR_CREATURE };
                on(d, When::YouAttack, vec![goblin], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }]);
            },
        ),
        "Enraged Flamecaster" => s(
            &["Whenever you cast a spell with mana value 4 or greater, this creature deals 2 damage to each opponent."],
            |d, _| on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![damage(2, Recipient::EachOpponent)]),
        ),
        "Crossroads Watcher" => s(
            &["Whenever another creature you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        "Chitinous Graspling" => s(&["Changeling"], |d, _| d.changeling = true),
        "Momo, Playful Pet" => s(
            &[
                "When Momo leaves the battlefield, choose one —",
                "• Create a Food token.",
                "• Put a +1/+1 counter on target creature you control.",
                "• Scry 2.",
            ],
            |d, t| {
                let modes = vec![
                    Ability::new(vec![], vec![make(t.food)]),
                    Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                    Ability::new(vec![], vec![Effect::Scry { n: 2 }]),
                ];
                on_modal(d, When::LeavesBattlefield, None, modes);
            },
        ),
        "Sokka's Haiku" => s(&["Counter target spell.", "Draw a card, then mill three cards.", "Untap target land."], |d, _| {
            let effects = vec![Effect::Counter(0), draw(1), Effect::Mill { who: Who::You, n: 3 }, Effect::UntapTarget(1)];
            spell(d, vec![SPELL, LAND], effects);
        }),
        "Fire Nation Engineer" => s(
            &["Raid — At the beginning of your end step, if you attacked this turn, put a +1/+1 counter on another target creature or Vehicle you control."],
            |d, _| {
                let other = Filter { other: true, controller: Controller::You, ..CREATURE_OR_VEHICLE };
                let counter = vec![Effect::Counters { slot: 0, n: 1 }];
                conditional(d, When::EndStep { your_turn_only: true }, Condition::Attacked, vec![other], counter);
            },
        ),
        "Twin Blades" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains double strike until end of turn.",
                "Equipped creature gets +1/+1.",
                "Equip {2}",
            ],
            |d, _| {
                let strike = Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE };
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }, strike]);
                attached(d, false, 1, 1, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        "Professor Zei, Anthropologist" => s(
            &[
                "{T}, Discard a card: Draw a card.",
                "{1}, {T}, Sacrifice Professor Zei: Return target instant or sorcery card from your graveyard to your hand. Activate only during your turn.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{1}", true, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Fire Nation Warship" => s(&["When this Vehicle dies, create a Clue token.", "Crew 2"], |d, t| {
            on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![make(t.clue)]);
            crew(d, 2);
        }),
        "Glider Kids" => s(&["When this creature enters, scry 1."], |d, _| on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }])),
        "Callous Inspector" => s(&["When this creature dies, it deals 1 damage to you. Create a Clue token."], |d, t| {
            on(d, When::Dies, vec![], vec![damage(1, Recipient::You), make(t.clue)]);
        }),
        // Sacrificed itself, its trigger finds nothing to put the counter on.
        "Pirate Peddlers" => s(&["Whenever you sacrifice another permanent, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouSacrifice, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Fire Nation Raider" => s(
            &["Raid — When this creature enters, if you attacked this turn, create a Clue token."],
            |d, t| on_if(d, Condition::Attacked, vec![], vec![make(t.clue)]),
        ),
        "Earth Rumble" => s(
            &["Earthbend 2. When you do, up to one target creature you control fights target creature an opponent controls."],
            |d, _| {
                earthbend_return(d);
                let fight = d.triggers.len();
                // The "up to one" target is the last slot, so it can be left out.
                let mut ability = Ability::new(vec![OPP_CREATURE, YOUR_CREATURE], vec![Effect::FightBetween { a: 1, b: 0 }]);
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Never, ability });
                let land = Filter { controller: Controller::You, ..LAND };
                spell(d, vec![land], vec![pa(LpPaEffect::Earthbend { slot: 0, n: 2 }), Effect::Reflexive(fight)]);
            },
        ),
        "Earthbending Lesson" => s(&["Earthbend 4."], |d, _| {
            earthbend_return(d);
            let land = Filter { controller: Controller::You, ..LAND };
            spell(d, vec![land], vec![pa(LpPaEffect::Earthbend { slot: 0, n: 4 })]);
        }),
        "Misty Palms Oasis" => s(
            &["This land enters tapped.", "{T}: Add {W} or {B}.", "{4}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Araña, Heart of the Spider" => s(
            &[
                "Whenever you attack, put a +1/+1 counter on target attacking creature.",
                "Whenever a modified creature you control deals combat damage to a player, exile the top card of your library. You may play that card this turn.",
            ],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                on(d, When::YouAttack, vec![attacking], vec![Effect::Counters { slot: 0, n: 1 }]);
                let exile = vec![Effect::ExileTopToPlayThisTurn(1)];
                on(d, When::LpHModifiedYourCreatureDealsCombatDamageToPlayer, vec![], exile);
            },
        ),
        "Flash Thompson, Spider-Fan" => s(
            &[
                "When Flash Thompson enters, choose one or both —",
                "• Heckle — Tap target creature.",
                "• Hero Worship — Untap target creature.",
            ],
            |d, _| {
                // The two modes may have the same target: a filter that isn't identical to the first
                // one is another "target" word to the engine (`Game::same_word_slots`).
                let again = Filter { creature_max_power: Some(i32::MAX), ..CREATURE };
                let modes = vec![
                    Ability::new(vec![CREATURE], vec![Effect::Tap(0)]),
                    Ability::new(vec![CREATURE], vec![Effect::UntapTarget(0)]),
                    Ability::new(vec![CREATURE, again], vec![Effect::Tap(0), Effect::UntapTarget(1)]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        "School Daze" => s(
            &["Choose one —", "• Do Homework — Draw three cards.", "• Fight Crime — Counter target spell. Draw a card."],
            |d, _| {
                let counter = Ability::new(vec![SPELL], vec![Effect::Counter(0), draw(1)]);
                modes(d, vec![Ability::new(vec![], vec![draw(3)]), counter]);
            },
        ),
        "Ezekiel Sims, Spider-Totem" => s(
            &["At the beginning of combat on your turn, target Spider you control gets +2/+2 until end of turn."],
            |d, _| {
                // "Target Spider": any permanent with the type, not only a creature.
                let spider = Filter { creatures: false, any_permanent: true, subtype: Some("Spider"), ..YOUR_CREATURE };
                on(d, When::BeginCombatYourTurn, vec![spider], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
            },
        ),
        "Morbius the Living Vampire" => s(
            &["{U}{B}, Exile this card from your graveyard: Look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                let n = activated(d, "{U}{B}", false, vec![], vec![look]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Daily Bugle Reporters" => s(
            &[
                "When this creature enters, choose one —",
                "• Puff Piece — Put a +1/+1 counter on each of up to two target creatures.",
                "• Investigative Journalism — Return target creature card with mana value 2 or less from your graveyard to your hand.",
            ],
            |d, _| {
                let counters = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                let card = Filter { max_mana_value: Some(2), ..graveyard_cards(true, Controller::You) };
                let modes = vec![up_to(vec![CREATURE; 2], counters), Ability::new(vec![card], vec![Effect::Bounce(0)])];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        _ => None,
    }
}

fn pa(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn pb(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

/// "Target creature or Vehicle" (as Agonasaur Rex).
const CREATURE_OR_VEHICLE: Filter = Filter {
    artifacts: true,
    grpc_creature_or_vehicle: true,
    ..CREATURE
};

fn make(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

fn crew(d: &mut CardDef, n: u8) {
    let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[i].crew = n;
}

/// Earthbend's granted return trigger (as Ba Sing Se).
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(d, When::Never, vec![], vec![pa(LpPaEffect::ReturnExtraTapped)]);
}

pub const W3_S12_SCRIPTED: &[&str] = &[
    "Requiting Hex",
    "Sizzling Changeling",
    "Eclipsed Kithkin",
    "Silvergill Peddler",
    "Boggart Prankster",
    "Enraged Flamecaster",
    "Crossroads Watcher",
    "Chitinous Graspling",
    "Momo, Playful Pet",
    "Sokka's Haiku",
    "Fire Nation Engineer",
    "Twin Blades",
    "Professor Zei, Anthropologist",
    "Fire Nation Warship",
    "Glider Kids",
    "Callous Inspector",
    "Pirate Peddlers",
    "Fire Nation Raider",
    "Earth Rumble",
    "Earthbending Lesson",
    "Misty Palms Oasis",
    "Araña, Heart of the Spider",
    "Flash Thompson, Spider-Fan",
    "School Daze",
    "Ezekiel Sims, Spider-Totem",
    "Morbius the Living Vampire",
    "Daily Bugle Reporters",
];
