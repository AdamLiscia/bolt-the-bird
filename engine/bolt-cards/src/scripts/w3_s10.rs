//! Cards push 3, Standard lane S10: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s10.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpOEffect, LpPaEffect, LpPbEffect, LpPcEffect};

fn earth(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// Earthbend's "When it dies or is exiled, return it to the battlefield tapped", as Ba Sing Se.
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(d, When::Never, vec![], vec![earth(LpPaEffect::ReturnExtraTapped)]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Nightmare Sower" => s(
            &["Whenever you cast a spell during an opponent's turn, put a -1/-1 counter on up to one target creature."],
            |d, _| {
                let ability = up_to(vec![CREATURE], vec![Effect::MinusCounter(0)]);
                d.triggers.push(Trigger { when: When::YouCastOnOpponentsTurn, ability });
            },
        ),
        "Impolite Entrance" => s(&["Target creature gains trample and haste until end of turn.", "Draw a card."], |d, _| {
            let keywords = Keywords::TRAMPLE.with(Keywords::HASTE);
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords }, draw(1)]);
        }),
        "Twinflame Travelers" => s(
            &["If a triggered ability of another Elemental you control triggers, it triggers an additional time."],
            |d, _| {
                d.doubles_triggers_of = Some(bolt_core::TriggerDoubler::LpPbOtherSubtypeWhileAtLeast("Elemental", 1));
            },
        ),
        "Bile-Vial Boggart" => s(&["When this creature dies, put a -1/-1 counter on up to one target creature."], |d, _| {
            let ability = up_to(vec![CREATURE], vec![Effect::MinusCounter(0)]);
            d.triggers.push(Trigger { when: When::Dies, ability });
        }),
        // As Pyrrhic Strike: naming a creature to blight casts the last mode.
        "Cinder Strike" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Cinder Strike deals 2 damage to target creature. It deals 4 damage to that creature instead if this spell's additional cost was paid.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![damage(2, Recipient::Target(0))]),
                        Ability::new(vec![CREATURE], vec![damage(4, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        "Reckless Ransacking" => s(
            &["Target creature gets +3/+2 until end of turn. Create a Treasure token."],
            |d, t| spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 2 }, token(t.treasure)]),
        ),
        "Prideful Feastling" => s(&["Changeling"], |d, _| d.changeling = true),
        "Tiger-Seal" => s(
            &["At the beginning of your upkeep, tap this creature.", "Whenever you draw your second card each turn, untap this creature."],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::TapSelf]);
                on(d, When::YouDrawSecond, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Earthbender Ascension" => s(
            &[
                "When this enchantment enters, earthbend 2. Then search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "Landfall — Whenever a land you control enters, put a quest counter on this enchantment. When you do, if it has four or more quest counters on it, put a +1/+1 counter on target creature you control. It gains trample until end of turn.",
            ],
            |d, _| {
                let fetch = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                on(d, When::Enters, vec![YOUR_LAND], vec![earth(LpPaEffect::Earthbend { slot: 0, n: 2 }), fetch]);
                on(d, When::LandYouControlEnters, vec![], vec![Effect::QuestCounterSelf, earth(LpPaEffect::Reflexive(2))]);
                conditional(
                    d,
                    When::Never,
                    Condition::SourceQuestCountersAtLeast(4),
                    vec![YOUR_CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }],
                );
                earthbend_return(d);
            },
        ),
        "Sokka, Bold Boomeranger" => s(
            &[
                "When Sokka enters, discard up to two cards, then draw that many cards.",
                "Whenever you cast an artifact or Lesson spell, put a +1/+1 counter on Sokka.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::DiscardUpToThenDrawThatMany(2)]);
                // No card is both an artifact and a Lesson, so one spell never triggers both.
                for when in [When::YouCastArtifact, When::YouCastSubtype("Lesson")] {
                    on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
                }
            },
        ),
        "Airbender's Reversal" => s(
            &["Choose one —", "• Destroy target attacking creature.", "• Airbend target creature you control."],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                let airbend = Effect::LaneLpPc(LpPcEffect::AirbendSlot(0));
                modes(
                    d,
                    vec![
                        Ability::new(vec![attacking], vec![Effect::Destroy(0)]),
                        Ability::new(vec![YOUR_CREATURE], vec![airbend]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W3_S10_SCRIPTED: &[&str] = &[
    "Nightmare Sower",
    "Impolite Entrance",
    "Twinflame Travelers",
    "Bile-Vial Boggart",
    "Cinder Strike",
    "Reckless Ransacking",
    "Prideful Feastling",
    "Tiger-Seal",
    "Earthbender Ascension",
    "Sokka, Bold Boomeranger",
    "Airbender's Reversal",
];
