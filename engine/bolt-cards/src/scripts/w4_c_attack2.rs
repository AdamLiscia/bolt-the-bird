//! Push 4 core, lane attack2: attacking, blocking and tapping (bolt-core game/w4c_attack2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_attack2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W4cAttack2Effect as Op;

const fn a2(e: Op) -> Effect {
    Effect::LaneW4cAttack2(e)
}

/// Turns the lane's hooks on: every card here that has one of its pieces does.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_attack2.on = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Blazing Archon" => s(&["Creatures can't attack you."], |d, _| {
            lane(d);
            d.mana_ext.w4c_attack2.creatures_cant_attack_you = true;
        }),
        "Survival Cache" => s(
            &[
                "You gain 2 life. Then if you have more life than an opponent, draw a card.",
                "Rebound",
            ],
            |d, _| {
                lane(d);
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                spell(d, vec![], vec![gain, a2(Op::DrawIfMoreLifeThanAnOpponent), Effect::Rebound]);
            },
        ),
        "Siege Behemoth" => s(
            &["As long as this creature is attacking, for each creature you control, you may have that creature assign its combat damage as though it weren't blocked."],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_attack2.yours_assign_as_unblocked_while_attacking = true;
            },
        ),
        "Desolation Giant" => s(
            &[
                "Kicker {W}{W}",
                "When this creature enters, destroy all other creatures you control. If it was kicked, destroy all other creatures instead.",
            ],
            |d, _| {
                lane(d);
                d.kicker = ManaCost::parse("{W}{W}");
                on(d, When::Enters, vec![], vec![a2(Op::DestroyOtherCreaturesYoursUnlessKicked)]);
            },
        ),
        "Read the Runes" => s(
            &["Draw X cards. For each card drawn this way, discard a card unless you sacrifice a permanent."],
            |d, _| {
                lane(d);
                let effects = vec![a2(Op::CountDrawsFromHere), Effect::DrawX, a2(Op::DiscardOrSacrificePerDraw)];
                spell(d, vec![], effects);
            },
        ),
        "Mystic Barrier" => s(
            &[
                "When this enchantment enters and at the beginning of your upkeep, choose left or right.",
                "Each player may attack only the nearest opponent in the last chosen direction and planeswalkers controlled by that opponent.",
            ],
            |d, _| {
                lane(d);
                for when in [When::Enters, When::Upkeep { your_turn_only: true }] {
                    on(d, when, vec![], vec![a2(Op::ChooseLeftOrRight)]);
                }
                d.lp_pd.attack_nearest_only = true; // as Pramikon, Sky Rampart
            },
        ),
        "War Cadence" => s(
            &["{X}{R}: This turn, creatures can't block unless their controller pays {X} for each blocking creature they control."],
            |d, _| {
                lane(d);
                activated(d, "{X}{R}", false, vec![], vec![a2(Op::BlockTaxXThisTurn)]);
            },
        ),
        "True-Name Nemesis" => s(
            &[
                "As this creature enters, choose a player.",
                "This creature has protection from the chosen player.",
            ],
            |d, _| {
                lane(d);
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_ext.w4c_attack2.protection_from_chosen_player = true;
            },
        ),
        "Angel of the Dire Hour" => s(
            &["When this creature enters, if you cast it from your hand, exile all attacking creatures."],
            |d, _| {
                lane(d);
                on_if(d, Condition::CastFromHand, vec![], vec![a2(Op::ExileAttackingCreatures)]);
            },
        ),
        "Breaching Leviathan" => s(
            &["When this creature enters, if you cast it from your hand, tap all nonblue creatures. Those creatures don't untap during their controllers' next untap steps."],
            |d, _| {
                lane(d);
                on_if(d, Condition::CastFromHand, vec![], vec![a2(Op::TapAndHoldNonblueCreatures)]);
            },
        ),
        "Xantcha, Sleeper Agent" => s(
            &[
                "Xantcha enters under the control of an opponent of your choice.",
                "Xantcha attacks each combat if able and can't attack its owner or planeswalkers its owner controls.",
                "{3}: Xantcha's controller loses 2 life and you draw a card. Any player may activate this ability.",
            ],
            |d, _| {
                lane(d);
                d.lp_pd.enters_under_chosen_opponent = true; // as Pendant of Prosperity
                d.must_attack = true;
                d.mana_ext.w4c_attack2.cant_attack_owner = true;
                activated(d, "{3}", false, vec![], vec![a2(Op::SourceControllerLosesLife(2)), draw(1)]);
                d.lp_pb.g13_any_player_activates = true;
            },
        ),
        "Jace, Architect of Thought" => s(
            &[
                "+1: Until your next turn, whenever a creature an opponent controls attacks, it gets -1/-0 until end of turn.",
                "−2: Reveal the top three cards of your library. An opponent separates those cards into two piles. Put one pile into your hand and the other on the bottom of your library in any order.",
                "−8: For each player, search that player's library for a nonland card and exile it, then that player shuffles. You may cast those cards without paying their mana costs.",
            ],
            |d, _| {
                lane(d);
                loyalty(d, 1, Ability::new(vec![], vec![a2(Op::ShrinkOpponentsAttackers)]));
                loyalty(d, -2, Ability::new(vec![], vec![a2(Op::RevealThreeOpponentPiles)]));
                loyalty(d, -8, Ability::new(vec![], vec![a2(Op::SearchEachLibraryCastFree)]));
            },
        ),
        _ => None,
    }
}

