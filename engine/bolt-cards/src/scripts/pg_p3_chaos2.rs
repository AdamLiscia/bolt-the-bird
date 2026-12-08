//! Lane PC: Adam's Chaos deck (NL 44, Yidris), the cards lane PB parked (59c62387). Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_chaos2.rs. Engine
//! pieces: bolt-core/src/game/lp_pc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPcEffect;

fn lane(e: LpPcEffect) -> Effect {
    Effect::LaneLpPc(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- random (CR 705, 706; the game's seeded RNG) ----
        "Grip of Chaos" => s(
            &["Whenever a spell or ability is put onto the stack, if it has a single target, reselect its target at random."],
            |d, _| {
                // Triggered from `Game::push_item` (game/lp_pc.rs); trigger 0.
                d.lp_pc.grip_of_chaos = true;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::GripReselect)]);
            },
        ),
        "Risky Move" => s(
            &[
                "At the beginning of each player's upkeep, that player gains control of this enchantment.",
                "When you gain control of this enchantment from another player, choose a creature you control and an opponent. Flip a coin. If you lose the flip, that opponent gains control of that creature.",
            ],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: false };
                on(d, upkeep, vec![], vec![lane(LpPcEffect::RiskyMoveUpkeep)]);
                // Trigger 1, on any control change from another player (game/lp_pc.rs).
                d.lp_pc.gain_control_trigger = true;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::RiskyMoveFlip)]);
            },
        ),
        "Wild Evocation" => s(
            &["At the beginning of each player's upkeep, that player reveals a card at random from their hand. If it's a land card, the player puts it onto the battlefield. Otherwise, the player casts it without paying its mana cost if able."],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: false };
                on(d, upkeep, vec![], vec![lane(LpPcEffect::WildEvocationReveal)]);
            },
        ),
        // ---- a choice for a player who isn't the controller; join forces ----
        "Collective Voyage" => s(
            &["Join forces — Starting with you, each player may pay any amount of mana. Each player searches their library for up to X basic land cards, where X is the total amount of mana paid this way, puts them onto the battlefield tapped, then shuffles."],
            |d, _| spell(d, vec![], vec![lane(LpPcEffect::JoinForcesBasics)]),
        ),
        "Ludevic, Necro-Alchemist" => s(
            &[
                "At the beginning of each player's end step, that player may draw a card if a player other than you lost life this turn.",
                "Partner",
            ],
            |d, _| {
                // An intervening "if" (CR 603.4): checked as it triggers and as it resolves.
                let mut a = Ability::new(vec![], vec![lane(LpPcEffect::ActivePlayerMayDraw)]);
                a.condition = Some(Condition::OpponentLostLifeThisTurn);
                d.triggers.push(Trigger {
                    when: When::EndStep { your_turn_only: false },
                    ability: a,
                });
            },
        ),
        "Hive Mind" => s(
            &["Whenever a player casts an instant or sorcery spell, each other player copies that spell. Each of those players may choose new targets for their copy."],
            |d, _| {
                // Triggered from the cast (game/lp_pc.rs), the spell in `extra`; trigger 0.
                d.lp_pc.hive_mind = true;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::EachOtherPlayerCopiesSpell)]);
            },
        ),
        "Curse of Verbosity" => s(
            &[
                "Enchant player",
                "Whenever enchanted player is attacked, you draw a card. Each opponent attacking that player does the same.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let draw = lane(LpPcEffect::YouAndAttackingOpponentDraw);
                on(d, When::LpOEnchantedPlayerAttacked, vec![], vec![draw]);
            },
        ),
        "Karazikar, the Eye Tyrant" => s(
            &[
                "Whenever you attack a player, tap target creature that player controls and goad it.",
                "Whenever an opponent attacks another one of your opponents, you and the attacking player each draw a card and lose 1 life.",
            ],
            |d, _| {
                // Above two players, once per player attacked, its target theirs (game/mp_pc.rs).
                d.mp_pc.role = bolt_core::MpPcRole::EachPlayerAttacked;
                on(d, When::YouAttack, vec![OPP_CREATURE], vec![Effect::Tap(0), Effect::Goad(0)]);
                // Trigger 1, pushed as attacks are declared above two players (game/lp_pc.rs).
                d.lp_pc.opponent_attacks_another = true;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::YouAndAttackerDrawLoseOne)]);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_CHAOS2_SCRIPTED: &[&str] = &[
    "Grip of Chaos",
    "Risky Move",
    "Wild Evocation",
    "Collective Voyage",
    "Ludevic, Necro-Alchemist",
    "Hive Mind",
    "Curse of Verbosity",
    "Karazikar, the Eye Tyrant",
];
