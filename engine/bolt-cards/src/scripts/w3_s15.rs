//! Cards push 3, Standard lane S15: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s15.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        "Birnin Zana Plaza" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {W}."], |d, _| {
            gain_land(d, Color::Green, Color::White)
        }),
        // The emblem as Ancient Silver Dragon's "for the rest of the game".
        "Wisdom of Ages" => s(
            &[
                "Return all instant and sorcery cards from your graveyard to your hand. You have no maximum hand size for the rest of the game.",
                "Exile Wisdom of Ages.",
            ],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::ReturnAllInstantsAndSorceriesToHand,
                        Effect::Emblem(EmblemKind::NoMaxHandSize),
                        Effect::ExileSourceSpell,
                    ],
                );
            },
        ),
        // "Up to X" as Kozilek's Command's cards: 12 slots, so X past 12 (27 mana) returns 12.
        "Divergent Equation" => s(
            &[
                "Return up to X target instant and/or sorcery cards from your graveyard to your hand.",
                "Exile Divergent Equation.",
            ],
            |d, _| {
                const UP_TO: u8 = 12;
                let card = Filter { up_to_x: true, instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let mut effects: Vec<Effect> = (0..UP_TO).map(Effect::Bounce).collect();
                effects.push(Effect::ExileSourceSpell);
                d.spell = Some(up_to(vec![card; UP_TO as usize], effects));
            },
        ),
        "Charging Strifeknight" => s(&["{T}, Discard a card: Draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![draw(1)]);
            d.activated[n].discard_any_card = true;
        }),
        "Essenceknit Scholar" => s(
            &[
                "When this creature enters, create a 1/1 black and green Pest creature token with \"Whenever this token attacks, you gain 1 life.\"",
                "At the beginning of your end step, if a creature died under your control this turn, draw a card.",
            ],
            |d, t| {
                let pest = t.grown("pest_bg_attack_life");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: pest, n: 1 }]);
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::CreatureDiedUnderYourControlThisTurn,
                    vec![],
                    vec![draw(1)],
                );
            },
        ),
        "Silverquill Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Put two +1/+1 counters on target creature.",
                "\u{2022} Exile target creature with power 2 or less.",
                "\u{2022} Each opponent loses 3 life and you gain 3 life.",
            ],
            |d, _| {
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
                        Ability::new(vec![small], vec![Effect::Exile(0)]),
                        Ability::new(
                            vec![],
                            vec![
                                Effect::LoseLife { who: Who::EachOpponent, n: 3 },
                                Effect::GainLife { who: Who::You, n: 3 },
                            ],
                        ),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W3_S15_SCRIPTED: &[&str] = &[
    "Birnin Zana Plaza",
    "Wisdom of Ages",
    "Divergent Equation",
    "Charging Strifeknight",
    "Essenceknit Scholar",
    "Silverquill Charm",
];
