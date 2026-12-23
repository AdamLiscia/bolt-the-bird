//! Cards push 4, core lane gaps2: precon cards unlocked by bolt-core game/w4c_gaps2.rs. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_gaps2.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On};
use bolt_core::game::w4c_gaps2::{
    W4cGaps2Effect as Op, W4cGaps2When as Ev, ARTIFACT as ARTIFACTS, CREATURE as CREATURES,
    ENCHANTMENT as ENCHANTMENTS,
};
use bolt_core::W3cHKinds;

const fn gaps(e: Op) -> Effect {
    Effect::LaneW4cGaps2(e)
}

/// One of the lane's triggers, and its hooks.
fn upon(d: &mut CardDef, when: Ev, effects: Vec<Effect>) {
    d.lp_pb.w4c_gaps2.on = true;
    on(d, When::LaneW4cGaps2(when), vec![], effects);
}

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Finale of Revelation" => s(
            &[
                "Draw X cards. If X is 10 or more, instead shuffle your graveyard into your library, draw X cards, untap up to five lands, and you have no maximum hand size for the rest of the game.",
                "Exile Finale of Revelation.",
            ],
            |d, _| spell(d, vec![], vec![gaps(Op::FinaleOfRevelation), Effect::ExileSourceSpell]),
        ),
        "Diabolic Servitude" => s(
            &[
                "When this enchantment enters, return target creature card from your graveyard to the battlefield.",
                "When the creature put onto the battlefield with this enchantment dies, exile it and return this enchantment to its owner's hand.",
                "When this enchantment leaves the battlefield, exile the creature put onto the battlefield with this enchantment.",
            ],
            |d, _| {
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![gaps(Op::ReturnLinked(0))]);
                upon(d, Ev::ReturnedCreatureDies, vec![gaps(Op::ExileExtraReturnSource)]);
                upon(d, Ev::LeavesWithReturned, vec![gaps(Op::ExileReturned)]);
            },
        ),
        "Martyr's Bond" => s(
            &["Whenever this enchantment or another nonland permanent you control is put into a graveyard from the battlefield, each opponent sacrifices a permanent of their choice that shares a card type with it."],
            |d, _| upon(d, Ev::NonlandOfYoursToGraveyard, vec![gaps(Op::OthersSacrificeSharing)]),
        ),
        "Grave Peril" => s(
            &["When a nonblack creature enters, sacrifice this enchantment. If you do, destroy that creature."],
            |d, _| upon(d, Ev::NonblackCreatureEnters, vec![gaps(Op::SacrificeThenDestroyExtra)]),
        ),
        "Reincarnation" => s(
            &["Choose target creature. When that creature dies this turn, return a creature card from its owner's graveyard to the battlefield under the control of that creature's owner."],
            |d, _| {
                spell(d, vec![CREATURE], vec![gaps(Op::WatchDeath(0))]);
                upon(d, Ev::WatchedDies, vec![gaps(Op::ReincarnateForOwner)]);
            },
        ),
        "Foster" => s(
            &["Whenever a creature you control dies, you may pay {1}. If you do, reveal cards from the top of your library until you reveal a creature card. Put that card into your hand and the rest into your graveyard."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::CreatureYouControlDies, vec![], vec![pay, gaps(Op::RevealUntilCreatureRestToGraveyard)]);
            },
        ),
        "Vish Kal, Blood Arbiter" => s(
            &[
                "Flying, lifelink",
                "Sacrifice a creature: Put X +1/+1 counters on Vish Kal, where X is the sacrificed creature's power.",
                "Remove all +1/+1 counters from Vish Kal: Target creature gets -1/-1 until end of turn for each +1/+1 counter removed this way.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let grow = W3cAEffect::Run(N::Amount, Do::Counters(On::Source)).effect();
                let n = activated(d, "", false, vec![], vec![grow]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].amount_from_victim_power = true;
                let shrink = Do::Pump { on: On::Slot(0), power: -1, toughness: -1 };
                let n = activated(d, "", false, vec![CREATURE], vec![W3cAEffect::Run(N::X, shrink).effect()]);
                d.activated[n].w3c_h.remove_all = Some(W3cHKinds::PLUS);
            },
        ),
        "Ravenous Slime" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "If a creature an opponent controls would die, instead exile it and put a number of +1/+1 counters equal to that creature's power on this creature.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                d.lp_pb.w4c_gaps2.on = true;
                d.lp_pb.w4c_gaps2.exiles_dying_for_counters = true;
            },
        ),
        "Shattergang Brothers" => s(
            &[
                "{2}{B}, Sacrifice a creature: Each other player sacrifices a creature.",
                "{2}{R}, Sacrifice an artifact: Each other player sacrifices an artifact.",
                "{2}{G}, Sacrifice an enchantment: Each other player sacrifices an enchantment.",
            ],
            |d, _| {
                let n = activated(d, "{2}{B}", false, vec![], vec![gaps(Op::OthersSacrifice(CREATURES))]);
                d.activated[n].sacrifice_creature = true;
                let n = activated(d, "{2}{R}", false, vec![], vec![gaps(Op::OthersSacrifice(ARTIFACTS))]);
                d.activated[n].sacrifice_artifact = true;
                let n = activated(d, "{2}{G}", false, vec![], vec![gaps(Op::OthersSacrifice(ENCHANTMENTS))]);
                d.activated[n].w4c_sacrifice_enchantment = true; // game/w4c_addcost.rs
            },
        ),
        "Wasitora, Nekoru Queen" => s(
            &[
                "Flying, trample",
                "Whenever Wasitora deals combat damage to a player, that player sacrifices a creature of their choice. If the player can't, you create a 3/3 black, red, and green Cat Dragon creature token with flying.",
            ],
            |d, t| {
                let def = t.grown("cat_dragon_3_3_brg_flying");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![gaps(Op::DamagedSacrificesElseToken { def })]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts, for the tests.
pub const W4_C_GAPS2_SCRIPTED: &[&str] = &[
    "Finale of Revelation",
    "Diabolic Servitude",
    "Martyr's Bond",
    "Grave Peril",
    "Reincarnation",
    "Foster",
    "Vish Kal, Blood Arbiter",
    "Ravenous Slime",
    "Shattergang Brothers",
    "Wasitora, Nekoru Queen",
];
