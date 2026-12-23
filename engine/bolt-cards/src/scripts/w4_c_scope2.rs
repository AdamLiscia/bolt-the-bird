//! Cards push 4, engine lane "scope2": the rest of the cards about groups of permanents
//! (bolt-core game/w4c_scope2.rs, on lanes P5 and scope).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_scope2.rs.

use super::*;

use bolt_core::effect::{W3cHEffect, W3cHFrom, W3cHKinds};
use bolt_core::{P5Is, P5Static, W4cP5Effect, W4cScope2Effect, W4cScopeEffect, W4cShield, W4cShieldFrom};

/// "[Group] have [keywords]", and get +P/+T.
fn group(d: &mut CardDef, who: P5Static, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::W4cP5(who), false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

fn scope2(e: W4cScope2Effect) -> Effect {
    Effect::LaneW4cScope(W4cScopeEffect::Two(e))
}

/// The card itself.
const SELF: &[P5Is] = &[P5Is::Not(&P5Is::Other)];
/// Other creatures you control with base power and toughness 1/1.
const OTHER_ONE_ONES: &[P5Is] = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::BasePt(1, 1)];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Commanders of any player that you control (CR 903.3), and the protection is theirs, not the
        // Praetor's.
        "Vexilus Praetor" => s(
            &["Aegis of the Emperor — Commanders you control have protection from everything."],
            |d, _| {
                d.mana_ext.w4c_scope.shield = Some(&W4cShield {
                    who: &[P5Is::You, P5Is::Commander],
                    from: W4cShieldFrom::Everything,
                });
            },
        ),
        "Reaver Titan" => s(
            &[
                "Void Shields — Protection from mana value 3 or less",
                "Gatling Blaster — Whenever this Vehicle attacks, it deals 5 damage to each opponent.",
                "Crew 4",
            ],
            |d, _| {
                d.mana_ext.w4c_scope.shield =
                    Some(&W4cShield { who: SELF, from: W4cShieldFrom::ManaValueAtMost(3) });
                let burn = Effect::Damage { amount: 5, kicked: None, to: Recipient::EachOpponent };
                on(d, When::Attacks, vec![], vec![burn]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 4;
            },
        ),
        "Mistmeadow Skulk" => s(&["Lifelink, protection from mana value 3 or greater"], |d, _| {
            d.keywords = d.keywords.with(Keywords::LIFELINK);
            d.mana_ext.w4c_scope.shield =
                Some(&W4cShield { who: SELF, from: W4cShieldFrom::ManaValueAtLeast(3) });
        }),
        "Lavabrink Venturer" => s(
            &[
                "As this creature enters, choose odd or even.",
                "This creature has protection from each mana value of the chosen quality.",
            ],
            |d, _| {
                d.enter_modes = true; // 0 odd, 1 even
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_ext.w4c_scope.shield =
                    Some(&W4cShield { who: SELF, from: W4cShieldFrom::ManaValueOfChosenParity });
            },
        ),
        // The type is asked for by the engine lane (`Game::w4c_scope2_ask_type`), not
        // `choose_creature_type`, which offers only the types on its controller's own cards.
        "Riders of Gavony" => s(
            &[
                "As this creature enters, choose a creature type.",
                "Human creatures you control have protection from creatures of the chosen type.",
            ],
            |d, _| {
                d.mana_ext.w4c_scope.shield = Some(&W4cShield {
                    who: &[P5Is::You, P5Is::Creature, P5Is::Subtype("Human")],
                    from: W4cShieldFrom::CreaturesOfChosenType,
                });
            },
        ),
        "Kaima, the Fractured Calm" => s(
            &["At the beginning of your end step, goad each creature your opponents control that's enchanted by an Aura you control. Put a +1/+1 counter on Kaima for each creature goaded this way."],
            |d, _| {
                let theirs = &[P5Is::Not(&P5Is::You), P5Is::Creature, P5Is::EnchantedByYou];
                let goad = scope2(W4cScope2Effect::GoadGroupCountersSelf(theirs));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![goad]);
            },
        ),
        "Bess, Soul Nourisher" => s(
            &[
                "Whenever one or more other creatures you control with base power and toughness 1/1 enter, put a +1/+1 counter on Bess.",
                "Whenever Bess attacks, each other creature you control with base power and toughness 1/1 gets +X/+X until end of turn, where X is the number of +1/+1 counters on Bess.",
            ],
            |d, _| {
                let grow = scope2(W4cScope2Effect::CounterSelf);
                on(d, When::W4cScope2GroupEnters(OTHER_ONE_ONES), vec![], vec![grow]);
                let pump = scope2(W4cScope2Effect::PumpGroupPerSourceCounter(OTHER_ONE_ONES));
                on(d, When::Attacks, vec![], vec![pump]);
            },
        ),
        "Armed and Armored" => s(
            &["Vehicles you control become artifact creatures until end of turn. Choose a Dwarf you control. Attach any number of Equipment you control to it."],
            |d, _| spell(d, vec![], vec![scope2(W4cScope2Effect::VehiclesThenArmDwarf)]),
        ),
        // The slime counters are Toxrill's (`Object::slime`).
        "Sludge Monster" => s(
            &[
                "Whenever this creature enters or attacks, put a slime counter on up to one other target creature.",
                "Non-Horror creatures with slime counters on them lose all abilities and have base power and toughness 2/2.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                for when in [When::Enters, When::Attacks] {
                    let slime = W3cHEffect::Put { on: W3cHFrom::Slot(0), kind: W3cHKinds::One(10), n: 1 };
                    let ability = up_to(vec![other], vec![Effect::LaneW3cH(slime)]);
                    d.triggers.push(Trigger { when, ability });
                }
                d.mana_ext.w4c_scope.sludge = true;
            },
        ),
        "Myr Galvanizer" => s(
            &["Other Myr creatures you control get +1/+1.", "{1}, {T}: Untap each other Myr you control."],
            |d, _| {
                let creatures = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Subtype("Myr")];
                group(d, P5Static::of(creatures), 1, 1, Keywords::NONE);
                let myr = &[P5Is::You, P5Is::Other, P5Is::Subtype("Myr")];
                activated(d, "{1}", true, vec![], vec![Effect::LaneW4cP5(W4cP5Effect::UntapGroup(myr))]);
            },
        ),
        // Anyone's Elves.
        "Elvish Champion" => s(&["Other Elf creatures get +1/+1 and have forestwalk."], |d, _| {
            let elves = P5Static::of(&[P5Is::Other, P5Is::Creature, P5Is::Subtype("Elf")]);
            group(d, P5Static { landwalk: Some("Forest"), ..elves }, 1, 1, Keywords::NONE);
        }),
        // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
        "K-9, Mark I" => s(
            &[
                "Negative — As long as K-9 is untapped, other legendary creatures you control have ward {1}.",
                "Affirmative — {1}{U}, {T}: Target legendary creature can't be blocked this turn.",
                "Doctor's companion",
            ],
            |d, _| {
                let legends = P5Static::of(&[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Legendary]);
                group(d, P5Static { ward: 1, ..legends }, 0, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::Untapped);
                let legend = Filter { legendary_only: true, ..CREATURE };
                let slip = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                activated(d, "{1}{U}", true, vec![legend], vec![slip]);
            },
        ),
        "Shanid, Sleepers' Scourge" => s(
            &[
                "Other legendary creatures you control have menace.",
                "Whenever you play a legendary land or cast a legendary spell, you draw a card and you lose 1 life.",
            ],
            |d, _| {
                let legends = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Legendary];
                group(d, P5Static::of(legends), 0, 0, Keywords::MENACE);
                for when in [When::W4cScope2YouPlayLegendaryLand, When::YouCastLegendary] {
                    on(d, when, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
                }
            },
        ),
        _ => None,
    }
}

pub const W4_C_SCOPE2_SCRIPTED: &[&str] = &[
    "Vexilus Praetor",
    "Reaver Titan",
    "Mistmeadow Skulk",
    "Lavabrink Venturer",
    "Riders of Gavony",
    "Kaima, the Fractured Calm",
    "Bess, Soul Nourisher",
    "Armed and Armored",
    "Sludge Monster",
    "Myr Galvanizer",
    "Elvish Champion",
    "K-9, Mark I",
    "Shanid, Sleepers' Scourge",
];
