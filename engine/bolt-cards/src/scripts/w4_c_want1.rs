//! Cards push 4, engine lane want1: Empower Jace X and the cards around it (bolt-core
//! game/w4c_want1.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want1.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::W4cWant1Effect as Want;

fn want(e: Want) -> Effect {
    Effect::LaneW4cWant1(e)
}

/// "Empower Jace N."
fn empower(t: &Tokens, n: i32) -> Vec<Effect> {
    let def = t.grown("jace_empower");
    vec![
        want(Want::JaceIfNone { def }),
        want(Want::LoyaltyOnJace { n: Some(n) }),
    ]
}

/// "Empower Jace X, where X is ...", counted before a Jace token is created.
fn empower_x(t: &Tokens, x: W3cACount) -> Vec<Effect> {
    let def = t.grown("jace_empower");
    vec![
        W3cAEffect::Keep(x).effect(),
        want(Want::JaceIfNone { def }),
        want(Want::LoyaltyOnJace { n: None }),
    ]
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Jace, Reality Sculptor" => s(
            &[
                "+1: Empower Jace X, where X is the number of Islands you control.",
                "\u{2212}3: Until your next turn, whenever a creature attacks you or a planeswalker you control, it gets -5/-0 until end of turn.",
                "0: Exile all but the bottom card of each opponent's library. Activate only if there are twenty-five or more loyalty counters among Jaces you control.",
            ],
            |d, t| {
                let trigger = d.triggers.len();
                let it = Filter { triggering: true, ..CREATURE };
                on(d, When::Never, vec![it], vec![Effect::Pump { slot: 0, power: -5, toughness: 0 }]);
                let islands = W3cACount::Permanents(W3cAWho::You, W3cAWhat::sub(&["Island"]));
                loyalty(d, 1, Ability::new(vec![], empower_x(t, islands)));
                let watch = want(Want::WheneverAttackedUntilYourNextTurn { trigger });
                loyalty(d, -3, Ability::new(vec![], vec![watch]));
                let exile = want(Want::ExileOpponentsLibrariesButBottom);
                loyalty(d, 0, Ability::new(vec![], vec![exile]));
                d.mana_ext.w4c_want1.needs_jace_loyalty = Some((2, 25));
            },
        ),
        "Overwrite the Multiverse" => s(
            &["Exile all creatures. Empower Jace X, where X is the number of creatures exiled this way."],
            |d, t| {
                let all = W3cAOn::Each(W3cAWho::Everyone, W3cAWhat::CREATURE);
                let mut effects = vec![W3cAEffect::Exile(all).effect()];
                effects.extend(empower_x(t, W3cACount::ThisWay(W3cAWho::Everyone, W3cAWhat::ANY)));
                spell(d, vec![], effects);
            },
        ),
        "Jace's Machinations" => s(
            &[
                "Until end of turn, you may activate loyalty abilities of Jace planeswalkers you control on any player's turn any time you could cast an instant.",
                "Empower Jace 8.",
            ],
            |d, t| {
                let mut effects = vec![want(Want::JacesAtInstantSpeed)];
                effects.extend(empower(t, 8));
                spell(d, vec![], effects);
            },
        ),
        "Chandra, Chill of Compliance" => s(
            &[
                "+1: Surveil 1. If you put a noncreature, nonland card into your graveyard this way, put that card into your hand.",
                "+1: Add {U}. Spend this mana only to cast a noncreature spell.",
                "\u{2212}X: Tap target artifact or creature. Put X stun counters on it.",
                "\u{2212}6: You get an emblem with \"Whenever you cast a spell, draw a card.\"",
            ],
            |d, _| {
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![draw(1)]); // the emblem's
                let surveil = [Want::SurveilWatched, Want::SurveiledNoncreatureNonlandToHand].map(want);
                loyalty(d, 1, Ability::new(vec![], surveil.to_vec()));
                loyalty(d, 1, Ability::new(vec![], vec![want(Want::BlueForNoncreatureSpell)]));
                let target = Filter { artifacts: true, ..CREATURE };
                let stun = Ability::new(vec![target], vec![want(Want::TapAndStunX(0))]);
                loyalty(d, bolt_core::card::LOYALTY_MINUS_X, stun);
                let emblem = EmblemKind::Triggered { when: When::YouCast, trigger };
                loyalty(d, -6, Ability::new(vec![], vec![Effect::Emblem(emblem)]));
            },
        ),
        "Countersculpt" => s(
            &[
                "As an additional cost to cast this spell, behold a Jace or pay {1}.",
                "Counter target spell. Empower Jace 1.",
            ],
            |d, t| {
                d.behold = Behold::OrPay(ManaCost { generic: 1, ..ManaCost::default() });
                d.mana_ext.behold_subtype = Some("Jace");
                d.mana_ext.w4c_want1.beholds_jace = true;
                let mut effects = vec![Effect::Counter(0)];
                effects.extend(empower(t, 1));
                spell(d, vec![SPELL], effects);
            },
        ),
        "Way of the Mind Sculptor" => s(
            &[
                "When Way of the Mind Sculptor enters, empower Jace 5.",
                "Whenever you activate a loyalty ability, if you removed two or more loyalty counters to activate it, draw a card.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], empower(t, 5));
                on(d, When::W4cWant1RemovedTwoLoyaltyToActivate, vec![], vec![draw(1)]);
            },
        ),
        "Loyal Tutor" => s(
            &["Search your library for a planeswalker card, reveal it, then shuffle and put that card on top."],
            |d, _| {
                let found = search(SearchFor::W4cWant1Planeswalker, SearchTo::Top);
                spell(d, vec![], vec![found]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_WANT1_SCRIPTED: &[&str] = &[
    "Jace, Reality Sculptor",
    "Overwrite the Multiverse",
    "Jace's Machinations",
    "Chandra, Chill of Compliance",
    "Loyal Tutor",
    "Countersculpt",
    "Way of the Mind Sculptor",
];
