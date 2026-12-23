//! Cards push 4, lane U16: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u16.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The two modes as the Tarkir Sieges' (tdm_c).
        "Palace Siege" => s(
            &[
                "As this enchantment enters, choose Khans or Dragons.",
                "• Khans — At the beginning of your upkeep, return target creature card from your graveyard to your hand.",
                "• Dragons — At the beginning of your upkeep, each opponent loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                d.enter_modes = true;
                let upkeep = When::Upkeep { your_turn_only: true };
                let card = graveyard_cards(true, Controller::You);
                conditional(d, upkeep, Condition::ChosenMode(0), vec![card], vec![Effect::Bounce(0)]);
                let drain = vec![
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                ];
                conditional(d, upkeep, Condition::ChosenMode(1), vec![], drain);
            },
        ),
        // As Research Thief's, in the granted wording of Antagonist Incorporator (w3_s8).
        "Co-Option Adjutant" => s(
            &["Artifact creatures you control have \"Whenever this creature deals combat damage to a player, draw a card.\""],
            |d, _| on(d, When::YourArtifactCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]),
        ),
        // Only the active player attacks, so "each opponent attacking that player" is the active
        // player on another player's turn and nobody on yours. Exactly one of the two triggers.
        "Curse of Vitality" => s(
            &[
                "Enchant player",
                "Whenever enchanted player is attacked, you gain 2 life. Each opponent attacking that player does the same.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let gain = |who| Effect::GainLife { who, n: 2 };
                let attacked = When::LpOEnchantedPlayerAttacked;
                conditional(d, attacked, Condition::YourTurn, vec![], vec![gain(Who::You)]);
                let both = vec![gain(Who::You), gain(Who::ActivePlayer)];
                conditional(d, attacked, Condition::NotYourTurn, vec![], both);
            },
        ),
        "Spawnsire of Ulamog" => s(
            &[
                "Annihilator 1",
                "{4}: Create two 0/1 colorless Eldrazi Spawn creature tokens. They have \"Sacrifice this token: Add {C}.\"",
                "{20}: Cast any number of Eldrazi spells from among cards you own outside the game without paying their mana costs.",
            ],
            |d, t| {
                // Annihilator 1: the defending player, as Kozilek, Butcher of Truth's.
                let sacrifice = Effect::SacrificePermanents { who: Who::OpponentThatPlayer, n: 1 };
                on(d, When::Attacks, vec![], vec![sacrifice]);
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 2 };
                activated(d, "{4}", false, vec![], vec![spawn]);
                // Nothing is outside the game in a Bolt game (as Invasion of Arcavios), so there's
                // never a spell to cast.
                activated(d, "{20}", false, vec![], vec![]);
            },
        ),
        _ => None,
    }
}

pub const W4_U16_SCRIPTED: &[&str] = &[
    "Palace Siege",
    "Co-Option Adjutant",
    "Curse of Vitality",
    "Spawnsire of Ulamog",
];
