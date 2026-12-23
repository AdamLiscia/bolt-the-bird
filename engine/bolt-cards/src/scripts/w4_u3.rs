//! Cards push 4, lane U3: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G5Effect, LpPaEffect, LpPbEffect};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Kyodai, Soul of Kamigawa.
        "Aegis Angel" => s(
            &["When this creature enters, another target permanent gains indestructible for as long as you control this creature."],
            |d, _| {
                let another = Filter { other: true, ..PERMANENT };
                let hold = Effect::LaneLpPb(LpPbEffect::G5(G5Effect::IndestructibleWhileYouControlSource(0)));
                on(d, When::Enters, vec![another], vec![hold]);
            },
        ),
        // As Portal Mage.
        "Misleading Signpost" => s(
            &[
                "When this artifact enters during the declare attackers step, you may reselect which player or permanent target attacking creature is attacking.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let attacking = Filter { attacking: true, ..CREATURE };
                let reselect = vec![Effect::LaneLpPa(LpPaEffect::ReselectAttack(0))];
                conditional(d, When::Enters, Condition::LpPaDuringDeclareAttackers, vec![attacking], reselect);
            },
        ),
        // The granted trigger as Herd Heirloom's; "that many" is the damage, the trigger's amount.
        "Hunter's Prowess" => s(
            &["Until end of turn, target creature gets +3/+3 and gains trample and \"Whenever this creature deals combat damage to a player, draw that many cards.\""],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::DrawAmount]);
                spell(
                    d,
                    vec![CREATURE],
                    vec![
                        Effect::Pump { slot: 0, power: 3, toughness: 3 },
                        Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                        Effect::GrantCombatDamageTrigger { slot: 0, trigger: 0 },
                    ],
                );
            },
        ),
        "Restless Spire" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U} or {R}.",
                "{U}{R}: Until end of turn, this land becomes a 2/1 blue and red Elemental creature with \"During your turn, this creature has first strike.\" It's still a land.",
                "Whenever this land attacks, scry 1.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
                let elemental = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 1,
                    subtypes: &["Elemental"],
                    keywords: Keywords::NONE,
                    colors: Some([false, true, false, true, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                // It lasts only for this turn, so "during your turn" is settled as it resolves: first
                // strike for the rest of your own turn, none on another player's.
                let first_strike = Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE };
                let n = activated(
                    d,
                    "{U}{R}",
                    false,
                    vec![],
                    vec![elemental, Effect::StopUnlessCondition, first_strike],
                );
                d.activated[n].ability.condition = Some(Condition::YourTurn);
                on(d, When::Attacks, vec![], vec![Effect::Scry { n: 1 }]);
            },
        ),
        // "Another creature" is any player's, as Soul Warden's: yours, or an opponent's.
        "Rampaging Ferocidon" => s(
            &[
                "Players can't gain life.",
                "Whenever another creature enters, this creature deals 1 damage to that creature's controller.",
            ],
            |d, _| {
                d.lp_pb.players_cant_gain_life = true;
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::You)]);
                on(d, When::CreatureOpponentControlsEnters, vec![], vec![damage(1, Recipient::OpponentThatPlayer)]);
            },
        ),
        _ => None,
    }
}

pub const W4_U3_SCRIPTED: &[&str] = &[
    "Aegis Angel",
    "Misleading Signpost",
    "Hunter's Prowess",
    "Restless Spire",
    "Rampaging Ferocidon",
];
