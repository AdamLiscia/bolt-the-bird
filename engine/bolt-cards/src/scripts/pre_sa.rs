//! NL Commander precons, lane SA: the unsupported cards of Political Puppets (cmd) and the other
//! lane-SA decks, card-only (no engine-core changes). Card text: assets/CMD_oracle_ext.json.
//! Tests: tests/pre_sa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpHEffect;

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
        // ---- Political Puppets (cmd) ----
        "Flametongue Kavu" => s(&["When this creature enters, it deals 4 damage to target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
        }),
        // As Oblivion Ring (lane H's exile and return), creatures only.
        "Journey to Nowhere" => s(
            &[
                "When this enchantment enters, exile target creature.",
                "When this enchantment leaves the battlefield, return the exiled card to the battlefield under its owner's control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::LaneLpH(LpHEffect::ORingExile(0))]);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::LaneLpH(LpHEffect::ORingReturn)]);
            },
        ),
        // You first, then each opponent (APNAP), as pg_d2's "each player draws".
        "Vision Skeins" => s(&["Each player draws two cards."], |d, _| {
            spell(d, vec![], vec![Effect::Draw { who: Who::You, n: 2 }, Effect::Draw { who: Who::EachOpponent, n: 2 }]);
        }),
        // A permanent of your choice, as annihilator's.
        "Perilous Research" => s(&["Draw two cards, then sacrifice a permanent."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::SacrificePermanents { who: Who::You, n: 1 }]);
        }),
        "False Prophet" => s(&["When this creature dies, exile all creatures."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::ExileAllOfType(1)]);
        }),
        // "That many" as Balefire Dragon's amount.
        "Rapacious One" => s(
            &["Whenever this creature deals combat damage to a player, create that many 0/1 colorless Eldrazi Spawn creature tokens. They have \"Sacrifice this token: Add {C}.\""],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensAmount { def: t.eldrazi_spawn }]),
        ),
        "Breath of Darigaaz" => s(
            &[
                "Kicker {2}",
                "Breath of Darigaaz deals 1 damage to each creature without flying and each player. If this spell was kicked, it deals 4 damage to each creature without flying and each player instead.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}");
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::Damage { amount: 1, kicked: Some(4), to: Recipient::EachCreature { without_flying: true } },
                        Effect::Damage { amount: 1, kicked: Some(4), to: Recipient::EachPlayer },
                    ],
                );
            },
        ),
        // Altar of Dementia's victim power as the amount, All Will Be One's amount damage to a player or object.
        "Brion Stoutarm" => s(
            &["{R}, {T}, Sacrifice another creature: Brion Stoutarm deals damage equal to the sacrificed creature's power to target player or planeswalker."],
            |d, _| {
                let player_or_pw = Filter { creatures: false, ..Filter::ANY };
                let n = activated(d, "{R}", true, vec![player_or_pw], vec![Effect::DamageAmountToAny(0)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        // Zealous Conscripts' threaten on any permanent, optional ("you may ... If you do").
        "Dominus of Fealty" => s(
            &["At the beginning of your upkeep, you may gain control of target permanent until end of turn. If you do, untap it and it gains haste until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                may(d, When::Upkeep { your_turn_only: true }, vec![PERMANENT], effects);
            },
        ),
        _ => None,
    }
}

pub const PRE_SA_SCRIPTED: &[&str] = &[
    "Flametongue Kavu",
    "Journey to Nowhere",
    "Vision Skeins",
    "Perilous Research",
    "False Prophet",
    "Rapacious One",
    "Breath of Darigaaz",
    "Brion Stoutarm",
    "Dominus of Fealty",
];