// Parked.
//
// Noble Quarry: ready once merged: lane restrict (`W4cRestrictRule::AllMustBlock`). Claim kept.
//   "Noble Quarry" => s(
//       &["Bestow {5}{G}", "All creatures able to block this creature or enchanted creature do so.", "Enchanted creature gets +1/+1."],
//       |d, _| {
//           d.alt_cost = Some((ManaCost::parse("{5}{G}").expect("cost"), 0));
//           d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
//           d.mana_ext.bestow = true;
//           attached(d, false, 1, 1, Keywords::NONE);
//           for these in [W4cRestrictWho::THIS, W4cRestrictWho::all(W4cRestrictWhose::Attached)] {
//               d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, W4cRestrictRule::AllMustBlock(these)));
//           }
//       },
//   ),
//
// Sleep: needs a row in the CMD pool; its effect is here (`TapAndHoldCreaturesOf`). Claim kept. Its test
// is in comments at the end of tests/w4_c_attack2.rs.
//   "Sleep" => s(
//       &["Tap all creatures target player controls. Those creatures don't untap during that player's next untap step."],
//       |d, _| {
//           lane(d);
//           spell(d, vec![Filter::PLAYER], vec![a2(Op::TapAndHoldCreaturesOf(0))]);
//       },
//   ),
//
// Hostility: needs a row in the CMD pool, a 3/1 red Elemental Shaman token with haste, and "if a spell you
// control would deal damage to an opponent, prevent it" with a token for each 1 prevented: lanes dmgmod and
// prevent have no prevention limited to your spells that makes tokens.
//
// Master Warcraft: missing piece: another player declares the attacks, and every defending player's
// blocks, for a turn (`Pending::DeclareAttackers`/`DeclareBlockers` answered by a chosen player). Lane
// restrict's `YouChooseOpponentsBlocks` covers only your opponents' blocks.

/// Every card this module scripts.
pub const W4_C_ATTACK2_SCRIPTED: &[&str] = &[
    "Blazing Archon",
    "Survival Cache",
    "Siege Behemoth",
    "Desolation Giant",
    "Read the Runes",
    "Mystic Barrier",
    "War Cadence",
    "True-Name Nemesis",
    "Angel of the Dire Hour",
    "Breaching Leviathan",
    "Xantcha, Sleeper Agent",
    "Jace, Architect of Thought",
];
