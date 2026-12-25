//! Cards push 5, lane C: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_c.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::LpPdSlot;

/// Count on resolution, then do it (lane W3cA).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Count once on resolution; the effects after it read `N::Kept`.
fn keep(n: N) -> Effect {
    W3cAEffect::Keep(n).effect()
}

/// "[scope] gets +power/+toughness for each ...", continuously (as w3_c_a's).
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

/// A prepare card's spell half (as w3_s17's).
fn prepare(d: &mut CardDef, enters: bool, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = enters;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Deathtouch is a keyword line. Enroot as Konstrari Improviser's Soul Tether.
        "Carnivorous Cultivator // Enroot" => s(
            &[
                "This creature enters prepared.",
                "Whenever this creature deals combat damage to a player, return target land card from your graveyard to your hand.",
            ],
            |d, _| {
                let enroot = Ability::new(vec![], vec![search(SearchFor::Land, SearchTo::Graveyard)]);
                prepare(d, true, "Enroot", "{G}", false, enroot);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::DealsCombatDamageToPlayer, vec![land], vec![Effect::Bounce(0)]);
            },
        ),
        // The draw as Kurn, Son of Mogh's draw-and-lose; the -3/-3 as Blight Grenade's.
        "Rise of the Deathbringer" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Draw cards equal to the greatest power among creatures you control. You lose life equal to the number of cards drawn this way.",
                "\u{2022} All creatures get -3/-3 until end of turn.",
            ],
            |d, _| {
                let draws = vec![
                    keep(N::Greatest(Stat::Power, W::You, What::CREATURE)),
                    run(N::Kept, Do::Draw(W::You)),
                    run(N::Kept, Do::LoseLife(W::You)),
                ];
                let shrink = vec![
                    Effect::PumpAll { who: Who::You, power: -3, toughness: -3 },
                    Effect::PumpAll { who: Who::EachOpponent, power: -3, toughness: -3 },
                ];
                modes(d, vec![Ability::new(vec![], draws), Ability::new(vec![], shrink)]);
            },
        ),
        // Affinity as Gearseeker Serpent's; the draw as Doctor Octopus's; the pump as Emissary Escort's.
        "Krang, Master Mind" => s(
            &[
                "Affinity for artifacts",
                "When Krang enters, if you have fewer than four cards in hand, draw cards equal to the difference.",
                "Krang gets +1/+0 for each other artifact you control.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                on(d, When::Enters, vec![], vec![Effect::DrawUpToHandSize(4)]);
                per(d, Scope::This, 1, 0, N::Permanents(W::You, What::ARTIFACT.other()));
            },
        ),
        // Improvise as Organic Extinction's.
        "Metallic Rebuke" => s(&["Improvise", "Counter target spell unless its controller pays {3}."], |d, _| {
            d.mana_ext.improvise = true;
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]);
        }),
        // The -7 as Riverchurn Monument's "any number of target players".
        "Jace, Memory Adept" => s(
            &[
                "+1: Draw a card. Target player mills a card.",
                "0: Target player mills ten cards.",
                "\u{2212}7: Any number of target players each draw twenty cards.",
            ],
            |d, _| {
                let mill = |n| Effect::Mill { who: Who::TargetPlayer(0), n };
                loyalty(d, 1, Ability::new(vec![Filter::PLAYER], vec![draw(1), mill(1)]));
                loyalty(d, 0, Ability::new(vec![Filter::PLAYER], vec![mill(10)]));
                let twenty = per_slot(Filter::PLAYER, |k| Effect::Draw { who: Who::TargetPlayer(k), n: 20 });
                let mut ult = Ability::new(per_player(Filter::PLAYER, LpPdSlot::EachUpTo), twenty);
                ult.min_targets = Some(0);
                loyalty(d, -7, ult);
            },
        ),
        // As Hidden Cataract (w3_l11).
        "Hidden Courtyard" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "{4}{W}, {T}, Sacrifice this land: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let n = activated(d, "{4}{W}", true, vec![], vec![Effect::Discover(4)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Germinate Recruits" => s(
            &["Create X 2/2 colorless Wizard Soldier creature tokens named Cadet, where X is the amount of life you gained this turn."],
            |d, t| {
                let cadets = run(N::LifeGained(W::You), Do::Tokens { who: W::You, def: t.grown("cadet") });
                spell(d, vec![], vec![cadets]);
            },
        ),
        _ => None,
    }
}

pub const W5_C_SCRIPTED: &[&str] = &[
    "Carnivorous Cultivator // Enroot",
    "Rise of the Deathbringer",
    "Krang, Master Mind",
    "Metallic Rebuke",
    "Jace, Memory Adept",
    "Hidden Courtyard",
    "Germinate Recruits",
];
