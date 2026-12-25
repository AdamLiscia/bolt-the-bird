//! Cards push 5, lane P: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_p.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpBEffect};

const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const TAPPED_CREATURE: Filter = Filter {
    tapped_only: true,
    ..CREATURE
};

fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Lightning Helix" => s(&["Lightning Helix deals 3 damage to any target and you gain 3 life."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        "Glimpse the Unthinkable" => s(&["Target player mills ten cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 10 }]);
        }),
        // As Assassinate.
        "Take Vengeance" => s(&["Destroy target tapped creature."], |d, _| {
            spell(d, vec![TAPPED_CREATURE], vec![Effect::Destroy(0)]);
        }),
        // As Zealous Lorecaster.
        "Ardent Elementalist" => s(
            &["When this creature enters, return target instant or sorcery card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Filigree Familiar" => s(&["When this creature enters, you gain 2 life.", "When this creature dies, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            on(d, When::Dies, vec![], vec![draw(1)]);
        }),
        // Buyback as Haze of Rage; the rest as Shallow Grave.
        "Corpse Dance" => s(
            &[
                "Buyback {2}",
                "Return the top creature card of your graveyard to the battlefield. That creature gains haste until end of turn. Exile it at the beginning of the next end step.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}");
                d.zones.buyback_mana = true;
                spell(d, vec![], vec![Effect::GrowPc(GrowPcEffect::ShallowGrave)]);
            },
        ),
        "Treasured Find" => s(&["Return target card from your graveyard to your hand. Exile Treasured Find."], |d, _| {
            spell(d, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0), Effect::ExileSourceSpell]);
        }),
        "Wylie Duke, Atiin Hero" => s(&["Whenever Wylie Duke becomes tapped, you gain 1 life and draw a card."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)]);
        }),
        "Titanic Ultimatum" => s(
            &["Until end of turn, creatures you control get +5/+5 and gain first strike, trample, and lifelink."],
            |d, _| {
                let k = Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE).with(Keywords::LIFELINK);
                let pump = Effect::PumpAll { who: Who::You, power: 5, toughness: 5 };
                spell(d, vec![], vec![pump, Effect::GrantAll { who: Who::You, keywords: k }]);
            },
        ),
        // As Circle of Power's PumpSubtypeGrant.
        "Adeliz, the Cinder Wind" => s(
            &["Whenever you cast an instant or sorcery spell, Wizards you control get +1/+1 until end of turn."],
            |d, _| {
                let pump = LpBEffect::PumpSubtypeGrant { sub: "Wizard", power: 1, toughness: 1, keywords: Keywords::NONE };
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::LaneLpB(pump)]);
            },
        ),
        "Precinct Captain" => s(
            &["Whenever this creature deals combat damage to a player, create a 1/1 white Soldier creature token."],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![make(t.grown("soldier_1_1_white"), 1)]),
        ),
        "Winds of Rebuke" => s(&["Return target nonland permanent to its owner's hand. Each player mills two cards."], |d, _| {
            let mill_you = Effect::Mill { who: Who::You, n: 2 };
            let mill_them = Effect::Mill { who: Who::EachOpponent, n: 2 };
            spell(d, vec![NONLAND], vec![Effect::Bounce(0), mill_you, mill_them]);
        }),
        // "Another target player": every other player is an opponent.
        "Splinter, Aging Champion" => s(
            &[
                "When Splinter enters, destroy up to one target tapped creature.",
                "When Splinter leaves the battlefield, you and another target player each draw a card.",
            ],
            |d, _| {
                let ability = up_to(vec![TAPPED_CREATURE], vec![Effect::Destroy(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let draws = vec![draw(1), Effect::Draw { who: Who::TargetPlayer(0), n: 1 }];
                on(d, When::LeavesBattlefield, vec![OPPONENT], draws);
            },
        ),
        // The static as Eidolon of Rhetoric.
        "High Noon" => s(
            &["Each player can't cast more than one spell each turn.", "{4}{R}, Sacrifice this enchantment: It deals 5 damage to any target."],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
                let n = activated(d, "{4}{R}", false, vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const W5_P_SCRIPTED: &[&str] = &[
    "Lightning Helix",
    "Glimpse the Unthinkable",
    "Take Vengeance",
    "Ardent Elementalist",
    "Filigree Familiar",
    "Corpse Dance",
    "Treasured Find",
    "Wylie Duke, Atiin Hero",
    "Titanic Ultimatum",
    "Adeliz, the Cinder Wind",
    "Precinct Captain",
    "Winds of Rebuke",
    "Splinter, Aging Champion",
    "High Noon",
];
