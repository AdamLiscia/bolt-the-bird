//! Cards push 4, lane tokcards2: cards that waited for a token or for one piece of another core lane, and
//! two small effects of its own (bolt-core's game/w4c_tokcards2.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_tokcards2.rs.

use super::*;
use bolt_core::{
    W4cActtrigEffect, W4cAtktrigEffect, W4cAtktrigWhen, W4cAtktrigWho, W4cP910When as P9When,
    W4cPhasesEffect, W4cSet2Effect, W4cSuspendEffect, W4cTokcards2Effect,
};

/// Marks a card with suspend or time travel: its time counters use the stack (game/w4c_suspend.rs).
fn time_card(d: &mut CardDef) {
    d.mana_ext.w4c_suspend.card = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Wizened Mentor" => s(
            &[
                "Whenever an opponent activates an ability of a permanent that isn't a mana ability, you create a 1/1 white Zombie creature token. This ability triggers only once each turn.",
            ],
            |d, t| {
                let when = P9When::OpponentActivates { any_permanent: true, once_each_turn: true };
                let zombie = Effect::CreateToken { who: Who::You, def: t.grown("zombie_1_1_white"), n: 1 };
                on(d, When::W4cP910(when), vec![], vec![zombie]);
            },
        ),
        "Vrestin, Menoptra Leader" => s(
            &[
                "Vrestin enters with X +1/+1 counters on it.",
                "When Vrestin enters, create X 1/1 green and white Alien Insect creature tokens with flying.",
                "Whenever you attack with one or more Insects, put a +1/+1 counter on each of them.",
            ],
            |d, t| {
                d.enters_with_x_counters = true;
                let insect = t.grown("alien_insect_1_1_green_white_flying");
                let tokens = Effect::LaneW4cTokcards2(W4cTokcards2Effect::CreateTokensEnteredX(insect));
                on(d, When::Enters, vec![], vec![tokens]);
                let insects = W4cAtktrigWho { subtype: Some("Insect"), ..W4cAtktrigWho::YOURS };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttack(insects));
                let grow = Effect::LaneW4cAtktrig(W4cAtktrigEffect::TheyGetCounters(1));
                on(d, attack, vec![], vec![grow]);
            },
        ),
        "Shuri's Fabricator" => s(
            &[
                "When this artifact enters, create two tapped Vibranium tokens.",
                "{6}, {T}: Return target artifact card from your graveyard to the battlefield with a finality counter on it. Activate only as a sorcery.",
            ],
            |d, t| {
                // Right only with lane singles' 5e51e007: until then its finality counter exiles creatures only
                // (tests waiting for that aren't in this lane).
                let vibranium = Effect::CreateTokensTapped { def: t.grown("vibranium"), n: 2 };
                on(d, When::Enters, vec![], vec![vibranium]);
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let back = Effect::LaneW4cActtrig(W4cActtrigEffect::ReturnWithFinality(0));
                let n = activated(d, "{6}", true, vec![card], vec![back]);
                d.activated[n].sorcery = true;
            },
        ),
        "Dinosaurs on a Spaceship" => s(
            &[
                "Other Dinosaurs you control get +1/+1 and have vigilance and trample.",
                "Suspend 4—{3}{R}{W}",
                "Whenever a time counter is removed from this card while it's exiled, create a 2/2 red and white Dinosaur creature token with flying and haste.",
            ],
            |d, t| {
                lord(d, "Dinosaur");
                let others = d.statics.last_mut().expect("the lord static");
                others.keywords = Keywords::VIGILANCE.with(Keywords::TRAMPLE);
                // Suspend, as lane suspend's cards have it.
                let n = activated(d, "{3}{R}{W}", false, vec![], vec![Effect::SuspendSource(4)]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
                time_card(d);
                // Fired by lane suspend's code only, once for each counter.
                let def = t.grown("dinosaur_2_2_red_white_flying_haste");
                on(d, When::Never, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                d.mana_ext.w4c_suspend.each_removed_in_exile = Some(d.triggers.len() - 1);
            },
        ),
        "Time Beetle" => s(
            &[
                "Skulk",
                "Parallel Universe — Whenever this creature deals combat damage to a player, time travel.",
            ],
            |d, _| {
                d.lp_pb.w4c_atktrig.skulk = true; // lane atktrig's flag, not lane restrict's
                time_card(d);
                let travel = Effect::LaneW4cSuspend(W4cSuspendEffect::TimeTravel(1));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![travel]);
            },
        ),
        "Transmogrifying Wand" => s(
            &[
                "This artifact enters with three charge counters on it.",
                "{1}, {T}, Remove a charge counter from this artifact: Destroy target creature. Its controller creates a 2/4 white Ox creature token. Activate only as a sorcery.",
            ],
            |d, t| {
                // Charge counters are its own named kind; core lane H clears them as it leaves (CR 122.2).
                d.lp_pb.w3c_h.on = true;
                d.zones.enters_with_kind_counters = 3;
                let ox = W4cSet2Effect::DestroyItsControllerCreates { slot: 0, def: t.grown("ox_2_4_white") };
                let n = activated(d, "{1}", true, vec![CREATURE], vec![Effect::LaneW4cSet2(ox)]);
                d.activated[n].remove_kind_counters = 1;
                d.activated[n].sorcery = true;
            },
        ),
        "The Moment" => s(
            &[
                "At the beginning of your upkeep, put a time counter on The Moment.",
                "{2}, {T}: Untap target creature you control. It phases out until The Moment leaves the battlefield.",
                "{3}, {T}: Destroy each nonland permanent with mana value less than or equal to the number of time counters on The Moment. Then sacrifice The Moment. Activate only as a sorcery.",
            ],
            |d, _| {
                time_card(d);
                d.mana_ext.w4c_phases.card = true;
                let tick = Effect::LaneW4cSuspend(W4cSuspendEffect::PutOnSource(1));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![tick]);
                let hold = W4cPhasesEffect::PhaseOutUntilSourceLeaves { slot: 0, tapped: false };
                let hold = vec![Effect::UntapTarget(0), Effect::LaneW4cPhases(hold)];
                activated(d, "{2}", true, vec![YOUR_CREATURE], hold);
                let destroy = Effect::LaneW4cTokcards2(W4cTokcards2Effect::DestroyByTimeCountersThenSacrifice);
                let n = activated(d, "{3}", true, vec![], vec![destroy]);
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

/// The CMD-pool cards of this lane.
pub const W4_C_TOKCARDS2_SCRIPTED: &[&str] = &[
    "Wizened Mentor",
    "Vrestin, Menoptra Leader",
    "Shuri's Fabricator",
    "Dinosaurs on a Spaceship",
    "Time Beetle",
    "Transmogrifying Wand",
    "The Moment",
];
