//! Cards push 5, lane MN: cards from current Modern meta decks (second half), archetype by archetype, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_mn.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::{W3cBCond, W3cBEffect, W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassTest, W4cMassWho};

/// "If `cond`, `then`. Otherwise, `otherwise`.", checked as it resolves (w3_c_b's `when`).
fn when(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "This creature gets +P/+T as long as" `condition` (CR 604.2), as pg_p3_dorks' `static_if`.
fn static_if(d: &mut CardDef, condition: StaticCondition, power: i32, toughness: i32) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(condition),
        power,
        toughness,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

/// A modal double-faced card's land back: "As this land enters, you may pay 3 life. If you don't,
/// it enters tapped." and one color (as pg_grow_r7_pc's `shock_back`).
fn shock_back(d: &mut CardDef, color: Color) {
    d.modal_back = true;
    let b = d.back.as_mut().expect("a land back");
    b.shock_land = true;
    b.zones.shock_life = 3;
    b.mana = Some(ManaSource::of(&[color]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Wild Nacatl" => s(
            &[
                "This creature gets +1/+1 as long as you control a Mountain.",
                "This creature gets +1/+1 as long as you control a Plains.",
            ],
            |d, _| {
                // Printed land subtypes, as Drover of the Mighty's check.
                static_if(d, StaticCondition::LpPbControlSubtype("Mountain"), 1, 1);
                static_if(d, StaticCondition::LpPbControlSubtype("Plains"), 1, 1);
            },
        ),
        "Mutagenic Growth" => s(&["Target creature gets +2/+2 until end of turn."], |d, _| {
            // {G/P}: the cost parser records the Phyrexian pip (CardDef::phyrexian).
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
        }),
        "Marrow Shards" => s(&["Marrow Shards deals 1 damage to each attacking creature."], |d, _| {
            let attackers = W3cAWhat { attacking: true, ..W3cAWhat::CREATURE };
            let each = W3cATo::Objects(W3cAOn::Each(W3cAWho::Everyone, attackers));
            spell(d, vec![], vec![W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::Damage(each)).effect()]);
        }),
        "Ruin Crab" => s(
            &["Landfall — Whenever a land you control enters, each opponent mills three cards."],
            |d, _| {
                let mill = Effect::Mill { who: Who::EachOpponent, n: 3 };
                on(d, When::LandYouControlEnters, vec![], vec![mill]);
            },
        ),
        "Faerie Macabre" => s(&["Discard this card: Exile up to two target cards from graveyards."], |d, _| {
            // One target word: the two slots can't take the same card (CR 115.3).
            let card = graveyard_cards(false, Controller::Any);
            let n = activated(d, "", false, vec![card, card], vec![Effect::Exile(0), Effect::Exile(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].ability.min_targets = Some(0);
        }),
        "Force of Despair" => s(
            &[
                "If it's not your turn, you may exile a black card from your hand rather than pay this spell's mana cost.",
                "Destroy all creatures that entered this turn.",
            ],
            |d, _| {
                d.pitch_not_your_turn = Some(2); // black, as Force of Vigor's green
                let entered = W3cAWhat { entered_this_turn: true, ..W3cAWhat::CREATURE };
                spell(d, vec![], vec![W3cAEffect::Destroy(W3cAOn::Each(W3cAWho::Everyone, entered)).effect()]);
            },
        ),
        "Hydroelectric Specimen // Hydroelectric Laboratory" => s(
            &[
                "When this creature enters, you may change the target of target instant or sorcery spell with a single target to this creature.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {U}.",
            ],
            |d, _| {
                // The target is mandatory; the change is the "may", asked on resolution.
                let spell_one = Filter { spell_instant_or_sorcery: true, single_target: true, ..SPELL };
                may(d, When::Enters, vec![spell_one], vec![Effect::ChangeATargetToSource(0)]);
                shock_back(d, Color::Blue);
            },
        ),
        "Abstergo Entertainment" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{3}, {T}, Exile Abstergo Entertainment: Return up to one target historic card from your graveyard to your hand, then exile all graveyards.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                // A paid mana ability making one mana, as The Mycosynth Gardens'.
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                let historic = Filter { grpd_historic_cards: true, ..graveyard_cards(false, Controller::You) };
                let all = vec![
                    Effect::Bounce(0),
                    Effect::ExileGraveyard { who: Who::You },
                    Effect::ExileGraveyard { who: Who::EachOpponent },
                ];
                let n = activated(d, "{3}", true, vec![historic], all);
                d.activated[n].exile_self = true;
                d.activated[n].ability.min_targets = Some(0);
            },
        ),
        "Bloodchief's Thirst" => s(
            &[
                "Kicker {2}{B}",
                "Destroy target creature or planeswalker with mana value 2 or less. If this spell was kicked, instead destroy target creature or planeswalker.",
            ],
            |d, _| {
                // Kicked, the spell is its kicked ability with the wider target (as Tear Asunder).
                let small = Filter { max_mana_value: Some(2), ..CREATURE_OR_PLANESWALKER };
                spell(d, vec![small], vec![Effect::Destroy(0)]);
                d.kicker = ManaCost::parse("{2}{B}");
                d.kicked_spell = Some(Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]));
            },
        ),
        "Glistening Deluge" => s(
            &["All creatures get -1/-1 until end of turn. Creatures that are green and/or white get an additional -2/-2 until end of turn."],
            |d, _| {
                const CREATURES: &[W4cMassTest] = &[W4cMassTest::OneOf(&[W4cMassKind::Creature])];
                const GREEN_WHITE: &[W4cMassTest] = &[
                    W4cMassTest::OneOf(&[W4cMassKind::Creature]),
                    W4cMassTest::OneOf(&[W4cMassKind::Color(4), W4cMassKind::Color(0)]),
                ];
                let all = W4cMassEffect::All { who: W4cMassWho::Everyone, tests: CREATURES, acts: &[W4cMassAct::Pump(-1, -1)] };
                let more = W4cMassEffect::All { who: W4cMassWho::Everyone, tests: GREEN_WHITE, acts: &[W4cMassAct::Pump(-2, -2)] };
                spell(d, vec![], vec![Effect::LaneW4cMass(all), Effect::LaneW4cMass(more)]);
            },
        ),
        "Cling to Dust" => s(
            &[
                "Exile target card from a graveyard. If it was a creature card, you gain 3 life. Otherwise, you draw a card.",
                "Escape—{3}{B}, Exile five other cards from your graveyard.",
            ],
            |d, _| {
                // The card's type doesn't change as it's exiled, so it's checked first.
                let gain = vec![Effect::Exile(0), Effect::GainLife { who: Who::You, n: 3 }];
                let draw_one = vec![Effect::Exile(0), draw(1)];
                let e = when(W3cBCond::SlotIsCreature(0), gain, draw_one);
                spell(d, vec![graveyard_cards(false, Controller::Any)], vec![e]);
                d.mana_ext.escape = Some((ManaCost::parse("{3}{B}").expect("cost"), 5, 0));
            },
        ),
        _ => None,
    }
}

pub const W5_MN_SCRIPTED: &[&str] = &[
    "Wild Nacatl",
    "Mutagenic Growth",
    "Marrow Shards",
    "Ruin Crab",
    "Faerie Macabre",
    "Force of Despair",
    "Hydroelectric Specimen // Hydroelectric Laboratory",
    "Abstergo Entertainment",
    "Bloodchief's Thirst",
    "Glistening Deluge",
    "Cling to Dust",
];
