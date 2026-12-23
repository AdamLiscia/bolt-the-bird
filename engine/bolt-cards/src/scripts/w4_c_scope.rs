//! Cards push 4, engine lane "scope": cards that care about groups of permanents, on lane P5's
//! tests (`P5Is`) and this lane's effects (bolt-core game/w4c_scope.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_scope.rs.

use super::*;

use bolt_core::{P5Is, P5Static, W4cScopeEffect, W4cScopeFrom};

/// "[Group] get +P/+T and have [keywords]."
fn group(d: &mut CardDef, who: P5Static, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::W4cP5(who), false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

/// "{cost}: Exile target card from a graveyard. If it was a creature card, create a `def` token."
fn exile_card_for_token(d: &mut CardDef, cost: &str, def: usize) {
    let effect = W4cScopeEffect::ExileCardTokenIfCreature { slot: 0, def };
    let card = graveyard_cards(false, Controller::Any);
    activated(d, cost, false, vec![card], vec![Effect::LaneW4cScope(effect)]);
}

/// Creatures you control with base power and toughness 2/2.
const BASE_TWO_TWO: &[P5Is] = &[P5Is::You, P5Is::Creature, P5Is::BasePt(2, 2)];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Glen Elendra Liege" => s(
            &["Other blue creatures you control get +1/+1.", "Other black creatures you control get +1/+1."],
            |d, _| {
                let blue = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::Blue)];
                let black = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::Black)];
                group(d, P5Static::of(blue), 1, 1, Keywords::NONE);
                group(d, P5Static::of(black), 1, 1, Keywords::NONE);
            },
        ),
        "Balefire Liege" => s(
            &[
                "Other red creatures you control get +1/+1.",
                "Other white creatures you control get +1/+1.",
                "Whenever you cast a red spell, this creature deals 3 damage to target player or planeswalker.",
                "Whenever you cast a white spell, you gain 3 life.",
            ],
            |d, _| {
                let red = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::Red)];
                let white = &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Color(Color::White)];
                group(d, P5Static::of(red), 1, 1, Keywords::NONE);
                group(d, P5Static::of(white), 1, 1, Keywords::NONE);
                let target = Filter { creatures: false, ..Filter::ANY };
                on(d, When::YouCastColor(Color::Red as usize), vec![target], vec![damage(3, Recipient::Target(0))]);
                on(d, When::YouCastColor(Color::White as usize), vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
            },
        ),
        "On the Shoulders of Giants" => s(&["Historic creatures you control have flying."], |d, _| {
            // CR 700.6: artifacts, legendaries and Sagas.
            let historic = &[
                P5Is::You,
                P5Is::Creature,
                P5Is::Any(&[P5Is::Artifact, P5Is::Legendary, P5Is::Subtype("Saga")]),
            ];
            group(d, P5Static::of(historic), 0, 0, Keywords::FLYING);
        }),
        // Split second as Wipe Away's. Anyone's white creatures.
        "Celestial Crusader" => s(&["Split second", "Other white creatures get +1/+1."], |d, _| {
            d.split_second = true;
            let white = &[P5Is::Other, P5Is::Creature, P5Is::Color(Color::White)];
            group(d, P5Static::of(white), 1, 1, Keywords::NONE);
        }),
        "One, Borg Evolved" => s(
            &["Artifact creatures you control have flying, double strike, vigilance, menace, lifelink, and ward {2}."],
            |d, _| {
                let artifacts = P5Static { ward: 2, ..P5Static::of(&[P5Is::You, P5Is::Artifact, P5Is::Creature]) };
                let keywords = Keywords::FLYING
                    .with(Keywords::DOUBLE_STRIKE)
                    .with(Keywords::VIGILANCE)
                    .with(Keywords::MENACE)
                    .with(Keywords::LIFELINK);
                group(d, artifacts, 0, 0, keywords);
            },
        ),
        // Its strife counters are its own kind of counter (`Object::kind_counters`).
        "Crescendo of War" => s(
            &[
                "At the beginning of each upkeep, put a strife counter on this enchantment.",
                "Attacking creatures get +1/+0 for each strife counter on this enchantment.",
                "Blocking creatures you control get +1/+0 for each strife counter on this enchantment.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![Effect::KindCounterSelf(1)]);
                let attacking = &[P5Is::Creature, P5Is::Attacking];
                let blocking = &[P5Is::You, P5Is::Creature, P5Is::Blocking];
                for who in [attacking.as_slice(), blocking.as_slice()] {
                    group(d, P5Static::of(who), 1, 0, Keywords::NONE);
                    d.statics.last_mut().expect("just added").scale = Some(Scale::PerKindCounter);
                }
            },
        ),
        "Pristine Angel" => s(
            &[
                "As long as this creature is untapped, it has protection from artifacts and from each color.",
                "Whenever you cast a spell, you may untap this creature.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.condition = Some(StaticCondition::Untapped);
                st.protection = [true; 5];
                d.mana_ext.w4c_scope.protection = Some(W4cScopeFrom::ArtifactsWhileUntapped);
                may(d, When::YouCast, vec![], vec![Effect::UntapSelf]);
            },
        ),
        // The choice as Coldsteel Heart's.
        "Voice of All" => s(
            &["As this creature enters, choose a color.", "This creature has protection from the chosen color."],
            |d, _| {
                d.choose_color = true;
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_ext.w4c_scope.protection = Some(W4cScopeFrom::ChosenColor);
            },
        ),
        "False Floor" => s(
            &[
                "This artifact enters tapped.",
                "Creatures enter tapped.",
                "{2}, {T}, Exile this artifact: Exile all untapped creatures. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana_ext.w4c_scope.creatures_enter_tapped = true;
                let exile = W4cScopeEffect::ExileGroup(&[P5Is::Creature, P5Is::Untapped]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::LaneW4cScope(exile)]);
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "General's Enforcer" => s(
            &[
                "Legendary Humans you control have indestructible.",
                "{2}{W}{B}: Exile target card from a graveyard. If it was a creature card, create a 1/1 white Human Soldier creature token.",
            ],
            |d, t| {
                let humans = &[P5Is::You, P5Is::Legendary, P5Is::Subtype("Human")];
                group(d, P5Static::of(humans), 0, 0, Keywords::INDESTRUCTIBLE);
                exile_card_for_token(d, "{2}{W}{B}", t.grown("human_soldier_1_1_white"));
            },
        ),
        // Beledros Witherbloom's Pest: 1/1 black and green, "When this token dies, you gain 1 life."
        "Feral Appetite" => s(
            &[
                "Attacking Pests you control get +1/+0 and have deathtouch.",
                "{1}{G}: Exile target card from a graveyard. If a creature card is exiled this way, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
            ],
            |d, t| {
                let pests = &[P5Is::You, P5Is::Attacking, P5Is::Subtype("Pest")];
                group(d, P5Static::of(pests), 1, 0, Keywords::DEATHTOUCH);
                exile_card_for_token(d, "{1}{G}", t.pest);
            },
        ),
        "Duskana, the Rage Mother" => s(
            &[
                "When Duskana enters, draw a card for each creature you control with base power and toughness 2/2.",
                "Whenever a creature you control with base power and toughness 2/2 attacks, it gets +3/+3 until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::LaneW4cScope(W4cScopeEffect::DrawPer(BASE_TWO_TWO))]);
                let pump = W4cScopeEffect::PumpAttacker { power: 3, toughness: 3 };
                on(d, When::W4cScopeGroupAttacks(BASE_TWO_TWO), vec![], vec![Effect::LaneW4cScope(pump)]);
            },
        ),
        "Arcane Lighthouse" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Until end of turn, creatures your opponents control lose hexproof and shroud and can't have hexproof or shroud.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let theirs = &[P5Is::Not(&P5Is::You), P5Is::Creature];
                let lose = W4cScopeEffect::NoHexproofOrShroud(theirs);
                activated(d, "{1}", true, vec![], vec![Effect::LaneW4cScope(lose)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_SCOPE_SCRIPTED: &[&str] = &[
    "Glen Elendra Liege",
    "Balefire Liege",
    "On the Shoulders of Giants",
    "Celestial Crusader",
    "One, Borg Evolved",
    "Crescendo of War",
    "Pristine Angel",
    "Voice of All",
    "False Floor",
    "General's Enforcer",
    "Feral Appetite",
    "Duskana, the Rage Mother",
    "Arcane Lighthouse",
];
