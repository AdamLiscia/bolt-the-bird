//! Cards push 5, lane PA: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cWhen, W3cWhich};
use bolt_core::{LpNsEffect, LpPbEffect};

/// "Miracle {cost}" (CR 702.94), as Reforge the Soul and Terminus.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    on(
        d,
        When::LpNsMiracle,
        vec![],
        vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Threshold is read as it resolves (the spell itself is on the stack, not in the graveyard).
        "Stitch Together" => s(
            &[
                "Return target creature card from your graveyard to your hand.",
                "Threshold — Return that card from your graveyard to the battlefield instead if there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                let branch = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &W3cBCond::Holds(Condition::Threshold),
                    then: &[Effect::Reanimate(0)],
                    otherwise: &[Effect::Bounce(0)],
                });
                spell(d, vec![graveyard_cards(true, Controller::You)], vec![branch]);
            },
        ),
        // The dies trigger as Theoretical Duplication's "nontoken creature an opponent controls";
        // the tapped Zombie as Xathrid Necromancer's.
        "Overseer of the Damned" => s(
            &[
                "When this creature enters, you may destroy target creature.",
                "Whenever a nontoken creature an opponent controls dies, create a tapped 2/2 black Zombie creature token.",
            ],
            |d, t| {
                may(d, When::Enters, vec![CREATURE], vec![Effect::Destroy(0)]);
                let theirs = W3cWhich { nontoken: true, yours: Some(false), ..W3cWhich::CREATURE };
                let zombie = Effect::CreateTokensTapped { def: t.zombie, n: 1 };
                on(d, When::W3cC(W3cWhen::Dies(theirs)), vec![], vec![zombie]);
            },
        ),
        // As Coastal Breach's bounce, with the miracle as Terminus's.
        "Devastation Tide" => s(
            &[
                "Return all nonland permanents to their owners' hands.",
                "Miracle {1}{U}",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::BounceAllExceptLandsAndSubtypes(&[])]);
                miracle(d, "{1}{U}");
            },
        ),
        // Tiered as Thunder Magic's. Blade Beam's "with different controllers" as Mass Mutiny's
        // per-player slots (every chosen target has a different controller, any number of them).
        // Omnislash as Sunblast Angel's "destroy all tapped creatures".
        "Cloud's Limit Break" => s(
            &[
                "Tiered",
                "• Cross-Slash — {0} — Destroy target tapped creature.",
                "• Blade Beam — {1} — Destroy any number of target tapped creatures with different controllers.",
                "• Omnislash — {3}{W} — Destroy all tapped creatures.",
            ],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..CREATURE };
                let cross = Ability::new(vec![tapped], vec![Effect::Destroy(0)]);
                let beam = up_to(
                    per_player(tapped, bolt_core::LpPdSlot::EachUpTo),
                    per_slot(tapped, Effect::Destroy),
                );
                let omni = Ability::new(vec![], vec![Effect::LaneLpPb(LpPbEffect::GrowDestroyAllTappedCreatures)]);
                modes(d, vec![cross, beam, omni]);
                d.mode_costs = ["{0}", "{1}", "{3}{W}"]
                    .map(|c| ManaCost::parse(c).expect("a mana cost"))
                    .to_vec();
            },
        ),
        // The prevention as Phantom Nishoba's (lane H's `phantom`).
        "Phantom Nantuko" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "If damage would be dealt to this creature, prevent that damage. Remove a +1/+1 counter from this creature.",
                "{T}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.phantom = true;
                d.enters_counters = Some((2, Condition::Always));
                activated(d, "", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const W5_PA_SCRIPTED: &[&str] = &[
    "Stitch Together",
    "Overseer of the Damned",
    "Devastation Tide",
    "Cloud's Limit Break",
    "Phantom Nantuko",
];
