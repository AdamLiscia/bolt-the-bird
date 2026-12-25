//! Cards push 5, lane W: the next most-used Commander cards (pool round 4), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_w.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// Count on resolution, then do it (w3_c_a's).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Creatures you control of the chosen color get +1/+1." (pg_d1's).
fn chosen_color_anthem(d: &mut CardDef, scope: Scope) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

/// Madness {cost}, as lane d1's.
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = ManaCost::parse(cost);
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Lavastep Raider" => s(&["{2}{R}: This creature gets +2/+0 until end of turn."], |d, _| {
            activated(d, "{2}{R}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
        }),
        // The land is the controller's choice (Molten Man's).
        "Goblin Firebug" => s(&["When this creature leaves the battlefield, sacrifice a land."], |d, _| {
            on(d, When::LeavesBattlefield, vec![], vec![Effect::SacrificeLands(1)]);
        }),
        "Raze the Effigy" => s(
            &[
                "Choose one —",
                "• Destroy target artifact.",
                "• Target attacking creature gets +2/+2 until end of turn.",
            ],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![attacker], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]),
                    ],
                );
            },
        ),
        // "You may" as Mind Over Matter's: the target is optional, and it toggles.
        "Twiddle" => s(&["You may tap or untap target artifact, creature, or land."], |d, _| {
            let f = Filter { artifacts: true, lands: true, ..CREATURE };
            d.spell = Some(up_to(vec![f], vec![Effect::TapOrUntap(0)]));
        }),
        // "Reveal" isn't modelled.
        "Deadeye Quartermaster" => s(
            &["When this creature enters, you may search your library for an Equipment or Vehicle card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let find = search(SearchFor::AnySubtype(&["Equipment", "Vehicle"]), SearchTo::Hand);
                may(d, When::Enters, vec![], vec![find]);
            },
        ),
        // The behold-or-pay cost as Thunderherd Migration's.
        "Silvergill Adept" => s(
            &[
                "As an additional cost to cast this spell, reveal a Merfolk card from your hand or pay {3}.",
                "When this creature enters, draw a card.",
            ],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost { generic: 3, ..ManaCost::default() });
                d.mana_ext.behold_subtype = Some("Merfolk");
                d.lp_pd.behold_reveal_only = true;
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "Sunscape Familiar" => s(&["Green spells and blue spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.colored_spell_discount = Some(([false, true, false, false, true], 1));
        }),
        "Hall of Triumph" => s(
            &["As Hall of Triumph enters, choose a color.", "Creatures you control of the chosen color get +1/+1."],
            |d, _| {
                d.choose_color = true;
                chosen_color_anthem(d, Scope::YourCreaturesOfChosenColor);
            },
        ),
        "Pirate's Prize" => s(&["Draw two cards. Create a Treasure token."], |d, t| {
            spell(d, vec![], vec![draw(2), Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        // As Borrowing 100,000 Arrows.
        "Theft of Dreams" => s(&["Draw a card for each tapped creature target opponent controls."], |d, _| {
            let tapped = What { tapped: true, ..What::CREATURE };
            spell(d, vec![OPPONENT], vec![run(N::Permanents(W::Slot(0), tapped), Do::Draw(W::You))]);
        }),
        "Volatile Fjord" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
        }),
        "Restless Reef" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U} or {B}.",
                "{2}{U}{B}: Until end of turn, this land becomes a 4/4 blue and black Shark creature with deathtouch. It's still a land.",
                "Whenever this land attacks, target player mills four cards.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 4,
                    toughness: 4,
                    subtypes: &["Shark"],
                    keywords: Keywords::DEATHTOUCH,
                    colors: Some([false, true, true, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{U}{B}", false, vec![], vec![animate]);
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 4 };
                on(d, When::Attacks, vec![Filter::PLAYER], vec![mill]);
            },
        ),
        "Bloodmad Vampire" => s(
            &["Whenever this creature deals combat damage to a player, put a +1/+1 counter on it.", "Madness {1}{R}"],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
                madness(d, "{1}{R}");
            },
        ),
        // "Reveal" isn't modelled.
        "Merrow Harbinger" => s(
            &["When this creature enters, you may search your library for a Merfolk card, reveal it, then shuffle and put that card on top."],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Merfolk"), SearchTo::Top)]);
            },
        ),
        _ => None,
    }
}

pub const W5_W_SCRIPTED: &[&str] = &[
    "Lavastep Raider",
    "Goblin Firebug",
    "Raze the Effigy",
    "Twiddle",
    "Deadeye Quartermaster",
    "Silvergill Adept",
    "Sunscape Familiar",
    "Hall of Triumph",
    "Pirate's Prize",
    "Theft of Dreams",
    "Volatile Fjord",
    "Restless Reef",
    "Bloodmad Vampire",
    "Merrow Harbinger",
];
