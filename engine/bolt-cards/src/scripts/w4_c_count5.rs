//! Cards push 4, core lane count5: the last cards of lanes count2 and count4, unlocked by
//! game/w4c_count5.rs. Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_count5.rs.

use super::*;
use bolt_core::effect::{W3cAttack, W3cCEffect, W3cObjs, W3cThen, W3cTokens};
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWho as W};
use bolt_core::game::w4c_count5::{W4cCount5Effect as E, W4cCount5Ext};

fn ext(d: &mut CardDef, e: W4cCount5Ext) {
    d.subsystems.w4c_count5 = Some(Box::new(e));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Betor, Ancestor's Voice" => s(
            &[
                "At the beginning of your end step, put a number of +1/+1 counters on up to one other target creature you control equal to the amount of life you gained this turn. Return up to one target creature card with mana value less than or equal to the amount of life you lost this turn from your graveyard to the battlefield.",
            ],
            |d, _| {
                ext(d, W4cCount5Ext { graveyard_target_life_lost: true, ..W4cCount5Ext::default() });
                let other = Filter { other: true, ..YOUR_CREATURE };
                let targets = vec![other, graveyard_cards(true, Controller::You)];
                let counters = W3cAEffect::Run(N::LifeGained(W::You), Do::Counters(On::Slot(0))).effect();
                // `No` to the first "up to one" goes on to the second (as Filigree Vector's).
                d.lp_pa.target_word_break = Some((d.triggers.len(), 1));
                let ability = up_to(targets, vec![counters, Effect::Reanimate(1)]);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        "Gyrus, Waker of Corpses" => s(
            &[
                "Gyrus enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it.",
                "Whenever Gyrus attacks, you may exile target creature card with lesser power from your graveyard. If you do, create a token that's a copy of that card and that's tapped and attacking. Exile the token at end of combat.",
            ],
            |d, _| {
                ext(d, W4cCount5Ext { enters_with_mana_spent: true, ..W4cCount5Ext::default() });
                let lesser = Filter { power_less_than_source: true, ..graveyard_cards(true, Controller::You) };
                let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: true });
                let copy = W3cTokens {
                    attacking: W3cAttack::Choose,
                    then: W3cThen::ExileAtEndOfCombat,
                    ..W3cTokens::of(W3cObjs::Found)
                };
                may(d, When::Attacks, vec![lesser], vec![exile, copy.effect()]);
            },
        ),
        "Impact Resonance" => s(
            &["Impact Resonance deals X damage divided as you choose among any number of target creatures, where X is the greatest amount of damage dealt by a source to a permanent or player this turn."],
            |d, _| {
                // X is the largest single hit, not a source's hits added up: the ruling is quoted at
                // `W4cCount5State::greatest` (game/w4c_count5.rs).
                ext(d, W4cCount5Ext { divides_greatest_hit: true, ..W4cCount5Ext::default() });
                d.spell = Some(up_to(vec![CREATURE; 30], vec![Effect::DividedDamage]));
            },
        ),
        "Conformer Shuriken" => s(
            &[
                "Equipped creature has \"Whenever this creature attacks, tap target creature defending player controls. If that creature has greater power than this creature, put a number of +1/+1 counters on this creature equal to the difference.\"",
                "Equip {2}",
            ],
            |d, _| {
                ext(d, W4cCount5Ext { host_has_attack_triggers: true, ..W4cCount5Ext::default() });
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                let counters = Effect::LaneW4cCount5(E::CountersToMatchTarget);
                on(d, When::EquippedAttacks, vec![theirs], vec![Effect::Tap(0), counters]);
                equip(d, "{2}");
            },
        ),
        _ => None,
    }
}

/// Every card scripted here, for the test.
pub const W4_C_COUNT5_SCRIPTED: &[&str] = &[
    "Betor, Ancestor's Voice",
    "Gyrus, Waker of Corpses",
    "Impact Resonance",
    "Conformer Shuriken",
];
