//! Push 4 core, lane cycle: cycling triggers, on game/w4c_cycle.rs. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_cycle.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cATo, W3cAWho};
use bolt_core::{W3cECards, W4cCycleEffect, W4cCycleWhen};

// Parked:
// Netherborn Altar: [needs:choice] waits for bugs6 (origin/core-w4-bugs6): with two commanders in
// the command zone, `Effect::CommanderFromCommandZoneToHand` takes the first; the player must
// choose. Finished script (its test is at the end of tests/w4_c_cycle.rs), to be put in once that's in:
//   "Netherborn Altar" => s(
//       &["{T}, Put a soul counter on this artifact: Put your commander into your hand from the command zone. Then you lose 3 life for each soul counter on this artifact."],
//       |d, _| {
//           // Counted as it resolves, last known if the Altar is gone (its rulings).
//           let souls = W3cACount::Times(3, &W3cACount::Source(W3cAStat::KindCounters));
//           let lose = W3cAEffect::Run(souls, W3cADo::LoseLife(W3cAWho::You)).effect();
//           let n = activated(d, "", true, vec![], vec![Effect::CommanderFromCommandZoneToHand, lose]);
//           d.activated[n].lpa_add_kind_counter = true;
//       },
//   ),
// Gavi, Nest Warden: [needs:cost] "you may pay {0} rather than pay the cycling cost of the first card you cycle each turn"

/// "Cycling {cost}".
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

fn cost(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("a mana cost")
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Astral Drift" => s(
            &[
                "Whenever you cycle this card or cycle another card while this enchantment is on the battlefield, you may exile target creature. If you do, return that card to the battlefield under its owner's control at the beginning of the next end step.",
                "Cycling {2}{W}",
            ],
            |d, _| {
                for when in [When::YouCycleThis, When::W4cCycle(W4cCycleWhen::You)] {
                    may(d, when, vec![CREATURE], vec![Effect::Flicker(0)]);
                }
                cycling(d, "{2}{W}");
            },
        ),
        "Lightning Rift" => s(
            &["Whenever a player cycles a card, you may pay {1}. If you do, this enchantment deals 2 damage to any target."],
            |d, _| {
                let effects = vec![Effect::MayPay(cost("{1}")), damage(2, Recipient::Target(0))];
                on(d, When::W4cCycle(W4cCycleWhen::AnyPlayer), vec![Filter::ANY], effects);
            },
        ),
        "Valiant Rescuer" => s(
            &[
                "Whenever you cycle another card for the first time each turn, create a 1/1 white Human Soldier creature token.",
                "Cycling {2}",
            ],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 1 };
                on(d, When::W4cCycle(W4cCycleWhen::YouFirstEachTurn), vec![], vec![soldier]);
                cycling(d, "{2}");
            },
        ),
        "Savai Thundermane" => s(
            &["Whenever you cycle a card, you may pay {2}. When you do, this creature deals 2 damage to target creature and you gain 2 life."],
            |d, _| {
                on(d, When::W4cCycle(W4cCycleWhen::You), vec![], vec![Effect::MayPay(cost("{2}")), Effect::Reflexive(1)]);
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                on(d, When::Never, vec![CREATURE], vec![damage(2, Recipient::Target(0)), gain]);
            },
        ),
        "Yidaro, Wandering Monster" => s(
            &[
                "Cycling {1}{R}",
                "When you cycle this card, shuffle it into your library from your graveyard. If you've cycled a card named Yidaro, Wandering Monster four or more times this game, put it onto the battlefield from your graveyard instead.",
            ],
            |d, _| {
                cycling(d, "{1}{R}");
                let back = Effect::LaneW4cCycle(W4cCycleEffect::ShuffleSourceInOrPutOntoBattlefieldAfter(4));
                on(d, When::YouCycleThis, vec![], vec![back]);
            },
        ),
        "Herald of the Forgotten" => s(
            &["When this creature enters, if you cast it, return any number of target permanent cards with cycling abilities from your graveyard to the battlefield."],
            |d, _| {
                // "Any number": twenty optional slots of one target word (CR 115.3).
                let card = Filter { permanent_cards: true, w3ce: W3cECards::Cycling, ..graveyard_cards(false, Controller::You) };
                let back = Effect::LaneW4cCycle(W4cCycleEffect::ReturnTargetsTogether);
                on_if(d, Condition::CastIt, vec![card; 20], vec![back]);
                d.triggers.last_mut().expect("just added").ability.min_targets = Some(0);
            },
        ),
        "Zenith Flare" => s(
            &["Zenith Flare deals X damage to any target and you gain X life, where X is the number of cards with a cycling ability in your graveyard."],
            |d, _| {
                let x = W3cACount::W4cCycleInYourGraveyard;
                let burn = W3cAEffect::Run(x, W3cADo::Damage(W3cATo::Slot(0))).effect();
                let gain = W3cAEffect::Run(x, W3cADo::GainLife(W3cAWho::You)).effect();
                spell(d, vec![Filter::ANY], vec![burn, gain]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CYCLE_SCRIPTED: &[&str] = &[
    "Astral Drift",
    "Lightning Rift",
    "Valiant Rescuer",
    "Savai Thundermane",
    "Yidaro, Wandering Monster",
    "Herald of the Forgotten",
    "Zenith Flare",
];
